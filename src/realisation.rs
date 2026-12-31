//! Réalisation d'équité postflop, pour évaluer « voir un flop » dans le solver préflop.

use crate::cartes::*;

const N: usize = NB_CLASSES;

/// Ce qu'une main récupère du pot selon sa position et la profondeur restante.
pub struct Contexte {
    pente: f32,
    ordonnee: f32,
    bonus: [f32; N],
}

impl Contexte {
    pub fn new(spr: f64, position: f32, initiative: bool) -> Self {
        let s = (spr / (spr + 4.0)) as f32;
        let mut bonus = [0.0; N];
        for (k, b) in bonus.iter_mut().enumerate() {
            let (h, l, assorti) = details_classe(k);
            let ecart = h - l;
            let mut x = 0.0;
            if assorti {
                x += 0.05
            }
            if ecart >= 1 && ecart <= 3 {
                x += 0.03 - 0.008 * ecart as f32
            }
            if h == l && h < 7 {
                x += 0.02
            }
            *b = (x - 0.03) * s;
        }
        let _ = initiative;
        Self { pente: 1.0 + 0.3 * s, ordonnee: (position - 0.5) * 0.12 * s, bonus }
    }
    pub fn bonus_moyen(&self, pi: &[f32; N]) -> f32 {
        let (mut a, mut b) = (0.0, 1e-9);
        for i in 0..N {
            let w = pi[i] * combos_classe(i) as f32;
            a += w * self.bonus[i];
            b += w;
        }
        a / b
    }
    #[inline]
    pub fn part(&self, eq: f32, i: usize, bonus_adverse: f32) -> f32 {
        (0.5 + self.pente * (eq - 0.5) + self.ordonnee + self.bonus[i] - bonus_adverse).max(0.0)
    }
    #[inline]
    pub fn part_multi(&self, eq: f32, i: usize, joueurs: usize) -> f32 {
        (eq + (self.ordonnee + self.bonus[i]) * 2.0 / joueurs as f32).clamp(0.0, 1.0)
    }
}

/// Probabilité que les tapis partent au milieu après le flop.
pub fn proba_tapis(spr: f64) -> f32 {
    (0.55 * (-spr / 4.0).exp()) as f32
}
