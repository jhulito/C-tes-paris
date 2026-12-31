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
    /// Coefficients ajustés par moindres carrés sur 84 flops résolus avec le solver postflop
    /// (8 textures, SPR 1 à 10, BTN/BB, HJ/BTN, SB/BB) : `atelier calibre` régénère les mesures.
    /// Erreur résiduelle ≈ 0,10 pot par classe (0,14 si on prenait l'équité brute).
    pub fn new(spr: f64, position: f32) -> Self {
        let s = (spr / (spr + 1.0)) as f32;
        let mut bonus = [0.0; N];
        for (k, b) in bonus.iter_mut().enumerate() {
            let (h, l, assorti) = details_classe(k);
            let ecart = h - l;
            let mut x = 0.0;
            if assorti {
                x += 0.086
            }
            match ecart {
                0 if h > 6 => x += 0.590 * (h - 6) as f32 / 6.0,
                0 => x += 0.133,
                1..=3 => x += 0.058 * (4 - ecart) as f32 / 3.0,
                _ => {}
            }
            if ecart > 0 {
                if h == 12 {
                    x -= 0.053
                }
                if l >= 8 {
                    x += 0.039
                }
                if h < 9 && !assorti {
                    x += 0.057
                }
            }
            *b = x * s;
        }
        Self { pente: 1.0 + 0.405 * s, ordonnee: (2.0 * position - 1.0) * 0.040 * s, bonus }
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
    pub fn part_multi(&self, eq: f32, i: usize, joueurs: usize, bonus_adverse: f32) -> f32 {
        (eq + (self.ordonnee + self.bonus[i] - bonus_adverse) * 2.0 / joueurs as f32).clamp(0.0, 1.0)
    }
}

/// Probabilité que les tapis partent au milieu après le flop. Mesuré sur les mêmes solutions :
/// 47 % à SPR 1, 21 % à 2,5, 9 % à 5, 2 % à 10.
pub fn proba_tapis(spr: f64) -> f32 {
    (0.65 * (-spr / 2.5).exp()) as f32
}
