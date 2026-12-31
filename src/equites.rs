//! Équités tête-à-tête exactes entre les 169 classes (énumération complète des tableaux),
//! calculées une fois par `atelier equites` et embarquées dans le binaire.

use crate::cartes::*;
use rayon::prelude::*;
use std::sync::OnceLock;

static BRUT: &[u8] = include_bytes!("../data/equites.bin");

pub struct Tables {
    /// `poids[i*169+j]` : proportion des combos de j compatibles avec un combo de i, pondérée
    /// pour que la somme sur j (range complète) fasse 1.
    pub poids: Vec<f32>,
    /// poids * équité de i contre j
    pub poids_eq: Vec<f32>,
    pub eq: Vec<f32>,
}

pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let n = NB_CLASSES;
        let compat = compatibles();
        let mut t = Tables { poids: vec![0.0; n * n], poids_eq: vec![0.0; n * n], eq: vec![0.5; n * n] };
        for i in 0..n {
            for j in 0..n {
                let k = i * n + j;
                let e = if BRUT.len() == n * n * 2 {
                    u16::from_le_bytes([BRUT[2 * k], BRUT[2 * k + 1]]) as f32 / 65535.0
                } else {
                    0.5
                };
                let p = compat[k] as f32 / (combos_classe(i) as f32 * 1225.0);
                t.eq[k] = e;
                t.poids[k] = p;
                t.poids_eq[k] = p * e;
            }
        }
        t
    })
}

/// Nombre de paires de combos sans carte commune, pour chaque couple de classes.
fn compatibles() -> Vec<u32> {
    let combos = tous_combos();
    let mut v = vec![0u32; NB_CLASSES * NB_CLASSES];
    for &(a, b, i) in &combos {
        for &(c, d, j) in &combos {
            if a != c && a != d && b != c && b != d {
                v[i * NB_CLASSES + j] += 1;
            }
        }
    }
    v
}

/// Énumère les 134 459 tableaux distincts à permutation de couleurs près.
pub fn calcule_equites() -> Vec<u8> {
    let mut plateaux: std::collections::HashMap<[u8; 5], u32> = Default::default();
    let perms: Vec<[u8; 4]> = {
        let mut p = vec![];
        for a in 0..4u8 {
            for b in 0..4u8 {
                for c in 0..4u8 {
                    for d in 0..4u8 {
                        if (1 << a | 1 << b | 1 << c | 1 << d) == 15 {
                            p.push([a, b, c, d]);
                        }
                    }
                }
            }
        }
        p
    };
    for a in 0..52u8 {
        for b in a + 1..52 {
            for c in b + 1..52 {
                for d in c + 1..52 {
                    for e in d + 1..52 {
                        let mut mini = [255u8; 5];
                        for p in &perms {
                            let mut x = [a, b, c, d, e].map(|k| (k & !3) | p[(k & 3) as usize]);
                            x.sort_unstable();
                            if x < mini {
                                mini = x;
                            }
                        }
                        *plateaux.entry(mini).or_default() += 1;
                    }
                }
            }
        }
    }
    let liste: Vec<_> = plateaux.into_iter().collect();
    eprintln!("{} tableaux canoniques", liste.len());
    let n = NB_CLASSES;
    let combos = tous_combos();
    // Le poids d'un tableau canonique s'applique aux classes (invariantes par couleur), donc exact.
    let (gagne, total) = liste
        .par_chunks(256)
        .map(|lot| {
            let mut g = vec![0u64; n * n]; // 2 par victoire, 1 par égalité
            let mut t = vec![0u64; n * n];
            for (b, poids) in lot {
                let masque: u64 = b.iter().map(|&c| 1u64 << c).sum();
                let mains: Vec<(u32, u8, u8, usize)> = combos
                    .iter()
                    .filter(|&&(x, y, _)| masque & (1 << x | 1 << y) == 0)
                    .map(|&(x, y, k)| (evalue(&[b[0], b[1], b[2], b[3], b[4], x, y]), x, y, k))
                    .collect();
                for (i, &(f, x, y, k)) in mains.iter().enumerate() {
                    for &(f2, x2, y2, k2) in &mains[i + 1..] {
                        if x == x2 || x == y2 || y == x2 || y == y2 {
                            continue;
                        }
                        let r = if f > f2 { 2 } else if f == f2 { 1 } else { 0 };
                        g[k * n + k2] += r * *poids as u64;
                        g[k2 * n + k] += (2 - r) * *poids as u64;
                        t[k * n + k2] += 2 * *poids as u64;
                        t[k2 * n + k] += 2 * *poids as u64;
                    }
                }
            }
            (g, t)
        })
        .reduce(
            || (vec![0u64; n * n], vec![0u64; n * n]),
            |mut a, b| {
                for i in 0..n * n {
                    a.0[i] += b.0[i];
                    a.1[i] += b.1[i];
                }
                a
            },
        );
    let mut sortie = Vec::with_capacity(n * n * 2);
    for i in 0..n * n {
        let e = gagne[i] as f64 / total[i] as f64;
        sortie.extend_from_slice(&((e * 65535.0).round() as u16).to_le_bytes());
    }
    sortie
}

/// Équité d'une main à plusieurs, à partir de ses équités face à chaque adversaire pris seul.
/// Formule des cotes : exacte pour des mains équivalentes, à ~2-3 points près sinon (cf. tests).
#[inline]
pub fn eq_multi(duels: &[f32]) -> f32 {
    if duels.len() == 1 {
        return duels[0];
    }
    let s: f32 = duels.iter().map(|&a| (1.0 - a) / a.max(1e-4)).sum();
    1.0 / (1.0 + s)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(s: &str) -> usize {
        (0..169).find(|&i| nom_classe(i) == s).unwrap()
    }
    #[test]
    fn equites_connues() {
        let t = tables();
        let e = |a: &str, b: &str| t.eq[k(a) * 169 + k(b)];
        // Valeurs de référence publiques, moyennées sur les couleurs
        for (a, b, attendu) in [("AA", "KK", 0.8195), ("AKs", "QQ", 0.4615), ("AKo", "22", 0.4735), ("JTs", "AA", 0.2150), ("72o", "AA", 0.1180)] {
            assert!((e(a, b) - attendu).abs() < 0.012, "{a} vs {b} = {}", e(a, b));
            assert!((e(a, b) + e(b, a) - 1.0).abs() < 1e-3);
        }
        // Somme des poids = 1 : aucune combinaison perdue
        for i in 0..169 {
            let s: f32 = t.poids[i * 169..(i + 1) * 169].iter().sum();
            assert!((s - 1.0).abs() < 1e-4);
        }
    }
}
