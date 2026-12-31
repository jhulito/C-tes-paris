//! Contexte de tournoi : ce que les fichiers ne disent pas directement (joueurs restants, dotation,
//! temps restant dans le niveau) est reconstitué ici, avec corrections manuelles possibles.

use crate::icm::*;
use crate::winamax::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Corrections saisies par l'utilisateur pour un tournoi.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Corrections {
    /// Vrais gains par place (index 0 = vainqueur)
    pub gains: Option<Vec<f64>>,
    /// Joueurs restants relevés à certaines mains
    pub restants: BTreeMap<String, usize>,
    pub inscrits: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tournoi {
    pub id: String,
    pub nom: String,
    pub mains: Vec<Main>, // chronologique
    pub resume: Option<Resume>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Cadre {
    pub inscrits: usize,
    pub tapis_depart: f64,
    /// Part du buy-in qui alimente les places payées
    pub part_prix: f64,
    /// Prime moyenne au départ
    pub prime_depart: f64,
    pub part_cash: f64,
    pub gains: Vec<f64>,
    pub gains_estimes: bool,
    /// Tous les gagnants reçoivent le même lot (tickets)
    pub satellite: bool,
    pub space: bool,
    pub ko: bool,
    /// Les primes sont lues dans les fichiers (sinon supposées égales à celle de départ)
    pub primes_lues: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chrono {
    /// Durée du niveau et temps restant estimé, en secondes
    pub duree: i64,
    pub reste: i64,
    pub bb_suivante: f64,
    pub ante_suivante: f64,
}

impl Tournoi {
    pub fn satellite(&self) -> bool {
        self.resume.as_ref().is_some_and(|r| r.genre == "qualifier") || self.tickets_annonces().is_some()
    }

    /// « … - 16 TICKETS GARANTIS »
    fn tickets_annonces(&self) -> Option<usize> {
        let nom = self.nom.to_lowercase();
        nom[..nom.find(" ticket")?].rsplit(' ').next()?.parse().ok().filter(|&n| n > 0)
    }

    pub fn cadre(&self, c: &Corrections, s: StructureGains) -> Cadre {
        let premiere = self.mains.first();
        let tapis_depart = premiere.map_or(0.0, |m| m.joueurs[m.heros].tapis);
        let space = self.nom.to_lowercase().contains("space");
        let buyin = match &self.resume {
            Some(r) if !r.buyin.is_empty() => r.buyin.clone(),
            _ => premiere.map(|m| montants(&m.buyin)).unwrap_or_default(),
        };
        let total: f64 = buyin.iter().sum();
        // La plus petite prime vue dans les premières mains est celle d'un joueur sans élimination
        let vue = self
            .mains
            .iter()
            .take(40)
            .flat_map(|m| m.joueurs.iter().filter_map(|j| j.prime))
            .filter(|&p| p > 0.0)
            .fold(f64::INFINITY, f64::min);
        let primes_lues = vue.is_finite();
        let ko = space || primes_lues;
        // hors rake
        let net = if buyin.len() >= 3 { buyin[0] + buyin[1] } else { buyin.first().copied().unwrap_or(0.0) };
        let theorique = if space { 0.5 * total } else if buyin.len() >= 3 { buyin[1] } else { 0.5 * net };
        let prime_depart = if !ko {
            0.0
        } else if primes_lues && vue < net {
            vue
        } else {
            theorique
        };
        let part_prix = (net - prime_depart).max(0.0);
        let inscrits = c.inscrits.or(self.resume.as_ref().map(|r| r.inscrits)).unwrap_or(0);
        let satellite = self.satellite();
        let (gains, gains_estimes) = match &c.gains {
            Some(g) if !g.is_empty() => (g.clone(), false),
            _ if satellite && inscrits > 0 && part_prix > 0.0 => {
                let dotation = inscrits as f64 * part_prix;
                let n = self.tickets_annonces().unwrap_or((dotation / (10.0 * total)).round() as usize).clamp(1, inscrits);
                (vec![dotation / n as f64; n], true)
            }
            _ => (echelle_gains(inscrits, inscrits as f64 * part_prix, s), true),
        };
        Cadre { inscrits, tapis_depart, part_prix, prime_depart, part_cash: 0.5, gains, gains_estimes, satellite, space, ko, primes_lues }
    }

    /// Joueurs encore en course à une main donnée. Les fichiers ne le disent pas : on interpole
    /// entre le départ (tous les inscrits) et la place finale du héros, en passant par les
    /// valeurs saisies à la main s'il y en a.
    pub fn restants(&self, m: &Main, cadre: &Cadre, c: &Corrections) -> Option<usize> {
        if cadre.inscrits < 2 {
            return None;
        }
        if let Some(&n) = c.restants.get(&m.id) {
            return Some(n.max(m.joueurs.len()));
        }
        let debut = self.resume.as_ref().map(|r| r.debut).filter(|&d| d > 0).unwrap_or(self.mains[0].date);
        let mut pts: Vec<(i64, f64)> = vec![(debut.min(self.mains[0].date), cadre.inscrits as f64)];
        for x in &self.mains {
            if let Some(&n) = c.restants.get(&x.id) {
                pts.push((x.date, n as f64));
            }
        }
        let fin = self.mains.last().unwrap();
        match self.resume.as_ref().map(|r| r.place).filter(|&p| p > 0) {
            // vainqueur ou éliminé : à sa dernière main il restait `place` joueurs (2 s'il gagne)
            Some(p) => pts.push((fin.date.max(debut + 1), p.max(2) as f64)),
            None => return None,
        }
        pts.sort_by_key(|p| p.0);
        let i = pts.iter().rposition(|p| p.0 <= m.date).unwrap_or(0).min(pts.len() - 2);
        let (a, b) = (pts[i], pts[i + 1]);
        let f = ((m.date - a.0) as f64 / (b.0 - a.0).max(1) as f64).clamp(0.0, 1.0);
        let n = (a.1.ln() + f * (b.1.ln() - a.1.ln())).exp().round() as usize;
        Some(n.clamp(m.joueurs.len(), cadre.inscrits.max(m.joueurs.len())))
    }

    /// Modèle de valeur en grosses blindes pour une main.
    pub fn modele(&self, m: &Main, cadre: &Cadre, restants: Option<usize>) -> Modele {
        // Un tapis de départ vaut le buy-in hors rake : sa part de dotation et sa part de primes
        let e = if cadre.tapis_depart > 0.0 { (cadre.part_prix + cadre.prime_depart) / cadre.tapis_depart * m.bb } else { 0.0 };
        let jetons = || Modele::jetons(if e > 0.0 { e } else { 1.0 }, cadre.part_cash);
        let Some(n) = restants else { return jetons() };
        if cadre.gains.is_empty() || cadre.gains[0] <= 0.0 {
            return jetons();
        }
        let table: f64 = m.joueurs.iter().map(|j| j.tapis).sum::<f64>() / m.bb;
        let autres = n.saturating_sub(m.joueurs.len());
        let total = cadre.inscrits as f64 * cadre.tapis_depart / m.bb;
        let moyen = if autres > 0 {
            let x = (total - table) / autres as f64;
            let moy_table = table / m.joueurs.len() as f64;
            if x > 0.2 * moy_table { x } else { moy_table }
        } else {
            0.0
        };
        Modele::icm(cadre.gains.clone(), autres, moyen, table, cadre.part_cash)
            .avec_primes(autres as f64 * prime_moyenne(cadre.prime_depart, cadre.inscrits, n, cadre.part_cash))
    }

    pub fn chrono(&self, m: &Main) -> Chrono {
        let premier = |n: usize| self.mains.iter().find(|x| x.niveau == n);
        let niveaux = self.resume.as_ref().map(|r| r.niveaux.as_slice()).unwrap_or(&[]);
        let k = niveaux.iter().position(|n| (n.bb - m.bb).abs() < 0.5 && (n.ante - m.ante).abs() < 0.5);
        // Sans résumé exploitable : durée déduite des changements de niveau observés
        let mut ecarts: Vec<i64> = self
            .mains
            .windows(2)
            .filter(|w| w[1].niveau == w[0].niveau + 1)
            .map(|w| w[1].date)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| w[1] - w[0])
            .collect();
        ecarts.sort();
        let duree = k.map(|k| niveaux[k].secondes).or(ecarts.get(ecarts.len() / 2).copied()).unwrap_or(0);
        let debut = premier(m.niveau).map_or(m.date, |x| x.date);
        let suivant = k.and_then(|k| niveaux.get(k + 1)).map(|n| (n.bb, n.ante));
        let (bb_suivante, ante_suivante) =
            suivant.or(premier(m.niveau + 1).map(|x| (x.bb, x.ante))).unwrap_or((m.bb, m.ante));
        Chrono { duree, reste: (duree - (m.date - debut)).clamp(0, duree.max(0)), bb_suivante, ante_suivante }
    }

    /// Un tournoi n'est analysable qu'une fois terminé : résumé écrit, ou dernière main ancienne.
    pub fn termine(&self, maintenant: i64) -> bool {
        let derniere = self.mains.last().map_or(0, |m| m.date);
        let calme = maintenant - derniere;
        self.resume.as_ref().is_some_and(|r| r.place > 0) && calme > 60 || calme > 6 * 3600
    }
}

/// Espérance moyenne de chaque position, en bb par coup (solver, 6 joueurs, 20 bb, ante 12,5 %).
/// Régénéré par `atelier position 20`. Sert à anticiper le coup suivant : celui qui sera de grosse blinde y perdra en moyenne.
const EV_POSITION: [f64; 6] = [0.060, 0.084, 0.117, 0.177, -0.157, -0.281];

/// Coût attendu du prochain coup pour chaque joueur, en bb actuelles. Les blindes du niveau
/// suivant s'appliquent si celui-ci démarre avant.
pub fn cout_futur(n: usize, ch: &Chrono, bb: f64) -> Vec<f64> {
    let hausse = if ch.duree > 0 && ch.reste < 45 { ch.bb_suivante / bb } else { 1.0 };
    (0..n)
        .map(|p| {
            let suivante = (p + n - 1) % n; // on recule d'une place : UTG devient BB
            -EV_POSITION[6 - n + suivante] * hausse
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tournoi() -> Tournoi {
        let base = lire_mains(include_str!("../tests/donnees/main_ko.txt")).remove(0);
        let mut r = lire_resume(include_str!("../tests/donnees/resume_ko.txt")).unwrap();
        r.debut = base.date - 3600;
        let mains = (0..5)
            .map(|i| {
                let mut m = base.clone();
                m.id = i.to_string();
                m.date += i * 600;
                m
            })
            .collect();
        Tournoi { id: base.tournoi.clone(), nom: "SPACE TEST".into(), mains, resume: Some(r) }
    }

    #[test]
    fn satellite_a_lots_egaux() {
        let mut t = tournoi();
        t.nom = "MEGA SAT - 16 TICKETS GARANTIS".into();
        let k = t.cadre(&Default::default(), Default::default());
        assert!(k.satellite && k.gains.len() == 16 && k.gains[0] == k.gains[15]);
        t.nom = "Deep Sat".into();
        assert!(!t.satellite());
        t.resume.as_mut().unwrap().genre = "qualifier".into();
        let g = t.cadre(&Default::default(), Default::default()).gains;
        assert!((g.iter().sum::<f64>() - 1840.0 * 9.0).abs() < 1e-6 && g[0] == *g.last().unwrap());
    }

    #[test]
    fn cadre_et_restants() {
        let t = tournoi();
        let c = Corrections::default();
        let k = t.cadre(&c, Default::default());
        assert!(k.space && k.primes_lues);
        assert_eq!((k.prime_depart, k.part_prix), (9.0, 9.0));
        let n: Vec<_> = t.mains.iter().map(|m| t.restants(m, &k, &c).unwrap()).collect();
        assert_eq!(*n.last().unwrap(), 212);
        assert!(n.windows(2).all(|w| w[0] > w[1]) && n[0] < 1840);
        // Une valeur saisie devient un point de passage
        let mut c2 = c.clone();
        c2.restants.insert("2".into(), 900);
        assert_eq!(t.restants(&t.mains[2], &k, &c2), Some(900));
        assert!(t.restants(&t.mains[1], &k, &c2).unwrap() > 900);
    }

    #[test]
    fn pas_d_analyse_en_cours_de_jeu() {
        let mut t = tournoi();
        let fin = t.mains.last().unwrap().date;
        assert!(!t.termine(fin + 5));
        assert!(t.termine(fin + 120));
        t.resume = None;
        assert!(!t.termine(fin + 3600));
        assert!(t.termine(fin + 7 * 3600));
    }
}
