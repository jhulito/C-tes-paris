//! Solver postflop à trois joueurs et plus (il accepte aussi deux joueurs, pour le contrôler).
//!
//! CFR linéaire : à chaque tour on tire une turn et une river, et on parcourt tout l'arbre des mises
//! avec les ranges complètes. Sur la rue étudiée chaque main a sa propre stratégie ; sur les rues
//! suivantes, les mains de force et de potentiel proches jouent pareil.
//! À trois joueurs, rien ne garantit un équilibre : la solution est approchée.

use crate::cartes::*;
use std::cell::OnceCell;
use std::rc::Rc;
use crate::memoire::combo;
use crate::postflop::index_combo;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jeu {
    Fold,
    Check,
    Call,
    /// Mise ou relance : total misé par le joueur sur la rue
    Mise(f64),
    Tapis(f64),
}

pub struct Joueur {
    /// Tapis restant au début de la rue
    pub tapis: f64,
    pub range: Vec<f32>,
}

/// `utilite(joueur, tapis finaux, éliminés par lui)` dans l'unité de son choix.
pub type Utilite<'a> = dyn Fn(usize, &[f64], &[usize]) -> f64 + 'a;

pub struct Partie<'a> {
    pub plateau: &'a [Carte],
    /// Joueurs encore en jeu, dans l'ordre de parole
    pub joueurs: Vec<Joueur>,
    pub pot: f64,
    /// Ce qui a été joué sur la rue
    pub ligne: Vec<Jeu>,
    pub utilite: &'a Utilite<'a>,
}

#[derive(Clone)]
struct Etat {
    rue: usize,
    pot: f64,
    /// Tapis au début de la rue, et mises de la rue
    tapis: Vec<f64>,
    mis: Vec<f64>,
    vivant: Vec<bool>,
    doit: Vec<bool>,
    a: usize,
    relances: usize,
    /// Total engagé depuis le début du calcul
    total: Vec<f64>,
}

enum Noeud {
    Choix { joueur: usize, coups: Vec<(Jeu, u32)>, debut: usize, rue: usize },
    Carte { suite: u32 },
    /// Pour chaque joueur : gain s'il perd tout, puis (gain en plus, adversaires à battre) du plus petit pot au principal
    Fin { gains: Vec<(f32, Vec<(f32, u8)>)>, rue: usize },
}

const TURN: usize = 256;
const RIVER: usize = 48 * 3;

/// Force d'un plateau complet : pour chaque combo, deux fois le nombre de combos battus plus les égalités.
fn forces(b: &[Carte; 5]) -> Vec<u16> {
    let mut v: Vec<(u32, u16)> = vec![];
    for y in 1..52u8 {
        for x in 0..y {
            if !b.contains(&x) && !b.contains(&y) {
                v.push((evalue(&[x, y, b[0], b[1], b[2], b[3], b[4]]), combo(x, y) as u16));
            }
        }
    }
    v.sort_unstable();
    let mut r = vec![0u16; 1326];
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j < v.len() && v[j].0 == v[i].0 {
            j += 1;
        }
        v[i..j].iter().for_each(|x| r[x.1 as usize] = (i + j) as u16);
        i = j;
    }
    r
}
/// Ce que la dernière carte change : 0 rien, 1 couleur possible, 2 paire au tableau, 3 plus haute carte
fn change(b: &[Carte]) -> usize {
    let (c, avant) = (b[b.len() - 1], &b[..b.len() - 1]);
    if b.iter().filter(|x| *x % 4 == c % 4).count() == 3 {
        1
    } else if avant.iter().any(|x| x / 4 == c / 4) {
        2
    } else if avant.iter().all(|x| x / 4 < c / 4) {
        3
    } else {
        0
    }
}

struct Suite {
    /// Par joueur et par main : sa catégorie (turn, river), sa force à la river, et encore possible ou non
    turn: Vec<Vec<u16>>,
    river: Vec<Vec<u16>>,
    force: Vec<Vec<u16>>,
    /// Mains encore possibles, de la plus faible à la plus forte : (force, main, ses deux cartes)
    ordre: Vec<Vec<(u16, u16, u8, u8)>>,
    libre: [Vec<Vec<f32>>; 2],
}

/// Range d'un joueur à un endroit de l'arbre, et ce qu'en voit celui qui apprend (calculé une seule fois).
struct Portee {
    w: Vec<f32>,
    vide: bool,
    masse: OnceCell<Vec<f32>>,
    bat: OnceCell<Vec<f32>>,
    /// La même une fois tout le tableau tombé
    abattue: OnceCell<Rc<Portee>>,
}
impl Portee {
    fn new(w: Vec<f32>) -> Rc<Self> {
        let vide = w.iter().all(|x| *x < 1e-9);
        Rc::new(Portee { w, vide, masse: OnceCell::new(), bat: OnceCell::new(), abattue: OnceCell::new() })
    }
}

pub struct Solveur {
    plateau: Vec<Carte>,
    n: usize,
    mains: Vec<Vec<(Carte, Carte)>>,
    poids: Vec<Vec<f32>>,
    /// [i * n + q] : mains communes aux deux joueurs, par leur place dans chaque liste
    memes: Vec<Vec<(u16, u16)>>,
    noeuds: Vec<Noeud>,
    regrets: Vec<f32>,
    cumul: Vec<f32>,
    /// Force à la river par (turn, river), et catégorie à la turn par turn
    forces: std::collections::HashMap<(Carte, Carte), Vec<u16>>,
    cat_turn: std::collections::HashMap<Carte, Vec<u16>>,
    suites: Vec<(Carte, Carte)>,
    tour: usize,
    ligne: Vec<Jeu>,
    /// Stratégies imposées à certains nœuds
    verrous: std::collections::HashMap<usize, Vec<f32>>,
}

/// Ce que donne la solution à un endroit de la ligne jouée.
pub struct Vue {
    pub joueur: usize,
    pub coups: Vec<Jeu>,
    pub mains: Vec<(Carte, Carte)>,
    /// [coup * nb de mains + main]
    pub strategie: Vec<f32>,
    pub ev: Vec<f32>,
    /// Présence de chaque main dans la range à ce moment (compatible avec les autres)
    pub presence: Vec<f32>,
    pub equite: Vec<f32>,
    /// Ranges de tous les joueurs à ce moment (1326)
    pub ranges: Vec<Vec<f32>>,
}

impl Solveur {
    pub fn new(p: &Partie) -> Self {
        let n = p.joueurs.len();
        let mut mains = vec![vec![]; n];
        let mut poids = vec![vec![]; n];
        for q in 0..n {
            for b in 1..52u8 {
                for a in 0..b {
                    let w = p.joueurs[q].range[index_combo(a, b)];
                    if w > 0.003 && !p.plateau.contains(&a) && !p.plateau.contains(&b) {
                        mains[q].push((a, b));
                        poids[q].push(w);
                    }
                }
            }
        }
        let mut s = Solveur {
            plateau: p.plateau.to_vec(),
            n,
            mains,
            poids,
            memes: vec![],
            noeuds: vec![],
            regrets: vec![],
            cumul: vec![],
            forces: Default::default(),
            cat_turn: Default::default(),
            suites: vec![],
            tour: 0,
            ligne: p.ligne.clone(),
            verrous: Default::default(),
        };
        let e = Etat {
            rue: p.plateau.len() - 3,
            pot: p.pot,
            tapis: p.joueurs.iter().map(|j| j.tapis).collect(),
            mis: vec![0.0; n],
            vivant: vec![true; n],
            doit: p.joueurs.iter().map(|j| j.tapis > 1e-6).collect(),
            a: 0,
            relances: 0,
            total: vec![0.0; n],
        };
        let ligne = p.ligne.clone();
        let depart: Vec<f64> = e.tapis.clone();
        s.monte(p, &depart, e, Some(&ligne));
        s.prepare();
        s
    }

    pub fn nb_noeuds(&self) -> usize {
        self.noeuds.len()
    }

    /// Construit l'arbre à partir de `e` ; `ligne` : ce qu'il reste à jouer de la vraie ligne.
    fn monte(&mut self, p: &Partie, depart: &[f64], e: Etat, ligne: Option<&[Jeu]>) -> u32 {
        let n = self.n;
        let ici = self.noeuds.len() as u32;
        let vivants = (0..n).filter(|&q| e.vivant[q]).count();
        let suivant = if vivants > 1 { (0..n).map(|k| (e.a + k) % n).find(|&q| e.vivant[q] && e.doit[q]) } else { None };
        let Some(j) = suivant else {
            let peuvent = (0..n).filter(|&q| e.vivant[q] && e.tapis[q] - e.mis[q] > 1e-6).count();
            if vivants > 1 && peuvent > 1 && e.rue < 2 {
                self.noeuds.push(Noeud::Carte { suite: 0 });
                let mut f = e.clone();
                f.rue += 1;
                f.pot += e.mis.iter().sum::<f64>();
                for q in 0..n {
                    f.tapis[q] -= e.mis[q];
                    f.mis[q] = 0.0;
                    f.doit[q] = f.vivant[q] && f.tapis[q] > 1e-6;
                }
                (f.a, f.relances) = (0, 0);
                let k = self.monte(p, depart, f, None);
                self.noeuds[ici as usize] = Noeud::Carte { suite: k };
            } else {
                self.noeuds.push(Noeud::Fin { gains: vec![], rue: 0 });
                let g = (0..n).map(|q| self.gains(p, depart, &e, q)).collect();
                self.noeuds[ici as usize] = Noeud::Fin { gains: g, rue: e.rue };
            }
            return ici;
        };
        let coups = self.coups(&e, j, ligne.and_then(|l| l.first()).copied());
        self.noeuds.push(Noeud::Fin { gains: vec![], rue: 0 });
        let categories = if e.rue + 3 == self.plateau.len() { self.mains[j].len() } else if e.rue == 1 { TURN } else { RIVER };
        let debut = self.regrets.len();
        self.regrets.resize(debut + categories * coups.len(), 0.0);
        self.cumul.resize(debut + categories * coups.len(), 0.0);
        let mut v = vec![];
        for (k, c) in coups.iter().enumerate() {
            let mut f = e.clone();
            f.doit[j] = false;
            f.a = (j + 1) % n;
            match *c {
                Jeu::Fold => f.vivant[j] = false,
                Jeu::Check => {}
                Jeu::Call => f.mis[j] = e.mis.iter().cloned().fold(0.0, f64::max).min(e.tapis[j]),
                Jeu::Mise(x) | Jeu::Tapis(x) => {
                    f.mis[j] = x;
                    f.relances += 1;
                    for q in 0..n {
                        f.doit[q] = q != j && f.vivant[q] && f.tapis[q] - f.mis[q] > 1e-6;
                    }
                }
            }
            f.total[j] = depart[j] - e.tapis[j] + f.mis[j];
            let reste = ligne.filter(|l| l.first().is_some_and(|x| self.proche(&coups, x) == Some(k))).map(|l| &l[1..]);
            v.push((*c, self.monte(p, depart, f, reste)));
        }
        self.noeuds[ici as usize] = Noeud::Choix { joueur: j, coups: v, debut, rue: e.rue };
        ici
    }

    /// Le coup de l'arbre qui correspond à un coup joué
    fn proche(&self, coups: &[Jeu], x: &Jeu) -> Option<usize> {
        let taille = |c: &Jeu| match c { Jeu::Mise(x) | Jeu::Tapis(x) => Some(*x), _ => None };
        coups.iter().position(|c| c == x).or_else(|| {
            let t = taille(x)?;
            (0..coups.len()).filter(|&k| taille(&coups[k]).is_some()).min_by(|&a, &b| (taille(&coups[a]).unwrap() - t).abs().total_cmp(&(taille(&coups[b]).unwrap() - t).abs()))
        })
    }

    fn coups(&self, e: &Etat, j: usize, joue: Option<Jeu>) -> Vec<Jeu> {
        let enjeu = e.mis.iter().cloned().fold(0.0, f64::max);
        let pot = e.pot + e.mis.iter().sum::<f64>();
        let du = enjeu - e.mis[j];
        let premiere = e.rue + 3 == self.plateau.len();
        // au-delà du deuxième plus gros tapis, miser plus ne change rien
        let max = e.tapis[j].min((0..self.n).filter(|&q| q != j && e.vivant[q]).map(|q| e.tapis[q]).fold(0.0, f64::max));
        let mut v = if du > 1e-9 { vec![Jeu::Fold, Jeu::Call] } else { vec![Jeu::Check] };
        if max <= enjeu + 1e-9 {
            return v;
        }
        let mut ajoute = |x: f64| {
            let c = if x >= 0.7 * max { Jeu::Tapis(max) } else { Jeu::Mise(x) };
            if !v.contains(&c) {
                v.push(c);
            }
        };
        if du <= 1e-9 {
            ajoute(pot * if premiere { 0.5 } else { 0.66 });
            if premiere && max < 1.5 * pot {
                ajoute(max);
            }
        } else if premiere && e.relances <= 1 {
            ajoute(enjeu + 0.8 * (pot + du));
            if max < 2.5 * pot {
                ajoute(max);
            }
        } else if max < 1.5 * (pot + du) && e.relances <= 2 {
            ajoute(max);
        }
        if let Some(x) = joue {
            match x {
                Jeu::Mise(t) | Jeu::Tapis(t) if t > enjeu + 1e-9 => {
                    let c = if t >= max - 1e-6 { Jeu::Tapis(max) } else { Jeu::Mise(t) };
                    // la taille jouée remplace la taille standard si elle en est proche
                    v.retain(|y| !matches!(y, Jeu::Mise(z) if (z / t - 1.0).abs() < 0.2));
                    if !v.contains(&c) {
                        v.push(c);
                    }
                }
                _ => {}
            }
        }
        let t = |c: &Jeu| match c { Jeu::Fold => -2.0, Jeu::Check | Jeu::Call => -1.0, Jeu::Mise(x) | Jeu::Tapis(x) => *x };
        v.sort_by(|a, b| t(a).total_cmp(&t(b)));
        v
    }

    /// Gains du joueur `i` à une fin de coup.
    fn gains(&self, p: &Partie, depart: &[f64], e: &Etat, i: usize) -> (f32, Vec<(f32, u8)>) {
        let n = self.n;
        let vivants: Vec<usize> = (0..n).filter(|&q| e.vivant[q]).collect();
        // pots : (montant, joueurs qui se le disputent), du principal au plus petit
        let mut pots: Vec<(f64, Vec<usize>)> = vec![];
        let mut paliers: Vec<f64> = vivants.iter().map(|&q| e.total[q]).collect();
        paliers.sort_by(f64::total_cmp);
        paliers.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut bas = 0.0;
        for (k, &h) in paliers.iter().enumerate() {
            let mut x: f64 = (0..n).map(|q| e.total[q].min(h) - e.total[q].min(bas)).sum();
            if k == 0 {
                x += p.pot;
            }
            if k + 1 == paliers.len() {
                x += (0..n).map(|q| (e.total[q] - h).max(0.0)).sum::<f64>();
            }
            pots.push((x, vivants.iter().copied().filter(|&q| e.total[q] >= h - 1e-9).collect()));
            bas = h;
        }
        let miens = pots.iter().take_while(|x| x.1.contains(&i)).count();
        // il gagne les pots m.. (tous ceux qu'il dispute à partir de m), les autres se partagent le reste
        let valeur = |m: usize| {
            let mut t: Vec<f64> = (0..n).map(|q| depart[q] - e.total[q]).collect();
            let mut sortis = vec![];
            for (k, (x, l)) in pots.iter().enumerate() {
                if k >= m && k < miens {
                    t[i] += x;
                } else {
                    let l: Vec<usize> = l.iter().copied().filter(|&q| q != i).collect();
                    l.iter().for_each(|&q| t[q] += x / l.len() as f64);
                }
            }
            if m < miens {
                sortis = pots[m].1.iter().copied().filter(|&q| q != i && t[q] < 1e-6).collect();
            }
            (p.utilite)(i, &t, &sortis) as f32
        };
        if !e.vivant[i] {
            return (valeur(miens), vec![]);
        }
        let perd = valeur(miens);
        let mut v = vec![];
        let mut avant = perd;
        for m in (0..miens).rev() {
            let g = valeur(m);
            v.push((g - avant, pots[m].1.iter().filter(|&&q| q != i).fold(0u8, |a, &q| a | 1 << q)));
            avant = g;
        }
        (perd, v)
    }

    fn prepare(&mut self) {
        for i in 0..self.n {
            for q in 0..self.n {
                let ou: std::collections::HashMap<_, _> = self.mains[q].iter().enumerate().map(|(k, m)| (*m, k as u16)).collect();
                self.memes.push(self.mains[i].iter().enumerate().filter_map(|(x, m)| Some((x as u16, *ou.get(m)?))).collect());
            }
        }
        if self.plateau.len() == 5 {
            self.forces.insert((0, 0), forces(&self.plateau.clone().try_into().unwrap()));
            self.suites = vec![(0, 0)];
            return;
        }
        let libres: Vec<Carte> = (0..52).filter(|c| !self.plateau.contains(c)).collect();
        let f = &self.plateau;
        if f.len() == 4 {
            for &r in &libres {
                self.forces.insert((0, r), forces(&[f[0], f[1], f[2], f[3], r]));
                self.suites.push((0, r));
            }
        } else {
            for (i, &t) in libres.iter().enumerate() {
                for &r in &libres[i + 1..] {
                    self.forces.insert((t, r), forces(&[f[0], f[1], f[2], t, r]));
                    self.suites.push((t, r));
                }
            }
            for &t in &libres {
                let mut m = vec![(0.0f32, 0.0f32); 1326];
                for &r in libres.iter().filter(|r| **r != t) {
                    let v = &self.forces[&(t.min(r), t.max(r))];
                    for (m, &x) in m.iter_mut().zip(v) {
                        let x = x as f32 / 1980.0;
                        m.0 += x;
                        m.1 += x * x;
                    }
                }
                let k = change(&[f[0], f[1], f[2], t]) * 64;
                self.cat_turn.insert(
                    t,
                    m.iter()
                        .map(|&(a, b)| {
                            let (a, b) = (a / 46.0, b / 46.0);
                            let d = (b - a * a).max(0.0).sqrt();
                            let niveau = ((1.0 - (1.0 - a.clamp(0.0, 1.0)).powf(0.7)) * 16.0).min(15.0) as usize;
                            (k + niveau * 4 + [0.1, 0.17, 0.25].iter().filter(|s| d > **s).count()) as u16
                        })
                        .collect(),
                );
            }
        }
        // ordre mêlé, toujours le même : chaque turn revient régulièrement
        let mut g = 0x9E3779B97F4A7C15u64;
        for i in (1..self.suites.len()).rev() {
            g ^= g << 13;
            g ^= g >> 7;
            g ^= g << 17;
            self.suites.swap(i, (g % (i as u64 + 1)) as usize);
        }
    }

    fn suite(&self, k: usize) -> Suite {
        let (mut t, mut r) = self.suites[k % self.suites.len()];
        let f = &self.forces[&(t, r)];
        if self.plateau.len() == 3 && (k / self.suites.len() + k) % 2 == 1 {
            std::mem::swap(&mut t, &mut r);
        }
        let tableau: Vec<Carte> = match self.plateau.len() {
            3 => self.plateau.iter().copied().chain([t, r]).collect(),
            4 => self.plateau.iter().copied().chain([r]).collect(),
            _ => self.plateau.clone(),
        };
        let libre = |c: Carte, v: &Vec<(Carte, Carte)>| v.iter().map(|m| (m.0 != c && m.1 != c) as u8 as f32).collect::<Vec<f32>>();
        let chg = if self.plateau.len() < 5 { [0, 1, 2, 0][change(&tableau)] } else { 0 };
        let force: Vec<Vec<u16>> = self.mains.iter().map(|v| v.iter().map(|m| f[combo(m.0, m.1)]).collect()).collect();
        Suite {
            turn: match self.cat_turn.get(&t) {
                Some(c) if self.plateau.len() == 3 => self.mains.iter().map(|v| v.iter().map(|m| c[combo(m.0, m.1)]).collect()).collect(),
                _ => vec![],
            },
            river: force
                .iter()
                .map(|v| v.iter().map(|&x| (chg * 48 + ((1.0 - (1.0 - (x as f32 / 1982.0).min(1.0)).powf(0.7)) * 48.0).min(47.0) as usize) as u16).collect())
                .collect(),
            ordre: force
                .iter()
                .zip(&self.mains)
                .map(|(v, m)| {
                    let mut o: Vec<_> = v.iter().enumerate().filter(|x| *x.1 > 0).map(|(k, &f)| (f, k as u16, m[k].0, m[k].1)).collect();
                    o.sort_unstable();
                    o
                })
                .collect(),
            libre: [self.mains.iter().map(|v| libre(if self.plateau.len() == 3 { t } else { 60 }, v)).collect(), self.mains.iter().map(|v| libre(if self.plateau.len() < 5 { r } else { 60 }, v)).collect()],
            force,
        }
    }

    pub fn itere(&mut self, tours: usize) {
        for _ in 0..tours {
            let s = self.suite(self.tour);
            self.tour += 1;
            for i in 0..self.n {
                let mut portee: Vec<_> = self.poids.iter().map(|w| Portee::new(w.clone())).collect();
                self.descend(0, i, &mut portee, &s, self.tour as f32);
            }
        }
    }

    /// Stratégie par main à un nœud, d'après les regrets (`moyenne` : d'après le cumul).
    fn strategie(&self, noeud: usize, s: &Suite, moyenne: bool) -> Vec<f32> {
        if let Some(v) = self.verrous.get(&noeud) {
            return v.clone();
        }
        let Noeud::Choix { joueur, coups, debut, rue } = &self.noeuds[noeud] else { unreachable!() };
        let (na, nh) = (coups.len(), self.mains[*joueur].len());
        let source = if moyenne { &self.cumul } else { &self.regrets };
        let cat = self.categories(*joueur, *rue, s);
        let mut v = vec![0.0f32; na * nh];
        for h in 0..nh {
            let d = debut + cat.map_or(h, |c| c[h] as usize) * na;
            let r = &source[d..d + na];
            let t: f32 = r.iter().map(|x| x.max(0.0)).sum();
            for a in 0..na {
                v[a * nh + h] = if t > 0.0 { r[a].max(0.0) / t } else { 1.0 / na as f32 };
            }
        }
        v
    }
    fn categories<'b>(&self, joueur: usize, rue: usize, s: &'b Suite) -> Option<&'b Vec<u16>> {
        if rue + 3 == self.plateau.len() { None } else if rue == 1 { Some(&s.turn[joueur]) } else { Some(&s.river[joueur]) }
    }

    /// Valeur de chaque main du joueur `i` sous ce nœud. `poids` > 0 : apprend ; 0 : évalue la solution moyenne.
    fn descend(&mut self, noeud: usize, i: usize, portee: &mut Vec<Rc<Portee>>, s: &Suite, poids: f32) -> Vec<f32> {
        let nh = self.mains[i].len();
        if (0..self.n).any(|q| q != i && portee[q].vide) {
            return vec![0.0; nh];
        }
        match &self.noeuds[noeud] {
            Noeud::Fin { gains, rue } => self.fin(&gains[i], *rue, i, portee, s),
            Noeud::Carte { suite } => {
                let suite = *suite as usize;
                // les cartes qui tombent ne peuvent pas être dans les mains : on compense la part perdue
                let rue = match &self.noeuds[suite] { Noeud::Choix { rue, .. } => *rue, _ => 2 };
                let reste = (50 - rue) as f32;
                let ech = reste / (reste - 2.0 * self.n as f32);
                let mut p: Vec<_> = portee.iter().zip(&s.libre[rue - 1]).map(|(a, b)| Portee::new(a.w.iter().zip(b).map(|(x, y)| x * y).collect())).collect();
                let mut v = self.descend(suite, i, &mut p, s, poids);
                v.iter_mut().zip(&s.libre[rue - 1][i]).for_each(|(x, l)| *x *= l * ech);
                v
            }
            Noeud::Choix { joueur, coups, debut, rue } => {
                let (j, na, debut, rue) = (*joueur, coups.len(), *debut, *rue);
                let suites: Vec<usize> = coups.iter().map(|c| c.1 as usize).collect();
                let st = self.strategie(noeud, s, poids == 0.0);
                let nj = self.mains[j].len();
                let garde = portee[j].clone();
                let mut v = vec![0.0f32; nh];
                let mut par = vec![];
                for a in 0..na {
                    portee[j] = Portee::new(garde.w.iter().zip(&st[a * nj..]).map(|(x, y)| x * y).collect());
                    let x = self.descend(suites[a], i, portee, s, poids);
                    if j == i {
                        v.iter_mut().zip(&x).zip(&st[a * nj..]).for_each(|((v, x), p)| *v += x * p);
                        par.push(x);
                    } else {
                        v.iter_mut().zip(&x).for_each(|(v, x)| *v += x);
                    }
                }
                portee[j] = garde;
                if j == i && poids > 0.0 {
                    let cat = if rue + 3 == self.plateau.len() { None } else if rue == 1 { Some(&s.turn[j]) } else { Some(&s.river[j]) };
                    for h in 0..nh {
                        let d = debut + cat.map_or(h, |c| c[h] as usize) * na;
                        let (w, r) = (poids * self.poids[i][h], poids * portee[i].w[h]);
                        for a in 0..na {
                            self.regrets[d + a] += w * (par[a][h] - v[h]);
                            self.cumul[d + a] += r * st[a * nh + h];
                        }
                    }
                }
                v
            }
        }
    }

    /// Poids total des mains du joueur `q` compatibles avec chaque main du joueur `i`
    fn masse(&self, i: usize, q: usize, w: &[f32]) -> Vec<f32> {
        let (mut total, mut carte) = (0.0f32, [0.0f32; 64]);
        for (m, &w) in self.mains[q].iter().zip(w) {
            total += w;
            carte[(m.0 & 63) as usize] += w;
            carte[(m.1 & 63) as usize] += w;
        }
        let mut v: Vec<f32> = self.mains[i].iter().map(|m| total - carte[(m.0 & 63) as usize] - carte[(m.1 & 63) as usize]).collect();
        // la même main chez l'autre a été retirée deux fois
        for &(x, y) in &self.memes[i * self.n + q] {
            v[x as usize] += w[y as usize];
        }
        let bruit = total * 1e-6;
        v.iter_mut().for_each(|x| *x = if *x > bruit { *x } else { 0.0 });
        v
    }

    /// Poids des mains du joueur `q` battues par chaque main du joueur `i` (égalité : la moitié)
    fn bat(&self, i: usize, q: usize, w: &[f32], s: &Suite) -> Vec<f32> {
        let mut v = vec![0.0f32; self.mains[i].len()];
        // un parcours pour « strictement moins fort », un pour « au plus aussi fort »
        for large in [0u16, 1] {
            let (mut t, mut c, mut k) = (0.0f32, [0.0f32; 64], 0);
            let oq = &s.ordre[q];
            for &(f, h, c0, c1) in &s.ordre[i] {
                while k < oq.len() && oq[k].0 < f + large {
                    let w = w[oq[k].1 as usize];
                    t += w;
                    c[(oq[k].2 & 63) as usize] += w;
                    c[(oq[k].3 & 63) as usize] += w;
                    k += 1;
                }
                v[h as usize] += 0.5 * (t - c[(c0 & 63) as usize] - c[(c1 & 63) as usize]);
            }
        }
        for &(x, y) in &self.memes[i * self.n + q] {
            if s.force[q][y as usize] > 0 {
                v[x as usize] += 0.5 * w[y as usize]; // retirée deux fois du compte « au plus aussi fort »
            }
        }
        v
    }

    fn fin(&self, g: &(f32, Vec<(f32, u8)>), rue: usize, i: usize, portee: &[Rc<Portee>], s: &Suite) -> Vec<f32> {
        let abattage = g.1.iter().any(|x| x.1 != 0);
        if abattage && rue < 2 {
            // tapis avant la river : les cartes qui manquent tombent ici
            let p: Vec<_> = (0..self.n)
                .map(|q| portee[q].abattue.get_or_init(|| {
                    let mut w = portee[q].w.clone();
                    (rue..2).for_each(|r| w.iter_mut().zip(&s.libre[r][q]).for_each(|(p, l)| *p *= l));
                    Portee::new(w)
                }).clone())
                .collect();
            let ech: f32 = (rue..2).map(|r| (49 - r) as f32 / (49 - r - 2 * self.n) as f32).product();
            let mut v = self.fin(g, 2, i, &p, s);
            (rue..2).for_each(|r| v.iter_mut().zip(&s.libre[r][i]).for_each(|(v, l)| *v *= l));
            v.iter_mut().for_each(|v| *v *= ech);
            return v;
        }
        let nh = self.mains[i].len();
        let autres: Vec<usize> = (0..self.n).filter(|&q| q != i).collect();
        let masses: Vec<&[f32]> = autres.iter().map(|&q| &portee[q].masse.get_or_init(|| self.masse(i, q, &portee[q].w))[..nh]).collect();
        let mut v = vec![g.0; nh];
        masses.iter().for_each(|m| v.iter_mut().zip(*m).for_each(|(v, m)| *v *= m));
        let mut x = vec![0.0f32; nh];
        for &(gain, contre) in &g.1 {
            x.fill(gain);
            for (k, &q) in autres.iter().enumerate() {
                let f = if contre >> q & 1 == 1 { &portee[q].bat.get_or_init(|| self.bat(i, q, &portee[q].w, s))[..nh] } else { masses[k] };
                x.iter_mut().zip(f).for_each(|(x, f)| *x *= f);
            }
            v.iter_mut().zip(&x).for_each(|(v, x)| *v += x);
        }
        v
    }

    /// Nœud atteint après `rang` coups de la ligne
    fn lieu(&self, rang: usize) -> Option<usize> {
        let mut noeud = 0usize;
        for c in self.ligne.iter().take(rang) {
            let Noeud::Choix { coups, .. } = &self.noeuds[noeud] else { return None };
            let l: Vec<Jeu> = coups.iter().map(|c| c.0).collect();
            noeud = coups[self.proche(&l, c)?].1 as usize;
        }
        Some(noeud)
    }
    /// Quel coup de l'arbre correspond au `rang`-ième coup joué
    pub fn joue(&self, rang: usize) -> Option<usize> {
        let Noeud::Choix { coups, .. } = &self.noeuds[self.lieu(rang)?] else { return None };
        let l: Vec<Jeu> = coups.iter().map(|c| c.0).collect();
        self.proche(&l, self.ligne.get(rang)?)
    }
    /// Impose une stratégie au `rang`-ième coup, et oublie ce qui a été calculé.
    pub fn impose(&mut self, rang: usize, strategie: Vec<f32>) {
        if let Some(k) = self.lieu(rang) {
            self.verrous.insert(k, strategie);
            self.regrets.fill(0.0);
            self.cumul.fill(0.0);
            self.tour = 0;
        }
    }

    /// Solution au `rang`-ième coup de la ligne, évaluée sur `essais` tirages.
    pub fn vue(&mut self, rang: usize, essais: usize) -> Option<Vue> {
        let mut noeud = 0usize;
        let mut portee = self.poids.clone();
        let vide = self.suite(0);
        for c in self.ligne.clone().iter().take(rang) {
            let Noeud::Choix { joueur, coups, .. } = &self.noeuds[noeud] else { return None };
            let l: Vec<Jeu> = coups.iter().map(|c| c.0).collect();
            let k = self.proche(&l, c)?;
            let (j, suite) = (*joueur, coups[k].1 as usize);
            let st = self.strategie(noeud, &vide, true);
            let nj = self.mains[j].len();
            portee[j].iter_mut().zip(&st[k * nj..]).for_each(|(p, s)| *p *= s);
            noeud = suite;
        }
        let Noeud::Choix { joueur, coups, .. } = &self.noeuds[noeud] else { return None };
        let (i, coups) = (*joueur, coups.clone());
        let nh = self.mains[i].len();
        let strategie = self.strategie(noeud, &vide, true);
        let essais = essais.min(self.suites.len() * if self.plateau.len() == 3 { 2 } else { 1 });
        let masse: Vec<f32> = {
            let f: Vec<_> = (0..self.n).filter(|&q| q != i).map(|q| self.masse(i, q, &portee[q])).collect();
            (0..nh).map(|h| f.iter().map(|x| x[h]).product()).collect()
        };
        let mut ev = vec![0.0f32; coups.len() * nh];
        let mut gagne = vec![(0.0f32, 1e-12f32); nh];
        for e in 0..essais {
            let s = self.suite(e);
            for (a, c) in coups.iter().enumerate() {
                let mut p: Vec<_> = (0..self.n).map(|q| Portee::new(if q == i { vec![1.0; nh] } else { portee[q].clone() })).collect();
                let v = self.descend(c.1 as usize, i, &mut p, &s, 0.0);
                ev[a * nh..(a + 1) * nh].iter_mut().zip(v).for_each(|(e, v)| *e += v);
            }
            let p: Vec<Vec<f32>> = (0..self.n).map(|q| portee[q].iter().enumerate().map(|(h, x)| x * s.libre[0][q][h] * s.libre[1][q][h]).collect()).collect();
            let f: Vec<_> = (0..self.n).filter(|&q| q != i).map(|q| (self.masse(i, q, &p[q]), self.bat(i, q, &p[q], &s))).collect();
            for h in 0..nh {
                let l = s.libre[0][i][h] * s.libre[1][i][h];
                gagne[h].0 += l * f.iter().map(|x| x.1[h]).product::<f32>();
                gagne[h].1 += l * f.iter().map(|x| x.0[h]).product::<f32>();
            }
        }
        for a in 0..coups.len() {
            for h in 0..nh {
                ev[a * nh + h] /= essais as f32 * masse[h].max(1e-12);
            }
        }
        let presence = (0..nh).map(|h| portee[i][h] * masse[h]).collect();
        let ranges = (0..self.n)
            .map(|q| {
                let mut r = vec![0.0; 1326];
                self.mains[q].iter().zip(&portee[q]).for_each(|(m, w)| r[index_combo(m.0, m.1)] = *w);
                r
            })
            .collect();
        Some(Vue { joueur: i, coups: coups.iter().map(|c| c.0).collect(), mains: self.mains[i].clone(), strategie, ev, presence, equite: gagne.iter().map(|x| x.0 / x.1).collect(), ranges })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cartes(t: &str) -> Vec<Carte> {
        t.split(' ').map(|c| lire_carte(c).unwrap()).collect()
    }
    fn range(mains: &str) -> Vec<f32> {
        let mut r = vec![0.0; 1326];
        for m in mains.split(' ') {
            r[index_combo(lire_carte(&m[..2]).unwrap(), lire_carte(&m[2..]).unwrap())] = 1.0;
        }
        r
    }
    /// Toutes les mains, avec un poids propre à chaque joueur
    fn large(k: usize) -> Vec<f32> {
        (0..1326).map(|i| if (i * (7 + 4 * k)) % 11 < 3 { 1.0 } else { 0.0 }).collect()
    }

    /// À la river, tout se calcule à la main : on compare aux comptes faits combo par combo.
    #[test]
    fn equite_a_trois() {
        let p = cartes("Ks 8h 3d 5c 2h");
        let gain = |i: usize, t: &[f64], _: &[usize]| t[i];
        let r = [range("AsAd KdQd 7c6c"), range("KhJh 8c7h 9s9d AsKc"), range("5h5d QcJc KhTh KdTd")];
        let partie = Partie { plateau: &p, joueurs: r.iter().map(|r| Joueur { tapis: 10.0, range: r.clone() }).collect(), pot: 6.0, ligne: vec![], utilite: &gain };
        let v = Solveur::new(&partie).vue(0, 1).unwrap();
        let mains = |r: &Vec<f32>| tous_combos().iter().filter(|c| r[index_combo(c.0, c.1)] > 0.0).map(|c| (c.0, c.1)).collect::<Vec<_>>();
        let force = |m: (Carte, Carte)| evalue(&[m.0, m.1, p[0], p[1], p[2], p[3], p[4]]);
        for (k, &m) in v.mains.iter().enumerate() {
            let (mut gagne, mut total) = (0.0, 0.0);
            for &a in &mains(&r[1]) {
                for &b in &mains(&r[2]) {
                    // le calcul ne retire que les cartes du joueur qui regarde
                    if [a.0, a.1].iter().chain([&b.0, &b.1]).any(|c| *c == m.0 || *c == m.1) {
                        continue;
                    }
                    total += 1.0;
                    gagne += (force(m) > force(a) && force(m) > force(b)) as u8 as f32;
                }
            }
            assert!((v.equite[k] - gagne / total).abs() < 1e-4, "{m:?} {} {}", v.equite[k], gagne / total);
        }
    }

    #[test]
    fn a_deux_la_river_est_exacte() {
        use crate::postflop::*;
        let p = cartes("Jh 8h 6c 2s Qh");
        let r = [large(0), large(1)];
        let d = Demande { plateau: &p, ranges: [&r[0], &r[1]], pot: 1000, effectif: 2000, gains: None, ligne: &[], finesse: Finesse::Minimale, agresseur_oop: true, souvenir: None };
        let (mut j, _) = construit(&d).unwrap();
        resout(&mut j, 0.003, 300, 1 << 30, std::time::Duration::from_secs(30), &|| false, |_| {}).unwrap();
        j.back_to_root();
        j.cache_normalized_weights();
        let gain = |i: usize, t: &[f64], _: &[usize]| t[i] - 20.0;
        let partie = Partie { plateau: &p, joueurs: r.iter().map(|r| Joueur { tapis: 20.0, range: r.clone() }).collect(), pot: 10.0, ligne: vec![], utilite: &gain };
        let mut s = Solveur::new(&partie);
        s.itere(300);
        let v = s.vue(0, 1).unwrap();
        let (ev, w) = (j.expected_values(0), j.normalized_weights(0));
        let (mut a, mut b, mut t) = (0.0, 0.0, 0.0);
        for (k, m) in j.private_cards(0).iter().enumerate() {
            let x = v.mains.iter().position(|y| y == m).unwrap();
            let n = v.mains.len();
            a += w[k] * ev[k] / 100.0;
            b += w[k] * (0..v.coups.len()).map(|c| v.strategie[c * n + x] * v.ev[c * n + x]).sum::<f32>();
            t += w[k];
        }
        assert!((a - b).abs() / t < 0.2, "{} {}", a / t, b / t);
    }

    /// Le brelan mise, le tirage raté se couche, et les pots annexes vont aux bons joueurs.
    #[test]
    fn a_trois_bon_sens_et_pots_annexes() {
        let p = cartes("Ks 8h 3d 5c 2h");
        let gain = |i: usize, t: &[f64], _: &[usize]| t[i];
        let partie = Partie {
            plateau: &p,
            joueurs: vec![
                Joueur { tapis: 5.0, range: range("KhKd") },
                Joueur { tapis: 20.0, range: range("AsKc 7c6c QsJs") },
                Joueur { tapis: 20.0, range: range("8c8d 9s9d QcJc") },
            ],
            pot: 6.0,
            ligne: vec![Jeu::Tapis(5.0), Jeu::Tapis(20.0)],
            utilite: &gain,
        };
        let mut s = Solveur::new(&partie);
        // on suppose que les deux premiers font toujours tapis, comme pour un coup joué hors théorie
        for rang in 0..2 {
            let (v, joue) = (s.vue(rang, 1).unwrap(), s.joue(rang).unwrap());
            let n = v.mains.len();
            s.impose(rang, (0..v.coups.len() * n).map(|k| (k / n == joue) as u8 as f32).collect());
        }
        s.itere(300);
        let v = s.vue(2, 1).unwrap();
        assert_eq!(v.joueur, 2);
        let n = v.mains.len();
        let k = v.mains.iter().position(|m| *m == (lire_carte("Jc").unwrap(), lire_carte("Qc").unwrap())).unwrap();
        assert!(v.strategie[k] > 0.99, "dame-valet se couche");
        // brelan de 8 : perd le pot principal, gagne le pot annexe (30) contre tout, moins son tapis
        let h = v.mains.iter().position(|m| m.0 / 4 == 6 && m.1 / 4 == 6).unwrap();
        assert!((v.ev[n + h] - 30.0).abs() < 1e-3, "{}", v.ev[n + h]);
        assert!((v.ev[h] - 20.0).abs() < 1e-3);
    }
}
