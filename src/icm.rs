//! Valeur en euros d'une situation de tournoi : ICM (Malmuth-Harville) + primes progressives.
//!
//! Malmuth-Harville équivaut à tirer pour chaque joueur un temps T ~ Exp(tapis) et à classer par
//! temps croissant. Conditionnellement à T, les autres joueurs sont indépendants : l'ICM devient
//! une intégrale à une dimension, exacte même avec des milliers de joueurs restants.

use serde::{Deserialize, Serialize};

const NB_T: usize = 240;

/// Modèle de valeur d'un tournoi à un instant donné.
pub struct Modele {
    /// Gains par place (index 0 = vainqueur), en euros. Vide = mode jetons (chipEV).
    pub gains: Vec<f64>,
    /// Joueurs assis ailleurs, supposés au tapis moyen `tapis_autres`.
    pub nb_autres: usize,
    pub tapis_autres: f64,
    /// Part de la prime encaissée immédiatement (0,5 en Space KO / PKO, 1 en KO classique).
    pub part_cash: f64,
    /// Euros par jeton (dotation + primes à venir), utilisé seulement en mode jetons.
    pub euro_par_jeton: f64,
    /// Total des primes portées par les joueurs assis ailleurs
    pub primes_autres: f64,
    total_autres: f64,
    grille: Vec<(f64, f64)>, // (t, pas en ln t)
    attendu: Vec<[f64; 10]>, // attendu[t][k] = E[gain | k joueurs de la table devant]
}

impl Modele {
    pub fn jetons(euro_par_jeton: f64, part_cash: f64) -> Self {
        Self {
            gains: vec![],
            nb_autres: 0,
            tapis_autres: 0.0,
            part_cash,
            euro_par_jeton,
            primes_autres: 0.0,
            total_autres: 0.0,
            grille: vec![],
            attendu: vec![],
        }
    }

    pub fn icm(gains: Vec<f64>, nb_autres: usize, tapis_autres: f64, total_table: f64, part_cash: f64) -> Self {
        let total = total_table + nb_autres as f64 * tapis_autres;
        let (lo, mut hi) = ((1e-5 / total).ln(), (2e4 / total * (1.0 + nb_autres as f64)).ln());
        // Inutile d'intégrer au-delà de la dernière place payée : on resserre la grille dessus.
        if nb_autres > gains.len() + 50 {
            let n = gains.len() as f64;
            let p = ((n + 8.0 * n.sqrt() + 20.0) / nb_autres as f64).min(1.0);
            if p < 0.999 {
                hi = hi.min((-(1.0 - p).ln() / tapis_autres).ln());
            }
        }
        let pas = (hi - lo) / (NB_T - 1) as f64;
        let grille: Vec<_> = (0..NB_T).map(|i| ((lo + pas * i as f64).exp(), pas)).collect();
        let attendu = grille
            .iter()
            .map(|&(t, _)| {
                let p = 1.0 - (-tapis_autres * t).exp();
                let loi = binomiale(nb_autres, p);
                let mut v = [0.0; 10];
                for (k, x) in v.iter_mut().enumerate() {
                    *x = loi.iter().map(|&(m, q)| q * gains.get(m + k).copied().unwrap_or(0.0)).sum();
                }
                v
            })
            .collect();
        Self {
            gains,
            nb_autres,
            tapis_autres,
            part_cash,
            euro_par_jeton: 0.0,
            primes_autres: 0.0,
            total_autres: nb_autres as f64 * tapis_autres,
            grille,
            attendu,
        }
    }

    pub fn avec_primes(mut self, total: f64) -> Self {
        self.primes_autres = total;
        self
    }

    pub fn est_icm(&self) -> bool {
        !self.gains.is_empty()
    }

    /// Valeur ICM (sans primes) du joueur `i`. Un tapis nul vaut le gain de la place où l'on sort.
    pub fn valeur(&self, tapis: &[f64], i: usize) -> f64 {
        if !self.est_icm() {
            return tapis[i] * self.euro_par_jeton;
        }
        let vivants = tapis.iter().filter(|&&s| s > 0.0).count() + self.nb_autres;
        if tapis[i] <= 0.0 {
            return self.gains.get(vivants).copied().unwrap_or(0.0);
        }
        let s = tapis[i];
        let mut total = 0.0;
        for (g, a) in self.grille.iter().zip(&self.attendu) {
            let (t, pas) = *g;
            let densite = s * t * (-s * t).exp() * pas;
            if densite < 1e-12 {
                continue;
            }
            // Loi du nombre de joueurs de la table arrivés avant t
            let mut loi = [0.0f64; 10];
            loi[0] = 1.0;
            let mut n = 0;
            for (j, &sj) in tapis.iter().enumerate() {
                if j == i || sj <= 0.0 {
                    continue;
                }
                let p = 1.0 - (-sj * t).exp();
                for k in (0..=n).rev() {
                    loi[k + 1] += loi[k] * p;
                    loi[k] *= 1.0 - p;
                }
                n += 1;
            }
            let e: f64 = (0..=n).map(|k| loi[k] * a[k]).sum();
            total += densite * e;
        }
        total
    }

    /// Probabilité de gagner le tournoi = part des jetons.
    pub fn proba_victoire(&self, tapis: &[f64], i: usize) -> f64 {
        let t: f64 = tapis.iter().sum::<f64>() + self.total_autres;
        if t > 0.0 {
            tapis[i] / t
        } else {
            0.0
        }
    }

    /// Valeur totale d'un joueur : ICM + primes encaissées dans le coup + primes à venir.
    ///
    /// Les primes encore en jeu finiront toutes dans la poche de quelqu'un, y compris celle du
    /// vainqueur. On les répartit au prorata des jetons : sans ce terme, garder son tapis semblerait
    /// ne rien valoir et le solver partirait à tapis bien trop souvent. La somme des valeurs de tous
    /// les joueurs redonne alors exactement dotation + primes restantes.
    ///
    /// En Space KO la prime est tirée au sort, mais son espérance est la valeur moyenne du token :
    /// seule la moyenne compte pour une décision.
    pub fn utilite(&self, tapis: &[f64], i: usize, primes: &[f64], gagnees: f64) -> f64 {
        let cash = self.part_cash * gagnees;
        let avenir = if self.est_icm() {
            (self.primes_autres + primes.iter().sum::<f64>() - cash) * self.proba_victoire(tapis, i)
        } else {
            0.0 // déjà compris dans la valeur du jeton
        };
        self.valeur(tapis, i) + cash + avenir
    }
}

/// Prime moyenne d'un joueur encore en course. Chaque élimination verse `part_cash` de la prime
/// et transfère le reste sur une autre tête, d'où une croissance en (inscrits/restants)^(1-part).
pub fn prime_moyenne(depart: f64, inscrits: usize, restants: usize, part_cash: f64) -> f64 {
    depart * (inscrits.max(1) as f64 / restants.max(1) as f64).max(1.0).powf(1.0 - part_cash)
}

/// Loi binomiale, tronquée à l'essentiel (approchée par une normale discrète quand n est grand).
fn binomiale(n: usize, p: f64) -> Vec<(usize, f64)> {
    if n == 0 || p <= 0.0 {
        return vec![(0, 1.0)];
    }
    if p >= 1.0 {
        return vec![(n, 1.0)];
    }
    let (m, sd) = (n as f64 * p, (n as f64 * p * (1.0 - p)).sqrt());
    let a = (m - 7.0 * sd - 12.0).max(0.0) as usize;
    let b = ((m + 7.0 * sd + 12.0) as usize).min(n);
    // Récurrence stable à partir du mode
    let mode = (((n + 1) as f64 * p) as usize).clamp(a, b);
    let r = p / (1.0 - p);
    let mut v = vec![0.0; b - a + 1];
    v[mode - a] = 1.0;
    for k in mode + 1..=b {
        v[k - a] = v[k - 1 - a] * r * (n - k + 1) as f64 / k as f64;
    }
    for k in (a..mode).rev() {
        v[k - a] = v[k + 1 - a] / r * (k + 1) as f64 / (n - k) as f64;
    }
    let s: f64 = v.iter().sum();
    v.iter().enumerate().map(|(i, x)| (a + i, x / s)).collect()
}

/// Hypothèse de structure de paiement quand on ne connaît pas la vraie.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct StructureGains {
    /// Part du field payée
    pub part_payee: f64,
    /// Gain minimal, en multiple de la part du buy-in qui va au prizepool
    pub min_cash: f64,
}
impl Default for StructureGains {
    fn default() -> Self {
        Self { part_payee: 0.15, min_cash: 1.5 }
    }
}

/// Échelle en loi de puissance : `pay(r) = pay(dernier) * (n/r)^a`, `a` ajusté pour distribuer
/// exactement la dotation.
pub fn echelle_gains(joueurs: usize, dotation: f64, s: StructureGains) -> Vec<f64> {
    if joueurs == 0 || dotation <= 0.0 {
        return vec![];
    }
    let n = ((joueurs as f64 * s.part_payee).round() as usize).clamp(1, joueurs);
    let somme = |a: f64| (1..=n).map(|r| (n as f64 / r as f64).powf(a)).sum::<f64>();
    let cible = (joueurs as f64 / s.min_cash).max(n as f64);
    let (mut lo, mut hi) = (0.0, 6.0);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        if somme(m) < cible {
            lo = m
        } else {
            hi = m
        }
    }
    let a = 0.5 * (lo + hi);
    let k = dotation / somme(a);
    (1..=n).map(|r| k * (n as f64 / r as f64).powf(a)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ICM récursif classique, pour comparaison.
    fn mh(tapis: &[f64], gains: &[f64], i: usize) -> f64 {
        fn rec(t: &mut Vec<Option<f64>>, gains: &[f64], i: usize, place: usize) -> f64 {
            if place >= gains.len() {
                return 0.0;
            }
            let s: f64 = t.iter().flatten().sum();
            let mut v = t[i].unwrap() / s * gains[place];
            for j in 0..t.len() {
                if j != i && t[j].is_some() {
                    let x = t[j].take();
                    v += x.unwrap() / s * rec(t, gains, i, place + 1);
                    t[j] = x;
                }
            }
            v
        }
        rec(&mut tapis.iter().map(|&x| Some(x)).collect(), gains, i, 0)
    }

    #[test]
    fn egal_a_malmuth_harville() {
        let t = [5000.0, 200.0, 3000.0, 1500.0, 40.0, 9000.0];
        let g = vec![50.0, 30.0, 20.0, 5.0];
        let m = Modele::icm(g.clone(), 0, 0.0, t.iter().sum(), 0.5);
        for i in 0..6 {
            let (a, b) = (m.valeur(&t, i), mh(&t, &g, i));
            assert!((a - b).abs() < 1e-3, "{a} {b}");
        }
        // Avec 3 joueurs ailleurs au même tapis
        let mut tt = t.to_vec();
        tt.extend([1000.0; 3]);
        let m = Modele::icm(g.clone(), 3, 1000.0, t.iter().sum(), 0.5);
        for i in 0..6 {
            assert!((m.valeur(&t, i) - mh(&tt, &g, i)).abs() < 2e-3);
        }
        // Sortie : on touche la place correspondante
        let m = Modele::icm(g, 0, 0.0, 100.0, 0.5);
        assert_eq!(m.valeur(&[50.0, 50.0, 0.0], 2), 20.0);
    }

    #[test]
    fn dotation_conservee() {
        for (n, d) in [(6, 60.0), (120, 500.0), (4000, 16000.0)] {
            let g = echelle_gains(n, d, Default::default());
            assert!((g.iter().sum::<f64>() - d).abs() < 1e-6);
            assert!(g.windows(2).all(|w| w[0] >= w[1]));
            // La somme des valeurs ICM de tous les joueurs = dotation
            let m = Modele::icm(g, n - 6, 1000.0, 6000.0, 0.5);
            let t = [1000.0; 6];
            let v = m.valeur(&t, 0) * n as f64;
            assert!((v / d - 1.0).abs() < 2e-3, "{n}: {v} pour {d}");
        }
    }

    /// La valeur totale en jeu se conserve quand un joueur en élimine un autre.
    #[test]
    fn valeur_conservee_avec_primes() {
        let g = vec![50.0, 30.0, 20.0];
        let m = Modele::icm(g, 0, 0.0, 100.0, 0.5);
        let (t, p) = ([40.0, 25.0, 20.0, 15.0], [10.0, 5.0, 8.0, 5.0]);
        let s: f64 = (0..4).map(|i| m.utilite(&t, i, &p, 0.0)).sum();
        assert!((s - 128.0).abs() < 0.01, "{s}");
        // 0 élimine 3 : 2,5 € encaissés, 25,5 € de primes restent en jeu
        let apres = [55.0, 25.0, 20.0, 0.0];
        let p2 = [12.5, 5.0, 8.0, 0.0];
        let s = m.utilite(&apres, 0, &p, 5.0) + m.utilite(&apres, 1, &p2, 0.0) + m.utilite(&apres, 2, &p2, 0.0) + m.valeur(&apres, 3);
        assert!((s - 128.0).abs() < 0.01, "{s}");
        assert_eq!(prime_moyenne(5.0, 1600, 400, 0.5), 10.0);
        assert_eq!(prime_moyenne(5.0, 1600, 400, 1.0), 5.0);
    }

    /// Bulle : doubler son tapis ne double pas sa valeur.
    #[test]
    fn pression_icm() {
        let g = echelle_gains(1000, 1000.0, Default::default());
        let m = Modele::icm(g, 149, 6500.0, 39000.0, 0.5);
        let base = [6500.0; 6];
        let mut x2 = base;
        x2[0] = 13000.0;
        x2[1] = 0.0;
        let (a, b) = (m.valeur(&base, 0), m.valeur(&x2, 0));
        assert!(b > a && b < 1.95 * a, "{a} {b}");
    }
}
