//! Lecture des historiques de mains et des résumés de tournoi Winamax.

use crate::cartes::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rue {
    Preflop,
    Flop,
    Turn,
    River,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coup {
    Fold,
    Check,
    Call,
    Mise,
    Relance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Geste {
    pub rue: Rue,
    /// Index dans `Main::joueurs`
    pub joueur: usize,
    pub coup: Coup,
    /// Total mis dans le tour après cette action (jetons, hors ante)
    pub total: f64,
    pub tapis: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Joueur {
    pub siege: usize,
    pub nom: String,
    pub tapis: f64,
    /// Prime affichée, en euros
    pub prime: Option<f64>,
    pub ante: f64,
    pub blinde: f64,
    pub cartes: Option<[Carte; 2]>,
    pub gagne: f64,
}

/// Une main, joueurs rangés dans l'ordre de parole préflop (dernier = grosse blinde).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Main {
    pub id: String,
    pub tournoi: String,
    pub nom_tournoi: String,
    pub buyin: String,
    pub niveau: usize,
    pub ante: f64,
    pub sb: f64,
    pub bb: f64,
    /// Secondes depuis 1970 (UTC)
    pub date: i64,
    pub places: usize,
    pub joueurs: Vec<Joueur>,
    pub heros: usize,
    pub gestes: Vec<Geste>,
    pub plateau: Vec<Carte>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Niveau {
    pub sb: f64,
    pub bb: f64,
    pub ante: f64,
    pub secondes: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Resume {
    pub tournoi: String,
    pub nom: String,
    /// Montants du buy-in dans l'ordre affiché (euros)
    pub buyin: Vec<f64>,
    pub inscrits: usize,
    pub dotation: f64,
    pub genre: String,
    pub vitesse: String,
    pub niveaux: Vec<Niveau>,
    pub debut: i64,
    pub place: usize,
    pub gain: f64,
    pub primes: f64,
    /// Nombre d'inscriptions (re-entries comprises)
    #[serde(default)]
    pub entrees: usize,
}

impl Main {
    /// Le héros a joué après le flop : il y a un arbre à résoudre.
    pub fn lourde(&self) -> bool {
        self.gestes.iter().any(|g| g.rue > Rue::Preflop && g.joueur == self.heros)
    }
}

pub fn nombre(s: &str) -> Option<f64> {
    let s = s.trim().trim_matches(|c: char| c == '€' || c == '$' || c.is_whitespace());
    let (s, k) = match s.chars().last()? {
        'k' | 'K' => (&s[..s.len() - 1], 1e3),
        'm' | 'M' => (&s[..s.len() - 1], 1e6),
        _ => (s, 1.0),
    };
    let net: String = s.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect();
    net.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).map(|x| x * k)
}

/// `2022/05/23 17:10:11 UTC` -> secondes Unix
pub fn date(s: &str) -> Option<i64> {
    let v: Vec<i64> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .take(6)
        .map(|x| x.parse().unwrap_or(0))
        .collect();
    if v.len() < 6 {
        return None;
    }
    let (y, m, d) = (if v[1] <= 2 { v[0] - 1 } else { v[0] }, v[1], v[2]);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) * 86400 + v[3] * 3600 + v[4] * 60 + v[5])
}

/// UTF-8, ou Windows-1252 pour les anciens fichiers.
pub fn decode(octets: &[u8]) -> String {
    match std::str::from_utf8(octets) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => octets.iter().map(|&b| if b == 0x80 { '€' } else { b as char }).collect(),
    }
}

fn entre<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}

fn cartes_de(s: &str) -> Vec<Carte> {
    s.split(|c: char| !c.is_ascii_alphanumeric()).filter_map(lire_carte).collect()
}

/// Découpe et lit toutes les mains de Hold'em No Limit d'un historique de tournoi.
pub fn lire_mains(texte: &str) -> Vec<Main> {
    let texte = texte.replace("\r\n", "\n");
    let mut v = vec![];
    let mut debut = None;
    for (i, _) in texte.match_indices("Winamax Poker - ") {
        if let Some(d) = debut {
            v.extend(lire_main(&texte[d..i]));
        }
        debut = Some(i);
    }
    if let Some(d) = debut {
        v.extend(lire_main(&texte[d..]));
    }
    v
}

fn lire_main(t: &str) -> Option<Main> {
    let mut lignes = t.lines();
    let tete = lignes.next()?;
    if !tete.contains("Tournament \"") || !tete.contains("Holdem no limit") {
        return None;
    }
    let apres_nom = &tete[tete.find("Tournament \"")? + 12..];
    let fin_nom = apres_nom.rfind("\" buyIn:").or_else(|| apres_nom.find('"'))?;
    let nom_tournoi = apres_nom[..fin_nom].to_string();
    let buyin = entre(tete, "buyIn: ", " level:").unwrap_or("").trim().to_string();
    let niveau = entre(tete, "level: ", " ").and_then(|s| s.parse().ok()).unwrap_or(0);
    let id = entre(tete, "HandId: #", " ")?.to_string();
    let blindes: Vec<f64> = entre(tete, "Holdem no limit (", ")")?.split('/').filter_map(nombre).collect();
    let (ante, sb, bb) = match blindes[..] {
        [a, s, b] => (a, s, b),
        [s, b] => (0.0, s, b),
        _ => return None,
    };
    let date = date(&tete[tete.rfind(" - ")? + 3..])?;
    let table = lignes.next()?;
    let nom_table = &table[table.find('\'')? + 1..table.rfind('\'')?];
    let tournoi = {
        let f = nom_table.rfind(')')?;
        let d = nom_table[..f].rfind('(')?;
        nom_table[d + 1..f].to_string()
    };
    let reste = &table[table.rfind('\'')? + 1..];
    let places = reste.trim().split('-').next().and_then(|s| s.trim().parse().ok()).unwrap_or(6);
    let bouton: usize = entre(reste, "Seat #", " ").and_then(|s| s.parse().ok())?;

    let mut j: Vec<Joueur> = vec![];
    let mut heros_nom = None;
    let mut rue = Rue::Preflop;
    let mut plateau = vec![];
    let mut gestes: Vec<Geste> = vec![];
    let mut tour: Vec<f64> = vec![];
    let mut resume = false;
    let mut enjeu = 0.0f64;
    for l in lignes {
        let l = l.trim_end();
        if l.starts_with("Seat ") && gestes.is_empty() && !resume && rue == Rue::Preflop && l.ends_with(')') {
            let deux = l.find(": ")?;
            let par = l.rfind(" (")?;
            let infos = &l[par + 2..l.len() - 1];
            let mut p = infos.split(", ");
            let tapis = nombre(p.next()?)?;
            // « 9€ bounty » ; on accepte aussi toute variante contenant un montant en euros
            let prime = p.filter(|x| x.contains('€') || x.contains("bounty")).find_map(|x| {
                let brut: String = x.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | 'k')).collect();
                nombre(&brut)
            });
            j.push(Joueur { siege: l[5..deux].trim().parse().ok()?, nom: l[deux + 2..par].to_string(), tapis, prime, ..Default::default() });
            tour.push(0.0);
            continue;
        }
        if l.starts_with("*** ") {
            rue = if l.contains(" FLOP ") && !l.contains("PRE") {
                Rue::Flop
            } else if l.contains(" TURN ") {
                Rue::Turn
            } else if l.contains(" RIVER ") {
                Rue::River
            } else {
                if l.contains("SUMMARY") {
                    resume = true;
                }
                rue
            };
            if matches!(rue, Rue::Flop | Rue::Turn | Rue::River) && l.contains('[') {
                plateau = cartes_de(&l[l.find('[').unwrap()..]);
                tour.iter_mut().for_each(|x| *x = 0.0);
                enjeu = 0.0;
            }
            continue;
        }
        if resume {
            continue;
        }
        if let Some(r) = l.strip_prefix("Dealt to ") {
            let c = r.rfind(" [")?;
            heros_nom = Some(r[..c].to_string());
            let k = j.iter().position(|x| x.nom == r[..c])?;
            if let [a, b] = cartes_de(&r[c..])[..] {
                j[k].cartes = Some([a, b]);
            }
            continue;
        }
        // Le nom le plus long d'abord : « Bob » et « Bob 2 » peuvent cohabiter
        let Some((k, suite)) = j
            .iter()
            .enumerate()
            .filter_map(|(k, x)| l.strip_prefix(x.nom.as_str()).and_then(|s| s.strip_prefix(' ')).map(|s| (k, s)))
            .max_by_key(|(k, _)| j[*k].nom.len())
        else {
            continue;
        };
        let tapis = suite.contains("all-in");
        let mots: Vec<&str> = suite.split_whitespace().collect();
        let n = |i: usize| mots.get(i).and_then(|s| nombre(s)).unwrap_or(0.0);
        let mut geste = |coup, total: f64| gestes.push(Geste { rue, joueur: k, coup, total, tapis });
        match mots.first().copied().unwrap_or("") {
            "posts" => match mots.get(1).copied() {
                Some("ante") => j[k].ante = n(2),
                Some("small") | Some("big") => {
                    let m = n(3);
                    j[k].blinde = m;
                    tour[k] += m;
                    enjeu = enjeu.max(m);
                }
                _ => {}
            },
            "folds" => geste(Coup::Fold, tour[k]),
            "checks" => geste(Coup::Check, tour[k]),
            "calls" => {
                tour[k] += n(1);
                geste(Coup::Call, tour[k]);
            }
            "bets" => {
                tour[k] += n(1);
                let relance = enjeu > 0.0;
                enjeu = enjeu.max(tour[k]);
                geste(if relance { Coup::Relance } else { Coup::Mise }, tour[k]);
            }
            "raises" => {
                let vers = mots.iter().position(|&m| m == "to").map(|i| n(i + 1));
                tour[k] = vers.unwrap_or(enjeu + n(1));
                enjeu = enjeu.max(tour[k]);
                geste(Coup::Relance, tour[k]);
            }
            "collected" => j[k].gagne += n(1),
            "shows" => {
                if let [a, b] = cartes_de(entre(suite, "[", "]").unwrap_or(""))[..] {
                    j[k].cartes = Some([a, b]);
                }
            }
            _ => {}
        }
    }
    let heros_nom = heros_nom?;
    if j.len() < 2 || bb <= 0.0 {
        return None;
    }
    // Ordre de parole : le siège après la grosse blinde parle en premier, la grosse blinde en dernier.
    let mut ordre: Vec<usize> = (0..j.len()).collect();
    ordre.sort_by_key(|&k| j[k].siege);
    let grosse = (0..j.len()).filter(|&k| j[k].blinde > 0.0).max_by(|&a, &b| {
        // à blindes égales (tapis courts), la BB est la plus éloignée du bouton
        let d = |k: usize| (j[k].siege + 20 - bouton) % 10;
        j[a].blinde.total_cmp(&j[b].blinde).then(d(a).cmp(&d(b)))
    });
    let grosse = grosse.or_else(|| {
        let apres = ordre.iter().position(|&k| j[k].siege > bouton).unwrap_or(0);
        let i = if j.len() == 2 { apres } else { apres + 1 };
        Some(ordre[i % j.len()])
    })?;
    let depart = ordre.iter().position(|&k| k == grosse)? + 1;
    ordre.rotate_left(depart % j.len());
    let mut nouveau = vec![0; j.len()];
    for (i, &k) in ordre.iter().enumerate() {
        nouveau[k] = i;
    }
    for g in &mut gestes {
        g.joueur = nouveau[g.joueur];
    }
    let joueurs: Vec<Joueur> = ordre.iter().map(|&k| j[k].clone()).collect();
    let heros = joueurs.iter().position(|x| x.nom == heros_nom)?;
    joueurs[heros].cartes?;
    Some(Main { id, tournoi, nom_tournoi, buyin, niveau, ante, sb, bb, date, places, joueurs, heros, gestes, plateau })
}

pub fn montants(s: &str) -> Vec<f64> {
    s.split('+').filter_map(nombre).collect()
}

pub fn lire_resume(texte: &str) -> Option<Resume> {
    let tete = texte.lines().find(|l| l.contains("Tournament summary"))?;
    let titre = &tete[tete.find(" : ")? + 3..];
    let (d, f) = (titre.rfind('(')?, titre.rfind(')')?);
    let mut r = Resume { tournoi: titre[d + 1..f].to_string(), nom: titre[..d].trim().to_string(), ..Default::default() };
    // Certains fichiers collent « Mode : sngType : sitngo »
    let texte = texte.replace("Type : ", "\nType : ");
    for l in texte.lines() {
        let l = l.trim();
        if let Some(x) = l.strip_prefix("Buy-In : ") {
            r.buyin = montants(x);
        } else if let Some(x) = l.strip_prefix("Registered players : ") {
            r.inscrits = x.trim().parse().unwrap_or(0);
        } else if let Some(x) = l.strip_prefix("Prizepool : ") {
            r.dotation = nombre(x).unwrap_or(0.0);
        } else if let Some(x) = l.strip_prefix("Type : ") {
            r.genre = x.to_string();
        } else if let Some(x) = l.strip_prefix("Speed : ") {
            r.vitesse = x.to_string();
        } else if l.starts_with("Levels : ") {
            for bloc in l[l.find('[').map_or(0, |i| i + 1)..].split("holdem-no-limit") {
                let c: Vec<&str> = bloc.trim_matches(|c| matches!(c, ',' | ':' | ']' | ' ')).split(':').collect();
                let [b, a, s] = c[..] else { continue };
                let Some((p, g)) = b.split_once('-') else { continue };
                if let (Some(sb), Some(bb), Some(ante), Ok(secondes)) = (nombre(p), nombre(g), nombre(a), s.parse()) {
                    r.niveaux.push(Niveau { sb, bb, ante, secondes });
                }
            }
        } else if let Some(x) = l.strip_prefix("Tournament started ") {
            r.debut = date(x).unwrap_or(0);
        } else if let Some(x) = l.strip_prefix("You finished in ") {
            let c: String = x.chars().take_while(|c| c.is_ascii_digit()).collect();
            r.place = c.parse().unwrap_or(0);
        } else if let Some(x) = l.strip_prefix("You won ") {
            for p in x.split(" + ") {
                match p.trim().strip_prefix("Bounty ") {
                    Some(b) => r.primes += nombre(b).unwrap_or(0.0),
                    None if p.contains("Ticket") => {}
                    None => r.gain += nombre(p).unwrap_or(0.0),
                }
            }
        }
    }
    Some(r)
}

/// Dossiers d'historique plausibles selon le système.
pub fn dossiers_probables() -> Vec<PathBuf> {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let mut bases = vec![];
    if let Some(a) = var("APPDATA") {
        bases.push(a.join("winamax"));
    }
    if let Some(l) = var("LOCALAPPDATA") {
        bases.push(l.join("winamax"));
    }
    if let Some(h) = var("USERPROFILE") {
        bases.extend([h.join("Documents/Winamax Poker"), h.join("OneDrive/Documents/Winamax Poker")]);
    }
    if let Some(h) = var("HOME") {
        bases.extend([
            h.join("Library/Application Support/winamax"),
            h.join("Documents/Winamax Poker"),
            h.join(".config/winamax"),
        ]);
    }
    let mut v = vec![];
    for b in bases {
        for comptes in [b.join("documents/accounts"), b.join("accounts")] {
            for c in std::fs::read_dir(&comptes).into_iter().flatten().flatten() {
                let h = c.path().join("history");
                if h.is_dir() && !v.contains(&h) {
                    v.push(h);
                }
            }
        }
    }
    v
}

pub fn fichiers(dossier: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")))
        .collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAIN: &str = include_str!("../tests/donnees/main_ko.txt");

    #[test]
    fn lit_une_main_ko() {
        let v = lire_mains(MAIN);
        assert_eq!(v.len(), 1);
        let m = &v[0];
        assert_eq!((m.niveau, m.ante, m.sb, m.bb), (11, 140.0, 600.0, 1200.0));
        assert_eq!(m.tournoi, "548967895");
        assert_eq!(m.nom_tournoi, "SPACE TEST");
        // Siège 3 au bouton : 4 = SB, 5 = BB (héros), 6 parle en premier
        let noms: Vec<_> = m.joueurs.iter().map(|j| j.siege).collect();
        assert_eq!(noms, [6, 1, 2, 3, 4, 5]);
        assert_eq!(m.heros, 5);
        assert_eq!(m.joueurs[3].prime, Some(45.0));
        assert_eq!(m.joueurs[4].prime, Some(17.43));
        assert_eq!(m.gestes.iter().filter(|g| g.rue == Rue::Preflop).count(), 6);
        assert_eq!(m.gestes[5].total, 2640.0); // call : total du tour
        assert_eq!(m.plateau.len(), 5);
        assert_eq!(m.joueurs[5].gagne, 63890.0);
        assert_eq!(m.date, 1653325811);
    }

    #[test]
    fn lit_un_resume() {
        let r = lire_resume(include_str!("../tests/donnees/resume_ko.txt")).unwrap();
        assert_eq!((r.inscrits, r.place), (1840, 212));
        assert_eq!(r.buyin, [18.0, 2.0]);
        assert_eq!(r.niveaux[2].secondes, 360);
        assert_eq!(r.niveaux[3].bb, 1250.0);
        assert_eq!((r.gain, r.primes), (21.4, 33.75));
    }

    #[test]
    fn nombres() {
        assert_eq!(nombre("15.52k"), Some(15520.0));
        assert_eq!(nombre("1,25k"), Some(1250.0));
        assert_eq!(nombre("17.43€"), Some(17.43));
        assert_eq!(nombre("n/a"), None);
    }
}
