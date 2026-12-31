//! Données de l'application : historiques lus, analyses enregistrées, réglages.

use crate::analyse::*;
use crate::icm::StructureGains;
use crate::tournoi::*;
use crate::winamax::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub cle: String,
    /// Dossiers d'historique ajoutés à la main (en plus de ceux détectés)
    pub dossiers: Vec<PathBuf>,
    pub structure: StructureGains,
    /// Analyse automatique des tournois joués depuis ce nombre de jours
    pub jours_auto: i64,
    /// Refaire en plus précis les mains où une erreur est détectée
    pub approfondir: bool,
    pub corrections: BTreeMap<String, Corrections>,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            cle: String::new(),
            dossiers: vec![],
            structure: Default::default(),
            jours_auto: 30,
            approfondir: true,
            corrections: Default::default(),
        }
    }
}

pub struct Magasin {
    pub racine: PathBuf,
    pub reglages: Reglages,
    pub tournois: HashMap<String, Arc<Tournoi>>,
    pub analyses: HashMap<String, Arc<Analyse>>,
    /// main -> tournoi
    index: HashMap<String, String>,
    vus: HashMap<PathBuf, SystemTime>,
    par_fichier: HashMap<PathBuf, (Vec<Main>, Vec<Resume>)>,
    pub demandes: VecDeque<(String, u8)>,
    /// Mains impossibles à analyser (raison), pour ne pas boucler dessus
    pub echecs: HashMap<String, String>,
    pub en_cours: Option<String>,
    /// Change à chaque correction : un calcul lancé avant est jeté
    pub generation: u64,
    /// Donner d'abord une réponse rapide aux mains longues à résoudre
    pub rapide: bool,
}

pub use crate::horloge::maintenant;

pub fn dossier_donnees() -> PathBuf {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    var("LABO_POKER_DONNEES")
        .or_else(|| var("APPDATA").map(|a| a.join("LaboPoker")))
        .or_else(|| var("HOME").map(|h| h.join(".labo-poker")))
        .unwrap_or_else(|| PathBuf::from("labo-poker-donnees"))
}

fn nom_sur(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

/// Un même fichier réunit plusieurs résumés quand on s'est réinscrit : le dernier fait foi, les gains
/// s'additionnent. (Ou quand des historiques de tournois différents sont collés bout à bout.)
fn resumes(texte: &str) -> Vec<Resume> {
    let mut debuts: Vec<usize> = texte.match_indices("Winamax Poker - Tournament summary").map(|x| x.0).collect();
    debuts.push(texte.len());
    let mut v: Vec<Resume> = vec![];
    for mut r in debuts.windows(2).filter_map(|d| lire_resume(&texte[d[0]..d[1]])) {
        r.entrees = 1;
        if let Some(k) = v.iter().position(|x| x.tournoi == r.tournoi) {
            let x = v.remove(k);
            r.gain += x.gain;
            r.primes += x.primes;
            r.entrees += x.entrees;
        }
        v.push(r);
    }
    v
}

/// La version 2 ne change que les satellites et les arbres trop gros, la 3 que les coups à plusieurs : le reste est bon.
fn valable(a: &Analyse, t: &Tournoi) -> bool {
    if a.version < 3 && a.decisions.iter().any(|d| d.verdict == Verdict::Indicatif) {
        return false;
    }
    a.version >= 2 || a.version == 1 && !t.satellite() && !a.alertes.iter().any(|x| x.contains("arbre trop gros"))
}

impl Magasin {
    /// Sans disque : la page web se charge de conserver les données.
    pub fn memoire() -> Self {
        let mut reglages = Reglages::default();
        reglages.approfondir = false;
        Self {
            racine: PathBuf::new(),
            reglages,
            tournois: Default::default(),
            analyses: Default::default(),
            index: Default::default(),
            vus: Default::default(),
            par_fichier: Default::default(),
            demandes: Default::default(),
            echecs: Default::default(),
            en_cours: None,
            generation: 0,
            rapide: false,
        }
    }

    /// Lit des historiques fournis par leur contenu. Renvoie le nombre de mains nouvelles.
    pub fn ajoute_textes(&mut self, textes: Vec<(String, String)>, suite: bool) -> usize {
        let avant = self.index.len();
        for (nom, t) in textes {
            let t = t.trim_start_matches('\u{feff}');
            self.par_fichier.insert(PathBuf::from(nom), (lire_mains(t), resumes(t)));
        }
        if !suite {
            self.regroupe();
        }
        self.index.len() - avant.min(self.index.len())
    }

    pub fn retire(&mut self, prefixe: &str) {
        self.par_fichier.retain(|f, _| !f.to_string_lossy().starts_with(prefixe));
        self.regroupe();
        let index = &self.index;
        self.analyses.retain(|id, _| index.contains_key(id));
    }

    pub fn accepte(&self, a: &Analyse) -> bool {
        self.tournoi_de(&a.main).is_some_and(|t| valable(a, &t)) && self.analyses.get(&a.main).is_none_or(|b| b.passe < a.passe)
    }

    pub fn ouvre(racine: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(racine.join("analyses"))?;
        let f = racine.join("reglages.json");
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut reglages: Reglages = match std::fs::read_to_string(&f) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{} illisible : {e}", f.display()))
            })?,
            Err(_) => Default::default(),
        };
        if reglages.cle.len() < 24 {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut b = [0u8; 16];
                getrandom::getrandom(&mut b).expect("générateur aléatoire indisponible");
                reglages.cle = b.iter().map(|x| format!("{x:02x}")).collect();
            }
        }
        let mut s = Self {
            racine,
            reglages,
            tournois: Default::default(),
            analyses: Default::default(),
            index: Default::default(),
            vus: Default::default(),
            par_fichier: Default::default(),
            demandes: Default::default(),
            echecs: Default::default(),
            en_cours: None,
            generation: 0,
            rapide: false,
        };
        s.enregistre_reglages()?;
        for e in std::fs::read_dir(s.racine.join("analyses"))?.flatten() {
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            for l in t.lines() {
                // une ligne tronquée (arrêt brutal) est simplement ignorée ; la dernière version gagne
                if let Ok(a) = serde_json::from_str::<Analyse>(l) {
                    if (1..=VERSION).contains(&a.version) {
                        s.analyses.insert(a.main.clone(), Arc::new(a));
                    }
                }
            }
        }
        Ok(s)
    }

    pub fn enregistre_reglages(&self) -> std::io::Result<()> {
        let f = self.racine.join("reglages.json");
        let tmp = self.racine.join("reglages.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&self.reglages)?)?;
        std::fs::rename(tmp, f)
    }

    pub fn dossiers(&self) -> Vec<PathBuf> {
        let mut v = self.reglages.dossiers.clone();
        for d in dossiers_probables() {
            if !v.contains(&d) {
                v.push(d);
            }
        }
        v
    }

    /// Relit les fichiers nouveaux ou modifiés. Renvoie vrai si quelque chose a changé.
    pub fn actualise(&mut self) -> bool {
        let mut change = false;
        for d in self.dossiers() {
            for f in fichiers(&d) {
                let Ok(date) = std::fs::metadata(&f).and_then(|m| m.modified()) else { continue };
                if self.vus.get(&f) == Some(&date) {
                    continue;
                }
                self.vus.insert(f.clone(), date);
                let Ok(o) = std::fs::read(&f) else { continue };
                let t = decode(&o);
                self.par_fichier.insert(f, (lire_mains(&t), resumes(&t)));
                change = true;
            }
        }
        if change {
            self.regroupe();
        }
        change
    }

    fn regroupe(&mut self) {
        let mut t: HashMap<String, Tournoi> = HashMap::new();
        let nouveau = |id: &str, nom: &str| Tournoi { id: id.into(), nom: nom.into(), mains: vec![], resume: None };
        for (mains, resumes) in self.par_fichier.values() {
            for m in mains {
                let x = t.entry(m.tournoi.clone()).or_insert_with(|| nouveau(&m.tournoi, &m.nom_tournoi));
                x.mains.push(m.clone());
            }
            for r in resumes {
                let x = t.entry(r.tournoi.clone()).or_insert_with(|| nouveau(&r.tournoi, &r.nom));
                x.resume = Some(r.clone());
            }
        }
        t.retain(|_, x| !x.mains.is_empty());
        self.index.clear();
        for x in t.values_mut() {
            x.mains.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
            x.mains.dedup_by(|a, b| a.id == b.id);
            for m in &x.mains {
                self.index.insert(m.id.clone(), x.id.clone());
            }
        }
        self.tournois = t.into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
        let (index, tournois) = (&self.index, &self.tournois);
        self.analyses.retain(|id, a| index.get(id).is_none_or(|t| valable(a, &tournois[t])));
    }

    pub fn corrections(&self, tournoi: &str) -> Corrections {
        self.reglages.corrections.get(tournoi).cloned().unwrap_or_default()
    }

    pub fn tournoi_de(&self, main: &str) -> Option<Arc<Tournoi>> {
        self.tournois.get(self.index.get(main)?).cloned()
    }

    fn analysable(t: &Tournoi) -> bool {
        t.termine(maintenant()) && t.mains[0].places <= 6
    }

    fn faite(&self, id: &str, passe: u8) -> bool {
        self.echecs.contains_key(id) || self.analyses.get(id).is_some_and(|a| a.passe >= passe)
    }

    /// Prochaine main à traiter : demandes de l'utilisateur, puis tournois récents, puis
    /// approfondissement des mains douteuses.
    pub fn prochaine(&mut self) -> Option<(String, u8)> {
        self.prochaine_sauf(&[], false)
    }

    /// `sauf` : mains déjà en cours de calcul ailleurs.
    /// `legere` : aucune main avec du postflop à résoudre, trop gourmand s'il y en a déjà une.
    pub fn prochaine_sauf(&mut self, sauf: &[String], legere: bool) -> Option<(String, u8)> {
        let mut k = 0;
        while let Some((id, p)) = self.demandes.get(k).cloned() {
            let t = self.tournoi_de(&id);
            let lourde = t.as_ref().is_some_and(|t| t.mains.iter().any(|m| m.id == id && m.lourde()));
            if self.rapide && !sauf.contains(&id) && !self.faite(&id, 0) && t.as_ref().is_some_and(|t| Self::analysable(t)) {
                return Some((id, 0)); // la demande reste, pour le calcul complet
            }
            if sauf.contains(&id) || legere && lourde {
                k += 1; // pas maintenant, mais la demande reste
                continue;
            }
            self.demandes.remove(k);
            if !self.faite(&id, p) && t.is_some_and(|t| Self::analysable(&t)) {
                return Some((id, p));
            }
        }
        let seuil = maintenant() - self.reglages.jours_auto * 86400;
        let mut v: Vec<&Arc<Tournoi>> =
            self.tournois.values().filter(|t| Self::analysable(t) && t.mains[0].date >= seuil).collect();
        v.sort_by_key(|t| -t.mains[0].date);
        if self.rapide {
            for t in &v {
                if let Some(m) = t.mains.iter().find(|m| !self.faite(&m.id, 0) && !sauf.contains(&m.id)) {
                    return Some((m.id.clone(), 0));
                }
            }
        }
        for t in &v {
            if let Some(m) = t.mains.iter().find(|m| !self.faite(&m.id, 1) && !sauf.contains(&m.id) && !(legere && m.lourde())) {
                return Some((m.id.clone(), 1));
            }
        }
        if self.reglages.approfondir {
            for t in &v {
                for m in &t.mains {
                    if self.analyses.get(&m.id).is_some_and(|a| a.passe < 2 && merite_mieux(a)) && !legere && !self.faite(&m.id, 2) && !sauf.contains(&m.id) {
                        return Some((m.id.clone(), 2));
                    }
                }
            }
        }
        None
    }

    /// Mains qui n'ont encore aucune réponse, même rapide, dans les tournois récents.
    pub fn muettes(&self) -> usize {
        let seuil = maintenant() - self.reglages.jours_auto * 86400;
        self.tournois.values().filter(|t| Self::analysable(t) && t.mains[0].date >= seuil).flat_map(|t| &t.mains).filter(|m| !self.faite(&m.id, 0)).count()
    }

    /// Mains qu'on pourrait encore analyser : (toutes, dont celles des tournois récents).
    pub fn reste(&self) -> (usize, usize) {
        let seuil = maintenant() - self.reglages.jours_auto * 86400;
        let mut r = (0, 0);
        for t in self.tournois.values().filter(|t| Self::analysable(t)) {
            let n = t.mains.iter().filter(|m| !self.faite(&m.id, 1)).count();
            r.0 += n;
            r.1 += if t.mains[0].date >= seuil { n } else { 0 };
        }
        r
    }

    pub fn ajoute(&mut self, a: Analyse) {
        if let Some(t) = self.index.get(&a.main).filter(|_| !self.racine.as_os_str().is_empty()) {
            let f = self.racine.join("analyses").join(format!("{}.jsonl", nom_sur(t)));
            let r = std::fs::OpenOptions::new().create(true).append(true).open(f).and_then(|mut f| {
                writeln!(f, "{}", serde_json::to_string(&a)?)
            });
            if let Err(e) = r {
                eprintln!("Impossible d'enregistrer l'analyse : {e}");
            }
        }
        self.analyses.insert(a.main.clone(), Arc::new(a));
    }

    /// Oublie les analyses d'un tournoi (corrections modifiées) pour les refaire.
    pub fn oublie(&mut self, tournoi: &str) {
        let Some(t) = self.tournois.get(tournoi).cloned() else { return };
        for m in &t.mains {
            self.analyses.remove(&m.id);
            self.echecs.remove(&m.id);
        }
        if self.racine.as_os_str().is_empty() {
            self.generation += 1;
            self.demandes.extend(t.mains.iter().map(|m| (m.id.clone(), 1)));
            return;
        }
        let _ = std::fs::remove_file(self.racine.join("analyses").join(format!("{}.jsonl", nom_sur(tournoi))));
        self.generation += 1;
        self.demandes.extend(t.mains.iter().map(|m| (m.id.clone(), 1)));
    }

    // ---- vues JSON -----------------------------------------------------------------------

    pub fn vue_tournois(&self) -> Value {
        let mut v: Vec<_> = self.tournois.values().collect();
        v.sort_by_key(|t| -t.mains[0].date);
        json!(v
            .iter()
            .map(|t| {
                let a: Vec<_> = t.mains.iter().filter_map(|m| self.analyses.get(&m.id)).collect();
                let r = t.resume.as_ref();
                json!({
                    "id": t.id, "nom": t.nom, "date": t.mains[0].date,
                    "buyin": r.map(|r| r.buyin.iter().sum::<f64>()).unwrap_or_else(|| montants(&t.mains[0].buyin).iter().sum()),
                    "inscrits": r.map(|r| r.inscrits), "place": r.map(|r| r.place),
                    "gain": r.map(|r| r.gain), "primes": r.map(|r| r.primes), "entrees": r.map(|r| r.entrees),
                    "mains": t.mains.len(), "analysees": a.len(),
                    "echecs": t.mains.iter().filter(|m| self.echecs.contains_key(&m.id)).count(),
                    "perte": a.iter().map(|a| a.perte).sum::<f32>(),
                    "erreurs": a.iter().flat_map(|a| &a.decisions).filter(|d| grave(d.verdict)).count(),
                    "termine": t.termine(maintenant()), "sixmax": t.mains[0].places <= 6,
                })
            })
            .collect::<Vec<_>>())
    }

    pub fn vue_tournoi(&self, id: &str) -> Option<Value> {
        let t = self.tournois.get(id)?;
        let c = self.corrections(id);
        let mains: Vec<Value> = t
            .mains
            .iter()
            .map(|m| {
                let h = &m.joueurs[m.heros];
                let a = self.analyses.get(&m.id);
                json!({
                    "id": m.id, "date": m.date, "niveau": m.niveau, "bb": m.bb, "tapis": h.tapis / m.bb,
                    "position": positions(m.joueurs.len().min(6)).get(m.heros).copied().unwrap_or("?"),
                    "cartes": h.cartes.map(|c| c.map(crate::cartes::ecrire_carte)),
                    "resultat": resultat(m), "plateau": m.plateau.iter().map(|&c| crate::cartes::ecrire_carte(c)).collect::<Vec<_>>(),
                    "perte": a.map(|a| a.perte), "passe": a.map(|a| a.passe),
                    "verdict": a.and_then(|a| pire(a)),
                    "echec": self.echecs.get(&m.id),
                })
            })
            .collect();
        Some(json!({
            "id": t.id, "nom": t.nom, "mains": mains, "resume": t.resume,
            "cadre": t.cadre(&c, self.reglages.structure), "corrections": c,
            "termine": t.termine(maintenant()),
        }))
    }

    pub fn vue_main(&self, id: &str) -> Option<Value> {
        let t = self.tournoi_de(id)?;
        let i = t.mains.iter().position(|m| m.id == id)?;
        let m = &t.mains[i];
        let termine = t.termine(maintenant());
        Some(json!({
            "main": m, "positions": positions(m.joueurs.len().min(6)),
            "tournoi": {"id": t.id, "nom": t.nom},
            "precedente": i.checked_sub(1).map(|k| &t.mains[k].id), "suivante": t.mains.get(i + 1).map(|m| &m.id),
            "analyse": if termine { self.analyses.get(id).cloned() } else { None },
            "echec": self.echecs.get(id), "termine": termine, "resultat": resultat(m),
            "en_cours": self.en_cours.as_deref() == Some(id),
        }))
    }

    pub fn vue_bilan(&self) -> Value {
        #[derive(Default)]
        struct Groupe {
            nb: usize,
            erreurs: usize,
            perte: f32,
            mains: Vec<(f32, String)>,
        }
        let mut fuites: HashMap<(String, String), Groupe> = HashMap::new();
        let mut situations: HashMap<String, (usize, f32)> = HashMap::new();
        let mut verdicts: BTreeMap<String, usize> = BTreeMap::new();
        let mut evolution = vec![];
        let mut ts: Vec<_> = self.tournois.values().collect();
        ts.sort_by_key(|t| t.mains[0].date);
        for t in ts {
            let (mut n, mut p) = (0, 0.0);
            for m in &t.mains {
                let Some(a) = self.analyses.get(&m.id) else { continue };
                n += 1;
                p += a.perte;
                for d in &a.decisions {
                    if d.verdict == Verdict::Indicatif {
                        continue;
                    }
                    *verdicts.entry(serde_json::to_value(d.verdict).unwrap().as_str().unwrap().into()).or_default() += 1;
                    let s = situation(d);
                    let e = situations.entry(s.clone()).or_default();
                    e.0 += 1;
                    e.1 += d.perte;
                    let g = fuites.entry((s, tendance(d).into())).or_default();
                    g.nb += 1;
                    if d.verdict >= Verdict::Imprecision {
                        g.erreurs += 1;
                        g.perte += d.perte;
                        g.mains.push((d.perte, m.id.clone()));
                    }
                }
            }
            if n >= 20 {
                evolution.push(json!({"id": t.id, "nom": t.nom, "date": t.mains[0].date, "mains": n, "perte_100": p / n as f32 * 100.0}));
            }
        }
        let mut f: Vec<_> = fuites.into_iter().filter(|(_, g)| g.erreurs > 0).collect();
        f.sort_by(|a, b| b.1.perte.total_cmp(&a.1.perte));
        json!({
            "fuites": f.into_iter().take(12).map(|((s, t), mut g)| {
                g.mains.sort_by(|a, b| b.0.total_cmp(&a.0));
                let total = situations.get(&s).map_or(0, |x| x.0);
                json!({"situation": s, "tendance": t, "erreurs": g.erreurs, "decisions": total, "perte": g.perte,
                       "mains": g.mains.iter().take(5).map(|m| &m.1).collect::<Vec<_>>()})
            }).collect::<Vec<_>>(),
            "situations": situations.iter().map(|(s, (n, p))| json!({"situation": s, "decisions": n, "perte": p})).collect::<Vec<_>>(),
            "verdicts": verdicts, "evolution": evolution,
        })
    }
}

impl PartialOrd for Verdict {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        let r = |v: &Verdict| match v {
            Verdict::Indicatif => 0,
            Verdict::Parfait => 1,
            Verdict::Correct => 2,
            Verdict::Imprecision => 3,
            Verdict::Erreur => 4,
            Verdict::GrosseErreur => 5,
        };
        Some(r(self).cmp(&r(o)))
    }
}

fn grave(v: Verdict) -> bool {
    v >= Verdict::Erreur
}

fn merite_mieux(a: &Analyse) -> bool {
    a.decisions.iter().any(|d| d.rue > Rue::Preflop && d.verdict >= Verdict::Imprecision)
}

fn pire(a: &Analyse) -> Option<Verdict> {
    a.decisions.iter().map(|d| d.verdict).fold(None, |x: Option<Verdict>, v| match x {
        Some(y) if y >= v => Some(y),
        _ => Some(v),
    })
}

/// Jetons gagnés ou perdus par le héros, en bb.
pub fn resultat(m: &Main) -> f64 {
    let mut mis = vec![[0.0f64; 4]; m.joueurs.len()];
    for (x, j) in mis.iter_mut().zip(&m.joueurs) {
        x[0] = j.blinde;
    }
    for g in &m.gestes {
        mis[g.joueur][g.rue as usize] = g.total;
    }
    // La part d'une mise que personne n'a payée est rendue
    let total: Vec<f64> = mis.iter().map(|x| x.iter().sum()).collect();
    let h = m.heros;
    let autre = (0..total.len()).filter(|&q| q != h).map(|q| total[q]).fold(0.0, f64::max);
    (m.joueurs[h].gagne - total[h].min(autre) - m.joueurs[h].ante) / m.bb
}

fn situation(d: &DecisionVue) -> String {
    match d.rue {
        Rue::Preflop => {
            let t = &d.titre;
            let r = &d.reference;
            if t.starts_with("Ouverture") {
                t.clone()
            } else if t.contains("3-bet") {
                "Face à un 3-bet".into()
            } else if t.contains("surrelance") {
                "Face à une surrelance".into()
            } else if t.contains("limp") {
                "Face à un limp".into()
            } else {
                let _ = r;
                format!("{} face à une ouverture", t.split(' ').next().unwrap_or(""))
            }
        }
        r => {
            let n = ["", "Flop", "Turn", "River"][r as usize];
            if d.cote.is_some() { format!("{n} face à une mise") } else { format!("{n}, à toi d'agir") }
        }
    }
}

/// Dans quel sens va l'erreur.
fn tendance(d: &DecisionVue) -> &'static str {
    let (j, b) = (d.choix[d.jouee].genre.as_str(), d.choix[d.meilleure].genre.as_str());
    let rang = |g: &str| match g {
        "fold" => 0,
        "check" => 1,
        "call" => 1,
        _ => 2,
    };
    match (rang(j), rang(b)) {
        (0, _) => "tu te couches trop",
        (_, 0) => "tu continues trop",
        (1, 2) => "tu n'attaques pas assez",
        (2, 1) => "tu attaques trop",
        _ if j != b => "tu choisis le mauvais type de relance",
        _ => "tu choisis la mauvaise taille",
    }
}

pub fn existe(p: &Path) -> bool {
    p.is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une demande de l'utilisateur attend son tour au lieu d'être perdue.
    #[test]
    fn demande_reportee_et_reinscriptions() {
        let mut m = Magasin::memoire();
        let r = include_str!("../tests/donnees/resume_ko.txt");
        m.ajoute_textes(vec![("a.txt".into(), include_str!("../tests/donnees/main_ko.txt").into()), ("r.txt".into(), format!("{r}\n{r}"))], false);
        let t = m.tournois.values().next().unwrap().clone();
        let x = t.resume.as_ref().unwrap();
        assert_eq!((x.entrees, x.primes), (2, 67.5));
        m.reglages.jours_auto = 0;
        let lourde = t.mains.iter().find(|x| x.lourde()).expect("main avec flop").id.clone();
        m.demandes.push_back((lourde.clone(), 1));
        assert_eq!(m.prochaine_sauf(&[], true), None);
        assert_eq!(m.prochaine_sauf(&[lourde.clone()], false), None);
        assert_eq!(m.prochaine_sauf(&[], false), Some((lourde, 1)));
        assert_eq!(m.reste().1, 0);
        // avec une réponse rapide d'abord, la demande complète reste en file
        m.rapide = true;
        let lourde = t.mains.iter().find(|x| x.lourde()).unwrap().id.clone();
        m.demandes.push_back((lourde.clone(), 1));
        assert_eq!(m.prochaine_sauf(&[], true), Some((lourde.clone(), 0)));
        assert_eq!(m.demandes.len(), 1);
        assert!(m.reste().0 > 0);
    }
}
