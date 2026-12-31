//! Serveur web local : l'interface (téléphone ou PC) et son API JSON.

use crate::cartes::*;
use crate::icm::*;
use crate::magasin::*;
use crate::preflop::*;
use crate::references;
use crate::tournoi::Corrections;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

pub type Partage = Arc<Mutex<Magasin>>;

const INDEX: &str = include_str!("../web/index.html");
const APP: &str = include_str!("../web/app.js");
const STYLE: &str = include_str!("../web/style.css");
const MANIFESTE: &str = include_str!("../web/manifest.json");
const ICONE: &str = include_str!("../web/icone.svg");

/// Adresses par lesquelles le téléphone peut joindre ce PC (Wi-Fi, ou Tailscale en 100.x).
pub fn adresses(port: u16) -> Vec<String> {
    let mut v = vec![];
    // Aucun paquet n'est envoyé : on demande juste au système quelle interface il utiliserait
    for cible in ["192.168.1.1:80", "10.0.0.1:80", "100.100.100.100:80", "8.8.8.8:80"] {
        if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if s.connect(cible).is_ok() {
                if let Ok(a) = s.local_addr() {
                    let u = format!("http://{}:{port}", a.ip());
                    if !a.ip().is_loopback() && !a.ip().is_unspecified() && !v.contains(&u) {
                        v.push(u);
                    }
                }
            }
        }
    }
    v
}

pub fn qr(url: &str) -> String {
    qrcode::QrCode::new(url)
        .map(|c| c.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).quiet_zone(true).build())
        .unwrap_or_default()
}

fn entete(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn repond(r: Request, code: u16, genre: &str, corps: impl Into<Vec<u8>>) {
    let rep = Response::from_data(corps.into())
        .with_status_code(code)
        .with_header(entete("Content-Type", genre))
        .with_header(entete("Cache-Control", "no-store"))
        .with_header(entete("X-Content-Type-Options", "nosniff"))
        .with_header(entete("Referrer-Policy", "no-referrer"))
        .with_header(entete("X-Frame-Options", "DENY"))
        .with_header(entete(
            "Content-Security-Policy",
            "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'none'",
        ));
    let _ = r.respond(rep);
}

pub fn sert(serveur: Arc<Server>, magasin: Partage, port: u16) {
    let fils: Vec<_> = (0..4)
        .map(|_| {
            let (s, m) = (serveur.clone(), magasin.clone());
            std::thread::spawn(move || {
                while let Ok(r) = s.recv() {
                    traite(r, &m, port);
                }
            })
        })
        .collect();
    for f in fils {
        let _ = f.join();
    }
}

fn egal(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (p, q)| x | (p ^ q)) == 0
}

fn traite(mut r: Request, magasin: &Partage, port: u16) {
    let url = r.url().split('?').next().unwrap_or("").to_string();
    const HTML: &str = "text/html; charset=utf-8";
    match url.as_str() {
        "/" => return repond(r, 200, HTML, INDEX),
        "/app.js" => return repond(r, 200, "text/javascript; charset=utf-8", APP),
        "/style.css" => return repond(r, 200, "text/css; charset=utf-8", STYLE),
        "/manifest.json" => return repond(r, 200, "application/manifest+json", MANIFESTE),
        "/icone.svg" => return repond(r, 200, "image/svg+xml", ICONE),
        _ => {}
    }
    let Some(chemin) = url.strip_prefix("/api/").map(str::to_string) else {
        return repond(r, 404, "text/plain; charset=utf-8", "Introuvable");
    };
    let cle = r.headers().iter().find(|h| h.field.equiv("X-Cle")).map(|h| h.value.as_str().to_string()).unwrap_or_default();
    if !egal(&cle, &magasin.lock().unwrap().reglages.cle) {
        std::thread::sleep(std::time::Duration::from_millis(300));
        return repond(r, 401, "application/json", r#"{"erreur":"clé invalide"}"#);
    }
    let post = *r.method() == Method::Post;
    let mut corps = String::new();
    if post && r.as_reader().take(1 << 20).read_to_string(&mut corps).is_err() {
        return repond(r, 400, "application/json", r#"{"erreur":"corps illisible"}"#);
    }
    // Une erreur de calcul ne doit pas faire tomber le serveur
    let rep = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| api(&chemin, post, &corps, magasin, port)))
        .unwrap_or_else(|_| Err((500, "erreur interne".into())));
    match rep {
        Ok(v) => repond(r, 200, "application/json; charset=utf-8", v.to_string()),
        Err((c, e)) => repond(r, c, "application/json; charset=utf-8", json!({ "erreur": e }).to_string()),
    }
}

type Rep = Result<Value, (u16, String)>;

fn lit<'a, T: Deserialize<'a>>(corps: &'a str) -> Result<T, (u16, String)> {
    serde_json::from_str(corps).map_err(|e| (400, format!("requête invalide : {e}")))
}

fn api(chemin: &str, post: bool, corps: &str, magasin: &Partage, port: u16) -> Rep {
    let absent = || (404, "introuvable".to_string());
    let (tete, id) = chemin.split_once('/').unwrap_or((chemin, ""));
    let verrou = || magasin.lock().unwrap();
    match (tete, post) {
        ("etat", false) => {
            let m = verrou();
            Ok(json!({
                "en_cours": m.en_cours, "tournois": m.tournois.len(),
                "mains": m.tournois.values().map(|t| t.mains.len()).sum::<usize>(), "analysees": m.analyses.len(),
                "file": m.demandes.len(), "dossiers": m.dossiers().iter().map(|d| json!({"chemin": d, "existe": existe(d)})).collect::<Vec<_>>(),
            }))
        }
        ("tournois", false) => Ok(verrou().vue_tournois()),
        ("tournoi", false) => verrou().vue_tournoi(id).ok_or_else(absent),
        ("main", false) => verrou().vue_main(id).ok_or_else(absent),
        ("bilan", false) => Ok(verrou().vue_bilan()),
        ("ranges", false) => Ok(serde_json::to_value(references::charts()).unwrap()),
        ("appareils", false) => {
            let cle = verrou().reglages.cle.clone();
            Ok(json!(adresses(port)
                .iter()
                .map(|a| {
                    let u = format!("{a}/#cle={cle}");
                    json!({"adresse": a, "lien": u, "qr": qr(&u)})
                })
                .collect::<Vec<_>>()))
        }
        ("analyser", true) => {
            #[derive(Deserialize)]
            struct D {
                main: Option<String>,
                tournoi: Option<String>,
            }
            let d: D = lit(corps)?;
            let mut m = verrou();
            if let Some(x) = d.main {
                m.tournoi_de(&x).ok_or_else(absent)?;
                m.echecs.remove(&x);
                let p = m.analyses.get(&x).map_or(1, |a| (a.passe + 1).min(2));
                m.demandes.push_front((x, p));
            } else if let Some(t) = d.tournoi {
                let t = m.tournois.get(&t).cloned().ok_or_else(absent)?;
                m.demandes.extend(t.mains.iter().map(|x| (x.id.clone(), 1)));
            }
            Ok(json!({"ok": true}))
        }
        ("corrections", true) => {
            #[derive(Deserialize)]
            struct D {
                tournoi: String,
                corrections: Corrections,
            }
            let mut d: D = lit(corps)?;
            if let Some(g) = &d.corrections.gains {
                if g.iter().any(|x| !x.is_finite() || *x < 0.0) || g.len() > 100_000 {
                    return Err((400, "gains invalides".into()));
                }
            }
            d.corrections.restants.retain(|_, n| *n >= 2);
            let mut m = verrou();
            m.tournois.get(&d.tournoi).ok_or_else(absent)?;
            m.reglages.corrections.insert(d.tournoi.clone(), d.corrections);
            m.enregistre_reglages().map_err(|e| (500, e.to_string()))?;
            m.oublie(&d.tournoi);
            Ok(json!({"ok": true}))
        }
        ("reglages", false) => {
            let m = verrou();
            let r = &m.reglages;
            Ok(json!({"dossiers": r.dossiers, "structure": r.structure, "jours_auto": r.jours_auto, "approfondir": r.approfondir}))
        }
        ("reglages", true) => {
            #[derive(Deserialize)]
            struct D {
                dossiers: Vec<std::path::PathBuf>,
                structure: StructureGains,
                jours_auto: i64,
                approfondir: bool,
            }
            let d: D = lit(corps)?;
            if !(0.01..=1.0).contains(&d.structure.part_payee) || !(1.0..=20.0).contains(&d.structure.min_cash) {
                return Err((400, "structure de gains invalide".into()));
            }
            let mut m = verrou();
            m.reglages.dossiers = d.dossiers;
            m.reglages.structure = d.structure;
            m.reglages.jours_auto = d.jours_auto.clamp(0, 36500);
            m.reglages.approfondir = d.approfondir;
            m.enregistre_reglages().map_err(|e| (500, e.to_string()))?;
            m.actualise();
            Ok(json!({"ok": true}))
        }
        ("labo", true) => labo(lit(corps)?),
        _ => Err(absent()),
    }
}

/// Situation préflop libre.
#[derive(Deserialize)]
pub struct Labo {
    /// Tapis en bb, dans l'ordre UTG ... BB
    pub tapis: Vec<f64>,
    /// Primes en euros
    pub primes: Vec<f64>,
    /// Ante par joueur en bb
    pub ante: f64,
    /// Actions précédentes, puis c'est à la position suivante de décider
    pub ligne: Vec<Act>,
    pub icm: Option<LaboIcm>,
    /// Euros par bb quand il n'y a pas d'ICM (pour convertir les primes)
    pub euro_par_bb: f64,
}
#[derive(Deserialize)]
pub struct LaboIcm {
    pub inscrits: usize,
    pub restants: usize,
    pub part_prix: f64,
    pub prime_depart: f64,
    pub tapis_moyen: f64,
    pub structure: StructureGains,
}

pub fn labo(l: Labo) -> Rep {
    let n = l.tapis.len();
    let fini = |x: &f64| x.is_finite() && (0.0..=1e6).contains(x);
    if !(2..=6).contains(&n) || l.primes.len() != n || !l.tapis.iter().chain(&l.primes).all(fini) || l.tapis.iter().any(|&t| !(0.5..=500.0).contains(&t)) {
        return Err((400, "entre 2 et 6 tapis de 0,5 à 500 bb".into()));
    }
    if !(0.0..=1.0).contains(&l.ante) || l.ligne.len() > 12 || !(l.euro_par_bb > 0.0) {
        return Err((400, "ante ou actions invalides".into()));
    }
    let modele = match &l.icm {
        Some(i) => {
            if i.inscrits < i.restants || i.restants < n || i.inscrits > 200_000 || !fini(&i.tapis_moyen) || !(i.part_prix > 0.0) || !fini(&i.prime_depart) {
                return Err((400, "nombre de joueurs incohérent".into()));
            }
            let g = echelle_gains(i.inscrits, i.inscrits as f64 * i.part_prix, i.structure);
            let autres = i.restants - n;
            Modele::icm(g, autres, if autres > 0 { i.tapis_moyen.max(0.1) } else { 0.0 }, l.tapis.iter().sum(), 0.5)
                .avec_primes(autres as f64 * prime_moyenne(i.prime_depart, i.inscrits, i.restants, 0.5))
        }
        None => Modele::jetons(l.euro_par_bb, 0.5),
    };
    let mut ligne = l.ligne;
    ligne.push(Act::Fold); // simple marqueur : c'est ce nœud-là qu'on veut lire
    let k = ligne.len();
    let cfg = Config { tapis: l.tapis, ante: l.ante, primes: l.primes, cout_futur: vec![0.0; n], ligne, ..Default::default() };
    let mut s = Solver::new(cfg, Arc::new(modele));
    if s.nb_noeuds() > 60_000 {
        return Err((400, "situation trop grosse".into()));
    }
    s.resout(400);
    let d = s.decisions().into_iter().last().filter(|_| k > 0).ok_or((400, "le coup est déjà terminé".to_string()))?;
    let tot = part_range(&d.range).max(1e-9);
    Ok(json!({
        "position": crate::analyse::positions(n)[d.joueur],
        "actions": d.acts,
        "grille": d.strategie.iter().map(|x| crate::analyse::coder(x)).collect::<Vec<_>>(),
        "presence": crate::analyse::coder(&d.range),
        "ev": d.ev,
        "total": d.strategie.iter().map(|x| {
            let r: Vec<f32> = (0..NB_CLASSES).map(|i| x[i] * d.range[i]).collect();
            part_range(&r) / tot
        }).collect::<Vec<_>>(),
        "precision_bb": s.exploitabilite().iter().fold(0.0f64, |a, &b| a.max(b)),
    }))
}
