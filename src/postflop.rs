//! Résolution postflop à deux joueurs, par-dessus `postflop-solver` (DCFR), avec gains ICM/primes.

use crate::cartes::*;
use crate::instinct::{Feuilles, Poids};
use postflop_solver::*;
use crate::horloge::Instant;
use std::time::Duration;

/// Unités entières par grosse blinde dans l'arbre postflop.
pub const UNITE: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Finesse {
    /// Pots limpés très profonds : comme `Eclair`, relances au flop seulement sur la ligne jouée
    Survol,
    /// Tapis très profonds : une taille par rue, pas de relance après le flop
    Eclair,
    Minimale,
    Rapide,
    Normale,
    Fine,
}

pub struct Demande<'a> {
    pub plateau: &'a [Carte],
    /// Poids par combo (index `card_pair_to_index`), [hors de position, en position]
    pub ranges: [&'a [f32]; 2],
    pub pot: i32,
    pub effectif: i32,
    pub gains: Option<PayoffTable>,
    /// Lignes réelles à garantir dans l'arbre (préfixes avec tailles exactes)
    pub ligne: &'a [Action],
    pub finesse: Finesse,
    /// Le joueur hors de position a l'initiative (dernier relanceur)
    pub agresseur_oop: bool,
    /// Ce flop a déjà été résolu : corrige l'estimation (avec `instinct`)
    pub souvenir: Option<crate::memoire::Souvenir>,
}

pub fn range_combos(classes: &[f32]) -> Vec<f32> {
    let mut v = vec![0.0; 1326];
    for (a, b, k) in tous_combos() {
        // les poids résiduels du solver préflop alourdissent l'arbre sans rien apporter
        v[index_combo(a, b)] = if classes[k] < 0.02 { 0.0 } else { classes[k] };
    }
    v
}

pub fn index_combo(a: Carte, b: Carte) -> usize {
    card_pair_to_index(a, b)
}

/// Signature d'un combo au flop : ses cartes de chaque couleur présente au tableau (tirages couleur).
fn signature(a: Carte, b: Carte, plateau: &[Carte]) -> usize {
    let mut s = 0;
    for c in 0..4u8 {
        if plateau.iter().any(|x| x & 3 == c) {
            s = s * 3 + (a & 3 == c) as usize + (b & 3 == c) as usize;
        }
    }
    s
}

/// Ne garde qu'une part des combos, répartis régulièrement par tirage couleur puis par classe :
/// l'arbre rétrécit d'autant et les proportions de la range sont conservées. `garde` reste toujours.
pub fn echantillon(range: &[f32], plateau: &[Carte], part: f64, garde: Option<usize>) -> Vec<f32> {
    let mut v: Vec<(usize, usize, usize)> = tous_combos()
        .into_iter()
        .filter(|&(a, b, _)| range[index_combo(a, b)] > 0.0 && !plateau.contains(&a) && !plateau.contains(&b))
        .map(|(a, b, k)| (signature(a, b, plateau), k, index_combo(a, b)))
        .collect();
    v.sort_unstable();
    let mut r = vec![0.0; range.len()];
    for (n, x) in v.iter().enumerate() {
        if ((n + 1) as f64 * part).floor() > (n as f64 * part).floor() || garde == Some(x.2) {
            r[x.2] = range[x.2];
        }
    }
    r
}

/// Range complète après la rue, d'après l'évolution des combos gardés les plus semblables.
pub fn complete(avant: &[f32], garde: &[f32], apres: &[f32], plateau: &[Carte]) -> Vec<f32> {
    use std::collections::HashMap;
    let mut fin: HashMap<(usize, usize), (f32, f32)> = HashMap::new();
    let mut gros: HashMap<usize, (f32, f32)> = HashMap::new();
    let mut tout = (0.0f32, 1e-9f32);
    let combos = tous_combos();
    for &(a, b, k) in &combos {
        let i = index_combo(a, b);
        if garde[i] > 0.0 {
            for t in [fin.entry((signature(a, b, plateau), k)).or_default(), gros.entry(k).or_default(), &mut tout] {
                t.0 += apres[i];
                t.1 += garde[i];
            }
        }
    }
    let mut r = vec![0.0; avant.len()];
    for &(a, b, k) in &combos {
        let i = index_combo(a, b);
        if avant[i] <= 0.0 || plateau.contains(&a) || plateau.contains(&b) {
            continue;
        }
        r[i] = if garde[i] > 0.0 {
            apres[i]
        } else {
            let t = fin.get(&(signature(a, b, plateau), k)).or(gros.get(&k)).unwrap_or(&tout);
            avant[i] * t.0 / t.1.max(1e-9)
        };
    }
    r
}

fn tailles(d: &Demande) -> [[BetSizeOptions; 2]; 3] {
    let o = |mises: &str, relances: &str| BetSizeOptions::try_from((mises, relances)).unwrap();
    let fin = d.finesse >= Finesse::Normale;
    let depart = d.plateau.len();
    // Au flop, le joueur hors de position checke à l'agresseur (quasi toujours vrai en théorie) :
    // on ne lui ouvre une mise que s'il est lui-même l'agresseur, ou s'il a réellement misé.
    let mini = d.finesse == Finesse::Minimale;
    let eclair = d.finesse <= Finesse::Eclair && depart == 3;
    let survol = d.finesse == Finesse::Survol && depart == 3;
    let flop_ip = if fin { o("33%, 75%", "60%") } else { o("50%", if survol { "" } else { "60%" }) };
    let flop_oop = if d.agresseur_oop { flop_ip.clone() } else { o("", if survol { "" } else { "60%" }) };
    let turn = match (depart, fin) {
        _ if eclair => o("66%", ""),
        (4, true) => o("33%, 75%, 125%", "60%"),
        (4, false) => o("50%, 100%", "60%"),
        _ if mini => o("66%", "a"),
        _ => o("66%", "60%"),
    };
    let river = match (depart, fin) {
        _ if eclair => o("75%", ""),
        (5, _) => o("33%, 66%, 100%, a", "60%, a"),
        (4, _) => o("50%, 100%", "a"),
        _ => o("66%", "a"),
    };
    [[flop_oop, flop_ip], [turn.clone(), turn], [river.clone(), river]]
}

/// Construit l'arbre, en y insérant la ligne réellement jouée.
/// Renvoie le jeu et la ligne traduite dans les actions de l'arbre.
pub fn construit(d: &Demande) -> Result<(PostFlopGame, Vec<Action>), String> {
    construit_avec(d, None)
}

/// Avec `instinct`, l'arbre s'arrête à la fin des enchères du flop : la suite est estimée.
pub fn construit_avec(d: &Demande, instinct: Option<&Poids>) -> Result<(PostFlopGame, Vec<Action>), String> {
    let etat = [BoardState::Flop, BoardState::Turn, BoardState::River][d.plateau.len() - 3];
    let [flop, turn, river] = tailles(d);
    let cfg = TreeConfig {
        initial_state: etat,
        starting_pot: d.pot,
        effective_stack: d.effectif,
        rake_rate: 0.0,
        rake_cap: 0.0,
        flop_bet_sizes: flop,
        turn_bet_sizes: turn,
        river_bet_sizes: river,
        turn_donk_sizes: Some(DonkSizeOptions::default()),
        river_donk_sizes: None,
        add_allin_threshold: if d.plateau.len() == 3 { 0.8 } else { 1.2 },
        force_allin_threshold: 0.2,
        merging_threshold: 0.1,
    };
    let mut arbre = ActionTree::new(cfg)?;
    let traduite = insere_ligne(&mut arbre, d)?;
    let mut b = [NOT_DEALT; 5];
    b[..d.plateau.len()].copy_from_slice(d.plateau);
    let cartes = CardConfig {
        range: [Range::from_raw_data(d.ranges[0])?, Range::from_raw_data(d.ranges[1])?],
        flop: [b[0], b[1], b[2]],
        turn: b[3],
        river: b[4],
    };
    let mut jeu = if instinct.is_some() { PostFlopGame::with_config_flop_only(cartes, arbre)? } else { PostFlopGame::with_config(cartes, arbre)? };
    if let Some(p) = instinct {
        let f = Feuilles::new(&jeu, p.clone(), d.souvenir.clone());
        jeu.set_leaves(std::sync::Arc::new(f));
    }
    if let Some(g) = &d.gains {
        jeu.set_payoff_table(g.clone());
    }
    Ok((jeu, traduite))
}

fn insere_ligne(arbre: &mut ActionTree, d: &Demande) -> Result<Vec<Action>, String> {
    let mut faite = vec![];
    arbre.back_to_root();
    for &a in d.ligne {
        if arbre.is_terminal_node() {
            break;
        }
        // Les cartes sont implicites dans l'arbre d'actions
        if arbre.is_chance_node() {
            arbre.play(Action::Chance(0))?;
        }
        if d.finesse == Finesse::Survol && arbre.available_actions().contains(&Action::Fold) {
            // relance de 60 % du pot, comme dans les autres arbres
            let mises = arbre.total_bet_amount();
            let (haut, bas) = (mises[0].max(mises[1]), mises[0].min(mises[1]));
            let x = haut + (0.6 * (d.pot + 2 * haut) as f64) as i32;
            if haut > bas && x < d.effectif * 2 / 3 {
                let _ = arbre.add_action(Action::Raise(x));
            } else if haut < d.effectif {
                let _ = arbre.add_action(Action::AllIn(d.effectif));
            }
        }
        let dispo = arbre.available_actions().to_vec();
        let montant = |x: &Action| match x {
            Action::Bet(m) | Action::Raise(m) | Action::AllIn(m) => Some(*m),
            _ => None,
        };
        let choix = match a {
            Action::Fold | Action::Check | Action::Call => dispo.iter().copied().find(|x| *x == a),
            _ => {
                let m = montant(&a).unwrap();
                let pot = d.pot + arbre.total_bet_amount().iter().sum::<i32>();
                let proche = dispo
                    .iter()
                    .copied()
                    .filter(|x| montant(x).is_some())
                    .min_by_key(|x| (montant(x).unwrap() - m).abs());
                match proche {
                    // à moins de 6 % du pot près, c'est la même taille
                    Some(p) if (montant(&p).unwrap() - m).abs() as f64 <= 0.06 * pot as f64 => Some(p),
                    _ => {
                        let relance = dispo.contains(&Action::Fold);
                        let maxi = dispo.iter().filter_map(montant).max().unwrap_or(0);
                        let nouvelle = if matches!(a, Action::AllIn(_)) {
                            Action::AllIn(m)
                        } else if relance {
                            Action::Raise(m)
                        } else {
                            Action::Bet(m)
                        };
                        match arbre.add_action(nouvelle) {
                            Ok(()) => arbre
                                .available_actions()
                                .iter()
                                .copied()
                                .find(|x| montant(x).is_some_and(|y| (y - m).abs() <= 1 || (m >= maxi && y == m))),
                            Err(_) => proche,
                        }
                    }
                }
            }
        };
        let Some(c) = choix else { break };
        arbre.play(c)?;
        faite.push(c);
    }
    arbre.back_to_root();
    Ok(faite)
}

/// Résout jusqu'à la précision voulue (part du pot) dans la limite d'itérations, de temps et de mémoire.
/// Renvoie la précision atteinte en part du pot.
pub fn resout(jeu: &mut PostFlopGame, cible: f32, max_iter: u32, memoire_max: u64, budget: Duration, stop: &(dyn Fn() -> bool + Sync), prepare: impl FnOnce(&mut PostFlopGame)) -> Result<f32, String> {
    let (brut, compresse) = jeu.memory_usage();
    let compression = brut > memoire_max;
    if compression && compresse > memoire_max {
        return Err(format!("arbre trop gros ({} Mo)", compresse >> 20));
    }
    jeu.allocate_memory(compression);
    prepare(jeu);
    let pot = jeu.tree_config().starting_pot as f32;
    let mut e = f32::INFINITY;
    let depart = Instant::now();
    for t in 0..max_iter {
        if stop() {
            return Err("interrompu".into());
        }
        solve_step(jeu, t);
        if (t + 1) % 10 == 0 {
            e = compute_exploitability(jeu) / pot;
            if e <= cible || depart.elapsed() > budget {
                break;
            }
        }
    }
    finalize(jeu);
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echantillon_garde_les_proportions() {
        let r = range_combos(&[1.0; 169]);
        let p: Vec<Carte> = ["Ks", "7s", "2c"].iter().map(|x| lire_carte(x).unwrap()).collect();
        let moi = index_combo(lire_carte("3d").unwrap(), lire_carte("4h").unwrap());
        let e = echantillon(&r, &p, 0.3, Some(moi));
        assert_eq!(e[moi], 1.0);
        let (t, n): (f32, f32) = (e.iter().sum(), 1176.0);
        assert!((t / n - 0.3).abs() < 0.01, "{t}");
        let piques = |v: &[f32]| tous_combos().iter().filter(|c| c.0 & 3 == 3 && c.1 & 3 == 3 && v[index_combo(c.0, c.1)] > 0.0).count() as f32;
        assert!((piques(&e) / 55.0 - 0.3).abs() < 0.03);
        // une range inchangée par la rue est retrouvée entière
        let c = complete(&r, &e, &e, &p);
        assert!((c.iter().sum::<f32>() - n).abs() < 0.1);
    }
}
