//! Cartes, évaluateur 7 cartes et les 169 classes de mains préflop.
//! Une carte vaut `4 * rang + couleur` (même convention que postflop-solver : 2c = 0, As = 51).

pub type Carte = u8;
pub const RANGS: &[u8; 13] = b"23456789TJQKA";
pub const COULEURS: &[u8; 4] = b"cdhs";
pub const NB_CLASSES: usize = 169;

pub fn lire_carte(s: &str) -> Option<Carte> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return None;
    }
    let r = RANGS.iter().position(|&x| x == b[0].to_ascii_uppercase())?;
    let c = COULEURS.iter().position(|&x| x == b[1].to_ascii_lowercase())?;
    Some((r * 4 + c) as u8)
}

pub fn ecrire_carte(c: Carte) -> String {
    format!("{}{}", RANGS[c as usize / 4] as char, COULEURS[c as usize % 4] as char)
}

/// Indice de classe : grille 13x13 lue depuis AA. Ligne < colonne = assorti, ligne > colonne = dépareillé.
pub fn classe(a: Carte, b: Carte) -> usize {
    let (ra, rb) = (12 - a as usize / 4, 12 - b as usize / 4);
    let (haut, bas) = if ra < rb { (ra, rb) } else { (rb, ra) };
    if a % 4 == b % 4 {
        haut * 13 + bas
    } else {
        bas * 13 + haut
    }
}

pub fn nom_classe(k: usize) -> String {
    let (l, c) = (k / 13, k % 13);
    let r = |i: usize| RANGS[12 - i] as char;
    if l == c {
        format!("{}{}", r(l), r(c))
    } else if l < c {
        format!("{}{}s", r(l), r(c))
    } else {
        format!("{}{}o", r(c), r(l))
    }
}

/// (rang haut, rang bas, assorti) avec 12 = As.
pub fn details_classe(k: usize) -> (usize, usize, bool) {
    let (l, c) = (k / 13, k % 13);
    if l <= c {
        (12 - l, 12 - c, l < c)
    } else {
        (12 - c, 12 - l, false)
    }
}

pub fn combos_classe(k: usize) -> usize {
    let (l, c) = (k / 13, k % 13);
    if l == c {
        6
    } else if l < c {
        4
    } else {
        12
    }
}

/// Force d'une main de 5 à 7 cartes : plus grand = meilleur. Catégorie dans `valeur >> 20`.
pub fn evalue(cartes: &[Carte]) -> u32 {
    let mut par_couleur = [0u16; 4];
    let mut nb = [0u8; 13];
    for &c in cartes {
        par_couleur[c as usize % 4] |= 1 << (c / 4);
        nb[c as usize / 4] += 1;
    }
    evalue_masques(&par_couleur, &nb)
}

fn quinte(m: u16) -> Option<u32> {
    let m = ((m as u32) << 1) | ((m as u32 >> 12) & 1); // l'As compte aussi en bas
    let s = m & (m >> 1) & (m >> 2) & (m >> 3) & (m >> 4);
    if s == 0 {
        None
    } else {
        Some(31 - s.leading_zeros() + 3) // rang de la carte haute (0 = deux)
    }
}

fn meilleurs(mut m: u16, n: usize) -> u32 {
    let mut v = 0;
    for _ in 0..n {
        if m == 0 {
            v <<= 4;
            continue;
        }
        let h = 15 - m.leading_zeros();
        v = (v << 4) | h;
        m &= !(1 << h);
    }
    v
}

pub fn evalue_masques(par_couleur: &[u16; 4], nb: &[u8; 13]) -> u32 {
    let tous = par_couleur[0] | par_couleur[1] | par_couleur[2] | par_couleur[3];
    for &m in par_couleur {
        if m.count_ones() >= 5 {
            if let Some(h) = quinte(m) {
                return (8 << 20) | h;
            }
            // carré/full impossibles à battre une couleur seulement si présents : vérifiés dessous
            let (mut carre, mut brelans, mut paires) = (false, 0, 0);
            for &n in nb {
                carre |= n == 4;
                brelans += (n == 3) as u32;
                paires += (n == 2) as u32;
            }
            if !carre && !(brelans >= 2 || (brelans == 1 && paires >= 1)) {
                return (5 << 20) | meilleurs(m, 5);
            }
        }
    }
    let (mut m4, mut m3, mut m2) = (0u16, 0u16, 0u16);
    for (r, &n) in nb.iter().enumerate() {
        match n {
            4 => m4 |= 1 << r,
            3 => m3 |= 1 << r,
            2 => m2 |= 1 << r,
            _ => {}
        }
    }
    if m4 != 0 {
        let h = 15 - m4.leading_zeros();
        return (7 << 20) | (h << 4) | meilleurs(tous & !(1 << h), 1);
    }
    if m3 != 0 {
        let h = 15 - m3.leading_zeros();
        let reste = (m3 & !(1 << h)) | m2;
        if reste != 0 {
            return (6 << 20) | (h << 4) | meilleurs(reste, 1);
        }
        if let Some(q) = quinte(tous) {
            return (4 << 20) | q;
        }
        return (3 << 20) | (h << 8) | meilleurs(tous & !(1 << h), 2);
    }
    if let Some(q) = quinte(tous) {
        return (4 << 20) | q;
    }
    if m2.count_ones() >= 2 {
        let deux = meilleurs(m2, 2);
        let masque = (1u16 << (deux >> 4)) | (1u16 << (deux & 15));
        return (2 << 20) | (deux << 4) | meilleurs(tous & !masque, 1);
    }
    if m2 != 0 {
        let h = 15 - m2.leading_zeros();
        return (1 << 20) | (h << 12) | meilleurs(tous & !(1 << h), 3);
    }
    meilleurs(tous, 5)
}

/// Toutes les combinaisons (c1 < c2), dans l'ordre du triangle, avec leur classe.
pub fn tous_combos() -> Vec<(Carte, Carte, usize)> {
    let mut v = Vec::with_capacity(1326);
    for a in 0..52u8 {
        for b in a + 1..52 {
            v.push((a, b, classe(a, b)));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(s: &str) -> u32 {
        evalue(&s.split(' ').map(|c| lire_carte(c).unwrap()).collect::<Vec<_>>())
    }
    #[test]
    fn classes_coherentes() {
        let mut n = [0; 169];
        for (_, _, k) in tous_combos() {
            n[k] += 1;
        }
        for k in 0..169 {
            assert_eq!(n[k], combos_classe(k), "{}", nom_classe(k));
        }
        assert_eq!(nom_classe(classe(lire_carte("As").unwrap(), lire_carte("Ks").unwrap())), "AKs");
        assert_eq!(nom_classe(classe(lire_carte("2s").unwrap(), lire_carte("7d").unwrap())), "72o");
        assert_eq!(details_classe(classe(lire_carte("2s").unwrap(), lire_carte("7d").unwrap())), (5, 0, false));
    }
    #[test]
    fn hierarchie() {
        let ordre = [
            "Ah Kd 9c 7s 5h 3d 2c",
            "Ah Ad 9c 7s 5h 3d 2c",
            "Ah Ad 9c 9s 5h 3d 2c",
            "Ah Ad Ac 9s 5h 3d 2c",
            "Ah 2d 3c 4s 5h 9d Kc",
            "6h 2d 3c 4s 5h 9d Kc",
            "Ah 9h 7h 3h 2h Kd Qc",
            "2h 2d 2c 3s 3h Kd Qc",
            "2h 2d 2c 2s 3h Kd Qc",
            "Ah 2h 3h 4h 5h Kd Qc",
            "Th Jh Qh Kh Ah 2d 2c",
        ];
        for w in ordre.windows(2) {
            assert!(e(w[0]) < e(w[1]), "{} < {}", w[0], w[1]);
        }
        assert_eq!(e("Ah Ad Kc Ks Qh Qd 2c"), e("As Ac Kc Ks Qh Qd 3c"));
    }
    /// Fréquences exactes connues des mains de 5 cartes.
    #[test]
    fn frequences_5_cartes() {
        let mut n = [0u32; 9];
        for a in 0..52u8 {
            for b in a + 1..52 {
                for c in b + 1..52 {
                    for d in c + 1..52 {
                        for f in d + 1..52 {
                            n[(evalue(&[a, b, c, d, f]) >> 20) as usize] += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(n, [1302540, 1098240, 123552, 54912, 10200, 5108, 3744, 624, 40]);
    }
}
