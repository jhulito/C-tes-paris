//! Charts préflop 6-max de référence : jetons purs, tapis égaux, ante 12,5 %.

use crate::cartes::NB_CLASSES;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const PROFONDEURS: [u32; 9] = [10, 15, 20, 25, 30, 40, 50, 75, 100];
static BRUT: &str = include_str!("../data/ranges.json");

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chart {
    pub actions: Vec<String>,
    pub genres: Vec<String>,
    /// Même codage que `analyse::Grille`
    pub grille: Vec<String>,
    /// L'adversaire est à tapis (à cette profondeur la théorie n'ouvre plus autrement)
    #[serde(default)]
    pub tapis: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vue {
    pub cle: String,
    pub profondeur: u32,
    pub actions: Vec<String>,
    pub freqs: Vec<f32>,
}

pub fn charts() -> &'static BTreeMap<String, Chart> {
    static C: OnceLock<BTreeMap<String, Chart>> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(BRUT).unwrap_or_default())
}

pub const POS: [&str; 6] = ["UTG", "HJ", "CO", "BTN", "SB", "BB"];

/// Clé d'un spot : `25/rfi/BTN`, `25/vs_open/BB/BTN`, `25/vs_3bet/BTN/BB`.
pub fn cherche(n: usize, utile: f64, h: usize, relances: &[usize], limps: usize, a_tapis: bool, classe: usize) -> Option<Vue> {
    if limps > 0 || n < 3 {
        return None;
    }
    let p = |i: usize| POS[6 - n + i];
    let prof = *PROFONDEURS.iter().min_by(|&&a, &&b| (a as f64 / utile).ln().abs().total_cmp(&(b as f64 / utile).ln().abs()))?;
    let spot = match relances {
        [] => format!("rfi/{}", p(h)),
        [o] if *o != h => format!("vs_open/{}/{}", p(h), p(*o)),
        [o, r] if *o == h => format!("vs_3bet/{}/{}", p(h), p(*r)),
        _ => return None,
    };
    let cle = format!("{prof}/{spot}");
    let c = charts().get(&cle).filter(|c| c.tapis == a_tapis)?;
    debug_assert!(classe < NB_CLASSES);
    let freqs: Vec<f32> = c.grille.iter().map(|g| (g.as_bytes()[classe] - b'a') as f32 / 20.0).collect();
    // main absente de la range à ce stade : la chart ne dit rien
    (freqs.iter().sum::<f32>() > 0.5).then(|| Vue { profondeur: prof, actions: c.actions.clone(), freqs, cle })
}
