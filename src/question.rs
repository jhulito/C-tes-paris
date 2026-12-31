//! Une situation décrite librement (« au bouton avec AK, le CO relance… ») transformée en main
//! complète : les joueurs dont on ne parle pas se couchent ou checkent, les montants manquants
//! prennent une taille courante.

use crate::analyse::positions;
use crate::cartes::*;
use crate::icm::prime_moyenne;
use crate::preflop::rang_postflop;
use crate::tournoi::{Corrections, Tournoi};
use crate::winamax::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Coupe {
    /// preflop | flop | turn | river
    pub rue: String,
    /// Position, « moi », ou « ? » si elle n'est pas dite
    pub qui: String,
    /// fold | check | call | mise | relance | tapis
    pub coup: String,
    #[serde(default)]
    pub montant: Option<f64>,
    /// bb (défaut) | pot (part du pot) | x (multiple de la mise précédente)
    #[serde(default)]
    pub unite: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    pub joueurs: Option<usize>,
    pub heros: String,
    /// « AhKd », ou sans couleurs : « AKs », « AKo », « 77 »
    pub cartes: String,
    /// Tapis en bb par position ; « tous » pour ceux qui ne sont pas précisés
    pub tapis: HashMap<String, f64>,
    /// Primes en euros par position
    pub primes: HashMap<String, f64>,
    /// « Qs », ou « Q » si la couleur n'est pas dite
    pub plateau: Vec<String>,
    /// arc-en-ciel (défaut) | bicolore | monocolore, pour les cartes sans couleur
    pub texture: Option<String>,
    pub coups: Vec<Coupe>,
    /// debut | milieu | bulle | places | finale | jetons (sans ICM ni prime)
    pub moment: String,
    pub inscrits: Option<usize>,
    pub restants: Option<usize>,
    /// Prix d'entrée en euros
    pub buyin: Option<f64>,
    pub sans_prime: bool,
}

pub struct Situation {
    pub tournoi: Tournoi,
    pub corrections: Corrections,
    pub main: Main,
    /// Ce qui a été supposé, à montrer
    pub suppose: Vec<String>,
}

const BB: f64 = 1000.0;
pub const ID: &str = "question";
const RUES: [(Rue, &str, usize); 4] = [(Rue::Preflop, "preflop", 0), (Rue::Flop, "flop", 3), (Rue::Turn, "turn", 4), (Rue::River, "river", 5)];

struct Table {
    n: usize,
    h: usize,
    tapis: Vec<f64>,
    ante: f64,
    mis: Vec<f64>,
    pot: f64,
    couche: Vec<bool>,
    gestes: Vec<Geste>,
}

impl Table {
    fn enjeu(&self) -> f64 {
        self.mis.iter().cloned().fold(0.0, f64::max)
    }
    /// Mise totale possible sur cette rue
    fn max(&self, p: usize) -> f64 {
        self.tapis[p] + self.mis[p]
    }
    fn joue(&mut self, rue: Rue, p: usize, coup: Coup, total: f64) {
        let total = total.min(self.max(p));
        let d = (total - self.mis[p]).max(0.0);
        self.tapis[p] -= d;
        self.pot += d;
        self.mis[p] += d;
        self.couche[p] |= coup == Coup::Fold;
        self.gestes.push(Geste { rue, joueur: p, coup, total: self.mis[p] * BB, tapis: self.tapis[p] < 1e-6 && coup != Coup::Fold });
    }
    /// Check ou call selon la situation
    fn suit(&mut self, rue: Rue, p: usize) {
        let e = self.enjeu();
        if e <= self.mis[p] + 1e-9 {
            self.joue(rue, p, Coup::Check, self.mis[p]);
        } else {
            self.joue(rue, p, Coup::Call, e);
        }
    }
    fn vivants(&self) -> usize {
        self.couche.iter().filter(|c| !**c).count()
    }
}

fn position(n: usize, s: &str, h: usize) -> Option<usize> {
    let s = s.trim().to_uppercase();
    if s == "MOI" {
        return Some(h);
    }
    let v = positions(n);
    v.iter().position(|x| *x == s).or_else(|| {
        // une position qui n'existe pas à cette table : la plus proche
        let i = positions(6).iter().position(|x| *x == s)?;
        Some(i.saturating_sub(6 - n))
    })
}

fn cartes_heros(s: &str, plateau: &[Carte], suppose: &mut Vec<String>) -> Result<[Carte; 2], String> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() == 4 && s.is_char_boundary(2) {
        let c = [lire_carte(&s[..2]).ok_or("cartes illisibles")?, lire_carte(&s[2..]).ok_or("cartes illisibles")?];
        if c[0] == c[1] || c.iter().any(|x| plateau.contains(x)) {
            return Err("tes cartes sont déjà sur le tableau".into());
        }
        return Ok(c);
    }
    let v: Vec<char> = s.chars().collect();
    let r = |c: Option<&char>| c.and_then(|c| RANGS.iter().position(|&x| x as char == c.to_ascii_uppercase())).ok_or("il me faut tes deux cartes");
    let (a, b) = (r(v.first())? as u8, r(v.get(1))? as u8);
    let assorti = v.get(2).is_some_and(|c| *c == 's') && a != b;
    // Sans couleur précisée, on évite d'inventer un tirage couleur
    let nb = |c: u8| plateau.iter().filter(|x| *x % 4 == c).count();
    let mut choix: Vec<[Carte; 2]> = vec![];
    for x in 0..4u8 {
        for y in 0..4u8 {
            let c = [a * 4 + x, b * 4 + y];
            if (x == y) == assorti && c[0] != c[1] && !c.iter().any(|z| plateau.contains(z)) {
                choix.push(c);
            }
        }
    }
    let c = choix.into_iter().min_by_key(|c| nb(c[0] % 4) + nb(c[1] % 4)).ok_or("tes cartes sont déjà sur le tableau")?;
    if !plateau.is_empty() {
        suppose.push("Couleur de tes cartes non précisée : pas de tirage couleur.".into());
    }
    Ok(c)
}

fn lit_plateau(q: &Question, prises: &[Carte]) -> Result<(Vec<Carte>, bool), String> {
    if ![0, 3, 4, 5].contains(&q.plateau.len()) {
        return Err(format!("il me faut 3 cartes au flop, 4 à la turn ou 5 à la river (compris : {})", q.plateau.len()));
    }
    let mut v: Vec<Option<Carte>> = q.plateau.iter().map(|s| if s.len() == 2 { lire_carte(s) } else { None }).collect();
    let mut suppose = false;
    let texture = q.texture.as_deref().unwrap_or("");
    for i in 0..v.len() {
        if v[i].is_some() {
            continue;
        }
        let r = q.plateau[i].chars().next().and_then(|c| RANGS.iter().position(|&x| x as char == c.to_ascii_uppercase())).ok_or("carte du tableau illisible")? as u8;
        let prise = |c: Carte| prises.contains(&c) || v.iter().flatten().any(|&x| x == c);
        let nb = |k: u8| v.iter().flatten().filter(|x| *x % 4 == k).count();
        let vise = match texture {
            "monocolore" if i < 3 => 3,
            "bicolore" if i == 1 => 1,
            _ => 0,
        };
        let c = (0..4u8)
            .filter(|&k| !prise(r * 4 + k))
            .min_by_key(|&k| if vise > 0 { 9 - nb(k).min(9) } else { nb(k) })
            .ok_or("une carte du tableau est en double")?;
        v[i] = Some(r * 4 + c);
        suppose |= texture.is_empty();
    }
    let v: Vec<Carte> = v.into_iter().flatten().collect();
    if (1..v.len()).any(|i| v[..i].contains(&v[i])) {
        return Err("une carte du tableau est en double".into());
    }
    Ok((v, suppose))
}

pub fn construit(q: &Question) -> Result<Situation, String> {
    let mut suppose = vec![];
    let n = q.joueurs.unwrap_or(6).clamp(2, 6);
    let noms = positions(n);
    let h = position(n, &q.heros, usize::MAX).filter(|&h| h < n).ok_or("il me faut ta position")?;
    let precises: Vec<Carte> = if q.cartes.len() == 4 { [&q.cartes[..2], &q.cartes[2..]].iter().filter_map(|c| lire_carte(c)).collect() } else { vec![] };
    let (plateau, couleurs_supposees) = lit_plateau(q, &precises)?;
    if couleurs_supposees {
        suppose.push("Couleurs du tableau non précisées : toutes différentes.".into());
    }
    let cartes = cartes_heros(&q.cartes, &plateau, &mut suppose)?;

    // Tapis : ceux qu'on ne connaît pas valent « tous », sinon le plus gros annoncé
    let par = |m: &HashMap<String, f64>| {
        let mut v = vec![None; n];
        for (k, x) in m {
            if let Some(p) = position(n, k, h) {
                v[p] = Some(*x);
            }
        }
        v
    };
    let connus = par(&q.tapis);
    let defaut = q.tapis.get("tous").copied().or(connus.iter().flatten().copied().reduce(f64::max)).unwrap_or_else(|| {
        suppose.push("Tapis non précisés : 30 bb pour tout le monde.".into());
        30.0
    });
    let depart: Vec<f64> = connus.iter().map(|x| x.unwrap_or(defaut)).collect();
    if depart.iter().any(|t| !(1.0..=300.0).contains(t)) {
        return Err("un tapis doit faire entre 1 et 300 bb".into());
    }

    // Qui est « ? » : le seul adversaire connu, sinon une place plausible
    let mut coups = q.coups.clone();
    let connu = coups.iter().filter_map(|c| position(n, &c.qui, h)).chain(q.tapis.keys().filter_map(|k| position(n, k, h))).find(|&p| p != h);
    for c in &mut coups {
        if position(n, &c.qui, h).is_none() {
            let ouvre = c.rue == "preflop" && matches!(c.coup.as_str(), "relance" | "mise" | "tapis");
            let p = connu.unwrap_or(if h == n - 1 { n.saturating_sub(3) } else if ouvre && h > 0 && !q.coups.iter().any(|x| x.rue == "preflop" && x.qui == "moi" && x.coup != "fold") { h - 1 } else { n - 1 });
            c.qui = noms[p].into();
            if connu.is_none() && !suppose.iter().any(|s: &String| s.starts_with("Adversaire")) {
                suppose.push(format!("Adversaire supposé : {}.", noms[p]));
            }
        }
    }
    let ante = 0.125;
    let mut t = Table {
        n,
        h,
        tapis: depart.iter().map(|x| (x - ante).max(0.0)).collect(),
        ante,
        mis: vec![0.0; n],
        pot: ante * n as f64,
        couche: vec![false; n],
        gestes: vec![],
    };
    let blindes: Vec<f64> = (0..n).map(|p| if p == n - 1 { 1.0 } else if p + 2 == n || n == 2 && p == 0 { 0.5 } else { 0.0 }).collect();
    for p in 0..n {
        let b = blindes[p].min(t.tapis[p]);
        t.tapis[p] -= b;
        t.mis[p] = b;
        t.pot += b;
    }
    let derniere = plateau.len();
    let mut decide = false;
    for (rue, nom, nb) in RUES {
        if nb > derniere {
            break;
        }
        let finale = nb == derniere;
        let mut file: Vec<(usize, Coupe)> = coups.iter().filter(|c| c.rue == nom).filter_map(|c| Some((position(n, &c.qui, h)?, c.clone()))).collect();
        let plus_tard: Vec<usize> = coups.iter().filter(|c| RUES.iter().any(|r| r.1 == c.rue && r.2 > nb)).filter_map(|c| position(n, &c.qui, h)).collect();
        let mut ordre: Vec<usize> = (0..n).collect();
        if rue != Rue::Preflop {
            ordre.sort_by_key(|&p| rang_postflop(n, p));
            t.mis = vec![0.0; n];
        } else if !finale && !file.iter().any(|c| c.1.coup != "fold") {
            // Rien de dit avant le flop : le premier des joueurs concernés a relancé, l'autre a payé
            let p = (0..n).find(|p| *p == h || plus_tard.contains(p)).unwrap_or(h);
            let p = if p == n - 1 { n.saturating_sub(3) } else { p };
            file.insert(0, (p, Coupe { rue: nom.into(), qui: noms[p].into(), coup: "relance".into(), ..Default::default() }));
            suppose.push(format!("Avant le flop : {} a relancé, l'autre a payé.", if p == h { "tu".to_string() } else { noms[p].to_string() }).replace("tu a relancé, l'autre", "tu as relancé, l'autre"));
        }
        let mut doit: Vec<bool> = (0..n).map(|p| !t.couche[p] && t.tapis[p] > 1e-6).collect();
        if doit.iter().filter(|x| **x).count() < 2 && rue != Rue::Preflop {
            return Err("les tapis sont déjà au milieu, il n'y a plus rien à décider".into());
        }
        let mut derniere_mise = ante;
        let mut k = 0;
        let mut tours = 0;
        while doit.iter().any(|x| *x) && t.vivants() > 1 {
            tours += 1;
            if tours > 200 {
                return Err("je ne suis pas la suite des actions".into());
            }
            let p = ordre[k % n];
            k += 1;
            if !doit[p] {
                continue;
            }
            doit[p] = false;
            let e = t.enjeu();
            let a_payer = e > t.mis[p] + 1e-9;
            if let Some(i) = file.iter().position(|c| c.0 == p) {
                let c = file.remove(i).1;
                match c.coup.as_str() {
                    "fold" if a_payer => t.joue(rue, p, Coup::Fold, t.mis[p]),
                    "relance" | "mise" | "tapis" => {
                        let pot = t.pot;
                        let du = e - t.mis[p];
                        let relances = t.gestes.iter().filter(|g| g.rue == rue && matches!(g.coup, Coup::Mise | Coup::Relance)).count();
                        let vise = match (c.coup.as_str(), c.montant, c.unite.as_deref()) {
                            ("tapis", ..) => f64::INFINITY,
                            (_, Some(x), Some("pot")) => if a_payer { e + x * (pot + du) } else { t.mis[p] + x * pot },
                            (_, Some(x), Some("x")) => e.max(1.0) * x,
                            (_, Some(x), _) => x,
                            _ if rue != Rue::Preflop => if a_payer { 3.0 * e } else { 0.5 * pot },
                            _ => match relances {
                                0 => (if p + 2 == n { 3.0 } else if t.max(p) > 40.0 { 2.2 } else { 2.0 }) + t.gestes.iter().filter(|g| g.coup == Coup::Call).count() as f64,
                                1 => e * if rang_postflop(n, p) > t.gestes.iter().rev().find(|g| g.coup == Coup::Relance).map_or(0, |g| rang_postflop(n, g.joueur)) { 3.0 } else { 3.8 },
                                _ => e * 2.3,
                            },
                        };
                        if vise <= e + 1e-9 {
                            return Err(format!("la relance de {} ({vise} bb) ne dépasse pas la mise précédente ({e} bb)", noms[p]));
                        }
                        // une relance qui engage presque tout le tapis est un tapis
                        let vise = if vise > 0.85 * t.max(p) { t.max(p) } else { vise };
                        if vise <= e + 1e-9 {
                            t.suit(rue, p); // trop court pour relancer : il paie à tapis
                        } else {
                            t.joue(rue, p, if a_payer || rue == Rue::Preflop { Coup::Relance } else { Coup::Mise }, vise);
                            derniere_mise = vise - e;
                            for q in 0..n {
                                doit[q] = q != p && !t.couche[q] && t.tapis[q] > 1e-6;
                            }
                        }
                    }
                    "check" if a_payer => return Err(format!("{} ne peut pas checker, il y a une mise à payer", noms[p])),
                    _ => t.suit(rue, p),
                }
            } else if p == h {
                if finale && (file.is_empty() || a_payer) {
                    decide = true;
                    t.joue(rue, p, if a_payer { Coup::Fold } else { Coup::Check }, t.mis[p]);
                    break;
                }
                t.suit(rue, p);
            } else if rue != Rue::Preflop || !a_payer {
                // Quelqu'un dont on ne dit rien checke, ou se couche s'il faut payer
                if a_payer && !plus_tard.contains(&p) && t.vivants() > 2 {
                    t.joue(rue, p, Coup::Fold, t.mis[p]);
                } else {
                    t.suit(rue, p);
                }
            } else {
                let seul = t.vivants() == 2 && !finale;
                if plus_tard.contains(&p) || seul {
                    t.suit(rue, p);
                } else {
                    t.joue(rue, p, Coup::Fold, t.mis[p]);
                }
            }
        }
        let _ = derniere_mise;
        if decide {
            break;
        }
        if t.vivants() < 2 {
            return Err("tout le monde s'est couché, il n'y a plus rien à décider".into());
        }
        if t.couche[h] {
            return Err("tu t'es couché, il n'y a plus rien à décider".into());
        }
    }
    if !decide {
        return Err("je ne vois pas ce que tu dois décider : dis-moi ce que fait l'adversaire juste avant toi".into());
    }

    // ---- le tournoi autour
    let jetons = q.moment == "jetons";
    let inscrits = q.inscrits.unwrap_or(700).clamp(n, 200_000);
    let payes = (inscrits as f64 * 0.15).max(1.0);
    let restants = q.restants.unwrap_or(match q.moment.as_str() {
        "debut" => (inscrits as f64 * 0.8) as usize,
        "bulle" => (payes * 1.08).ceil() as usize,
        "places" => (payes * 0.5) as usize,
        "finale" => n,
        _ => (inscrits as f64 * 0.4) as usize,
    });
    let restants = restants.clamp(n, inscrits.max(n));
    let prix = q.buyin.unwrap_or(10.0).clamp(0.01, 10_000.0);
    let prime = if q.sans_prime || jetons { 0.0 } else { 0.5 * prix };
    let moyenne = prime_moyenne(prime, inscrits, restants, 0.5);
    let connues = par(&q.primes);
    let prime_de = |p: usize| (prime > 0.0).then(|| connues[p].unwrap_or(moyenne));
    let main = Main {
        id: ID.into(),
        tournoi: ID.into(),
        nom_tournoi: if prime > 0.0 { "SPACE KO".into() } else { "Tournoi".into() },
        buyin: String::new(),
        niveau: 1,
        ante: ante * BB,
        sb: 0.5 * BB,
        bb: BB,
        date: 1_700_000_000,
        places: 6,
        joueurs: (0..n)
            .map(|p| Joueur {
                siege: p + 1,
                nom: noms[p].into(),
                tapis: depart[p] * BB,
                prime: prime_de(p),
                ante: ante.min(depart[p]) * BB,
                blinde: blindes[p] * BB,
                cartes: (p == h).then_some(cartes),
                gagne: 0.0,
            })
            .collect(),
        heros: h,
        gestes: t.gestes,
        plateau,
    };
    // Une première main fictive porte le tapis et la prime de départ
    let mut debut = main.clone();
    debut.id = "depart".into();
    debut.date -= 3600;
    debut.gestes.clear();
    let moyen = depart.iter().sum::<f64>() / n as f64;
    for j in &mut debut.joueurs {
        j.tapis = moyen * BB * restants as f64 / inscrits as f64;
        j.prime = (prime > 0.0).then_some(prime);
    }
    let resume = Resume { tournoi: ID.into(), nom: main.nom_tournoi.clone(), buyin: vec![0.9 * prix, 0.1 * prix], inscrits, place: 1, debut: debut.date, ..Default::default() };
    let _ = (t.n, t.h, t.ante);
    Ok(Situation {
        tournoi: Tournoi { id: ID.into(), nom: main.nom_tournoi.clone(), mains: vec![debut, main.clone()], resume: Some(resume) },
        corrections: Corrections { restants: [(ID.to_string(), restants)].into(), inscrits: (!jetons).then_some(inscrits).or(Some(1)), ..Default::default() },
        main,
        suppose,
    })
}

impl Situation {
    /// Identique pour deux situations qui ont la même solution : couleurs permutées, tapis à un
    /// demi-bb près.
    pub fn cle(&self) -> String {
        let m = &self.main;
        let c = m.joueurs[m.heros].cartes.unwrap();
        let mut mini: Option<String> = None;
        for p in 0..256u32 {
            let p = [0, 2, 4, 6].map(|k| (p >> k & 3) as u8);
            if (1 << p[0] | 1 << p[1] | 1 << p[2] | 1 << p[3]) != 15 {
                continue;
            }
            let t = |c: &Carte| c / 4 * 4 + p[(c % 4) as usize];
            let mut main: Vec<u8> = c.iter().map(t).collect();
            main.sort_unstable_by(|a, b| b.cmp(a));
            let mut plateau: Vec<u8> = m.plateau.iter().map(t).collect();
            let n = plateau.len().min(3);
            plateau[..n].sort_unstable_by(|a, b| b.cmp(a));
            let s: String = main.iter().chain(&plateau).map(|c| ecrire_carte(*c)).collect();
            if mini.as_ref().is_none_or(|x| s < *x) {
                mini = Some(s);
            }
        }
        let bb = |x: f64| (2.0 * x / BB).round() / 2.0;
        let j: Vec<String> = m.joueurs.iter().map(|j| format!("{}/{:.0}", bb(j.tapis), j.prime.unwrap_or(0.0) * 2.0)).collect();
        let g: Vec<String> = m.gestes.iter().map(|g| format!("{}{:?}{:.1}", g.joueur, g.coup, g.total / BB)).collect();
        format!("{}|{}|{}|{}|{:?}", mini.unwrap(), m.heros, j.join(" "), g.join(" "), self.corrections.restants.values().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(rue: &str, qui: &str, coup: &str, montant: Option<f64>) -> Coupe {
        Coupe { rue: rue.into(), qui: qui.into(), coup: coup.into(), montant, unite: None }
    }
    fn resume(s: &Situation) -> String {
        let p = positions(s.main.joueurs.len());
        s.main.gestes.iter().map(|g| format!("{} {:?} {}", p[g.joueur], g.coup, g.total / BB)).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn preflop_les_autres_se_couchent() {
        let q = Question { heros: "BTN".into(), cartes: "AKo".into(), coups: vec![c("preflop", "UTG", "relance", Some(2.0))], ..Default::default() };
        let s = construit(&q).unwrap();
        assert_eq!(resume(&s), "UTG Relance 2, HJ Fold 0, CO Fold 0, BTN Fold 0");
        assert_eq!(s.main.joueurs[3].tapis, 30_000.0);
        // ouverture : personne n'a parlé avant
        let s = construit(&Question { heros: "CO".into(), cartes: "77".into(), ..Default::default() }).unwrap();
        assert_eq!(resume(&s), "UTG Fold 0, HJ Fold 0, CO Fold 0");
    }

    #[test]
    fn postflop_les_trous_sont_combles() {
        let q = Question {
            heros: "BB".into(),
            cartes: "Th9h".into(),
            plateau: ["Qh", "7h", "2c"].map(String::from).to_vec(),
            coups: vec![Coupe { unite: Some("pot".into()), ..c("flop", "BTN", "mise", Some(0.5)) }],
            ..Default::default()
        };
        let s = construit(&q).unwrap();
        assert_eq!(resume(&s), "UTG Fold 0, HJ Fold 0, CO Fold 0, BTN Relance 2, SB Fold 0.5, BB Call 2, BB Check 0, BTN Mise 2.625, BB Fold 0");
        assert!(s.suppose.iter().any(|x| x.contains("BTN a relancé")), "{:?}", s.suppose);
        // 3-bet, puis deux rues, avec « ? » pour l'adversaire
        let q = Question {
            heros: "BTN".into(),
            cartes: "AA".into(),
            plateau: ["Q", "7", "2", "5"].map(String::from).to_vec(),
            coups: vec![c("preflop", "CO", "relance", Some(2.2)), c("preflop", "moi", "relance", Some(6.5)), c("flop", "moi", "mise", Some(5.0)), c("turn", "?", "check", None)],
            ..Default::default()
        };
        let s = construit(&q).unwrap();
        assert_eq!(resume(&s), "UTG Fold 0, HJ Fold 0, CO Relance 2.2, BTN Relance 6.5, SB Fold 0.5, BB Fold 1, CO Call 6.5, CO Check 0, BTN Mise 5, CO Call 5, CO Check 0, BTN Check 0");
        assert_eq!(s.main.plateau.iter().map(|x| x % 4).collect::<std::collections::HashSet<_>>().len(), 4);
    }

    /// Réponse immédiate : la suite du flop est estimée, en bien moins de temps que le calcul complet.
    #[test]
    fn reponse_rapide_au_flop() {
        use crate::analyse::{analyse, Options};
        let c = |rue: &str, qui: &str, coup: &str| Coupe { rue: rue.into(), qui: qui.into(), coup: coup.into(), ..Default::default() };
        let q = Question {
            heros: "BB".into(),
            cartes: "8h8d".into(),
            plateau: vec!["8s".into(), "7d".into(), "2c".into()],
            tapis: [("tous".to_string(), 30.0)].into(),
            coups: vec![c("preflop", "BTN", "relance"), c("preflop", "moi", "call"), c("flop", "moi", "check"), c("flop", "BTN", "mise")],
            ..Default::default()
        };
        let s = construit(&q).unwrap();
        let p = crate::instinct::base().poids();
        let a = analyse(&s.tournoi, &s.main, &s.tournoi.cadre(&s.corrections, Default::default()), &s.corrections, &Options { instinct: Some(&p), ..Options::new(0, 1 << 30) }).unwrap();
        let d = a.decisions.last().unwrap();
        assert_eq!((a.passe, d.rue), (0, Rue::Flop));
        assert!((d.choix.iter().map(|c| c.freq).sum::<f32>() - 1.0).abs() < 1e-3);
        // un brelan max ne se couche pas
        assert!(d.choix.iter().find(|c| c.genre == "fold").unwrap().freq < 0.01);
    }

    #[test]
    fn cle_insensible_aux_couleurs() {
        let q = |c: &str, p: [&str; 3]| construit(&Question { heros: "BTN".into(), cartes: c.into(), plateau: p.map(String::from).to_vec(), ..Default::default() }).unwrap().cle();
        assert_eq!(q("AhKh", ["Qh", "7d", "2c"]), q("KsAs", ["2h", "Qs", "7c"]));
        assert_ne!(q("AhKh", ["Qh", "7d", "2c"]), q("AhKd", ["Qh", "7d", "2c"]));
    }

    #[test]
    fn erreurs_dites_clairement() {
        let q = Question { heros: "BTN".into(), cartes: "AhKh".into(), plateau: vec!["Ah".into(), "7d".into()], ..Default::default() };
        assert!(construit(&q).err().unwrap().contains("3 cartes"));
        let q = Question { heros: "BTN".into(), cartes: "AhKh".into(), plateau: ["Ah", "7d", "2c"].map(String::from).to_vec(), ..Default::default() };
        assert!(construit(&q).err().unwrap().contains("déjà"));
        assert!(construit(&Question { cartes: "AK".into(), ..Default::default() }).err().unwrap().contains("position"));
    }

    #[test]
    fn se_resout_de_bout_en_bout() {
        use crate::analyse::*;
        for (moment, icm) in [("bulle", true), ("jetons", false)] {
            let q = Question { heros: "BB".into(), cartes: "AKo".into(), moment: moment.into(), coups: vec![c("preflop", "BTN", "tapis", None)], tapis: [("tous".to_string(), 12.0)].into(), ..Default::default() };
            let s = construit(&q).unwrap();
            let k = s.tournoi.cadre(&s.corrections, Default::default());
            let a = analyse(&s.tournoi, &s.main, &k, &s.corrections, &Options::new(1, 1 << 30)).unwrap();
            assert_eq!(a.infos.icm, icm, "{moment}");
            let d = a.decisions.last().unwrap();
            assert!(d.choix.iter().find(|x| x.genre == "call").unwrap().freq > 0.95, "{:?}", d.choix);
        }
    }
}
