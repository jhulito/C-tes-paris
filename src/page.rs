//! Le moteur dans une page web (téléphone ou navigateur) : mêmes vues que le serveur, sans réseau.
//!
//! Échanges avec le JavaScript : du JSON en UTF-8, écrit dans un tampon obtenu par `reserve`.
//! La page tient une instance pour les données et d'autres, jetables, pour les calculs.

use crate::analyse::{analyse, positions, Analyse, Options};
use crate::instinct::{self, Poids, Savoir};
use crate::question::{construit, Question};
use crate::icm::StructureGains;
use crate::magasin::*;
use crate::references;
use crate::tournoi::{Corrections, Tournoi};
use crate::winamax::Main;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;

thread_local! {
    static M: RefCell<Magasin> = RefCell::new({
        let mut m = Magasin::memoire();
        m.rapide = true;
        m
    });
    static INSTINCT: RefCell<Poids> = RefCell::new(instinct::base().poids());
    static SORTIE: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
}

#[link(wasm_import_module = "page")]
extern "C" {
    fn journal(p: *const u8, n: usize);
}

#[no_mangle]
pub extern "C" fn demarre() {
    std::panic::set_hook(Box::new(|i| {
        let s = i.to_string();
        unsafe { journal(s.as_ptr(), s.len()) }
    }));
}

#[no_mangle]
pub extern "C" fn reserve(n: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; n].into_boxed_slice()) as *mut u8
}

/// Traite une requête `{chemin, corps}` ; renvoie la longueur de la réponse, lue à `reponse()`.
#[no_mangle]
pub unsafe extern "C" fn requete(p: *mut u8, n: usize) -> usize {
    let e = Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n));
    #[derive(Deserialize)]
    struct R {
        chemin: String,
        #[serde(default)]
        corps: Value,
    }
    let r = serde_json::from_slice::<R>(&e).map_err(|e| e.to_string()).and_then(|r| traite(&r.chemin, r.corps));
    let s = match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "erreur": e }),
    };
    SORTIE.with(|x| {
        *x.borrow_mut() = s.to_string().into_bytes();
        x.borrow().len()
    })
}

#[no_mangle]
pub extern "C" fn reponse() -> *const u8 {
    SORTIE.with(|x| x.borrow().as_ptr())
}

fn lit<T: for<'a> Deserialize<'a>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("requête invalide : {e}"))
}

fn traite(chemin: &str, corps: Value) -> Result<Value, String> {
    let (tete, id) = chemin.split_once('/').unwrap_or((chemin, ""));
    let absent = || "introuvable".to_string();
    M.with(|m| {
        let mut m = m.borrow_mut();
        match tete {
            // ---- données
            "ajoute" => {
                #[derive(Deserialize)]
                struct D {
                    textes: Vec<(String, String)>,
                    /// D'autres textes suivent : le regroupement attendra le dernier envoi
                    #[serde(default)]
                    suite: bool,
                }
                let d: D = lit(corps)?;
                Ok(json!(m.ajoute_textes(d.textes, d.suite)))
            }
            "retire" => {
                // historiques dont le nom commence ainsi (tournoi d'exemple)
                let p: String = lit(corps)?;
                m.retire(&p);
                Ok(json!(true))
            }
            "restaure" => {
                // analyses déjà calculées, ici ou sur un autre appareil
                let v: Vec<Value> = lit(corps)?;
                let mut n = 0;
                for a in v.into_iter().filter_map(|a| serde_json::from_value::<Analyse>(a).ok()) {
                    if m.accepte(&a) {
                        m.ajoute(a);
                        n += 1;
                    }
                }
                Ok(json!(n))
            }
            "prochaine" => {
                let (sauf, legere): (Vec<String>, bool) = lit(corps)?;
                Ok(m.prochaine_sauf(&sauf, legere).map_or(Value::Null, |(id, passe)| {
                    let t = m.tournoi_de(&id).unwrap();
                    let x = t.mains.iter().find(|x| x.id == id).unwrap();
                    json!({"id": id, "passe": passe, "tournoi": *t, "corrections": m.corrections(&t.id), "structure": m.reglages.structure,
                           "generation": m.generation, "lourde": passe > 0 && x.lourde()})
                }))
            }
            "echec" => {
                let (id, e): (String, String) = lit(corps)?;
                m.echecs.insert(id, e);
                Ok(json!(true))
            }
            // tournoi de chaque main (null si inconnue)
            "index" => {
                let v: Vec<String> = lit(corps)?;
                Ok(json!(v.iter().map(|x| m.tournoi_de(x).map(|t| t.id.clone())).collect::<Vec<_>>()))
            }
            "generation" => Ok(json!(m.generation)),
            "en_cours" => {
                m.en_cours = lit(corps)?;
                Ok(json!(true))
            }
            "analyser" => {
                #[derive(Deserialize)]
                struct D {
                    main: Option<String>,
                    tournoi: Option<String>,
                }
                let d: D = lit(corps)?;
                if let Some(x) = d.main {
                    m.tournoi_de(&x).ok_or_else(absent)?;
                    m.echecs.remove(&x);
                    let p = m.analyses.get(&x).map_or(1, |a| (a.passe + 1).min(2));
                    m.demandes.push_front((x, p));
                } else if let Some(t) = d.tournoi {
                    let t = m.tournois.get(&t).cloned().ok_or_else(absent)?;
                    m.demandes.extend(t.mains.iter().map(|x| (x.id.clone(), 1)));
                }
                Ok(json!(true))
            }
            "corrections" => {
                #[derive(Deserialize)]
                struct D {
                    tournoi: String,
                    corrections: Corrections,
                }
                let mut d: D = lit(corps)?;
                if d.corrections.gains.as_ref().is_some_and(|g| g.len() > 100_000 || g.iter().any(|x| !x.is_finite() || *x < 0.0)) {
                    return Err("gains invalides".into());
                }
                d.corrections.restants.retain(|_, n| *n >= 2);
                m.reglages.corrections.insert(d.tournoi.clone(), d.corrections);
                m.oublie(&d.tournoi);
                Ok(json!(true))
            }
            "reglages" => {
                #[derive(Deserialize)]
                struct D {
                    structure: StructureGains,
                    jours_auto: i64,
                }
                if !corps.is_null() {
                    let d: D = lit(corps)?;
                    if !(0.01..=1.0).contains(&d.structure.part_payee) || !(1.0..=20.0).contains(&d.structure.min_cash) {
                        return Err("structure de gains invalide".into());
                    }
                    m.reglages.structure = d.structure;
                    m.reglages.jours_auto = d.jours_auto.clamp(0, 36500);
                }
                Ok(json!({"structure": m.reglages.structure, "jours_auto": m.reglages.jours_auto}))
            }
            // ---- vues
            "etat" => Ok(json!({
                "en_cours": m.en_cours, "tournois": m.tournois.len(),
                "mains": m.tournois.values().map(|t| t.mains.len()).sum::<usize>(), "analysees": m.analyses.len(), "reste": m.reste(), "muettes": m.muettes(),
            })),
            "tournois" => Ok(m.vue_tournois()),
            "tournoi" => m.vue_tournoi(id).ok_or_else(absent),
            "main" => m.vue_main(id).ok_or_else(absent),
            "bilan" => Ok(m.vue_bilan()),
            "ranges" => serde_json::to_value(references::charts()).map_err(|e| e.to_string()),
            // ---- calcul (instance jetable)
            "analyse" => {
                #[derive(Deserialize)]
                struct D {
                    id: String,
                    passe: u8,
                    tournoi: crate::tournoi::Tournoi,
                    corrections: Corrections,
                    structure: StructureGains,
                    /// Mémoire visée pour un arbre de flop, en Mo
                    memoire: u64,
                }
                let d: D = lit(corps)?;
                if !d.tournoi.termine(crate::horloge::maintenant()) {
                    return Err("tournoi en cours".into());
                }
                let x = d.tournoi.mains.iter().find(|x| x.id == d.id).ok_or_else(absent)?;
                let (a, lecon) = resout(&d.tournoi, x, &d.corrections, d.structure, d.passe, d.memoire)?;
                Ok(json!({"analyse": a, "lecon": lecon}))
            }
            // Réunit ce qui a été appris ici et ailleurs ; sert ensuite aux réponses immédiates
            "savoir" => {
                let v: Vec<String> = lit(corps)?;
                let mut s = instinct::base();
                let depart = s.flops;
                for x in v.iter().filter_map(|x| Savoir::lit(&octets(x)?)) {
                    s.ajoute(&x);
                }
                INSTINCT.with(|i| *i.borrow_mut() = s.poids());
                Ok(json!({"flops": s.flops, "tiens": s.flops - depart}))
            }
            // Additionne des leçons
            "retient" => {
                let v: Vec<String> = lit(corps)?;
                let mut s = Savoir::default();
                for x in v.iter().filter_map(|x| Savoir::lit(&octets(x)?)) {
                    s.ajoute(&x);
                }
                Ok(json!({"savoir": hexa(&s.octets()), "flops": s.flops, "erreur": s.erreurs / s.flops.max(1.0)}))
            }
            "situation" => {
                let q: Question = lit(corps)?;
                let s = construit(&q)?;
                Ok(json!({"main": s.main, "positions": positions(s.main.joueurs.len()), "suppose": s.suppose, "cle": s.cle(), "restants": s.corrections.restants.values().next()}))
            }
            "question" => {
                #[derive(Deserialize)]
                struct D {
                    question: Question,
                    passe: u8,
                    memoire: u64,
                    structure: StructureGains,
                }
                let d: D = lit(corps)?;
                let s = construit(&d.question)?;
                let (mut a, lecon) = resout(&s.tournoi, &s.main, &s.corrections, d.structure, d.passe, d.memoire)?;
                let mut x = a.decisions.pop().filter(|x| x.geste + 1 == s.main.gestes.len()).ok_or("pas de solution pour cette situation")?;
                // le dernier geste n'est là que pour poser la question : rien à juger
                x.textes.retain(|t| !t.contains(" coûte "));
                Ok(json!({"decision": x, "infos": a.infos, "alertes": a.alertes, "passe": a.passe, "ms": a.duree_ms, "lecon": lecon}))
            }
            _ => Err(absent()),
        }
    })
}

fn hexa(o: &[u8]) -> String {
    o.iter().map(|x| format!("{x:02x}")).collect()
}
fn octets(s: &str) -> Option<Vec<u8>> {
    s.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}

/// Analyse une main ; rend aussi ce que ses flops résolus en entier ont appris.
fn resout(t: &Tournoi, m: &Main, c: &Corrections, structure: StructureGains, passe: u8, memoire: u64) -> Result<(Analyse, Option<String>), String> {
    let instinct = INSTINCT.with(|i| i.borrow().clone());
    let appris: std::sync::Mutex<Option<Savoir>> = Default::default();
    let apprend = |v: Vec<instinct::Exemple>| {
        if !v.is_empty() {
            *appris.lock().unwrap() = Some(Savoir::lecon(&v, &instinct));
        }
    };
    let o = Options { memoire_max: (memoire * 3 / 2) << 20, economie: Some(memoire), instinct: Some(&instinct), apprend: Some(&apprend), ..Options::new(passe, 0) };
    let a = analyse(t, m, &t.cadre(c, structure), c, &o)?;
    let l = appris.lock().unwrap().take().map(|s| hexa(&s.octets()));
    Ok((a, l))
}
