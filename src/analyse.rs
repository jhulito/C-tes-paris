//! Analyse complète d'une main : chaque décision du héros est comparée à la solution.

use crate::cartes::*;
use crate::equites;
use crate::icm::Modele;
use crate::postflop::{self, *};
use crate::preflop::{self, *};
use crate::references;
use crate::tournoi::*;
use crate::winamax::*;
use postflop_solver::{Action, PayoffTable, PostFlopGame};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

/// À augmenter quand le moteur change : les anciennes analyses sont alors refaites.
pub const VERSION: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Parfait,
    Correct,
    Imprecision,
    Erreur,
    GrosseErreur,
    /// Pas d'évaluation chiffrée (pot à plusieurs)
    Indicatif,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Choix {
    pub nom: String,
    /// fold | check | call | mise | relance | tapis
    pub genre: String,
    /// Fréquence théorique avec cette main précise
    pub freq: f32,
    /// EV en bb, relative au fold (ou au check préflop)
    pub ev: f32,
    /// Fréquence toutes mains confondues
    pub freq_range: f32,
}

/// Grille 13x13 compacte : une chaîne de 169 caractères par action, 'a' = 0 % ... 'u' = 100 %.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Grille {
    pub actions: Vec<String>,
    pub presence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DecisionVue {
    pub rue: Rue,
    pub geste: usize,
    pub titre: String,
    pub choix: Vec<Choix>,
    pub jouee: usize,
    pub meilleure: usize,
    /// Coût de l'erreur en bb
    pub perte: f32,
    pub pot: f32,
    pub verdict: Verdict,
    pub main: String,
    pub equite: Option<f32>,
    pub cote: Option<f32>,
    pub grille: Option<Grille>,
    /// Range supposée de l'adversaire principal
    pub adverse: Option<String>,
    pub nom_adverse: Option<String>,
    /// Chart théorique (jetons, tapis égaux) la plus proche
    pub reference: Option<references::Vue>,
    /// Fréquences avec cette main sans ICM ni prime (mêmes tapis)
    pub en_jetons: Option<Vec<f32>>,
    pub textes: Vec<String>,
    /// Précision de la résolution, en % du pot
    pub precision: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Infos {
    pub restants: Option<usize>,
    pub payes: usize,
    pub inscrits: usize,
    pub tapis_moyen: f64,
    pub icm: bool,
    pub chrono: Chrono,
    /// Valeur de chaque prime pour le héros, en bb (0 s'il ne couvre pas)
    pub primes_bb: Vec<f64>,
    pub gains_estimes: bool,
    /// Ce que vaut un jeton gagné par rapport à un jeton perdu (1 = pas de pression ICM)
    pub pression: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Analyse {
    pub version: u32,
    pub passe: u8,
    pub main: String,
    pub decisions: Vec<DecisionVue>,
    pub perte: f32,
    pub infos: Infos,
    pub alertes: Vec<String>,
    pub duree_ms: u64,
}

/// Ce qui décide si une fiche de la mémoire convient.
#[derive(Clone, Debug)]
pub struct Rappel<'a> {
    pub flop: &'a [Carte],
    /// Positions (0 = premier à parler avant le flop) du joueur hors position, puis de l'autre
    pub places: [usize; 2],
    pub agresseur_oop: bool,
    /// Tapis effectif / pot
    pub spr: f32,
}

pub struct Options<'a> {
    /// 0 = réponse immédiate, 1 = première passe, 2 = approfondie, 9 = leçon (atelier)
    pub passe: u8,
    pub memoire_max: u64,
    /// Appareil modeste (téléphone) : mémoire visée pour un arbre, en Mo. Au flop, on ne garde
    /// qu'une partie des combos s'il le faut pour y tenir.
    pub economie: Option<u64>,
    pub stop: &'a (dyn Fn() -> bool + Sync),
    /// Passe 0 (réponse immédiate) : le flop est résolu avec ce qui a été appris
    pub instinct: Option<&'a crate::instinct::Poids>,
    /// Reçoit la leçon de chaque flop résolu en entier
    pub apprend: Option<&'a (dyn Fn(Vec<crate::instinct::Exemple>) + Sync)>,
    /// Passe 0 : fiche d'un flop déjà résolu, selon le flop, l'agresseur hors position ou non, et la profondeur
    pub memoire: Option<&'a (dyn Fn(&Rappel) -> Option<crate::memoire::Fiche> + Sync)>,
}

impl Options<'_> {
    pub fn new(passe: u8, memoire_max: u64) -> Self {
        Options { passe, memoire_max, economie: None, stop: &|| false, instinct: None, apprend: None, memoire: None }
    }
}

pub fn positions(n: usize) -> &'static [&'static str] {
    match n {
        2 => &["SB", "BB"],
        3 => &["BTN", "SB", "BB"],
        4 => &["CO", "BTN", "SB", "BB"],
        5 => &["HJ", "CO", "BTN", "SB", "BB"],
        _ => &["UTG", "HJ", "CO", "BTN", "SB", "BB"],
    }
}

pub fn code(f: f32) -> char {
    (b'a' + (f.clamp(0.0, 1.0) * 20.0).round() as u8) as char
}

pub fn coder(v: &[f32]) -> String {
    v.iter().map(|&f| code(f)).collect()
}

fn bb(x: f64) -> String {
    let s = if x.abs() >= 10.0 { format!("{x:.1}") } else { format!("{x:.2}") };
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    s.replace('.', ",")
}

fn pct(x: f32) -> String {
    format!("{:.0} %", x * 100.0)
}

/// `bruit` : imprécision du calcul en part du pot. Un écart plus petit ne prouve pas une erreur.
fn juge(perte: f32, freq: f32, pot: f32, bruit: f32) -> Verdict {
    let r = (perte / pot.max(1.0) - 0.5 * bruit).max(0.0);
    if freq >= 0.15 && r < 0.05f32.max(1.5 * bruit) || r <= 0.005 {
        Verdict::Parfait
    } else if r <= 0.015 {
        Verdict::Correct
    } else if r <= 0.05 || perte < 0.15 {
        Verdict::Imprecision
    } else if r <= 0.12 || perte < 0.5 {
        Verdict::Erreur
    } else {
        Verdict::GrosseErreur
    }
}

struct Contexte<'a> {
    m: &'a Main,
    modele: Arc<Modele>,
    cfg: Config,
    primes: Vec<f64>,
    noms: &'static [&'static str],
}

pub fn analyse(t: &Tournoi, m: &Main, cadre: &Cadre, corr: &Corrections, o: &Options) -> Result<Analyse, String> {
    let depart = crate::horloge::Instant::now();
    let n = m.joueurs.len();
    if n > MAX_J {
        return Err("table de plus de 6 joueurs".into());
    }
    let h = m.heros;
    let restants = t.restants(m, cadre, corr);
    let modele = Arc::new(t.modele(m, cadre, restants));
    let chrono = t.chrono(m);
    let tapis: Vec<f64> = m.joueurs.iter().map(|j| j.tapis / m.bb).collect();
    let primes: Vec<f64> =
        m.joueurs.iter().map(|j| if cadre.ko { j.prime.unwrap_or(cadre.prime_depart) } else { 0.0 }).collect();
    let mut alertes = vec![];
    if cadre.ko && !cadre.primes_lues {
        alertes.push("Les primes ne figurent pas dans ce fichier : valeur de départ supposée pour tout le monde.".into());
    }
    if !modele.est_icm() {
        alertes.push("Nombre de joueurs ou dotation inconnus : calcul en jetons, sans ICM.".into());
    }
    let sb = m.joueurs[if n == 2 { 0 } else { n - 2 }].blinde / m.bb;

    // Ligne préflop, tronquée après la dernière décision du héros s'il s'est couché
    let mut ligne: Vec<(usize, Act, usize)> = vec![];
    let mut mis: Vec<f64> = m.joueurs.iter().map(|j| j.blinde / m.bb).collect();
    for (i, g) in m.gestes.iter().enumerate().take_while(|(_, g)| g.rue == Rue::Preflop) {
        let x = g.total / m.bb;
        let max = tapis[g.joueur] - m.joueurs[g.joueur].ante / m.bb;
        let a = match g.coup {
            Coup::Fold => Act::Fold,
            Coup::Check => Act::Check,
            Coup::Call => Act::Call(x),
            _ if g.tapis || x >= max - 1e-6 => Act::AllIn(max),
            _ => Act::Raise(x),
        };
        mis[g.joueur] = x;
        ligne.push((g.joueur, a, i));
        if g.joueur == h && a == Act::Fold {
            break;
        }
    }
    let Some(derniere) = ligne.iter().rposition(|l| l.0 == h) else {
        return Ok(Analyse {
            version: VERSION,
            passe: o.passe,
            main: m.id.clone(),
            decisions: vec![],
            perte: 0.0,
            infos: infos(cadre, restants, &modele, chrono, &tapis, &primes, h),
            alertes,
            duree_ms: 0,
        });
    };
    // Si le coup s'arrête préflop après le héros, la suite ne le concerne plus
    let postflop = m.gestes.iter().any(|g| g.rue > Rue::Preflop && g.joueur == h);
    if !postflop {
        ligne.truncate(derniere + 1);
    }
    let cfg = Config {
        tapis: tapis.clone(),
        ante: m.ante / m.bb,
        sb,
        primes: primes.clone(),
        cout_futur: if modele.est_icm() { cout_futur(n, &chrono, m.bb) } else { vec![0.0; n] },
        ligne: ligne.iter().map(|l| l.1).collect(),
        pousse_ou_passe: false,
    };
    let c = Contexte { m, modele: modele.clone(), cfg: cfg.clone(), primes: primes.clone(), noms: positions(n) };
    let iterations = match o.passe {
        0 | 9 => 150,
        1 => 300,
        _ => 800,
    };
    let lance = |cfg: Config, modele: Arc<Modele>| {
        let mut s = Solver::new(cfg, modele);
        // arbres géants (pots limpés à plusieurs) : moins d'itérations, sans descendre sous 80
        let it = iterations.min(if o.passe == 0 { (120_000 / s.nb_noeuds().max(1)).max(30) } else { (iterations * 6000 / s.nb_noeuds().max(1)).max(80) });
        let t = crate::horloge::Instant::now();
        let d = s.resout_ligne(it, (!postflop).then_some(h));
        if std::env::var_os("LABO_POKER_CHRONO").is_some() {
            eprintln!("préflop : {} nœuds, {it} itérations, {:?}", s.nb_noeuds(), t.elapsed());
        }
        (s, d)
    };
    let (solveur, dec) = lance(cfg.clone(), modele.clone());
    if (o.stop)() {
        return Err("interrompu".into());
    }
    let special = modele.est_icm() || primes.iter().any(|&p| p > 0.0);
    let dec_jetons = (special && ![0, 9].contains(&o.passe)).then(|| {
        lance(Config { primes: vec![0.0; n], cout_futur: vec![0.0; n], ..cfg.clone() }, Arc::new(Modele::jetons(1.0, 0.5))).1
    });

    let mut decisions = vec![];
    let decalage = ligne.len() - dec.len();
    for (k, d) in dec.iter().enumerate() {
        let (j, _, geste) = ligne[decalage + k];
        debug_assert_eq!(j, d.joueur);
        if j == h {
            let dj = dec_jetons.as_ref().and_then(|v| v.get(k)).filter(|x| x.acts.len() == d.acts.len());
            if let Some(v) = vue_preflop(&c, &ligne[..decalage + k], d, dj, &dec[..k], &solveur, geste) {
                decisions.push(v);
            }
        }
    }

    if postflop {
        if let Some(issue) = solveur.issue(&dec) {
            if let Err(e) = joue_postflop(&c, &issue, o, &mut decisions, &mut alertes) {
                if e == "interrompu" {
                    return Err(e);
                }
                alertes.push(format!("Postflop non résolu : {e}."));
            }
        }
    }
    let perte = decisions.iter().filter(|d| d.verdict != Verdict::Indicatif).map(|d| d.perte).sum();
    Ok(Analyse {
        version: VERSION,
        passe: o.passe,
        main: m.id.clone(),
        decisions,
        perte,
        infos: infos(cadre, restants, &modele, chrono, &tapis, &primes, h),
        alertes,
        duree_ms: depart.elapsed().as_millis() as u64,
    })
}

fn infos(cadre: &Cadre, restants: Option<usize>, modele: &Modele, chrono: Chrono, tapis: &[f64], primes: &[f64], h: usize) -> Infos {
    let valeur = |t: &[f64]| modele.utilite(t, h, primes, 0.0);
    let u = |d: f64| {
        let mut t = tapis.to_vec();
        t[h] = (t[h] + d).max(0.0);
        valeur(&t)
    };
    let d = (tapis[h] * 0.1).min(1.0);
    let par_bb = ((u(d) - u(-d)) / (2.0 * d)).max(1e-9);
    // Pression ICM mesurée sur un quitte ou double contre le plus gros tapis (hors prime)
    let v = (0..tapis.len()).filter(|&q| q != h).max_by(|&a, &b| tapis[a].total_cmp(&tapis[b])).unwrap();
    let eff = tapis[h].min(tapis[v]);
    let transfert = |x: f64| {
        let mut t = tapis.to_vec();
        t[h] += x;
        t[v] -= x;
        valeur(&t)
    };
    let (gagne, perd) = (transfert(eff) - valeur(tapis), valeur(tapis) - transfert(-eff));
    Infos {
        restants,
        payes: cadre.gains.len(),
        inscrits: cadre.inscrits,
        tapis_moyen: if modele.nb_autres > 0 { modele.tapis_autres } else { tapis.iter().sum::<f64>() / tapis.len() as f64 },
        icm: modele.est_icm(),
        chrono,
        primes_bb: (0..tapis.len())
            .map(|q| {
                if q == h || tapis[q] > tapis[h] + 1e-9 {
                    return 0.0;
                }
                let pv = if modele.est_icm() { modele.proba_victoire(tapis, h) } else { 0.0 };
                primes[q] * (modele.part_cash + (1.0 - modele.part_cash) * pv) / par_bb
            })
            .collect(),
        gains_estimes: cadre.gains_estimes,
        pression: if perd > 1e-9 { gagne / perd } else { 1.0 },
    }
}

pub fn nom_act(a: &Act) -> (String, &'static str) {
    match a {
        Act::Fold => ("Fold".into(), "fold"),
        Act::Check => ("Check".into(), "check"),
        Act::Call(x) if *x <= 1.0 + 1e-9 => ("Limp".into(), "call"),
        Act::Call(_) => ("Call".into(), "call"),
        Act::Raise(x) => (format!("Relance {} bb", bb(*x)), "relance"),
        Act::AllIn(x) => (format!("Tapis {} bb", bb(*x)), "tapis"),
    }
}

fn vue_preflop(
    c: &Contexte,
    avant: &[(usize, Act, usize)],
    d: &preflop::Decision,
    jetons: Option<&preflop::Decision>,
    decs: &[preflop::Decision],
    s: &Solver,
    geste: usize,
) -> Option<DecisionVue> {
    let (m, h) = (c.m, c.m.heros);
    let [c1, c2] = m.joueurs[h].cartes?;
    let k = classe(c1, c2);
    let jouee = d.jouee?;
    let na = d.acts.len();
    // Pot au moment de décider
    let mut mis: Vec<f64> = m.joueurs.iter().map(|j| j.blinde / m.bb).collect();
    for &(j, a, _) in avant {
        if let Act::Call(x) | Act::Raise(x) | Act::AllIn(x) = a {
            mis[j] = x;
        }
    }
    let pot = mis.iter().sum::<f64>() + m.joueurs.iter().map(|j| j.ante).sum::<f64>() / m.bb;
    let tot: f32 = part_range(&d.range).max(1e-9);
    let choix: Vec<Choix> = (0..na)
        .map(|a| {
            let (nom, genre) = nom_act(&d.acts[a]);
            let r: Vec<f32> = (0..169).map(|i| d.range[i] * d.strategie[a][i]).collect();
            Choix { nom, genre: genre.into(), freq: d.strategie[a][k], ev: d.ev[a][k], freq_range: part_range(&r) / tot }
        })
        .collect();
    let meilleure = (0..na).max_by(|&a, &b| d.ev[a][k].total_cmp(&d.ev[b][k]))?;
    let perte = (d.ev[meilleure][k] - d.ev[jouee][k]).max(0.0);
    let verdict = juge(perte, d.strategie[jouee][k], pot as f32, 0.0);
    let perte = if verdict == Verdict::Parfait { 0.0 } else { perte }; // écart sous le bruit du calcul

    // Situation : qui a ouvert, qui a payé
    let relances: Vec<usize> = avant.iter().filter(|x| matches!(x.1, Act::Raise(_) | Act::AllIn(_))).map(|x| x.0).collect();
    let limps = avant.iter().filter(|x| matches!(x.1, Act::Call(_))).count();
    // le premier à entrer a-t-il limpé ?
    let limpe = avant.iter().find(|x| x.1 != Act::Fold).is_some_and(|x| matches!(x.1, Act::Call(_)));
    let pos = c.noms[h];
    let titre = match (relances.len(), limps) {
        (0, 0) => format!("Ouverture au {pos}"),
        (0, _) => format!("{pos} face à un limp"),
        (1, 0) => format!("{pos} face à l'ouverture {}", du(c.noms[relances[0]])),
        (1, _) if limpe => format!("{pos} face à la relance {} après un limp", du(c.noms[relances[0]])),
        (1, _) => format!("{pos} face à l'ouverture {} et un call", du(c.noms[relances[0]])),
        (2, _) => format!("{pos} face au 3-bet {}", du(c.noms[relances[1]])),
        _ => format!("{pos} face à une surrelance"),
    };
    let adverse_i = relances.last().copied().filter(|&q| q != h);
    let mut range_adv = None;
    if let Some(q) = adverse_i {
        let mut r = vec![1.0f32; 169];
        for x in decs.iter().filter(|x| x.joueur == q) {
            if let Some(a) = x.jouee {
                r = range_apres(&r, &x.acts, &x.strategie, &x.ev, a);
            }
        }
        range_adv = Some(r);
    }
    let t = equites::tables();
    let equite = range_adv.as_ref().map(|r| {
        let (mut x, mut n) = (0.0, 1e-9);
        for z in 0..169 {
            x += t.poids_eq[k * 169 + z] * r[z];
            n += t.poids[k * 169 + z] * r[z];
        }
        x / n
    });
    let enjeu = mis.iter().cloned().fold(0.0, f64::max);
    let payer = (enjeu - mis[h]).min(c.cfg.tapis[h] - c.cfg.ante - mis[h]).max(0.0);
    let cote = (payer > 1e-9 && !relances.is_empty()).then(|| (payer / (pot + payer)) as f32);

    let vivants: Vec<usize> = (0..m.joueurs.len()).filter(|&q| !avant.iter().any(|x| x.0 == q && x.1 == Act::Fold)).collect();
    let utile = vivants.iter().filter(|&&q| q != h).map(|&q| c.cfg.tapis[q].min(c.cfg.tapis[h])).fold(0.0, f64::max);
    let a_tapis = matches!(avant.iter().rev().find(|x| !matches!(x.1, Act::Fold)), Some(x) if matches!(x.1, Act::AllIn(_)));
    let reference = references::cherche(m.joueurs.len(), utile, h, &relances, limps, a_tapis, k);

    // Explications
    let mut textes = vec![];
    let main = nom_classe(k);
    let g = |x: &[f32], a: usize| x[a];
    let freqs: Vec<f32> = (0..na).map(|a| d.strategie[a][k]).collect();
    let dominante = (0..na).max_by(|&a, &b| freqs[a].total_cmp(&freqs[b])).unwrap();
    textes.push(if g(&freqs, dominante) > 0.95 {
        format!("Avec {main} et {} bb utiles, la solution est nette : {}.", bb(utile), choix[dominante].nom.to_lowercase())
    } else {
        let mix: Vec<String> = (0..na)
            .filter(|&a| freqs[a] > 0.05)
            .map(|a| format!("{} {}", choix[a].nom.to_lowercase(), pct(freqs[a])))
            .collect();
        format!("Avec {main} et {} bb utiles, la solution mélange : {}.", bb(utile), mix.join(", "))
    });
    if perte > 0.02 {
        textes.push(format!("{} coûte {} bb par rapport à {}.", choix[jouee].nom, bb(perte as f64), choix[meilleure].nom.to_lowercase()));
    }
    let en_jetons = jetons.map(|j| (0..na).map(|a| j.strategie[a][k]).collect::<Vec<f32>>());
    if let Some(j) = jetons {
        let joue = |x: &preflop::Decision| 1.0 - x.strategie[0].iter().zip(&x.range).enumerate().map(|(i, (f, r))| f * r * combos_classe(i) as f32).sum::<f32>() / (part_range(&x.range) * 1326.0).max(1e-9);
        let (a, b) = (joue(j), joue(d));
        if (a - b).abs() > 0.02 && d.acts[0] == Act::Fold {
            let sens = if b > a { "plus large" } else { "plus serré" };
            let mut pourquoi = vec![];
            if c.primes.iter().any(|&p| p > 0.0) {
                pourquoi.push("primes");
            }
            if c.modele.est_icm() {
                pourquoi.push("ICM");
            }
            textes.push(format!("{} : il faut jouer {sens} ici ({} des mains au lieu de {} en jetons purs).", majuscule(&pourquoi.join(" et ")), pct(b), pct(a)));
        }
    }
    if let (Some(e), Some(q), Some(ct)) = (equite, adverse_i, cote) {
        textes.push(format!("Ta main a {} d'équité contre la range {} ; il en faut {} en jetons pour payer.", pct(e), du(c.noms[q]), pct(ct)));
        let couvre = c.cfg.tapis[h] >= c.cfg.tapis[q] - 1e-9;
        if c.primes[q] > 0.0 {
            textes.push(if couvre {
                format!("Tu couvres {} : sa prime ({} €) est à prendre, ce qui abaisse l'équité nécessaire.", c.noms[q], bb(c.primes[q]))
            } else {
                format!("Tu ne couvres pas {} : sa prime n'est pas en jeu pour toi, alors que la tienne l'est pour lui.", c.noms[q])
            });
        }
    }
    let _ = s;
    let std = matches!(d.acts[jouee], Act::Raise(_)).then(|| taille_standard(c, h, &relances, limps, utile, enjeu)).flatten();
    if let (Act::Raise(x), Some((lo, hi))) = (d.acts[jouee], std) {
        if x > hi * 1.15 || x < lo * 0.85 {
            textes.push(format!("Taille : {} bb, alors que le standard est autour de {} bb.", bb(x), if (hi - lo) < 0.05 { bb(lo) } else { format!("{} à {}", bb(lo), bb(hi)) }));
        }
    }
    Some(DecisionVue {
        rue: Rue::Preflop,
        geste,
        titre,
        choix,
        jouee,
        meilleure,
        perte,
        pot: pot as f32,
        verdict,
        main,
        equite,
        cote,
        grille: Some(Grille { actions: d.strategie.iter().map(|s| coder(s)).collect(), presence: coder(&d.range) }),
        adverse: range_adv.map(|r| coder(&r)),
        nom_adverse: adverse_i.map(|q| c.noms[q].to_string()),
        reference,
        en_jetons,
        textes,
        precision: None,
    })
}

fn du(p: &str) -> String {
    match p {
        "UTG" | "HJ" => format!("d'{p}").replace("d'HJ", "du HJ"),
        "SB" | "BB" => format!("de la {p}"),
        _ => format!("du {p}"),
    }
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn taille_standard(c: &Contexte, h: usize, relances: &[usize], limps: usize, utile: f64, enjeu: f64) -> Option<(f64, f64)> {
    let n = c.m.joueurs.len();
    let ip = |q: usize| rang_postflop(n, h) > rang_postflop(n, q);
    match (relances.len(), limps) {
        (0, 0) if c.noms[h] == "SB" => Some(if utile > 40.0 { (2.5, 3.5) } else { (2.0, 3.0) }),
        (0, 0) => Some(if utile > 60.0 { (2.2, 2.5) } else if utile > 30.0 { (2.0, 2.3) } else { (2.0, 2.1) }),
        (0, l) => Some((3.0 + l as f64 - 1.0, 4.0 + l as f64)),
        (1, 0) => {
            let k = if ip(relances[0]) { (2.8, 3.3) } else { (3.5, 4.5) };
            Some((enjeu * k.0, enjeu * k.1))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Postflop

struct Etat {
    base: Vec<f64>, // tapis restants (bb)
    pot: f64,
    vivants: Vec<usize>,
    ranges: Vec<Vec<f32>>, // 1326 combos par joueur
    /// Incertitude (part du pot) héritée d'un flop résolu sur une partie des combos
    flou: f32,
}

fn joue_postflop(c: &Contexte, issue: &Issue, o: &Options, sortie: &mut Vec<DecisionVue>, alertes: &mut Vec<String>) -> Result<(), String> {
    let (m, h) = (c.m, c.m.heros);
    let n = m.joueurs.len();
    let ante: Vec<f64> = m.joueurs.iter().map(|j| j.ante / m.bb).collect();
    let mut e = Etat {
        base: (0..n).map(|p| (c.cfg.tapis[p] - ante[p] - issue.mis[p]).max(0.0)).collect(),
        pot: issue.mis.iter().sum::<f64>() + ante.iter().sum::<f64>(),
        vivants: issue.ranges.iter().map(|r| r.0).collect(),
        ranges: vec![vec![]; n],
        flou: 0.0,
    };
    for (p, r) in &issue.ranges {
        e.ranges[*p] = range_combos(r);
    }
    let [c1, c2] = m.joueurs[h].cartes.ok_or("cartes inconnues")?;
    let moi = index_combo(c1, c2);
    let derniere_heros = m.gestes.iter().rposition(|g| g.joueur == h).unwrap();
    let mut agresseur = m
        .gestes
        .iter()
        .filter(|g| g.rue == Rue::Preflop && g.coup == Coup::Relance)
        .next_back()
        .map(|g| g.joueur);
    for (rue, nb) in [(Rue::Flop, 3), (Rue::Turn, 4), (Rue::River, 5)] {
        let gestes: Vec<(usize, &Geste)> = m.gestes.iter().enumerate().filter(|(_, g)| g.rue == rue).collect();
        if gestes.is_empty() || m.plateau.len() < nb || gestes[0].0 > derniere_heros {
            break;
        }
        let plateau = &m.plateau[..nb];
        // La main du héros reste possible même si la théorie ne l'aurait pas amenée ici
        let max = e.ranges[h].iter().cloned().fold(0.0, f32::max).max(1e-6);
        e.ranges[h][moi] = e.ranges[h][moi].max(0.05 * max);
        if e.vivants.len() == 2 && std::env::var_os("V_MULTI").is_none() {
            rue_a_deux(c, &mut e, rue, plateau, &gestes, moi, agresseur, o, sortie, derniere_heros)?;
            if rue == Rue::Flop && e.flou > 0.0 {
                alertes.push("Calcul allégé au flop (une partie des mains possibles) : un écart de 0,1 bb environ sur la suite ne veut rien dire.".into());
            }
        } else {
            if rue == Rue::Flop {
                alertes.push(format!("Flop à {} joueurs : solution approchée. À plus de deux, la théorie n'a pas de réponse unique.", e.vivants.len()));
            }
            rue_multi(c, &mut e, rue, plateau, &gestes, moi, o, sortie, derniere_heros)?;
        }
        // Mise à jour des tapis et du pot
        let mut mis = vec![0.0f64; n];
        for (_, g) in &gestes {
            mis[g.joueur] = g.total / m.bb;
            if g.coup == Coup::Fold {
                e.vivants.retain(|&p| p != g.joueur);
            }
            if matches!(g.coup, Coup::Mise | Coup::Relance) {
                agresseur = Some(g.joueur);
            }
        }
        for p in 0..n {
            e.base[p] = (e.base[p] - mis[p]).max(0.0);
            e.pot += mis[p];
        }
        if !e.vivants.contains(&h) || e.vivants.len() < 2 || e.vivants.iter().filter(|&&p| e.base[p] > 1e-6).count() < 2 {
            break;
        }
    }
    Ok(())
}

/// Gains postflop en ICM + primes, en unités de l'arbre, relatifs à « j'abandonne tout de suite ».
fn table_gains(c: &Contexte, e: &Etat, j: [usize; 2], eff: f64) -> Option<PayoffTable> {
    let primes = &c.primes;
    if !c.modele.est_icm() && primes.iter().all(|&p| p <= 0.0) {
        return None;
    }
    let n = c.m.joueurs.len();
    let cf = &c.cfg.cout_futur;
    let valeur = |p: usize, q: usize, a: f64, part: f64| {
        let mut t = e.base.clone();
        t[p] += -a + part * (e.pot + 2.0 * a);
        t[q] += -a + (1.0 - part) * (e.pot + 2.0 * a);
        let prime = if t[q] <= 1e-6 { primes[q] } else { 0.0 };
        for x in 0..n {
            t[x] = if t[x] > 1e-6 { (t[x] - cf[x]).max(t[x] * 0.25) } else { 0.0 };
        }
        c.modele.utilite(&t, p, primes, prime)
    };
    let echelle: Vec<(f64, f64)> = (0..2)
        .map(|i| {
            let (p, q) = (j[i], j[1 - i]);
            let zero = valeur(p, q, 0.0, 0.0);
            // euros par bb autour de la situation présente
            let pente = (valeur(p, q, 0.0, 1.0) - zero) / e.pot;
            (zero, pente.max(1e-12))
        })
        .collect();
    let ligne = |a: f64| {
        [0, 1].map(|i| {
            [1.0, 0.5, 0.0].map(|part| (valeur(j[i], j[1 - i], a, part) - echelle[i].0) / echelle[i].1 * UNITE)
        })
    };
    const K: usize = 24;
    Some(PayoffTable {
        grid: (0..=K).map(|k| ligne((eff * k as f64 / K as f64).min(eff - 1e-3).max(0.0))).collect(),
        allin: ligne(eff),
    })
}

fn nom_action(a: &Action, pot: f64, enjeu: f64, moi: f64) -> (String, String) {
    let u = |x: i32| x as f64 / UNITE;
    let (n, g) = match a {
        Action::Fold => ("Fold".to_string(), "fold"),
        Action::Check => ("Check".into(), "check"),
        Action::Call => ("Call".into(), "call"),
        Action::Bet(x) => (format!("Mise {} bb ({} pot)", bb(u(*x)), pct((u(*x) / pot) as f32)), "mise"),
        Action::Raise(x) => (format!("Relance à {} bb", bb(u(*x))), "relance"),
        Action::AllIn(x) => (format!("Tapis {} bb", bb(u(*x))), "tapis"),
        _ => (String::new(), ""),
    };
    let _ = (enjeu, moi);
    (n, g.into())
}

/// Fréquence supposée d'une action hors théorie selon le rang `q` de la main dans la range (1 = la meilleure).
fn frequence_supposee(a: &Action, q: f32) -> f32 {
    match a {
        Action::Check => if q > 0.8 { 0.4 } else { 1.0 },
        Action::Call => if q < 0.3 { 0.02 } else if q > 0.9 { 0.5 } else { 1.0 },
        _ => ((q - 0.4) / 0.4).clamp(0.15, 1.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn rue_a_deux(
    c: &Contexte,
    e: &mut Etat,
    rue: Rue,
    plateau: &[Carte],
    gestes: &[(usize, &Geste)],
    moi: usize,
    agresseur: Option<usize>,
    o: &Options,
    sortie: &mut Vec<DecisionVue>,
    derniere_heros: usize,
) -> Result<(), String> {
    let (m, h) = (c.m, c.m.heros);
    let n = m.joueurs.len();
    let mut j = [e.vivants[0], e.vivants[1]];
    j.sort_by_key(|&p| rang_postflop(n, p));
    let eff = e.base[j[0]].min(e.base[j[1]]);
    if eff < 0.02 {
        return Ok(());
    }
    let effectif = (eff * UNITE).round() as i32;
    let ligne: Vec<Action> = gestes
        .iter()
        .map(|(_, g)| {
            let x = ((g.total / m.bb) * UNITE).round() as i32;
            match g.coup {
                Coup::Fold => Action::Fold,
                Coup::Check => Action::Check,
                Coup::Call => Action::Call,
                _ if x >= effectif => Action::AllIn(effectif),
                Coup::Mise => Action::Bet(x),
                Coup::Relance => Action::Raise(x),
            }
        })
        .collect();
    let gains = table_gains(c, e, j, eff);
    // (arbre, précision visée, itérations, mémoire souhaitée en Mo) : on prend le premier arbre
    // qui tient dans la mémoire souhaitée, le dernier sinon. Le temps de calcul suit la mémoire.
    let eco = |r: Finesse, m: Finesse| {
        let x = o.economie.unwrap_or(0);
        let (cible, iters) = if o.passe >= 2 { (0.008, 250) } else { (0.02, 80) };
        if rue == Rue::Flop {
            [(Finesse::Rapide, cible, iters, x / 2), (Finesse::Minimale, cible, iters, x * 2 / 3), (Finesse::Eclair, cible, iters, x), (Finesse::Survol, cible, iters, 0)]
        } else {
            [(r, 0.005, 200, x / 2), (m, 0.01, 200, 0), (m, 0.01, 200, 0), (m, 0.01, 200, 0)]
        }
    };
    let eco = eco(Finesse::Normale, Finesse::Rapide);
    let instinct = o.instinct.filter(|_| o.passe == 0 && rue == Rue::Flop);
    // Flop déjà résolu : sa fiche corrige le modèle livré, sur lequel elle a été établie
    let souvenir = instinct.and(o.memoire).and_then(|f| f(&Rappel { flop: plateau, places: j, agresseur_oop: agresseur == Some(j[0]) || agresseur.is_none(), spr: (eff / e.pot) as f32 })).and_then(|f| crate::memoire::Souvenir::new(f, plateau));
    let livre = souvenir.as_ref().map(|_| crate::instinct::base().poids());
    let instinct = livre.as_ref().or(instinct);
    let etapes: &[(Finesse, f32, u32, u64)] = match (rue, o.passe) {
        (Rue::Flop, 0) if instinct.is_some() => &[(Finesse::Survol, 0.002, 300, 0)], // les mêmes tailles que dans les leçons
        (Rue::Turn | Rue::River, 0) => &[(Finesse::Rapide, 0.015, 60, 0)],
        (Rue::Flop, 9) => &[(Finesse::Survol, 0.03, 40, 0)],
        _ if o.economie.is_some() => &eco,
        (Rue::Flop, 1) => &[(Finesse::Rapide, 0.02, 100, 500), (Finesse::Minimale, 0.02, 100, 700), (Finesse::Eclair, 0.02, 100, 1100), (Finesse::Survol, 0.02, 100, 0)],
        (Rue::Flop, _) => &[(Finesse::Normale, 0.004, 400, 4000), (Finesse::Rapide, 0.005, 400, 4000), (Finesse::Minimale, 0.008, 300, 5000), (Finesse::Eclair, 0.008, 300, 6000), (Finesse::Survol, 0.01, 300, 0)],
        (_, 1) => &[(Finesse::Normale, 0.005, 200, 2000), (Finesse::Rapide, 0.01, 200, 0)],
        _ => &[(Finesse::Normale, 0.0025, 600, 4000), (Finesse::Rapide, 0.005, 300, 0)],
    };
    let budget = Duration::from_millis(match (o.passe, o.economie) {
        (0, _) => 1500,
        (2.., _) => 600_000,
        (_, None) => 60_000,
        _ => 120_000,
    });
    // Stratégies imposées aux nœuds où un joueur a dévié de la théorie : (position dans la ligne, ...)
    let mut verrous: Vec<(usize, Vec<f32>)> = vec![];
    let max_verrous = if o.passe >= 2 { 3 } else if rue == Rue::Flop { 1 } else { 2 };
    let mut vues = 0; // décisions du héros déjà enregistrées sur cette rue
    let mut echant: Option<[Vec<f32>; 2]> = None;
    if instinct.is_some() {
        e.flou = 0.03; // l'estimation de la suite vaut à peu près celle d'un échantillon
    }
    'resolution: loop {
        let mut erreur = String::new();
        let mut resolu = None;
        for (n_etape, &(finesse, cible, iters, souhait)) in etapes.iter().enumerate() {
            if echant.is_some() && n_etape + 1 < etapes.len() {
                continue; // même arbre qu'avant le verrou
            }
            let gardees = echant.clone();
            let monte_avec = |r: [&Vec<f32>; 2], instinct| {
                let d = Demande {
                    plateau,
                    ranges: [r[0], r[1]],
                    pot: (e.pot * UNITE).round() as i32,
                    effectif,
                    gains: gains.clone(),
                    ligne: &ligne,
                    finesse,
                    agresseur_oop: agresseur == Some(j[0]) || agresseur.is_none(),
                    souvenir: souvenir.clone(),
                };
                construit_avec(&d, instinct)
            };
            let monte = |r: [&Vec<f32>; 2]| monte_avec(r, instinct);
            let (mut jeu, mut traduite) = match &gardees {
                Some(r) => monte([&r[0], &r[1]])?,
                None => monte([&e.ranges[j[0]], &e.ranges[j[1]]])?,
            };
            if let (Some(x), true, None, true) = (o.economie, rue == Rue::Flop, &echant, n_etape + 1 == etapes.len()) {
                let mut part = (x << 20) as f64 / jeu.memory_usage().0 as f64;
                if part < 1.0 {
                    part = part.max(0.12);
                    loop {
                        let r = [0, 1].map(|q| echantillon(&e.ranges[j[q]], plateau, part, (j[q] == h).then_some(moi)));
                        (jeu, traduite) = monte([&r[0], &r[1]])?;
                        echant = Some(r);
                        // Un échantillon casse les symétries de couleur : l'arbre rétrécit moins que prévu
                        let trop = jeu.memory_usage().1 as f64 / o.memoire_max as f64;
                        if trop <= 0.95 || part < 0.03 {
                            break;
                        }
                        part *= (0.85 / trop).min(0.8);
                    }
                }
            }
            let (brut, compresse) = jeu.memory_usage();
            if (brut > souhait << 20 || compresse > o.memoire_max) && n_etape + 1 < etapes.len() {
                continue;
            }
            let depart = crate::horloge::Instant::now();
            // Leçon de l'atelier : le flop est joué comme le solver rapide le jouerait, pour lui
            // apprendre ce que valent les situations où il se met lui-même.
            let mut sien = vec![];
            if let (Rue::Flop, 9, Some(p)) = (rue, o.passe, o.instinct) {
                let r = echant.as_ref().map_or([&e.ranges[j[0]], &e.ranges[j[1]]], |r| [&r[0], &r[1]]);
                let mut rapide = monte_avec(r, Some(p))?.0;
                postflop::resout(&mut rapide, 0.004, 200, o.memoire_max, budget, o.stop, |_| ())?;
                sien = strategies_du_flop(&mut rapide);
            }
            let r = postflop::resout(&mut jeu, cible, iters, o.memoire_max, budget, o.stop, |jeu| {
                for (chemin, s) in &sien {
                    jeu.apply_history(chemin);
                    jeu.lock_current_strategy(s);
                }
                jeu.back_to_root();
                for (k, s) in &verrous {
                    jeu.back_to_root();
                    for a in &traduite[..*k] {
                        let i = jeu.available_actions().iter().position(|x| x == a).unwrap();
                        jeu.play(i);
                    }
                    if s.len() == jeu.available_actions().len() * jeu.private_cards(jeu.current_player()).len() {
                        jeu.lock_current_strategy(s);
                    }
                }
                jeu.back_to_root();
            });
            if std::env::var_os("LABO_POKER_CHRONO").is_some() {
                eprintln!("{rue:?} : {finesse:?}, {} Mo, {} verrous, {:?}", jeu.memory_usage().0 >> 20, verrous.len(), depart.elapsed());
            }
            match r {
                Ok(p) => {
                    if let (Some(f), Rue::Flop, None, true) = (o.apprend, rue, instinct, verrous.is_empty()) {
                        f(crate::instinct::releve(&mut jeu, &gains));
                    }
                    resolu = Some((jeu, traduite, p));
                    break;
                }
                Err(x) if x == "interrompu" => return Err(x),
                Err(x) => erreur = x,
            }
        }
        let Some((mut jeu, traduite, precision)) = resolu else { return Err(erreur) };
        jeu.back_to_root();
        let mut nb_heros = 0;
        let mut enjeu = [0.0f64; 2];
        for (i, a) in traduite.iter().enumerate() {
            if jeu.is_terminal_node() || jeu.is_chance_node() {
                break;
            }
            let p = jeu.current_player();
            let actions = jeu.available_actions();
            let Some(choix) = actions.iter().position(|x| x == a) else { break };
            jeu.cache_normalized_weights();
            let nh = jeu.private_cards(p).len();
            let strat = jeu.strategy();
            let (geste, g) = gestes[i];
            if j[p] == h {
                nb_heros += 1;
                if nb_heros > vues {
                    vues += 1;
                    sortie.push(vue_postflop(c, e, rue, plateau, &jeu, p, choix, &enjeu, precision, geste, g, j[1 - p], moi));
                    if instinct.is_some() {
                        sortie.last_mut().unwrap().precision = None;
                    }
                }
            }
            // Action presque absente de la théorie : la suite de l'arbre serait mal définie.
            // On impose une range plausible à ce nœud, puis on résout à nouveau.
            let w = jeu.normalized_weights(p);
            let tot: f32 = w.iter().sum();
            let f: f32 = (0..nh).map(|k| w[k] * strat[choix * nh + k]).sum::<f32>() / tot.max(1e-12);
            let suite = geste < derniere_heros;
            if f < 0.015 && suite && verrous.len() < max_verrous && !verrous.iter().any(|v| v.0 == i) {
                // Les EV de cette action ne valent rien, faute de réponse adverse travaillée : on se
                // fie à la force des mains. Mise ou relance : surtout les fortes, quelques bluffs.
                // Call ou check : plutôt les moyennes, moins de très grosses.
                let eq = jeu.equity(p);
                let mut ordre: Vec<usize> = (0..nh).filter(|&k| w[k] > 1e-6 * tot).collect();
                ordre.sort_by(|&x, &y| eq[x].total_cmp(&eq[y]));
                let mut s = strat.clone();
                let mut impose = |k: usize, f: f32| {
                    let autres = (1.0 - strat[choix * nh + k]).max(1e-6);
                    for b in 0..actions.len() {
                        s[b * nh + k] = if b == choix { f } else { strat[b * nh + k] * (1.0 - f) / autres };
                    }
                };
                let mut pris = 0.0;
                for k in ordre {
                    let q = (pris + 0.5 * w[k]) / tot;
                    pris += w[k];
                    impose(k, frequence_supposee(a, q));
                }
                if j[p] == h {
                    if let Some(k) = jeu.private_cards(p).iter().position(|&(a, b)| index_combo(a, b) == moi) {
                        impose(k, 1.0);
                    }
                }
                verrous.push((i, s));
                verrous.sort_by_key(|v| v.0);
                continue 'resolution;
            }
            match a {
                Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => enjeu[p] = *x as f64 / UNITE,
                Action::Call => enjeu[p] = enjeu[1 - p],
                _ => {}
            }
            jeu.play(choix);
        }
        if echant.is_some() {
            e.flou = 0.03; // mesuré : l'EV bouge d'environ 0,1 bb d'un échantillon à l'autre
        }
        for p in 0..2 {
            let mut r = vec![0.0f32; 1326];
            let max = jeu.weights(p).iter().cloned().fold(0.0, f32::max).max(1e-30);
            for (&(a, b), &w) in jeu.private_cards(p).iter().zip(jeu.weights(p)) {
                let x = w / max;
                r[index_combo(a, b)] = if x < 0.005 { 0.0 } else { x };
            }
            if let Some(g) = &echant {
                r = complete(&e.ranges[j[p]], &g[p], &r, plateau);
            }
            e.ranges[j[p]] = r;
        }
        return Ok(());
    }
}

#[allow(clippy::too_many_arguments)]
fn vue_postflop(
    c: &Contexte,
    e: &Etat,
    rue: Rue,
    plateau: &[Carte],
    jeu: &PostFlopGame,
    p: usize,
    jouee: usize,
    enjeu: &[f64; 2],
    precision: f32,
    geste: usize,
    g: &Geste,
    adv: usize,
    moi: usize,
) -> DecisionVue {
    let h = c.m.heros;
    let actions = jeu.available_actions();
    let cartes = jeu.private_cards(p);
    let (nh, na) = (cartes.len(), actions.len());
    let k = cartes.iter().position(|&(a, b)| index_combo(a, b) == moi).expect("main du héros dans la range");
    let strat = jeu.strategy();
    let ev = jeu.expected_values_detail(p);
    let w = jeu.normalized_weights(p);
    let tot: f32 = w.iter().sum::<f32>().max(1e-12);
    let pot = e.pot + enjeu[0] + enjeu[1];
    let payer = (enjeu[1 - p] - enjeu[p]).max(0.0);
    let choix: Vec<Choix> = (0..na)
        .map(|a| {
            let (nom, genre) = nom_action(&actions[a], pot, enjeu[1 - p], enjeu[p]);
            Choix {
                nom,
                genre,
                freq: strat[a * nh + k],
                ev: ev[a * nh + k] / UNITE as f32,
                freq_range: (0..nh).map(|i| w[i] * strat[a * nh + i]).sum::<f32>() / tot,
            }
        })
        .collect();
    let meilleure = (0..na).max_by(|&a, &b| choix[a].ev.total_cmp(&choix[b].ev)).unwrap();
    let perte = (choix[meilleure].ev - choix[jouee].ev).max(0.0);
    let verdict = juge(perte, choix[jouee].freq, pot as f32, precision + e.flou);
    let perte = if verdict == Verdict::Parfait { 0.0 } else { perte };
    // Grilles agrégées par classe
    let mut par_classe = vec![vec![0.0f32; 169]; na];
    let mut masse = vec![0.0f32; 169];
    let mut simple = vec![vec![0.0f32; 169]; na];
    let mut nb = vec![0.0f32; 169];
    for (i, &(a, b)) in cartes.iter().enumerate() {
        let z = classe(a, b);
        masse[z] += w[i];
        nb[z] += 1.0;
        for x in 0..na {
            par_classe[x][z] += w[i] * strat[x * nh + i];
            simple[x][z] += strat[x * nh + i];
        }
    }
    for x in 0..na {
        for z in 0..169 {
            par_classe[x][z] = if masse[z] > 1e-5 * tot { par_classe[x][z] / masse[z] } else { simple[x][z] / nb[z].max(1.0) };
        }
    }
    let agrege = |q: usize| {
        let mut v = vec![0.0f32; 169];
        for (&(a, b), &x) in jeu.private_cards(q).iter().zip(jeu.weights(q)) {
            v[classe(a, b)] += x / combos_classe(classe(a, b)) as f32;
        }
        let max = v.iter().cloned().fold(1e-12, f32::max);
        v.iter().map(|x| x / max).collect::<Vec<_>>()
    };
    let equite = jeu.equity(p)[k];
    let equite_range = {
        let q = jeu.equity(p);
        q.iter().zip(w).map(|(a, b)| a * b).sum::<f32>() / tot
    };
    let cote = (payer > 1e-9).then(|| (payer / (pot + payer)) as f32);
    let [c1, c2] = c.m.joueurs[h].cartes.unwrap();
    let quoi = decrit([c1, c2], plateau);
    let nom_adv = c.noms[adv];

    let mut textes = vec![];
    let freqs: Vec<f32> = choix.iter().map(|x| x.freq).collect();
    let dom = (0..na).max_by(|&a, &b| freqs[a].total_cmp(&freqs[b])).unwrap();
    textes.push(if freqs[dom] > 0.95 {
        format!("Tu as {quoi}. La solution est nette : {}.", choix[dom].nom.to_lowercase())
    } else {
        let mix: Vec<String> =
            (0..na).filter(|&a| freqs[a] > 0.05).map(|a| format!("{} {}", choix[a].nom.to_lowercase(), pct(freqs[a]))).collect();
        format!("Tu as {quoi}. La solution mélange : {}.", mix.join(", "))
    });
    if perte > 0.02 {
        textes.push(format!("{} coûte {} bb par rapport à {}.", choix[jouee].nom, bb(perte as f64), choix[meilleure].nom.to_lowercase()));
    }
    match cote {
        Some(ct) => {
            textes.push(format!("{} d'équité contre sa range, {} nécessaires pour payer en jetons.", pct(equite), pct(ct)));
            let fold = choix.iter().find(|x| x.genre == "fold").map_or(0.0, |x| x.freq_range);
            let mdf = 1.0 - (payer / pot) as f32;
            if mdf > 0.0 {
                textes.push(format!("Avec toute ta range, la théorie défend {} du temps ici (repère de défense minimale : {}).", pct(1.0 - fold), pct(mdf)));
            }
        }
        None => textes.push(format!(
            "Ta range a {} d'équité ({}). Ta main précise : {}.",
            pct(equite_range),
            if equite_range > 0.53 { "avantage pour toi" } else if equite_range < 0.47 { "avantage pour lui" } else { "équilibré" },
            pct(equite)
        )),
    }
    if matches!(g.coup, Coup::Mise) {
        let mise_tot: f32 = choix.iter().filter(|x| matches!(x.genre.as_str(), "mise" | "tapis")).map(|x| x.freq).sum();
        if mise_tot > 0.5 && choix[jouee].freq < 0.15 && meilleure != jouee && choix[meilleure].genre != "check" {
            textes.push("Miser est bon, c'est surtout la taille qui pose problème.".into());
        }
    }
    let couvre = e.base[h] >= e.base[adv] - 1e-9;
    if c.primes[adv] > 0.0 && e.base[h].min(e.base[adv]) < 1.5 * pot {
        textes.push(if couvre {
            format!("Les tapis sont courts par rapport au pot et tu couvres {nom_adv} : sa prime ({} €) pousse à jouer pour tapis.", bb(c.primes[adv]))
        } else {
            format!("{nom_adv} te couvre et ta prime l'intéresse : il paiera plus large que d'habitude.")
        });
    }
    let nom_rue = ["Préflop", "Flop", "Turn", "River"][rue as usize];
    let titre = if payer > 1e-9 {
        format!("{nom_rue} : face à {} bb dans {} bb", bb(payer), bb(pot - payer))
    } else if enjeu[1 - p] == 0.0 && geste > 0 && c.m.gestes[geste - 1].rue == rue {
        format!("{nom_rue} : {nom_adv} a checké")
    } else {
        format!("{nom_rue} : à toi de parler")
    };
    DecisionVue {
        rue,
        geste,
        titre,
        choix,
        jouee,
        meilleure,
        perte,
        pot: pot as f32,
        verdict,
        main: format!("{}{}", ecrire_carte(c1), ecrire_carte(c2)),
        equite: Some(equite),
        cote,
        grille: Some(Grille { actions: par_classe.iter().map(|v| coder(v)).collect(), presence: coder(&agrege(p)) }),
        adverse: Some(coder(&agrege(1 - p))),
        nom_adverse: Some(nom_adv.to_string()),
        reference: None,
        en_jetons: None,
        textes,
        precision: Some(precision * 100.0),
    }
}

/// Description de la main en français.
pub fn decrit(m: [Carte; 2], plateau: &[Carte]) -> String {
    const N: [&str; 13] = ["deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "valets", "dames", "rois", "as"];
    let toutes: Vec<Carte> = m.iter().chain(plateau).copied().collect();
    let f = evalue(&toutes);
    let fp = if plateau.len() == 5 { evalue(plateau) } else { 0 };
    let (a, b) = (m[0] / 4, m[1] / 4);
    let rp: Vec<u8> = plateau.iter().map(|c| c / 4).collect();
    let max_p = *rp.iter().max().unwrap();
    let base = match f >> 20 {
        8 => "une quinte flush".to_string(),
        7 => "un carré".into(),
        6 => "un full".into(),
        5 => "une couleur".into(),
        4 => "une quinte".into(),
        3 if a == b => format!("un brelan caché de {}", N[a as usize]),
        3 if rp.contains(&a) || rp.contains(&b) => "un brelan".into(),
        3 => "un brelan au tableau".into(),
        2 if a != b && rp.contains(&a) && rp.contains(&b) => "deux paires".into(),
        2 | 1 => {
            if a == b {
                if a > max_p { format!("une overpair ({})", N[a as usize]) } else { format!("une paire servie de {}", N[a as usize]) }
            } else if rp.contains(&a) || rp.contains(&b) {
                let x = if rp.contains(&a) && (!rp.contains(&b) || a > b) { a } else { b };
                let rang = rp.iter().filter(|&&r| r > x).collect::<std::collections::HashSet<_>>().len();
                let t = ["top paire", "deuxième paire", "troisième paire", "petite paire"][rang.min(3)];
                format!("{t} ({})", N[x as usize])
            } else {
                "rien de plus que la paire du tableau".into()
            }
        }
        _ => {
            let au_dessus = [a, b].iter().filter(|&&r| r > max_p).count();
            match au_dessus {
                2 => "deux cartes au-dessus du tableau".into(),
                1 if a.max(b) == 12 => "hauteur as".into(),
                _ => "une main sans paire".into(),
            }
        }
    };
    if fp == f && plateau.len() == 5 {
        return "le tableau, sans l'améliorer".into();
    }
    if plateau.len() == 5 || f >> 20 >= 4 {
        return base;
    }
    let mut tirages = vec![];
    for s in 0..4 {
        let total = toutes.iter().filter(|&&c| c % 4 == s).count();
        let mien = m.iter().filter(|&&c| c % 4 == s).count();
        if total == 4 && mien > 0 {
            tirages.push("tirage couleur");
        }
    }
    let masque = toutes.iter().fold(0u16, |x, c| x | 1 << (c / 4));
    let mp = rp.iter().fold(0u16, |x, r| x | 1 << r);
    let complete = |mm: u16| {
        (0..13).filter(|&r| {
            let t = mm | 1 << r;
            let e = (t << 1) | (t >> 12 & 1);
            mm & (1 << r) == 0 && (e & e >> 1 & e >> 2 & e >> 3 & e >> 4) != 0
        }).count()
    };
    let (q, qp) = (complete(masque), complete(mp));
    if q >= 2 && q > qp {
        tirages.push("tirage quinte par les deux bouts");
    } else if q == 1 && qp == 0 {
        tirages.push("tirage quinte par le ventre");
    }
    if tirages.is_empty() {
        base
    } else {
        format!("{base}, avec {}", tirages.join(" et "))
    }
}

/// Rue à trois joueurs et plus : solution approchée, jusqu'à la river (`crate::multi`).
#[allow(clippy::too_many_arguments)]
fn rue_multi(c: &Contexte, e: &mut Etat, rue: Rue, plateau: &[Carte], gestes: &[(usize, &Geste)], moi: usize, o: &Options, sortie: &mut Vec<DecisionVue>, derniere_heros: usize) -> Result<(), String> {
    use crate::multi::*;
    let (m, h, n) = (c.m, c.m.heros, c.m.joueurs.len());
    let mut j = e.vivants.clone();
    j.sort_by_key(|&p| rang_postflop(n, p));
    let ligne: Vec<Jeu> = gestes
        .iter()
        .map(|(_, g)| {
            let x = g.total / m.bb;
            match g.coup {
                Coup::Fold => Jeu::Fold,
                Coup::Check => Jeu::Check,
                Coup::Call => Jeu::Call,
                _ if g.tapis || x >= e.base[g.joueur] - 1e-6 => Jeu::Tapis(x),
                _ => Jeu::Mise(x),
            }
        })
        .collect();
    let cf = &c.cfg.cout_futur;
    let brute = |i: usize, t: &[f64], sortis: &[usize]| {
        let mut v = e.base.clone();
        for (k, &p) in j.iter().enumerate() {
            v[p] = t[k];
        }
        let prime = sortis.iter().map(|&k| c.primes[j[k]]).sum();
        for x in 0..n {
            v[x] = if v[x] > 1e-6 { (v[x] - cf[x]).max(v[x] * 0.25) } else { 0.0 };
        }
        c.modele.utilite(&v, j[i], &c.primes, prime)
    };
    // en bb, par rapport à « j'abandonne tout de suite »
    let tapis: Vec<f64> = j.iter().map(|&p| e.base[p]).collect();
    let echelle: Vec<(f64, f64)> = (0..j.len())
        .map(|i| {
            let avec = |q: Option<usize>| {
                let mut t = tapis.clone();
                match q {
                    Some(q) => t[q] += e.pot,
                    None => (0..t.len()).filter(|&q| q != i).for_each(|q| t[q] += e.pot / (j.len() - 1) as f64),
                }
                brute(i, &t, &[])
            };
            let zero = avec(None);
            (zero, ((avec(Some(i)) - zero) / e.pot).max(1e-12))
        })
        .collect();
    let connus = std::cell::RefCell::new(std::collections::HashMap::new());
    let utilite = |i: usize, t: &[f64], sortis: &[usize]| {
        let cle: Vec<i64> = t.iter().map(|x| (x * 1000.0).round() as i64).chain([i as i64, sortis.iter().map(|k| 1 << k).sum()]).collect();
        *connus.borrow_mut().entry(cle).or_insert_with(|| (brute(i, t, sortis) - echelle[i].0) / echelle[i].1)
    };
    let p = Partie {
        plateau,
        joueurs: j.iter().map(|&p| Joueur { tapis: e.base[p], range: e.ranges[p].clone() }).collect(),
        pot: e.pot,
        ligne,
        utilite: &utilite,
    };
    let (budget, tours, essais) = match o.passe {
        0 | 9 => (2500, 250, 40),
        1 => (12_000, 1200, 200),
        _ => (60_000, 4000, 500),
    };
    let depart = crate::horloge::Instant::now();
    let mut s = Solveur::new(&p);
    let resout = |s: &mut Solveur| {
        let t = crate::horloge::Instant::now();
        for _ in 0..tours / 10 {
            if (o.stop)() {
                return Err("interrompu".to_string());
            }
            s.itere(10);
            if t.elapsed().as_millis() > budget {
                break;
            }
        }
        Ok(())
    };
    resout(&mut s)?;
    let mut mis = vec![0.0f64; n];
    let mut vivants = e.vivants.clone();
    for (rang, &(geste, g)) in gestes.iter().enumerate() {
        if geste > derniere_heros {
            break;
        }
        let sien = g.joueur == h;
        let Some(mut v) = s.vue(rang, if sien { essais } else { 1 }) else { break };
        let Some(joue) = s.joue(rang) else { break };
        let nh = v.mains.len();
        let tot: f32 = v.presence.iter().sum::<f32>().max(1e-12);
        let f: f32 = (0..nh).map(|k| v.presence[k] * v.strategie[joue * nh + k]).sum::<f32>() / tot;
        if f < 0.015 && geste < derniere_heros {
            // coup que la théorie ne joue pas : range plausible, puis on recalcule la suite
            if !sien {
                v = s.vue(rang, 40).unwrap();
            }
            let mut ordre: Vec<usize> = (0..nh).collect();
            ordre.sort_by(|&a, &b| v.equite[a].total_cmp(&v.equite[b]));
            let mut pris = 0.0;
            let mut st = v.strategie.clone();
            for k in ordre {
                let q = (pris + 0.5 * v.presence[k]) / tot;
                pris += v.presence[k];
                let a = match v.coups[joue] { Jeu::Check => Action::Check, Jeu::Call => Action::Call, _ => Action::AllIn(0) };
                let x = if sien && index_combo(v.mains[k].0, v.mains[k].1) == moi { 1.0 } else { frequence_supposee(&a, q) };
                let autres = (1.0 - v.strategie[joue * nh + k]).max(1e-6);
                for b in 0..v.coups.len() {
                    st[b * nh + k] = if b == joue { x } else { v.strategie[b * nh + k] * (1.0 - x) / autres };
                }
            }
            if sien {
                sortie.push(vue_multi(c, e, rue, plateau, &v, joue, &mis, &vivants, &j, geste, moi));
            }
            s.impose(rang, st);
            resout(&mut s)?;
            v = match s.vue(rang, 1) { Some(v) => v, None => break };
        } else if sien {
            sortie.push(vue_multi(c, e, rue, plateau, &v, joue, &mis, &vivants, &j, geste, moi));
        }
        let p = g.joueur;
        let max = (0..nh).map(|k| v.ranges[v.joueur][index_combo(v.mains[k].0, v.mains[k].1)] * v.strategie[joue * nh + k]).fold(1e-30f32, f32::max);
        let mut r = vec![0.0f32; 1326];
        for (k, x) in v.mains.iter().enumerate() {
            let i = index_combo(x.0, x.1);
            let y = v.ranges[v.joueur][i] * v.strategie[joue * nh + k] / max;
            r[i] = if y < 0.005 { 0.0 } else { y };
        }
        if g.coup == Coup::Fold {
            vivants.retain(|&q| q != p);
        } else {
            e.ranges[p] = r;
        }
        mis[p] = g.total / m.bb;
    }
    if std::env::var_os("LABO_POKER_CHRONO").is_some() {
        eprintln!("{rue:?} à {} : {} nœuds, {:?}", j.len(), s.nb_noeuds(), depart.elapsed());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn vue_multi(c: &Contexte, e: &Etat, rue: Rue, plateau: &[Carte], v: &crate::multi::Vue, jouee: usize, mis: &[f64], vivants: &[usize], j: &[usize], geste: usize, moi: usize) -> DecisionVue {
    use crate::multi::Jeu;
    let h = c.m.heros;
    let (nh, na) = (v.mains.len(), v.coups.len());
    let k = v.mains.iter().position(|x| index_combo(x.0, x.1) == moi).expect("main du héros dans la range");
    let pot = e.pot + mis.iter().sum::<f64>();
    let enjeu = mis.iter().cloned().fold(0.0, f64::max);
    let payer = (enjeu - mis[h]).min(e.base[h] - mis[h]).max(0.0);
    let tot: f32 = v.presence.iter().sum::<f32>().max(1e-12);
    let choix: Vec<Choix> = (0..na)
        .map(|a| {
            let (nom, genre) = match v.coups[a] {
                Jeu::Fold => ("Fold".to_string(), "fold"),
                Jeu::Check => ("Check".into(), "check"),
                Jeu::Call => ("Call".into(), "call"),
                Jeu::Mise(x) if enjeu > 1e-9 => (format!("Relance à {} bb", bb(x)), "relance"),
                Jeu::Mise(x) => (format!("Mise {} bb ({} pot)", bb(x), pct((x / pot) as f32)), "mise"),
                Jeu::Tapis(x) => (format!("Tapis {} bb", bb(x)), "tapis"),
            };
            Choix { nom, genre: genre.into(), freq: v.strategie[a * nh + k], ev: v.ev[a * nh + k], freq_range: (0..nh).map(|i| v.presence[i] * v.strategie[a * nh + i]).sum::<f32>() / tot }
        })
        .collect();
    let meilleure = (0..na).max_by(|&a, &b| choix[a].ev.total_cmp(&choix[b].ev)).unwrap();
    let perte = (choix[meilleure].ev - choix[jouee].ev).max(0.0);
    const FLOU: f32 = 0.03;
    let verdict = juge(perte, choix[jouee].freq, pot as f32, FLOU);
    let perte = if verdict == Verdict::Parfait { 0.0 } else { perte };
    let mut par_classe = vec![vec![0.0f32; 169]; na];
    let mut simple = par_classe.clone();
    let (mut masse, mut nb) = (vec![0.0f32; 169], vec![0.0f32; 169]);
    for (i, x) in v.mains.iter().enumerate() {
        let z = classe(x.0, x.1);
        masse[z] += v.presence[i];
        nb[z] += 1.0;
        for a in 0..na {
            par_classe[a][z] += v.presence[i] * v.strategie[a * nh + i];
            simple[a][z] += v.strategie[a * nh + i];
        }
    }
    for a in 0..na {
        for z in 0..169 {
            par_classe[a][z] = if masse[z] > 1e-5 * tot { par_classe[a][z] / masse[z] } else { simple[a][z] / nb[z].max(1.0) };
        }
    }
    let agrege = |q: usize| {
        let mut r = vec![0.0f32; 169];
        for b in 1..52u8 {
            for a in 0..b {
                r[classe(a, b)] += v.ranges[q][index_combo(a, b)] / combos_classe(classe(a, b)) as f32;
            }
        }
        let max = r.iter().cloned().fold(1e-12, f32::max);
        coder(&r.iter().map(|x| x / max).collect::<Vec<_>>())
    };
    let equite = v.equite[k];
    let [c1, c2] = c.m.joueurs[h].cartes.unwrap();
    let autres: Vec<usize> = vivants.iter().copied().filter(|&p| p != h).collect();
    // celui qui mise, sinon celui qui parle en dernier
    let adv = *autres.iter().max_by(|&&a, &&b| mis[a].total_cmp(&mis[b]).then(rang_postflop(c.m.joueurs.len(), a).cmp(&rang_postflop(c.m.joueurs.len(), b)))).unwrap();
    let quoi = decrit([c1, c2], plateau);
    let dom = (0..na).max_by(|&a, &b| choix[a].freq.total_cmp(&choix[b].freq)).unwrap();
    let mut textes = vec![if choix[dom].freq > 0.95 {
        format!("Tu as {quoi}. La solution est nette : {}.", choix[dom].nom.to_lowercase())
    } else {
        format!("Tu as {quoi}. La solution mélange : {}.", choix.iter().filter(|x| x.freq > 0.05).map(|x| format!("{} {}", x.nom.to_lowercase(), pct(x.freq))).collect::<Vec<_>>().join(", "))
    }];
    if perte > 0.02 {
        textes.push(format!("{} coûte {} bb par rapport à {}.", choix[jouee].nom, bb(perte as f64), choix[meilleure].nom.to_lowercase()));
    }
    let cote = (payer > 1e-9).then(|| (payer / (pot + payer)) as f32);
    let noms = autres.iter().map(|&p| c.noms[p]).collect::<Vec<_>>().join(", ");
    textes.push(match cote {
        Some(ct) => format!("{} d'équité contre {noms}, {} nécessaires pour payer en jetons.", pct(equite), pct(ct)),
        None => format!("Ta main a {} d'équité contre {noms} (part égale : {}).", pct(equite), pct(1.0 / (autres.len() + 1) as f32)),
    });
    let nom_rue = ["Préflop", "Flop", "Turn", "River"][rue as usize];
    let place = j.iter().position(|&p| p == adv).unwrap();
    DecisionVue {
        rue,
        geste,
        titre: if payer > 1e-9 { format!("{nom_rue} à {} joueurs : face à {} bb dans {} bb", vivants.len(), bb(payer), bb(pot - payer)) } else { format!("{nom_rue} à {} joueurs : à toi de parler", vivants.len()) },
        choix,
        jouee,
        meilleure,
        perte,
        pot: pot as f32,
        verdict,
        main: format!("{}{}", ecrire_carte(c1), ecrire_carte(c2)),
        equite: Some(equite),
        cote,
        grille: Some(Grille { actions: par_classe.iter().map(|v| coder(v)).collect(), presence: agrege(v.joueur) }),
        adverse: Some(agrege(place)),
        nom_adverse: Some(c.noms[adv].to_string()),
        reference: None,
        en_jetons: None,
        textes,
        precision: None,
    }
}

/// Stratégie à chaque décision du flop, avec un peu de hasard pour voir aussi les coups rares.
fn strategies_du_flop(jeu: &mut PostFlopGame) -> Vec<(Vec<usize>, Vec<f32>)> {
    let (mut v, mut pile) = (vec![], vec![vec![]]);
    while let Some(chemin) = pile.pop() {
        jeu.apply_history(&chemin);
        if jeu.is_chance_node() || jeu.is_terminal_node() {
            continue;
        }
        let n = jeu.available_actions().len();
        v.push((chemin.clone(), jeu.strategy().iter().map(|x| 0.9 * x + 0.1 / n as f32).collect()));
        pile.extend((0..n).map(|k| chemin.iter().copied().chain([k]).collect::<Vec<_>>()));
    }
    jeu.back_to_root();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(s: &str) -> Vec<Carte> {
        s.split(' ').map(|x| lire_carte(x).unwrap()).collect()
    }
    #[test]
    fn descriptions() {
        let d = |m: &str, p: &str| {
            let m = c(m);
            decrit([m[0], m[1]], &c(p))
        };
        assert_eq!(d("Ah Kd", "Ks 7d 2c"), "top paire (rois)");
        assert_eq!(d("Ah 5h", "Kh 7h 2c"), "hauteur as, avec tirage couleur");
        assert_eq!(d("9h 8d", "7s 6d 2c"), "deux cartes au-dessus du tableau, avec tirage quinte par les deux bouts");
        assert_eq!(d("7h 7d", "7s 6d 2c"), "un brelan caché de sept");
        assert_eq!(d("Qh Qd", "7s 6d 2c"), "une overpair (dames)");
        assert_eq!(d("3h 2d", "As Ks Qd Jc Ts"), "le tableau, sans l'améliorer");
        assert_eq!(d("Ah 4d", "7s 7d 2c"), "rien de plus que la paire du tableau");
    }
}
