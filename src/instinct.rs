//! L'instinct du moteur : ce que vaut chaque main une fois les enchères du flop terminées, appris
//! sur les coups déjà résolus. Il évite de dérouler la turn et la river, donc un flop se résout en
//! une fraction de seconde au lieu de plusieurs dizaines.

use crate::cartes::*;
use postflop_solver::{Action, Game, LeafEvaluator, PayoffTable, PostFlopGame};
use std::sync::Mutex;

/// Ce qu'on sait d'une main au moment d'estimer sa part du pot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Indices {
    /// Équité contre la range adverse à cet endroit
    pub e: f32,
    /// Variation de cette équité selon la turn : grande pour un tirage
    pub h: f32,
    /// Part de la range adverse battue tout de suite
    pub c: f32,
    pub position: f32,
    /// Profondeur restante : tapis / (tapis + pot)
    pub s: f32,
    /// 1 : dernier à avoir misé, -1 : il a payé, 0 : personne n'a misé
    pub agresseur: f32,
    /// Équité moyenne de sa propre range
    pub m: f32,
    pub couleur: f32,
    pub paire: f32,
    pub suite: f32,
}

/// Équités main contre main sur un flop, et indices qui ne changent pas pendant le calcul.
pub struct Table {
    /// Par joueur : une ligne par main, une colonne par main adverse
    eq: [Vec<f32>; 2],
    mains: [Vec<(Carte, Carte)>; 2],
    /// La même main chez l'adversaire, si elle existe
    jumelle: [Vec<Option<u16>>; 2],
    h: [Vec<f32>; 2],
    c: [Vec<f32>; 2],
    couleur: f32,
    paire: f32,
    suite: f32,
}

fn produit(m: &[f32], v: &[f32], r: &mut [f32]) {
    for (l, r) in m.chunks_exact(v.len()).zip(r) {
        let mut a = [0.0f32; 8];
        let (x, y) = (l.chunks_exact(8), v.chunks_exact(8));
        let reste: f32 = x.remainder().iter().zip(y.remainder()).map(|(a, b)| a * b).sum();
        for (x, y) in x.zip(y) {
            for k in 0..8 {
                a[k] += x[k] * y[k];
            }
        }
        *r = a.iter().sum::<f32>() + reste;
    }
}

fn transpose(m: &[f32], l: usize, c: usize) -> Vec<f32> {
    let mut t = vec![0.0; m.len()];
    for i in 0..l {
        for j in 0..c {
            t[j * l + i] = m[i * c + j];
        }
    }
    t
}

impl Table {
    pub fn new(jeu: &PostFlopGame) -> Self {
        let mains = [jeu.private_cards(0), jeu.private_cards(1)];
        let n = [mains[0].len(), mains[1].len()];
        let poids = [jeu.initial_weights(0), jeu.initial_weights(1)];
        let mut compat = vec![0.0f32; n[0] * n[1]];
        for (i, a) in mains[0].iter().enumerate() {
            for (j, b) in mains[1].iter().enumerate() {
                compat[i * n[1] + j] = (a.0 != b.0 && a.0 != b.1 && a.1 != b.0 && a.1 != b.1) as u8 as f32;
            }
        }
        let compat = [compat.clone(), transpose(&compat, n[0], n[1])];
        let masse = [0, 1].map(|p| {
            let mut r = vec![0.0; n[p]];
            produit(&compat[p], poids[1 - p], &mut r);
            r
        });
        // Chaque paire compatible voit 45 turns et 44 rivers ; une victoire compte 2
        let mut total = vec![0.0f32; n[0] * n[1]];
        let mut stat = [0, 1].map(|p| vec![(0.0f32, 0.0f32, 0.0f32); n[p]]);
        let mut ligne = vec![0.0f32; n[1]];
        jeu.runout_wins(|turn, v| {
            let libre = |c: &(Carte, Carte)| (c.0 != turn && c.1 != turn) as u8 as f32;
            let vus = [0, 1].map(|p| mains[p].iter().map(libre).collect::<Vec<f32>>());
            let mut colonne = vec![0.0f32; n[1]];
            for i in 0..n[0] {
                if vus[0][i] == 0.0 {
                    continue;
                }
                let mut s = 0.0;
                for (((t, l), &x), &w) in total[i * n[1]..].iter_mut().zip(&mut ligne).zip(&v[i * n[1]..(i + 1) * n[1]]).zip(poids[1]) {
                    *l = x as f32 / 88.0;
                    *t += *l / 45.0;
                    s += *l * w;
                }
                for (c, l) in colonne.iter_mut().zip(&ligne) {
                    *c += (1.0 - l) * poids[0][i];
                }
                let x = &mut stat[0][i];
                let q = s / masse[0][i].max(1e-9);
                *x = (x.0 + 1.0, x.1 + q, x.2 + q * q);
            }
            for j in 0..n[1] {
                if vus[1][j] > 0.0 {
                    // les mains incompatibles comptaient pour 1 : même biais à chaque turn, sans effet sur la variation
                    let x = &mut stat[1][j];
                    let q = colonne[j] / masse[1][j].max(1e-9);
                    *x = (x.0 + 1.0, x.1 + q, x.2 + q * q);
                }
            }
        });
        let h = stat.map(|v| v.into_iter().map(|(n, a, b)| (b / n.max(1.0) - (a / n.max(1.0)).powi(2)).max(0.0).sqrt()).collect::<Vec<_>>());
        let mut inverse = transpose(&total, n[0], n[1]);
        for (x, c) in inverse.iter_mut().zip(&compat[1]) {
            *x = c - *x;
        }
        let flop = jeu.current_board();
        let force = |c: &(Carte, Carte)| evalue(&[c.0, c.1, flop[0], flop[1], flop[2]]);
        let forces = [0, 1].map(|p| mains[p].iter().map(force).collect::<Vec<u32>>());
        let c = [0, 1].map(|p| {
            (0..n[p])
                .map(|i| {
                    let bat = |j: usize| if forces[p][i] > forces[1 - p][j] { 1.0 } else if forces[p][i] == forces[1 - p][j] { 0.5 } else { 0.0 };
                    (0..n[1 - p]).map(|j| compat[p][i * n[1 - p] + j] * poids[1 - p][j] * bat(j)).sum::<f32>() / masse[p][i].max(1e-9)
                })
                .collect()
        });
        let mut r: Vec<i32> = flop[..3].iter().map(|x| *x as i32 / 4).collect();
        r.sort();
        let couleurs = (0..4).map(|k| flop[..3].iter().filter(|x| *x % 4 == k).count()).max().unwrap();
        Table {
            eq: [total, inverse],
            jumelle: [0, 1].map(|p| mains[p].iter().map(|c| mains[1 - p].iter().position(|d| c == d).map(|k| k as u16)).collect()),
            mains: mains.map(|m| m.to_vec()),
            h,
            c,
            couleur: (couleurs - 1) as f32 / 2.0,
            paire: (r[0] == r[1] || r[1] == r[2]) as u8 as f32,
            suite: [r[1] - r[0], r[2] - r[1]].iter().filter(|x| (1..=2).contains(*x)).count() as f32 / 2.0,
        }
    }

    /// (masse adverse compatible, équité) de chaque main
    fn equites(&self, p: usize, adverse: &[f32], masse: &mut [f32], e: &mut [f32]) {
        let (mut total, mut par_carte) = (0.0f64, [0.0f64; 52]);
        for (&(a, b), &w) in self.mains[1 - p].iter().zip(adverse) {
            total += w as f64;
            par_carte[a as usize] += w as f64;
            par_carte[b as usize] += w as f64;
        }
        for ((m, &(a, b)), j) in masse.iter_mut().zip(&self.mains[p]).zip(&self.jumelle[p]) {
            *m = (total - par_carte[a as usize] - par_carte[b as usize] + j.map_or(0.0, |j| adverse[j as usize] as f64)).max(0.0) as f32;
        }
        produit(&self.eq[p], adverse, e);
        for (e, m) in e.iter_mut().zip(masse) {
            *e = if *m > 1e-7 { (*e / *m).clamp(0.0, 1.0) } else { 0.5 };
        }
    }

    fn indices(&self, p: usize, i: usize, e: f32, m: f32, s: f32, agresseur: f32) -> Indices {
        Indices { e, h: self.h[p][i], c: self.c[p][i], position: p as f32, s, agresseur, m, couleur: self.couleur, paire: self.paire, suite: self.suite }
    }
}

/// Profondeur restante et rôle à la fin des enchères du flop
fn fin_du_flop(pot: i32, effectif: i32, mise: i32, dernier: usize, p: usize) -> (f32, f32) {
    let (reste, pot) = ((effectif - mise) as f32, (pot + 2 * mise) as f32);
    (reste / (reste + pot), if mise == 0 { 0.0 } else if dernier == p { -1.0 } else { 1.0 })
}

pub struct Exemple {
    pub x: Indices,
    /// Part du pot réellement obtenue
    pub y: f32,
    pub poids: f32,
}

/// Relève, dans un flop résolu en entier, ce que chaque main vaut à la fin des enchères.
pub fn releve(jeu: &mut PostFlopGame, gains: &Option<PayoffTable>) -> Vec<Exemple> {
    let table = Table::new(jeu);
    let (pot, effectif) = (jeu.tree_config().starting_pot, jeu.tree_config().effective_stack);
    let mut v = vec![];
    let mut pile: Vec<Vec<usize>> = vec![vec![]];
    while let Some(chemin) = pile.pop() {
        jeu.apply_history(&chemin);
        if jeu.is_chance_node() {
            let mise = jeu.total_bet_amount()[0];
            if mise >= effectif {
                continue;
            }
            jeu.cache_normalized_weights();
            let mut avant = chemin.clone();
            avant.pop();
            jeu.apply_history(&avant);
            let dernier = jeu.current_player();
            jeu.apply_history(&chemin);
            jeu.cache_normalized_weights();
            let total: f32 = jeu.normalized_weights(0).iter().sum();
            for p in 0..2 {
                let w = jeu.normalized_weights(p).to_vec();
                let ev = jeu.expected_values_detail(p);
                let (mut masse, mut e) = (vec![0.0; w.len()], vec![0.0; w.len()]);
                table.equites(p, jeu.weights(1 - p), &mut masse, &mut e);
                let m = w.iter().zip(&e).map(|(a, b)| a * b).sum::<f32>() / total.max(1e-12);
                let (s, a) = fin_du_flop(pot, effectif, mise, dernier, p);
                let (perd, gagne) = match gains {
                    Some(g) => {
                        let [w, _, l] = g.payoffs(p, mise, effectif);
                        (l as f32, w as f32)
                    }
                    None => (0.0, (pot + 2 * mise) as f32),
                };
                for i in 0..w.len() {
                    if w[i] > 1e-5 * total {
                        v.push(Exemple { x: table.indices(p, i, e[i], m, s, a), y: (ev[i] - perd) / (gagne - perd), poids: w[i] / total });
                    }
                }
            }
        } else if !jeu.is_terminal_node() {
            for k in 0..jeu.available_actions().len() {
                if jeu.available_actions()[k] != Action::Fold {
                    let mut c = chemin.clone();
                    c.push(k);
                    pile.push(c);
                }
            }
        }
    }
    jeu.back_to_root();
    v
}

/// Taille de la description d'une main pour le modèle.
pub const K: usize = 91;

/// Décrit une main : l'équité découpée en zones, croisée avec la position, la profondeur et
/// l'initiative, plus ce qui distingue un tirage d'une main déjà faite.
fn decrit(x: &Indices, f: &mut [f32; K]) {
    let z = 1.0 - 2.0 * x.position;
    let s = 4.0 * x.s - 2.0;
    let m = 8.0 * (x.m - 0.5);
    let ctx = [1.0, z, s, z * s, x.agresseur, x.agresseur * z, x.agresseur * s, m];
    f.fill(0.0);
    let t = (x.e.clamp(0.0, 1.0) * 8.0).min(7.9999);
    let (k, r) = (t as usize, t.fract());
    for (n, c) in ctx.iter().enumerate() {
        f[n * 9 + k] = (1.0 - r) * c;
        f[n * 9 + k + 1] = r * c;
    }
    let (h, c, e) = (8.0 * x.h, 4.0 * (x.c - x.e), 4.0 * (x.e - 0.5));
    f[72..].copy_from_slice(&[
        h, h * x.s, h * z, h * x.agresseur, c, c * x.s, c * x.agresseur, h * x.couleur, h * x.e, c * x.couleur,
        x.couleur * e, x.paire * e, x.suite * e, x.couleur * z, x.paire * z, x.suite * z, x.s * x.s * e * 4.0, m * x.s, m * m,
    ]);
}

/// Tout ce qui a été appris, sous une forme qui s'additionne : on peut ajouter un flop, ou réunir ce
/// qu'ont appris deux appareils (moindres carrés, équations normales).
#[derive(Clone, Debug)]
pub struct Savoir {
    /// Nombre de flops étudiés
    pub flops: f32,
    /// Somme des erreurs d'estimation constatées avant d'apprendre chaque flop (part du pot)
    pub erreurs: f32,
    a: Vec<f32>,
    b: Vec<f32>,
}

impl Default for Savoir {
    fn default() -> Self {
        Savoir { flops: 0.0, erreurs: 0.0, a: vec![0.0; K * (K + 1) / 2], b: vec![0.0; K] }
    }
}

impl Savoir {
    /// Leçon tirée d'un flop. `avant` : le modèle qu'on avait, pour mesurer son erreur.
    pub fn lecon(v: &[Exemple], avant: &Poids) -> Self {
        let mut s = Savoir { flops: 1.0, ..Default::default() };
        let total: f32 = v.iter().map(|x| x.poids).sum::<f32>().max(1e-12);
        let mut f = [0.0; K];
        let mut e = 0.0;
        for x in v {
            decrit(&x.x, &mut f);
            let (w, y) = (x.poids / total, x.y - x.x.e);
            e += w * (avant.corrige(&x.x) - y).powi(2);
            let mut k = 0;
            for i in 0..K {
                let wi = w * f[i];
                if wi != 0.0 {
                    for (a, g) in s.a[k..k + i + 1].iter_mut().zip(&f) {
                        *a += wi * g;
                    }
                    s.b[i] += wi * y;
                }
                k += i + 1;
            }
        }
        s.erreurs = e.sqrt();
        s
    }

    pub fn ajoute(&mut self, o: &Savoir) {
        self.flops += o.flops;
        self.erreurs += o.erreurs;
        self.a.iter_mut().zip(&o.a).for_each(|(x, y)| *x += y);
        self.b.iter_mut().zip(&o.b).for_each(|(x, y)| *x += y);
    }

    /// Résout les moindres carrés, avec un rappel vers zéro pour ce qui a été peu vu.
    pub fn poids(&self) -> Poids {
        let tri = |i: usize, j: usize| i * (i + 1) / 2 + j;
        let trace: f64 = (0..K).map(|i| self.a[tri(i, i)] as f64).sum::<f64>() / K as f64;
        let rappel = (3e-3 * trace).max(1e-9);
        // Cholesky
        let mut l = vec![0.0f64; self.a.len()];
        for i in 0..K {
            for j in 0..=i {
                let mut x = self.a[tri(i, j)] as f64 + if i == j { rappel } else { 0.0 };
                for k in 0..j {
                    x -= l[tri(i, k)] * l[tri(j, k)];
                }
                l[tri(i, j)] = if i == j { x.max(1e-12).sqrt() } else { x / l[tri(j, j)] };
            }
        }
        let mut y = vec![0.0f64; K];
        for i in 0..K {
            y[i] = (self.b[i] as f64 - (0..i).map(|k| l[tri(i, k)] * y[k]).sum::<f64>()) / l[tri(i, i)];
        }
        for i in (0..K).rev() {
            y[i] = (y[i] - (i + 1..K).map(|k| l[tri(k, i)] * y[k]).sum::<f64>()) / l[tri(i, i)];
        }
        Poids(y.into_iter().map(|x| x as f32).collect())
    }

    pub fn octets(&self) -> Vec<u8> {
        [self.flops, self.erreurs].iter().chain(&self.a).chain(&self.b).flat_map(|x| x.to_le_bytes()).collect()
    }
    pub fn lit(o: &[u8]) -> Option<Self> {
        let v: Vec<f32> = o.chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect();
        let n = K * (K + 1) / 2;
        (v.len() == 2 + n + K && v.iter().all(|x| x.is_finite())).then(|| Savoir { flops: v[0], erreurs: v[1], a: v[2..2 + n].to_vec(), b: v[2 + n..].to_vec() })
    }
}

/// Appris avant livraison, sur des flops tirés au hasard (`atelier ecole` puis `atelier apprend`).
pub fn base() -> Savoir {
    Savoir::lit(include_bytes!("../data/instinct.bin")).expect("data/instinct.bin")
}

/// Le modèle prêt à l'emploi : une correction de l'équité brute.
#[derive(Clone, Debug)]
pub struct Poids(Vec<f32>);

impl Poids {
    pub fn corrige(&self, x: &Indices) -> f32 {
        let mut f = [0.0; K];
        decrit(x, &mut f);
        f.iter().zip(&self.0).map(|(a, b)| a * b).sum()
    }
}

pub struct Feuilles {
    table: Table,
    modele: Poids,
    pot: i32,
    effectif: i32,
    /// Dernière range vue de chaque joueur à chaque feuille
    ranges: Mutex<std::collections::HashMap<(usize, usize), Vec<f32>>>,
    depart: [Vec<f32>; 2],
}

impl Feuilles {
    pub fn new(jeu: &PostFlopGame, modele: Poids) -> Self {
        Self {
            table: Table::new(jeu),
            modele,
            pot: jeu.tree_config().starting_pot,
            effectif: jeu.tree_config().effective_stack,
            ranges: Default::default(),
            depart: [jeu.initial_weights(0).to_vec(), jeu.initial_weights(1).to_vec()],
        }
    }
}

impl LeafEvaluator for Feuilles {
    fn shares(&self, feuille: usize, mise: i32, dernier: usize, p: usize, adverse: &[f32], masse: &mut [f32], part: &mut [f32]) {
        self.table.equites(p, adverse, masse, part);
        if mise >= self.effectif {
            return;
        }
        let m = {
            let mut r = self.ranges.lock().unwrap();
            r.insert((feuille, 1 - p), adverse.to_vec());
            let mien = r.get(&(feuille, p)).unwrap_or(&self.depart[p]);
            let (mut a, mut b) = (0.0f32, 1e-12f32);
            for i in 0..mien.len() {
                a += mien[i] * masse[i] * part[i];
                b += mien[i] * masse[i];
            }
            a / b
        };
        let (s, a) = fin_du_flop(self.pot, self.effectif, mise, dernier, p);
        for i in 0..part.len() {
            part[i] += self.modele.corrige(&self.table.indices(p, i, part[i], m, s, a));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hasard(g: &mut u64) -> f32 {
        *g ^= *g << 13;
        *g ^= *g >> 7;
        *g ^= *g << 17;
        (*g >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Le savoir s'additionne, se relit, et retrouve une loi simple.
    #[test]
    fn apprend_et_se_reunit() {
        let mut g = 42;
        let rien = Savoir::default().poids();
        let flop = |g: &mut u64| -> Vec<Exemple> {
            (0..400)
                .map(|_| {
                    let x = Indices { e: hasard(g), h: 0.2 * hasard(g), c: hasard(g), position: (hasard(g) > 0.5) as u8 as f32, s: hasard(g), agresseur: 0.0, m: 0.5, ..Default::default() };
                    let y = x.e + 0.3 * (x.e - 0.5) + 0.5 * x.h - 0.05 * (1.0 - x.position);
                    Exemple { x, y, poids: 1.0 }
                })
                .collect()
        };
        let (mut a, mut b) = (Savoir::default(), Savoir::default());
        for _ in 0..30 {
            a.ajoute(&Savoir::lecon(&flop(&mut g), &rien));
            b.ajoute(&Savoir::lecon(&flop(&mut g), &rien));
        }
        a.ajoute(&Savoir::lit(&b.octets()).unwrap());
        assert_eq!(a.flops, 60.0);
        let neuf = Savoir::lecon(&flop(&mut g), &a.poids());
        assert!(neuf.erreurs < 0.02 && a.erreurs / 60.0 > 0.08, "{} {}", neuf.erreurs, a.erreurs / 60.0);
        assert!(Savoir::lit(&[0; 12]).is_none());
    }
}
