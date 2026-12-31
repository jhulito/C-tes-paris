//! Mémoire des flops déjà résolus : ce que chaque main y vaut à la fin des enchères du flop.
//!
//! Une fiche garde l'écart entre la vraie valeur et l'estimation du modèle général. Quand le même
//! flop revient (aux couleurs près), l'écart corrige l'estimation, main par main, même si les
//! tapis ou les tailles de mise ne sont pas exactement les mêmes.

use crate::cartes::Carte;

pub const COMBOS: usize = 1326;
const RIEN: i8 = i8::MIN;
const PAS: f32 = 0.02;
const ZONES: usize = 8;

pub fn combo(a: Carte, b: Carte) -> usize {
    let (a, b) = if a < b { (a as usize, b as usize) } else { (b as usize, a as usize) };
    b * (b - 1) / 2 + a
}

/// Flop et couleurs ramenés à une forme unique : 1 755 flops au lieu de 22 100.
pub fn canonique(flop: &[Carte]) -> ([Carte; 3], [u8; 4]) {
    let mut mieux: Option<([Carte; 3], [u8; 4])> = None;
    for k in 0..24usize {
        let mut libres = vec![0u8, 1, 2, 3];
        let p = [libres.remove(k / 6), libres.remove(k % 6 / 2), libres.remove(k % 2), libres[0]];
        let mut f = [0, 1, 2].map(|i| flop[i] / 4 * 4 + p[(flop[i] % 4) as usize]);
        f.sort_unstable_by(|a, b| b.cmp(a));
        if mieux.is_none_or(|m| f < m.0) {
            mieux = Some((f, p));
        }
    }
    mieux.unwrap()
}
pub fn tourne(c: Carte, p: &[u8; 4]) -> Carte {
    c / 4 * 4 + p[(c % 4) as usize]
}

/// Une fin d'enchères du flop. `qui` : 0 tout le monde a checké, 1 le joueur hors position a payé, 2 l'autre.
#[derive(Clone, Debug)]
pub struct Noeud {
    pub qui: u8,
    /// Tapis restant / (tapis restant + pot)
    pub s: f32,
    pub zones: [[i8; ZONES]; 2],
    pub ecarts: [Vec<i8>; 2],
}

#[derive(Clone, Debug)]
pub struct Fiche {
    pub flop: [Carte; 3],
    pub noeuds: Vec<Noeud>,
}

fn serre(x: f32) -> i8 {
    (x / PAS).round().clamp(-127.0, 127.0) as i8
}
fn zone(e: f32) -> usize {
    ((e * ZONES as f32) as usize).min(ZONES - 1)
}

/// Ce qu'une main a vraiment valu à la fin des enchères d'un flop résolu.
pub struct Vu {
    pub qui: u8,
    pub joueur: u8,
    pub mise: i32,
    pub s: f32,
    pub cartes: (Carte, Carte),
    pub equite: f32,
    pub ecart: f32,
    pub poids: f32,
}

impl Fiche {
    pub fn new(flop: &[Carte], vus: &[Vu]) -> Self {
        let (f, p) = canonique(flop);
        // plusieurs lignes peuvent finir pareil (mise payée d'emblée ou après un check) : on moyenne
        let mut cles: Vec<(u8, i32)> = vus.iter().map(|v| (v.qui, v.mise)).collect();
        cles.sort_unstable();
        cles.dedup();
        let noeuds = cles
            .iter()
            .map(|&(qui, mise)| {
                let mut som = [vec![(0.0f32, 1e-12f32); COMBOS], vec![(0.0f32, 1e-12f32); COMBOS]];
                let mut z = [[(0.0f32, 1e-12f32); ZONES]; 2];
                let mut s = 0.0;
                for v in vus.iter().filter(|v| (v.qui, v.mise) == (qui, mise)) {
                    s = v.s;
                    for x in [&mut som[v.joueur as usize][combo(tourne(v.cartes.0, &p), tourne(v.cartes.1, &p))], &mut z[v.joueur as usize][zone(v.equite)]] {
                        x.0 += v.poids * v.ecart;
                        x.1 += v.poids;
                    }
                }
                let ecarts = som.map(|l| l.iter().map(|x| if x.1 > 1e-11 { serre(x.0 / x.1) } else { RIEN }).collect());
                Noeud { qui, s, zones: z.map(|l| l.map(|x| serre(x.0 / x.1))), ecarts }
            })
            .collect();
        Fiche { flop: f, noeuds }
    }

    pub fn octets(&self) -> Vec<u8> {
        let mut o = self.flop.to_vec();
        o.push(self.noeuds.len() as u8);
        for n in &self.noeuds {
            o.push(n.qui);
            o.push((n.s * 255.0).round() as u8);
            for q in 0..2 {
                o.extend(n.zones[q].iter().map(|x| *x as u8));
                o.extend(n.ecarts[q].iter().map(|x| *x as u8));
            }
        }
        o
    }
    /// Lit une fiche et rend ce qui suit.
    pub fn lit(o: &[u8]) -> Option<(Self, &[u8])> {
        const L: usize = 2 + 2 * (ZONES + COMBOS);
        let n = *o.get(3)? as usize;
        let corps = o.get(4..4 + n * L)?;
        let lis = |v: &[u8]| v.iter().map(|x| *x as i8).collect::<Vec<i8>>();
        let noeuds = corps
            .chunks_exact(L)
            .map(|c| {
                let q = |k: usize| &c[2 + k * (ZONES + COMBOS)..2 + (k + 1) * (ZONES + COMBOS)];
                Noeud { qui: c[0], s: c[1] as f32 / 255.0, zones: [0, 1].map(|k| std::array::from_fn(|i| q(k)[i] as i8)), ecarts: [0, 1].map(|k| lis(&q(k)[ZONES..])) }
            })
            .collect();
        Some((Fiche { flop: [o[0], o[1], o[2]], noeuds }, &o[4 + n * L..]))
    }
}

/// La fiche d'un flop, tournée dans les couleurs de la main étudiée.
#[derive(Clone, Debug)]
pub struct Souvenir {
    fiche: Fiche,
    tour: [u8; 4],
}

impl Souvenir {
    pub fn new(fiche: Fiche, flop: &[Carte]) -> Option<Self> {
        let (f, tour) = canonique(flop);
        (f == fiche.flop).then_some(Souvenir { fiche, tour })
    }
    /// Ajoute à `part` l'écart mémorisé pour chaque main. `equite` sert aux mains absentes de la fiche.
    pub fn corrige(&self, qui: u8, s: f32, joueur: usize, mains: &[(Carte, Carte)], equite: &[f32], part: &mut [f32]) -> bool {
        // les deux fins de flop les plus proches en profondeur, de part et d'autre si possible
        let l: Vec<&Noeud> = self.fiche.noeuds.iter().filter(|n| n.qui == qui).collect();
        let sous = l.iter().filter(|n| n.s <= s).max_by(|a, b| a.s.total_cmp(&b.s));
        let sur = l.iter().filter(|n| n.s > s).min_by(|a, b| a.s.total_cmp(&b.s));
        let (a, b, t) = match (sous, sur) {
            (Some(a), Some(b)) => (*a, *b, (s - a.s) / (b.s - a.s)),
            (Some(a), None) | (None, Some(a)) => (*a, *a, 0.0),
            _ => return false,
        };
        for ((c, e), part) in mains.iter().zip(equite).zip(part) {
            let k = combo(tourne(c.0, &self.tour), tourne(c.1, &self.tour));
            let lis = |n: &Noeud| match n.ecarts[joueur][k] {
                RIEN => n.zones[joueur][zone(*e)] as f32,
                x => x as f32,
            };
            *part += PAS * ((1.0 - t) * lis(a) + t * lis(b));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compte_1755_flops() {
        let mut v = std::collections::HashSet::new();
        for a in 0..52u8 {
            for b in 0..a {
                for c in 0..b {
                    let (f, p) = canonique(&[b, a, c]);
                    assert_eq!(canonique(&f).0, f);
                    let mut g = [a, b, c].map(|x| tourne(x, &p));
                    g.sort_unstable_by(|a, b| b.cmp(a));
                    assert_eq!(g, f);
                    v.insert(f);
                }
            }
        }
        assert_eq!(v.len(), 1755);
    }

    #[test]
    fn une_fiche_se_relit_dans_d_autres_couleurs() {
        let vu = |cartes, ecart| Vu { qui: 1, joueur: 0, mise: 10, s: 0.6, cartes, equite: 0.5, ecart, poids: 1.0 };
        // flop bicolore : As Ks 2h, tirage couleur QsJs
        let f = Fiche::new(&[51, 47, 2], &[vu((43, 39), 0.4), vu((40, 36), -0.2)]);
        let o = f.octets();
        let (g, reste) = Fiche::lit(&o).unwrap();
        assert!(reste.is_empty());
        // le même en trèfle et carreau
        let s = Souvenir::new(g, &[48, 1, 44]).unwrap();
        let mut part = [0.5, 0.5];
        assert!(s.corrige(1, 0.6, 0, &[(40, 36), (0, 5)], &[0.5, 0.5], &mut part));
        assert!((part[0] - 0.9).abs() < 0.011, "{part:?}");
        assert!((part[1] - 0.6).abs() < 0.011, "{part:?}"); // absente : moyenne de sa zone
        assert!(!s.corrige(2, 0.6, 0, &[], &[], &mut []));
    }
}
