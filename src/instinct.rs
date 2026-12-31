//! L'instinct du moteur : ce que vaut chaque main une fois les enchères du flop terminées, appris
//! sur les coups déjà résolus. Il évite de dérouler la turn et la river, donc un flop se résout en
//! une fraction de seconde au lieu de plusieurs dizaines.

use crate::cartes::*;
use crate::memoire::{Fiche, Souvenir, Vu};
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
    /// Place de la main dans sa propre range, de 0 (la pire) à 1
    pub rang: f32,
    /// Forme de sa range, puis de celle d'en face
    pub forme: [Forme; 2],
}

/// Une range polarisée (très fortes et très faibles) a un grand étalement ; une range de mains
/// moyennes, un petit.
#[derive(Clone, Copy, Debug)]
pub struct Forme {
    /// Écart type de l'équité
    pub etale: f32,
    /// Part des mains à plus de 80 % d'équité
    pub forte: f32,
}

impl Default for Forme {
    fn default() -> Self {
        Forme { etale: 0.2, forte: 0.15 }
    }
}

/// Équité moyenne, forme de la range et place de chaque main. `poids` : présence de chaque main.
fn mesure(poids: &[f32], e: &[f32], rang: &mut Vec<f32>) -> (f32, Forme) {
    const N: usize = 256;
    let case = |e: f32| (e.clamp(0.0, 1.0) * (N - 1) as f32) as usize;
    let mut par = [0.0f32; N];
    let (mut t, mut a, mut b, mut f) = (1e-12f32, 0.0f32, 0.0f32, 0.0f32);
    for (&w, &e) in poids.iter().zip(e) {
        t += w;
        a += w * e;
        b += w * e * e;
        f += if e > 0.8 { w } else { 0.0 };
        par[case(e)] += w;
    }
    let mut avant = 0.0;
    for x in &mut par {
        let w = *x;
        *x = (avant + 0.5 * w) / t;
        avant += w;
    }
    rang.clear();
    rang.extend(e.iter().map(|&e| par[case(e)]));
    let m = a / t;
    (m, Forme { etale: (b / t - m * m).max(0.0).sqrt(), forte: f / t })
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
        Indices { e, h: self.h[p][i], c: self.c[p][i], position: p as f32, s, agresseur, m, couleur: self.couleur, paire: self.paire, suite: self.suite, ..Default::default() }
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
    pub cartes: (Carte, Carte),
    /// Fin d'enchères : 0 tout le monde a checké, 1 le joueur hors position a payé, 2 l'autre ; puis la mise
    pub fin: (u8, i32),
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
            let vues = [0, 1].map(|p| {
                let w = jeu.normalized_weights(p).to_vec();
                let (mut masse, mut e, mut rang) = (vec![0.0; w.len()], vec![0.0; w.len()], vec![]);
                table.equites(p, jeu.weights(1 - p), &mut masse, &mut e);
                let (m, forme) = mesure(&w, &e, &mut rang);
                (w, e, rang, m, forme)
            });
            for p in 0..2 {
                let (w, e, rang, m, forme) = &vues[p];
                let ev = jeu.expected_values_detail(p);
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
                        v.push(Exemple { x: Indices { rang: rang[i], forme: [*forme, vues[1 - p].4], ..table.indices(p, i, e[i], *m, s, a) }, y: (ev[i] - perd) / (gagne - perd), poids: w[i] / total, cartes: jeu.private_cards(p)[i], fin: (if mise == 0 { 0 } else { 1 + dernier as u8 }, mise) });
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

/// La fiche d'un flop résolu : ses écarts au modèle livré.
pub fn fiche(flop: &[Carte], v: &[Exemple], modele: &Poids) -> Fiche {
    let vus: Vec<Vu> = v
        .iter()
        .map(|e| Vu { qui: e.fin.0, mise: e.fin.1, joueur: e.x.position as u8, s: e.x.s, cartes: e.cartes, equite: e.x.e, ecart: e.y - e.x.e - modele.corrige(&e.x), poids: e.poids })
        .collect();
    Fiche::new(flop, &vus)
}

/// Taille de la description d'une main pour le modèle.
pub const K: usize = 261;

/// Décrit une main : l'équité découpée en zones, croisée avec la position, la profondeur,
/// l'initiative et la forme des ranges, plus ce qui distingue un tirage d'une main déjà faite.
fn decrit(x: &Indices, f: &mut [f32; K]) {
    let z = 1.0 - 2.0 * x.position;
    let s = 4.0 * x.s - 2.0;
    let m = 8.0 * (x.m - 0.5);
    let a = x.agresseur;
    f.fill(0.0);
    // position entre deux repères : (premier repère, part du second)
    let zone = |v: f32, n: usize| {
        let t = (v.clamp(0.0, 1.0) * n as f32).min(n as f32 - 1e-3);
        (t as usize, t.fract())
    };
    let ctx = [1.0, z, s, z * s, a, a * z, a * s, m, x.couleur, x.paire, x.suite, s * s / 4.0, m * z, m * s, m * a];
    let (k, r) = zone(x.e, 8);
    for (n, c) in ctx.iter().enumerate() {
        f[n * 9 + k] = (1.0 - r) * c;
        f[n * 9 + k + 1] = r * c;
    }
    // part battue tout de suite, puis rang : huit repères, le premier (zéro) ne sert pas
    let mut huit = |debut: usize, v: f32, ctx: &[f32]| {
        let (k, r) = zone(v, 8);
        for (n, c) in ctx.iter().enumerate() {
            if k > 0 {
                f[debut + n * 8 + k - 1] = (1.0 - r) * c;
            }
            f[debut + n * 8 + k] = r * c;
        }
    };
    huit(135, x.c, &[1.0, s, z]);
    huit(189, x.rang, &[1.0, s, z, a]);
    let (h, c, e) = (8.0 * x.h, 4.0 * (x.c - x.e), 4.0 * (x.e - 0.5));
    f[159..189].copy_from_slice(&[
        h, h * x.s, h * z, h * a, c, c * x.s, c * a, h * x.couleur, h * x.e, c * x.couleur,
        x.couleur * e, x.paire * e, x.suite * e, x.couleur * z, x.paire * z, x.suite * z, x.s * x.s * e * 4.0, m * x.s, m * m,
        h * h / 2.0, h * h * x.e, h * z * x.s, h * a * x.s, c * c, c * z, c * x.e, c * x.e * x.s, h * m, c * m, h * c,
    ]);
    let [mien, sien] = x.forme;
    let (so, sa, fo, fa) = (8.0 * (mien.etale - 0.2), 8.0 * (sien.etale - 0.2), 4.0 * (mien.forte - 0.15), 4.0 * (sien.forte - 0.15));
    let (k, r) = zone(x.e, 4);
    for (n, c) in [so, sa, fo, fa, so * s, sa * s, fa * z, fo * z].iter().enumerate() {
        f[221 + n * 5 + k] = (1.0 - r) * c;
        f[221 + n * 5 + k + 1] = r * c;
    }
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
        let rappel = (1e-3 * trace).max(1e-9);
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
    /// Fiche de ce flop, s'il a déjà été résolu
    souvenir: Option<Souvenir>,
    pot: i32,
    effectif: i32,
    /// À chaque feuille, range moyenne de chaque joueur (0, 1), puis sa part et sa forme (2, 3)
    /// et le nombre de tours vus (4, 5)
    ranges: Mutex<std::collections::HashMap<(usize, usize), Vec<f32>>>,
    depart: [Vec<f32>; 2],
}

impl Feuilles {
    pub fn new(jeu: &PostFlopGame, modele: Poids, souvenir: Option<Souvenir>) -> Self {
        Self {
            table: Table::new(jeu),
            modele,
            souvenir,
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
        let (mien, sien, autre) = {
            let mut r = self.ranges.lock().unwrap();
            // Range moyenne au fil du calcul, les derniers tours comptant le plus : celle d'un seul
            // tour peut être vide si ce coup est abandonné un instant, et l'estimation ne vaudrait rien.
            let n = r.entry((feuille, 5 - p)).or_insert_with(|| vec![0.0]);
            n[0] += 1.0;
            let poids = 2.0 / (n[0] + 1.0);
            let moyenne = r.entry((feuille, 1 - p)).or_insert_with(|| self.depart[1 - p].clone());
            moyenne.iter_mut().zip(adverse).for_each(|(m, x)| *m += poids * (x - *m));
            let mien: Vec<f32> = r.get(&(feuille, p)).unwrap_or(&self.depart[p]).iter().zip(&self.depart[p]).zip(&*masse).map(|((a, d), b)| (a + 0.005 * d) * b).collect();
            let v = r.get(&(feuille, 3 - p));
            (mien, v.map_or(Forme::default(), |v| Forme { etale: v[1], forte: v[2] }), v.map(|v| v[0]))
        };
        let mut rang = vec![];
        let (m, forme) = mesure(&mien, part, &mut rang);
        let (s, a) = fin_du_flop(self.pot, self.effectif, mise, dernier, p);
        let equite = self.souvenir.as_ref().map(|_| part.to_vec());
        for i in 0..part.len() {
            let x = Indices { rang: rang[i], forme: [forme, sien], ..self.table.indices(p, i, part[i], m, s, a) };
            part[i] += self.modele.corrige(&x);
        }
        if let (Some(v), Some(e)) = (&self.souvenir, equite) {
            v.corrige(if mise == 0 { 0 } else { 1 + dernier as u8 }, s, p, &self.table.mains[p], &e, part);
        }
        // Les deux joueurs se partagent un seul pot : ce qui est estimé en trop (ou en moins) au
        // total est réparti. Sinon le solver court après les fins de coup surestimées pour les deux.
        let x = mien.iter().zip(&*part).map(|(a, b)| a * b).sum::<f32>() / mien.iter().sum::<f32>().max(1e-12);
        self.ranges.lock().unwrap().insert((feuille, 2 + p), vec![x, forme.etale, forme.forte]);
        let trop = autre.map_or(0.0, |y| (x + y - 1.0) / 2.0);
        part.iter_mut().for_each(|v| *v -= trop);
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base 64 (le savoir pèse 138 Ko : il doit tenir dans un document en ligne)
pub fn code64(o: &[u8]) -> String {
    let mut s = String::with_capacity(o.len() * 4 / 3 + 4);
    for c in o.chunks(3) {
        let x = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= c.len() { B64[(x >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    s
}
pub fn octets(s: &str) -> Option<Vec<u8>> {
    let (mut v, mut x, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes().take_while(|c| *c != b'=') {
        let k = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        x = x << 6 | k as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            v.push((x >> n) as u8);
            x &= (1 << n) - 1;
        }
    }
    Some(v)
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
                    Exemple { x, y, poids: 1.0, cartes: (0, 1), fin: (0, 0) }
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

    #[test]
    fn base64_aller_retour() {
        for n in 0..9u8 {
            let v: Vec<u8> = (0..n).map(|k| k.wrapping_mul(97) ^ 0xf3).collect();
            assert_eq!(super::octets(&super::code64(&v)), Some(v));
        }
        assert_eq!(super::code64(b"Labo"), "TGFibw==");
    }
}
