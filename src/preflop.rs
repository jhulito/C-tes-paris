//! Solver préflop 2 à 6 joueurs (DCFR sur les 169 classes).
//!
//! Résout la situation exacte : tapis réels, antes, primes, ICM. Les tapis à tapis sont évalués
//! avec les équités exactes ; les flops vus le sont avec un modèle de réalisation d'équité calibré
//! sur des solutions du solver postflop (voir `realisation.rs`).
//!
//! Joueurs indexés dans l'ordre de parole préflop : 0 = premier à parler, n-2 = SB, n-1 = BB
//! (en tête-à-tête : 0 = SB/bouton, 1 = BB). Toutes les quantités sont en grosses blindes.

use crate::cartes::*;
use crate::equites::*;
use crate::icm::Modele;
use crate::realisation::{self, Contexte};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::UnsafeCell;

const N: usize = NB_CLASSES;
pub const MAX_J: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Fold,
    Check,
    /// Payer (montant total mis dans le tour)
    Call(f64),
    /// Relancer à
    Raise(f64),
    /// À tapis (total mis dans le tour)
    AllIn(f64),
}

#[derive(Clone)]
pub struct Config {
    pub tapis: Vec<f64>,
    pub ante: f64,
    pub sb: f64,
    /// Primes affichées (euros)
    pub primes: Vec<f64>,
    /// Coût attendu du prochain coup selon la position (blindes à venir), en bb
    pub cout_futur: Vec<f64>,
    /// Ligne réellement jouée (fold/check/call/raise/all-in), insérée dans l'arbre
    pub ligne: Vec<Act>,
    /// Ne garder que tapis/fold (équilibre de Nash classique, sans modèle postflop)
    pub pousse_ou_passe: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tapis: vec![100.0; 6],
            ante: 0.125,
            sb: 0.5,
            primes: vec![0.0; 6],
            cout_futur: vec![0.0; 6],
            ligne: vec![],
            pousse_ou_passe: false,
        }
    }
}

impl Config {
    pub fn n(&self) -> usize {
        self.tapis.len()
    }
}

/// Ordre de parole postflop : plus grand = en position.
pub fn rang_postflop(n: usize, p: usize) -> usize {
    if n == 2 {
        1 - p
    } else {
        (p + 2) % n
    }
}

#[derive(Clone)]
struct Etat {
    mis: [f64; MAX_J], // hors ante
    couche: u8,
    tapis_mask: u8,
    a_parler: u8, // joueurs qui doivent encore agir
    enjeu: f64,
    relance_min: f64,
    nb_relances: usize,
    nb_limps: usize,
    relanceur: usize,
    volontaire: u8,
}

struct Terminal {
    vivants: Vec<usize>,
    /// Gains par joueur : `v[p][w]` = p remporte les pots à partir de la couche w
    v: Vec<Vec<f32>>,
    /// Joueurs éligibles à chaque couche
    couches: Vec<u8>,
    flop: Option<Box<[Contexte]>>, // un contexte par joueur vivant
}

enum Genre {
    Decision { joueur: usize, acts: Vec<Act>, enfants: Vec<usize>, sur_ligne: bool },
    Fin(Terminal),
}

struct Noeud {
    genre: Genre,
    taille: usize,
}

struct Donnees {
    regrets: Vec<f32>,
    cumul: Vec<f32>,
}
struct Cellule(UnsafeCell<Donnees>);
// Chaque nœud n'est visité que par une seule tâche par itération (c'est un arbre).
unsafe impl Sync for Cellule {}

/// Portée d'un joueur et ses produits avec les tables, partagés par tous les terminaux.
struct Portee {
    pi: [f32; N],
    n: [f32; N], // proba que l'adversaire soit là, vu chaque main (effet de bloqueur inclus)
    x: [f32; N], // idem, pondérée par l'équité contre lui
}

impl Portee {
    fn new(pi: [f32; N]) -> Self {
        let t = tables();
        let mut s = Self { pi, n: [0.0; N], x: [0.0; N] };
        // poids[i][j] : on accumule par j (colonnes) pour vectoriser
        for j in 0..N {
            let p = pi[j];
            if p < 1e-6 {
                continue;
            }
            // poids symétrique à combos près : lire la ligne j et corriger
            let cj = combos_classe(j) as f32 * p;
            let (l, le) = (&t.poids[j * N..(j + 1) * N], &t.poids_eq[j * N..(j + 1) * N]);
            for i in 0..N {
                s.n[i] += cj * l[i];
                s.x[i] += cj * (l[i] - le[i]);
            }
        }
        for i in 0..N {
            let c = 1.0 / combos_classe(i) as f32;
            s.n[i] *= c;
            s.x[i] *= c;
        }
        s
    }
}

pub struct Solver {
    pub cfg: Config,
    pub modele: std::sync::Arc<Modele>,
    noeuds: Vec<Noeud>,
    donnees: Vec<Cellule>,
    racine: usize,
    chemin: Vec<usize>, // nœuds de décision le long de la ligne jouée
    etat_final: Option<Etat>,
    pub iterations: usize,
    /// Stratégies imposées : (nœud, joueur, fréquences, action jouée)
    verrous: Vec<(usize, usize, Vec<f32>, usize)>,
}

type Valeurs = Vec<[f32; N]>;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Apprend(usize),
    Moyenne,
    MeilleureReponse(usize),
}

/// Résultat à un nœud de décision de la ligne jouée.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub joueur: usize,
    pub acts: Vec<Act>,
    /// `strategie[a][classe]`
    pub strategie: Vec<Vec<f32>>,
    /// Espérance de chaque action en bb équivalentes, relative au fold
    pub ev: Vec<Vec<f32>>,
    /// Range avec laquelle le joueur arrive à ce nœud
    pub range: Vec<f32>,
    /// Index de l'action jouée
    pub jouee: Option<usize>,
}

pub struct Issue {
    /// Joueurs encore en jeu et leur range (classes)
    pub ranges: Vec<(usize, Vec<f32>)>,
    pub mis: Vec<f64>,
}

impl Solver {
    pub fn new(cfg: Config, modele: std::sync::Arc<Modele>) -> Self {
        let n = cfg.n();
        assert!((2..=MAX_J).contains(&n));
        let mut e = Etat {
            mis: [0.0; MAX_J],
            couche: 0,
            tapis_mask: 0,
            a_parler: (1u16 << n) as u8 - 1,
            enjeu: 1.0,
            relance_min: 1.0,
            nb_relances: 0,
            nb_limps: 0,
            relanceur: n - 1,
            volontaire: 0,
        };
        let sb = if n == 2 { 0 } else { n - 2 };
        for (p, m) in [(sb, cfg.sb), (n - 1, 1.0)] {
            let dispo = (cfg.tapis[p] - cfg.ante).max(0.0);
            e.mis[p] = m.min(dispo);
        }
        for p in 0..n {
            if cfg.tapis[p] - cfg.ante - e.mis[p] <= 1e-9 {
                e.tapis_mask |= 1 << p;
                e.a_parler &= !(1 << p);
            }
        }
        let mut s = Self {
            cfg,
            modele,
            noeuds: vec![],
            donnees: vec![],
            racine: 0,
            chemin: vec![],
            etat_final: None,
            iterations: 0,
            verrous: vec![],
        };
        // Les premiers folds de la ligne n'influencent pas la suite : on démarre après eux.
        let mut i = 0;
        let mut dernier = n - 1;
        while i < s.cfg.ligne.len() && s.cfg.ligne[i] == Act::Fold {
            let Some(p) = s.suivant(&e, dernier) else { break };
            // garder au moins deux joueurs
            if (e.couche.count_ones() as usize) + 2 >= n && i + 1 < s.cfg.ligne.len() {
                break;
            }
            // On veut pouvoir évaluer le dernier fold de la ligne (celui du héros)
            if i + 1 == s.cfg.ligne.len() {
                break;
            }
            e.couche |= 1 << p;
            e.a_parler &= !(1 << p);
            dernier = p;
            i += 1;
        }
        s.racine = s.construit(e, dernier, Some(i));
        s
    }

    pub fn nb_noeuds(&self) -> usize {
        self.noeuds.len()
    }

    fn suivant(&self, e: &Etat, dernier: usize) -> Option<usize> {
        let n = self.cfg.n();
        (1..=n).map(|k| (dernier + k) % n).find(|&p| e.a_parler & (1 << p) != 0)
    }

    fn vivants(&self, e: &Etat) -> Vec<usize> {
        (0..self.cfg.n()).filter(|&p| e.couche & (1 << p) == 0).collect()
    }

    fn reste(&self, e: &Etat, p: usize) -> f64 {
        (self.cfg.tapis[p] - self.cfg.ante - e.mis[p]).max(0.0)
    }

    fn construit(&mut self, e: Etat, dernier: usize, ligne: Option<usize>) -> usize {
        let vivants = self.vivants(&e);
        let prochain = self.suivant(&e, dernier);
        let actifs = vivants.iter().filter(|&&p| e.tapis_mask & (1 << p) == 0).count();
        // Un joueur seul face à des tapis qu'il couvre déjà n'a plus de décision
        let fini = vivants.len() == 1
            || prochain.is_none()
            || (actifs <= 1 && prochain.is_some_and(|p| e.mis[p] >= e.enjeu - 1e-9));
        if fini {
            if ligne.is_some() {
                self.etat_final = Some(e.clone());
            }
            let t = self.terminal(&e, &vivants);
            self.noeuds.push(Noeud { genre: Genre::Fin(t), taille: 1 });
            self.donnees.push(Cellule(UnsafeCell::new(Donnees { regrets: vec![], cumul: vec![] })));
            return self.noeuds.len() - 1;
        }
        let p = prochain.unwrap();
        let observee = ligne.and_then(|i| self.cfg.ligne.get(i).copied());
        let (acts, jouee) = self.actions(&e, p, observee);
        if ligne.is_some() && observee.is_none() {
            self.etat_final = Some(e.clone());
        }
        let mut enfants = vec![];
        let mut taille = 1;
        for (k, a) in acts.iter().enumerate() {
            let e2 = self.applique(&e, p, *a);
            let suite = if jouee == Some(k) { ligne.map(|i| i + 1) } else { None };
            let c = self.construit(e2, p, suite);
            taille += self.noeuds[c].taille;
            enfants.push(c);
        }
        let na = acts.len();
        let id = self.noeuds.len();
        if ligne.is_some() && observee.is_some() {
            self.chemin.push(id); // rempli de la fin vers le début
        }
        self.noeuds.push(Noeud {
            genre: Genre::Decision { joueur: p, acts, enfants, sur_ligne: ligne.is_some() },
            taille,
        });
        self.donnees.push(Cellule(UnsafeCell::new(Donnees {
            regrets: vec![0.0; na * N],
            cumul: vec![0.0; na * N],
        })));
        id
    }

    fn applique(&self, e: &Etat, p: usize, a: Act) -> Etat {
        let mut e = e.clone();
        e.a_parler &= !(1 << p);
        match a {
            Act::Fold => e.couche |= 1 << p,
            Act::Check => {}
            Act::Call(x) => {
                if e.nb_relances == 0 {
                    e.nb_limps += 1;
                }
                e.mis[p] = x;
                e.volontaire |= 1 << p;
            }
            Act::Raise(x) | Act::AllIn(x) => {
                if x > e.enjeu + 1e-9 {
                    e.relance_min = (x - e.enjeu).max(e.relance_min);
                    e.enjeu = x;
                    e.nb_relances += 1;
                    e.relanceur = p;
                    for q in 0..self.cfg.n() {
                        if q != p && e.couche & (1 << q) == 0 && e.tapis_mask & (1 << q) == 0 {
                            e.a_parler |= 1 << q;
                        }
                    }
                }
                e.mis[p] = x;
                e.volontaire |= 1 << p;
            }
        }
        if self.reste(&e, p) <= 1e-9 {
            e.tapis_mask |= 1 << p;
        }
        e
    }

    /// Actions proposées, et index de l'action observée (toujours présente si fournie).
    fn actions(&self, e: &Etat, p: usize, obs: Option<Act>) -> (Vec<Act>, Option<usize>) {
        let n = self.cfg.n();
        let reste = self.reste(e, p);
        let total = e.mis[p] + reste; // mise maximale de p dans ce tour
        let a_payer = (e.enjeu - e.mis[p]).max(0.0);
        let mut v = vec![];
        if a_payer > 1e-9 {
            v.push(Act::Fold);
        } else {
            v.push(Act::Check);
        }
        let adversaires: Vec<usize> = (0..n).filter(|&q| q != p && e.couche & (1 << q) == 0).collect();
        // Profondeur utile face au plus gros adversaire encore en jeu
        let maxi = adversaires.iter().map(|&q| e.mis[q] + self.reste(e, q)).fold(0.0, f64::max);
        let utile = total.min(maxi);
        let dans_le_coup = adversaires
            .iter()
            .filter(|&&q| (e.mis[q] >= e.enjeu - 1e-9 || e.tapis_mask & (1 << q) != 0) && (e.volontaire & (1 << q) != 0))
            .count();
        let blinde = p >= n - 2;
        let sb = p == n - 2 || (n == 2 && p == 0);
        let bb = p == n - 1;
        let sur_tapis = e.tapis_mask & (1 << e.relanceur) != 0 && e.nb_relances > 0;

        if a_payer > 1e-9 {
            let permis = match e.nb_relances {
                0 => sb || (e.nb_limps > 0 && dans_le_coup < 3),
                1 => dans_le_coup < 2 || (bb && dans_le_coup < 3) || sur_tapis && dans_le_coup < 3,
                _ => (e.volontaire & (1 << p) != 0 || sur_tapis) && dans_le_coup < 3,
            };
            if permis || matches!(obs, Some(Act::Call(_))) {
                v.push(Act::Call(e.enjeu.min(total)));
            }
        }
        // Relances : seulement s'il reste quelqu'un pour y répondre
        let peut = total > e.enjeu + 1e-9
            && adversaires.iter().any(|&q| e.tapis_mask & (1 << q) == 0 && e.mis[q] + self.reste(e, q) > e.enjeu + 1e-9);
        if peut {
            let en_position = |q: usize| rang_postflop(n, p) > rang_postflop(n, q);
            let mut taille = match e.nb_relances {
                0 => {
                    let base = if e.nb_limps > 0 {
                        3.0 + e.nb_limps as f64 + if blinde { 0.5 } else { 0.0 }
                    } else if sb {
                        if utile > 40.0 { 3.0 } else if utile > 20.0 { 2.5 } else { 2.2 }
                    } else if utile > 60.0 {
                        2.3
                    } else if utile > 30.0 {
                        2.1
                    } else {
                        2.0
                    };
                    base
                }
                1 => {
                    let k = if en_position(e.relanceur) { 3.0 } else if utile > 60.0 { 4.2 } else { 3.7 };
                    e.enjeu * k + e.enjeu * dans_le_coup.saturating_sub(1) as f64
                }
                2 => e.enjeu * if en_position(e.relanceur) { 2.15 } else { 2.35 },
                _ => f64::INFINITY,
            };
            let mut tapis_ok = match e.nb_relances {
                0 => utile <= if blinde { 25.0 } else { 20.0 } || (e.nb_limps > 0 && utile <= 30.0),
                1 => utile <= 45.0,
                _ => true,
            };
            let mut forcee = false;
            if let Some(Act::Raise(x)) = obs {
                if x < 0.85 * utile {
                    taille = x;
                    forcee = true;
                }
            }
            let mini = e.enjeu + e.relance_min;
            if forcee || (taille >= mini - 1e-9 && taille <= 0.42 * utile) {
                v.push(Act::Raise(taille));
            } else {
                tapis_ok = true;
            }
            tapis_ok |= self.cfg.pousse_ou_passe;
            if matches!(obs, Some(Act::AllIn(_))) || (matches!(obs, Some(Act::Raise(_))) && !forcee) {
                tapis_ok = true;
            }
            if tapis_ok {
                v.push(Act::AllIn(total));
            }
        }
        if self.cfg.pousse_ou_passe {
            let a_tapis = e.nb_relances > 0;
            v.retain(|a| match a {
                Act::Raise(_) => false,
                Act::Call(_) => a_tapis,
                _ => true,
            });
        }
        let jouee = obs.and_then(|o| {
            v.iter()
                .position(|a| match (o, a) {
                    (Act::Fold, Act::Fold) | (Act::Check, Act::Check) | (Act::Call(_), Act::Call(_)) => true,
                    (Act::AllIn(_), Act::AllIn(_)) => true,
                    (Act::Raise(x), Act::Raise(y)) => (x - y).abs() < 1e-6,
                    _ => false,
                })
                .or_else(|| match o {
                    // relance quasi à tapis, ou tapis inférieur à l'enjeu = call
                    Act::Raise(_) => v.iter().position(|a| matches!(a, Act::AllIn(_))),
                    Act::AllIn(_) => v.iter().position(|a| matches!(a, Act::Call(_))),
                    _ => None,
                })
        });
        (v, jouee)
    }

    fn utilite(&self, tapis: &[f64], p: usize, primes: f64) -> f32 {
        let c = &self.cfg.cout_futur;
        let t: Vec<f64> = tapis
            .iter()
            .enumerate()
            .map(|(q, &s)| if s > 1e-9 { (s - c.get(q).copied().unwrap_or(0.0)).max(s * 0.25) } else { 0.0 })
            .collect();
        self.modele.utilite(&t, p, &self.cfg.primes, primes) as f32
    }

    fn terminal(&self, e: &Etat, vivants: &[usize]) -> Terminal {
        let n = self.cfg.n();
        let investi: Vec<f64> = (0..n).map(|p| e.mis[p] + self.cfg.ante.min(self.cfg.tapis[p])).collect();
        let base: Vec<f64> = (0..n).map(|p| (self.cfg.tapis[p] - investi[p]).max(0.0)).collect();
        let mut niveaux: Vec<f64> = vivants.iter().map(|&p| investi[p]).collect();
        niveaux.sort_by(f64::total_cmp);
        niveaux.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let m = niveaux.len();
        let montant: Vec<f64> = (0..m)
            .map(|k| {
                let bas = if k == 0 { 0.0 } else { niveaux[k - 1] };
                let haut = if k + 1 == m { f64::INFINITY } else { niveaux[k] };
                investi.iter().map(|&x| x.min(haut) - x.min(bas)).sum()
            })
            .collect();
        let couches: Vec<u8> = niveaux
            .iter()
            .map(|&l| vivants.iter().filter(|&&p| investi[p] >= l - 1e-9).map(|&p| 1u8 << p).sum())
            .collect();
        let liste = |mask: u8| (0..n).filter(move |&p| mask & (1 << p) != 0).collect::<Vec<_>>();
        let sommet = |p: usize| couches.iter().rposition(|&c| c & (1 << p) != 0).unwrap();
        let mut v = vec![vec![]; n];
        for p in 0..n {
            if vivants.contains(&p) {
                let kp = sommet(p);
                for w in 0..=kp + 1 {
                    let mut t = base.clone();
                    for k in 0..m {
                        if k >= w && k <= kp {
                            t[p] += montant[k];
                        } else {
                            // pot perdu : partagé entre les gagnants possibles
                            let cand = if k < w && w <= kp {
                                liste(couches[w - 1] & !couches[w])
                            } else if k <= kp {
                                liste(couches[kp] & !(1 << p))
                            } else {
                                liste(couches[k])
                            };
                            let part = montant[k] / cand.len().max(1) as f64;
                            for q in cand {
                                t[q] += part;
                            }
                        }
                    }
                    let mut primes = 0.0;
                    for &q in vivants {
                        if q != p && base[q] <= 1e-9 {
                            let kq = sommet(q);
                            if kq >= w && kq <= kp {
                                primes += self.cfg.primes[q];
                            }
                        }
                    }
                    v[p].push(self.utilite(&t, p, primes));
                }
            } else {
                // Spectateur : moyenne sur le vainqueur
                let mut u = 0.0;
                for &g in vivants {
                    let mut t = base.clone();
                    for k in 0..m {
                        let q = if couches[k] & (1 << g) != 0 { vec![g] } else { liste(couches[k]) };
                        for &x in &q {
                            t[x] += montant[k] / q.len() as f64;
                        }
                    }
                    u += self.utilite(&t, p, 0.0) / vivants.len() as f32;
                }
                v[p].push(u);
            }
        }
        // Flop vu avec des jetons derrière ?
        let actifs = vivants.iter().filter(|&&p| base[p] > 1e-9).count();
        let mut flop = None;
        if vivants.len() >= 2 && actifs >= 2 {
            let pot: f64 = investi.iter().sum();
            let mut ctx = vec![];
            for &p in vivants {
                let adv: Vec<usize> = vivants.iter().copied().filter(|&q| q != p).collect();
                let effectif = adv.iter().map(|&q| base[q].min(base[p])).fold(0.0, f64::max);
                let rang = adv.iter().filter(|&&q| rang_postflop(n, q) < rang_postflop(n, p)).count();
                let position = rang as f64 / adv.len() as f64; // 1 = dernier à parler
                let spr = effectif / pot;
                ctx.push(Contexte::new(spr, position as f32));
                // Part non linéaire (prime, ICM) des jetons qui partiront au milieu postflop.
                // En pur jetons cette correction est nulle.
                if vivants.len() == 2 && couches.len() == 1 {
                    let q = adv[0];
                    let kappa = realisation::proba_tapis(spr);
                    let mut gagne = base.clone();
                    gagne[p] += pot + effectif;
                    gagne[q] -= effectif;
                    let mut perd = base.clone();
                    perd[q] += pot + effectif;
                    perd[p] -= effectif;
                    let prime = if gagne[q] <= 1e-9 { self.cfg.primes[q] } else { 0.0 };
                    let (vw, vl) = (v[p][0], v[p][1]);
                    let pente = (vw - vl) / pot as f32 * effectif as f32;
                    let ug = self.utilite(&gagne, p, prime);
                    let up = self.utilite(&perd, p, 0.0);
                    v[p][0] += kappa * (ug - vw - pente);
                    v[p][1] += kappa * (up - vl + pente);
                }
            }
            flop = Some(ctx.into_boxed_slice());
        }
        Terminal { vivants: vivants.to_vec(), v, couches, flop }
    }

    fn evalue_fin(&self, t: &Terminal, r: &[&Portee]) -> Valeurs {
        let n = r.len();
        let mut out = vec![[0.0f32; N]; n];
        for p in 0..n {
            // proba que chaque adversaire soit arrivé ici
            let mut d = [1.0f32; N];
            for q in 0..n {
                if q != p {
                    for i in 0..N {
                        d[i] *= r[q].n[i];
                    }
                }
            }
            let Some(rang) = t.vivants.iter().position(|&x| x == p) else {
                let u = t.v[p][0];
                for i in 0..N {
                    out[p][i] = u * d[i];
                }
                continue;
            };
            if t.vivants.len() == 1 {
                let u = t.v[p][0];
                for i in 0..N {
                    out[p][i] = u * d[i];
                }
                continue;
            }
            let v = &t.v[p];
            if t.vivants.len() == 2 {
                let q = t.vivants[1 - rang];
                let (rq, o) = (r[q], &mut out[p]);
                match &t.flop {
                    None if v.len() == 2 => {
                        for i in 0..N {
                            let e = rq.x[i] / rq.n[i].max(1e-12);
                            o[i] = d[i] * (v[1] + e * (v[0] - v[1]));
                        }
                    }
                    None => {
                        // couche 0 disputée, couche 1 = surplus non payé qui me revient
                        for i in 0..N {
                            let e = rq.x[i] / rq.n[i].max(1e-12);
                            o[i] = d[i] * (v[1] + e * (v[0] - v[1]));
                        }
                    }
                    Some(ctx) => {
                        let c = &ctx[rang];
                        let moy = ctx[1 - rang].bonus_moyen(&rq.pi);
                        for i in 0..N {
                            let e = rq.x[i] / rq.n[i].max(1e-12);
                            let s = c.part(e, i, moy);
                            o[i] = d[i] * (v[1] + s * (v[0] - v[1]));
                        }
                    }
                }
                continue;
            }
            // À plusieurs : couches imbriquées
            let kp = v.len() - 2;
            let moy = t.flop.as_ref().map_or(0.0, |ctx| {
                let autres = t.vivants.iter().enumerate().filter(|&(_, &q)| q != p);
                autres.map(|(z, &q)| ctx[z].bonus_moyen(&r[q].pi)).sum::<f32>() / (t.vivants.len() - 1) as f32
            });
            let mut duels = [0.0f32; MAX_J];
            for i in 0..N {
                if d[i] <= 0.0 {
                    continue;
                }
                let mut prec = 0.0;
                let mut u = 0.0;
                for w in 0..=kp {
                    let mut k = 0;
                    for &q in &t.vivants {
                        if q != p && t.couches[w] & (1 << q) != 0 {
                            duels[k] = (r[q].x[i] / r[q].n[i].max(1e-12)).clamp(0.0, 1.0);
                            k += 1;
                        }
                    }
                    let mut q = if k == 0 { 1.0 } else { eq_multi(&duels[..k]) };
                    if let (Some(ctx), 0) = (&t.flop, w) {
                        q = ctx[rang].part_multi(q, i, t.vivants.len(), moy);
                    }
                    let q = q.max(prec);
                    u += (q - prec) * v[w];
                    prec = q;
                }
                u += (1.0 - prec) * v[kp + 1];
                out[p][i] = d[i] * u;
            }
        }
        out
    }

    fn strategie_courante(&self, id: usize, na: usize, moyenne: bool) -> Vec<f32> {
        if let Some(v) = self.verrous.iter().find(|v| v.0 == id) {
            return v.2.clone();
        }
        let d = unsafe { &*self.donnees[id].0.get() };
        let src = if moyenne { &d.cumul } else { &d.regrets };
        let mut s = vec![0.0f32; na * N];
        for i in 0..N {
            let mut tot = 0.0;
            for a in 0..na {
                tot += src[a * N + i].max(0.0);
            }
            for a in 0..na {
                s[a * N + i] = if tot > 1e-20 { src[a * N + i].max(0.0) / tot } else { 1.0 / na as f32 };
            }
        }
        s
    }

    fn parcours(&self, id: usize, r: &[&Portee], mode: Mode, releve: &std::sync::Mutex<Vec<(usize, Decision)>>) -> Valeurs {
        let noeud = &self.noeuds[id];
        let (joueur, acts, enfants, sur_ligne) = match &noeud.genre {
            Genre::Fin(t) => return self.evalue_fin(t, r),
            Genre::Decision { joueur, acts, enfants, sur_ligne } => (*joueur, acts, enfants, *sur_ligne),
        };
        let na = acts.len();
        let sigma = self.strategie_courante(id, na, !matches!(mode, Mode::Apprend(_)));
        // Nœud verrouillé : seule la branche réellement jouée sert encore
        let seule = self.verrous.iter().find(|v| v.0 == id).map(|v| v.3);
        let descend = |a: usize| {
            if seule.is_some_and(|b| b != a) {
                return vec![[0.0f32; N]; r.len()];
            }
            let mut pi = [0.0f32; N];
            for i in 0..N {
                pi[i] = r[joueur].pi[i] * sigma[a * N + i];
            }
            let nouvelle = Portee::new(pi);
            let mut r2 = r.to_vec();
            r2[joueur] = &nouvelle;
            self.parcours(enfants[a], &r2, mode, releve)
        };
        let vals: Vec<Valeurs> = if noeud.taille > 60 {
            (0..na).into_par_iter().map(descend).collect()
        } else {
            (0..na).map(descend).collect()
        };
        let n = r.len();
        let mut out = vec![[0.0f32; N]; n];
        for (a, v) in vals.iter().enumerate() {
            for p in 0..n {
                if p == joueur {
                    let s = &sigma[a * N..(a + 1) * N];
                    if mode == Mode::MeilleureReponse(p) {
                        for i in 0..N {
                            out[p][i] = if a == 0 { v[p][i] } else { out[p][i].max(v[p][i]) };
                        }
                    } else {
                        for i in 0..N {
                            out[p][i] += s[i] * v[p][i];
                        }
                    }
                } else {
                    for i in 0..N {
                        out[p][i] += v[p][i];
                    }
                }
            }
        }
        match mode {
            Mode::Apprend(t) => {
                let d = unsafe { &mut *self.donnees[id].0.get() };
                let t = t as f32 + 1.0;
                let pos = t.powf(1.5) / (t.powf(1.5) + 1.0);
                let g = (t / (t + 1.0)).powi(2);
                for a in 0..na {
                    for i in 0..N {
                        let k = a * N + i;
                        let ancien = d.regrets[k];
                        d.regrets[k] =
                            ancien * if ancien > 0.0 { pos } else { 0.5 } + vals[a][joueur][i] - out[joueur][i];
                        d.cumul[k] = d.cumul[k] * g + r[joueur].pi[i] * sigma[k];
                    }
                }
            }
            Mode::Moyenne if sur_ligne => {
                let mut den = [1.0f32; N];
                for q in 0..n {
                    if q != joueur {
                        for i in 0..N {
                            den[i] *= r[q].n[i];
                        }
                    }
                }
                let ev = (0..na)
                    .map(|a| (0..N).map(|i| vals[a][joueur][i] / den[i].max(1e-20)).collect())
                    .collect();
                releve.lock().unwrap().push((
                    id,
                    Decision {
                        joueur,
                        acts: acts.clone(),
                        strategie: (0..na).map(|a| sigma[a * N..(a + 1) * N].to_vec()).collect(),
                        ev,
                        range: r[joueur].pi.to_vec(),
                        jouee: None,
                    },
                ));
            }
            _ => {}
        }
        out
    }

    fn portees_initiales(&self) -> Vec<Portee> {
        (0..self.cfg.n()).map(|_| Portee::new([1.0; N])).collect()
    }

    pub fn resout(&mut self, iterations: usize) {
        let p = self.portees_initiales();
        let r: Vec<&Portee> = p.iter().collect();
        let vide = Default::default();
        for t in 0..iterations {
            self.parcours(self.racine, &r, Mode::Apprend(self.iterations + t), &vide);
        }
        self.iterations += iterations;
    }

    /// Résout puis renvoie les décisions de la ligne jouée. Quand quelqu'un a fait une action que la
    /// théorie ne joue (presque) jamais, l'équilibre ne dit rien de fiable sur la suite : on lui
    /// attribue la range la plus plausible, on la fige et on résout de nouveau pour les suivants.
    ///
    /// `observe` : seules les décisions de ce joueur seront lues (rien à refaire après la dernière).
    pub fn resout_ligne(&mut self, iterations: usize, observe: Option<usize>) -> Vec<Decision> {
        self.resout(iterations);
        let mut v = self.decisions();
        let fin = observe.map_or(v.len(), |h| v.iter().rposition(|d| d.joueur == h).map_or(0, |k| k + 1));
        let mut k = 0;
        while k + 1 < fin {
            let d = &v[k];
            if let Some(a) = d.jouee.filter(|&a| action_rare(&d.range, &d.strategie[a])) {
                let r = range_apres(&d.range, &d.acts, &d.strategie, &d.ev, a);
                let mut sigma = vec![0.0f32; d.acts.len() * N];
                for i in 0..N {
                    let f = if d.range[i] > 1e-6 { (r[i] / d.range[i]).min(1.0) } else { 0.0 };
                    let reste: f32 = (0..d.acts.len()).filter(|&b| b != a).map(|b| d.strategie[b][i]).sum();
                    for b in 0..d.acts.len() {
                        sigma[b * N + i] = if b == a {
                            f
                        } else if reste > 1e-6 {
                            (1.0 - f) * d.strategie[b][i] / reste
                        } else {
                            (1.0 - f) / (d.acts.len() - 1).max(1) as f32
                        };
                    }
                }
                let id = self.chemin[self.chemin.len() - 1 - k];
                self.verrous.push((id, d.joueur, sigma, a));
                for c in &mut self.donnees {
                    let c = c.0.get_mut();
                    c.regrets.fill(0.0);
                    c.cumul.fill(0.0);
                }
                self.iterations = 0;
                self.resout(iterations);
                let suite = self.decisions().split_off(k + 1);
                v.truncate(k + 1);
                v.extend(suite);
            }
            k += 1;
        }
        v
    }

    /// Ce que chaque joueur gagnerait au mieux à dévier, en bb. Proche de 0 = équilibre.
    pub fn exploitabilite(&self) -> Vec<f64> {
        let p = self.portees_initiales();
        let r: Vec<&Portee> = p.iter().collect();
        let vide = Default::default();
        let moy = |v: &[f32; N]| (0..N).map(|i| v[i] as f64 * combos_classe(i) as f64 / 1326.0).sum::<f64>();
        let base = self.parcours(self.racine, &r, Mode::Moyenne, &vide);
        (0..self.cfg.n())
            .map(|q| {
                if self.verrous.iter().any(|v| v.1 == q) {
                    return 0.0; // stratégie imposée : l'écart n'a pas de sens
                }
                let v = self.parcours(self.racine, &r, Mode::MeilleureReponse(q), &vide);
                (moy(&v[q]) - moy(&base[q])) / self.euro_par_bb(q)
            })
            .collect()
    }

    /// Espérance de chaque joueur sur le coup, en bb gagnées/perdues par rapport à son tapis.
    pub fn ev_joueurs(&self) -> Vec<f64> {
        let p = self.portees_initiales();
        let r: Vec<&Portee> = p.iter().collect();
        let v = self.parcours(self.racine, &r, Mode::Moyenne, &Default::default());
        (0..self.cfg.n())
            .map(|q| {
                let m: f64 = (0..N).map(|i| v[q][i] as f64 * combos_classe(i) as f64 / 1326.0).sum();
                (m - self.utilite(&self.cfg.tapis, q, 0.0) as f64) / self.euro_par_bb(q)
            })
            .collect()
    }

    /// Valeur marginale d'une bb pour ce joueur (euros) : sert à exprimer les écarts en bb.
    pub fn euro_par_bb(&self, p: usize) -> f64 {
        let t = &self.cfg.tapis;
        let d = (t[p] * 0.1).min(1.0);
        let (mut a, mut b) = (t.clone(), t.clone());
        a[p] += d;
        b[p] -= d;
        ((self.utilite(&a, p, 0.0) - self.utilite(&b, p, 0.0)) as f64 / (2.0 * d)).max(1e-12)
    }

    /// Décisions le long de la ligne jouée (dans l'ordre), EV en bb relatives à la première action.
    pub fn decisions(&self) -> Vec<Decision> {
        let p = self.portees_initiales();
        let r: Vec<&Portee> = p.iter().collect();
        let releve = Default::default();
        self.parcours(self.racine, &r, Mode::Moyenne, &releve);
        let mut brut: std::collections::HashMap<usize, Decision> = releve.into_inner().unwrap().into_iter().collect();
        let mut v = vec![];
        for (k, id) in self.chemin.iter().rev().enumerate() {
            let Some(mut d) = brut.remove(id) else { continue };
            let u = self.euro_par_bb(d.joueur) as f32;
            for i in 0..N {
                let f = d.ev[0][i];
                for a in 0..d.acts.len() {
                    d.ev[a][i] = (d.ev[a][i] - f) / u;
                }
            }
            let decalage = self.cfg.ligne.len() - self.chemin.len();
            if let Genre::Decision { enfants, .. } = &self.noeuds[*id].genre {
                let suivant = self.chemin.iter().rev().nth(k + 1);
                d.jouee = match suivant {
                    Some(s) => enfants.iter().position(|e| e == s),
                    None => None,
                };
                if d.jouee.is_none() {
                    // dernier coup de la ligne : retrouver l'action par son type
                    let obs = self.cfg.ligne[decalage + k];
                    d.jouee = d.acts.iter().position(|a| {
                        std::mem::discriminant(a) == std::mem::discriminant(&obs)
                    });
                    if d.jouee.is_none() {
                        d.jouee = match obs {
                            Act::Raise(_) => d.acts.iter().position(|a| matches!(a, Act::AllIn(_))),
                            Act::AllIn(_) => d.acts.iter().position(|a| matches!(a, Act::Call(_))),
                            _ => None,
                        };
                    }
                }
            }
            v.push(d);
        }
        v
    }

    /// Ranges des joueurs encore en jeu à la fin de la ligne.
    pub fn issue(&self, decisions: &[Decision]) -> Option<Issue> {
        let e = self.etat_final.as_ref()?;
        let mut ranges: Vec<Vec<f32>> = vec![vec![1.0; N]; self.cfg.n()];
        for d in decisions {
            let a = d.jouee?;
            ranges[d.joueur] = range_apres(&ranges[d.joueur], &d.acts, &d.strategie, &d.ev, a);
        }
        Some(Issue {
            ranges: self.vivants(e).into_iter().map(|p| (p, ranges[p].clone())).collect(),
            mis: e.mis[..self.cfg.n()].to_vec(),
        })
    }
}

/// Moins de 2 % de la range (ou de 4 combos) prend cette action.
pub fn action_rare(range: &[f32], freq: &[f32]) -> bool {
    let c = |i: usize| combos_classe(i) as f32;
    let avant: f32 = (0..N).map(|i| range[i] * c(i)).sum();
    let apres: f32 = (0..N).map(|i| range[i] * freq[i] * c(i)).sum();
    apres < 0.02 * avant || apres < 4.0
}

/// Range après une action. Si la théorie ne joue presque jamais cette action, les EV calculées à cet
/// endroit ne valent rien (personne ne s'y prépare). On suppose alors que le joueur a pris des mains
/// qu'il est raisonnable de jouer ici, classées selon ce que valent les actions que la théorie utilise :
/// les meilleures pour une relance ou un tapis, un peu moins de très grosses mains pour un call.
pub fn range_apres(range: &[f32], acts: &[Act], strategie: &[Vec<f32>], ev: &[Vec<f32>], a: usize) -> Vec<f32> {
    let c = |i: usize| combos_classe(i) as f32;
    if !action_rare(range, &strategie[a]) {
        return (0..N).map(|i| range[i] * strategie[a][i]).collect();
    }
    let avant: f32 = (0..N).map(|i| range[i] * c(i)).sum();
    let actives: Vec<usize> = (0..acts.len()).filter(|&b| acts[b] != Act::Fold).collect();
    let mut fiables: Vec<usize> = actives.iter().copied().filter(|&b| !action_rare(range, &strategie[b])).collect();
    if fiables.is_empty() {
        fiables = actives.clone();
    }
    let force = |i: usize| fiables.iter().map(|&b| ev[b][i]).fold(f32::MIN, f32::max);
    let joue: f32 = (0..N).map(|i| range[i] * c(i) * actives.iter().map(|&b| strategie[b][i]).sum::<f32>()).sum::<f32>() / avant.max(1e-9);
    let (part, haut) = match acts[a] {
        Act::AllIn(_) => ((joue * 0.6).clamp(0.05, 0.25), 1.0),
        Act::Raise(_) => ((joue * 1.2).clamp(0.12, 0.45), 1.0),
        _ => ((joue * 1.5).clamp(0.15, 0.60), 0.3),
    };
    let mut ordre: Vec<usize> = (0..N).filter(|&i| range[i] > 1e-3).collect();
    ordre.sort_by(|&x, &y| force(y).total_cmp(&force(x)));
    let (mut pris, cible) = (0.0, (part * avant).max(20.0).min(avant));
    let mut r = vec![0.0; N];
    for i in ordre {
        if pris >= cible {
            break;
        }
        r[i] = range[i] * if pris < 0.15 * cible { haut } else { 1.0 };
        pris += range[i] * c(i);
    }
    r
}

pub fn part_range(range: &[f32]) -> f32 {
    (0..N).map(|i| range[i] * combos_classe(i) as f32).sum::<f32>() / 1326.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn k(s: &str) -> usize {
        (0..N).find(|&i| nom_classe(i) == s).unwrap()
    }

    /// Min-raise UTG à 10 bb : jamais joué par la théorie. Sans verrou, la BB répondrait au hasard.
    #[test]
    fn action_hors_theorie() {
        let ligne = vec![Act::Raise(2.0), Act::Fold, Act::Fold, Act::Fold, Act::Fold, Act::Fold];
        let cfg = Config { tapis: vec![10.0; 6], ligne, ..Default::default() };
        let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
        let d = s.resout_ligne(150, None);
        assert_eq!(s.verrous.len(), 1);
        let bb = d.last().unwrap();
        assert_eq!(bb.joueur, 5);
        assert!(d[0].range.len() == N && bb.strategie[bb.acts.len() - 1][k("72o")] < 0.05);
        let utg = range_apres(&d[0].range, &d[0].acts, &d[0].strategie, &d[0].ev, d[0].jouee.unwrap());
        assert!(utg[k("AA")] > 0.9 && utg[k("72o")] == 0.0);
        assert!(bb.strategie.last().unwrap()[k("AA")] + bb.strategie[1][k("AA")] > 0.99);
        let jam = part_range(&bb.strategie[bb.acts.len() - 1]);
        assert!(jam < 0.5, "{jam}");
    }

    /// Tête-à-tête, 10 bb sans ante : Nash publié (Sage / HoldemResources) : SB ~58 %, BB ~37 %.
    #[test]
    fn nash_tete_a_tete() {
        let cfg = Config {
            tapis: vec![10.0; 2],
            ante: 0.0,
            primes: vec![0.0; 2],
            cout_futur: vec![0.0; 2],
            ligne: vec![Act::AllIn(10.0), Act::Call(10.0)],
            pousse_ou_passe: true,
            ..Default::default()
        };
        let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
        s.resout(500);
        assert!(s.exploitabilite().iter().all(|&e| e < 0.003), "{:?}", s.exploitabilite());
        let d = s.decisions();
        let (sb, bb) = (part_range(&d[0].strategie[1]), part_range(&d[1].strategie[1]));
        assert!((sb - 0.583).abs() < 0.015 && (bb - 0.374).abs() < 0.015, "{sb} {bb}");
        assert!(d[0].strategie[1][k("K2o")] > 0.9 && d[0].strategie[1][k("72o")] < 0.01);
        assert!(d[1].strategie[1][k("K7o")] > 0.9 && d[1].strategie[1][k("J8o")] < 0.1);
        // Jeu à somme nulle
        assert!(s.ev_joueurs().iter().sum::<f64>().abs() < 1e-3);
    }

    fn resserre(modele: Modele, primes: Vec<f64>) -> f32 {
        let cfg = Config {
            tapis: vec![15.0; 6],
            primes,
            ligne: vec![Act::Fold, Act::Fold, Act::Fold, Act::AllIn(14.875), Act::Fold, Act::Call(14.875)],
            ..Default::default()
        };
        let mut s = Solver::new(cfg, Arc::new(modele));
        s.resout(200);
        let d = s.decisions();
        part_range(&d.last().unwrap().strategie[1])
    }

    /// Payer un tapis : plus serré à la bulle, plus large avec une prime à gagner.
    #[test]
    fn effets_icm_et_primes() {
        let gains = crate::icm::echelle_gains(1000, 4000.0, Default::default());
        let icm = || Modele::icm(gains.clone(), 149, 15.0, 90.0, 0.5);
        let jetons = resserre(Modele::jetons(1.0, 0.5), vec![0.0; 6]);
        let bulle = resserre(icm(), vec![0.0; 6]);
        let ko = resserre(icm(), vec![15.0; 6]); // têtes déjà gonflées à ce stade
        assert!(bulle < jetons - 0.03, "bulle {bulle} jetons {jetons}");
        assert!(ko > bulle + 0.03, "ko {ko} bulle {bulle}");
    }

    /// Un tapis court impliqué : pots annexes et primes, tout le monde conserve ses jetons.
    #[test]
    fn jetons_conserves_a_plusieurs() {
        let cfg = Config {
            tapis: vec![4.0, 25.0, 9.0, 14.0, 12.0, 30.0],
            ligne: vec![Act::AllIn(3.875), Act::Raise(8.5)],
            ..Default::default()
        };
        let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
        s.resout(150);
        let t: f64 = s.ev_joueurs().iter().sum();
        assert!(t.abs() < 0.15, "{t} {:?}", s.ev_joueurs());
    }
}
