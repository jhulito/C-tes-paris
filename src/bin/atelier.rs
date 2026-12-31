//! Outils de fabrication des données embarquées (équités, calibration, charts).
use labo_poker::{cartes::*, icm::*, preflop::*};
use std::sync::Arc;

fn affiche(d: &Decision) {
    let tot: f32 = part_range(&d.range);
    for (a, act) in d.acts.iter().enumerate() {
        let r: Vec<f32> = (0..169).map(|i| d.range[i] * d.strategie[a][i]).collect();
        print!("  {:?} {:.1}%", act, 100.0 * part_range(&r) / tot);
    }
    println!();
}

fn grille(d: &Decision) {
    for l in 0..13 {
        for c in 0..13 {
            let i = l * 13 + c;
            let f = 1.0 - d.strategie[0][i];
            print!("{:>4}{:3.0} ", nom_classe(i), f * 100.0);
        }
        println!();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("equites") => std::fs::write("data/equites.bin", labo_poker::equites::calcule_equites()).unwrap(),
        Some("rfi") => {
            let bb: f64 = a[2].parse().unwrap();
            let it: usize = a[3].parse().unwrap();
            for p in 0..5 {
                let mut ligne = vec![Act::Fold; p + 1];
                ligne[p] = if p == 4 { Act::Fold } else { Act::Fold };
                let cfg = Config { tapis: vec![bb; 6], ligne, ..Default::default() };
                let t = std::time::Instant::now();
                let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
                s.resout(it);
                let d = s.decisions();
                print!("{} noeuds={} {:?} expl={:.4?}", ["LJ", "HJ", "CO", "BTN", "SB"][p], s.nb_noeuds(), t.elapsed(), s.exploitabilite().iter().fold(0.0f64, |a, &b| a.max(b)));
                affiche(&d[0]);
                if a.len() > 4 { grille(&d[0]); }
            }
        }
        Some("chrono") => {
            // vitesse postflop : BTN contre BB, pot relancé, à plusieurs profondeurs
            use labo_poker::postflop::*;
            for bb in a[2..].iter().map(|x| x.parse::<f64>().unwrap()) {
                let ligne = vec![Act::Fold, Act::Fold, Act::Fold, Act::Raise(2.1), Act::Fold, Act::Call(2.1)];
                let mut s = Solver::new(Config { tapis: vec![bb; 6], ligne, ..Default::default() }, Arc::new(Modele::jetons(1.0, 0.5)));
                s.resout(200);
                let i = s.issue(&s.decisions()).unwrap();
                let (btn, bbr) = (range_combos(&i.ranges[0].1), range_combos(&i.ranges[1].1));
                for (f, n) in [("Ks7d2c", Finesse::Rapide), ("Ks7d2c", Finesse::Minimale), ("Ks7d2c", Finesse::Eclair), ("Ks7d2c", Finesse::Survol)] {
                    let p: Vec<u8> = (0..3).map(|k| lire_carte(&f[2 * k..2 * k + 2]).unwrap()).collect();
                    let d = Demande { plateau: &p, ranges: [&bbr, &btn], pot: 545, effectif: ((bb - 2.225) * 100.0) as i32, gains: None, ligne: &[], finesse: n, agresseur_oop: false };
                    let (mut j, _) = construit(&d).unwrap();
                    println!("{bb}bb {f} {n:?} Mo={:?}", (j.memory_usage().0 >> 20, j.memory_usage().1 >> 20));
                    if std::env::var("MEM").is_ok() { continue; }
                    let t = std::time::Instant::now();
                    let e = resout(&mut j, 0.02, 100, 4 << 30, std::time::Duration::from_secs(30), &|| false, |_| {});
                    println!("{bb}bb {f} {n:?} {:?} Mo={} {:?}", e, j.memory_usage().0 >> 20, t.elapsed());
                }
            }
        }
        Some("spot") => {
            // spot <bb> <prime> <icm 0/1> : BTN face à une ouverture UTG ; EV de quelques mains
            let (bb, prime, icm): (f64, f64, bool) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4] == "1");
            let m = if icm {
                Modele::icm(echelle_gains(1500, 6000.0, Default::default()), 1300, bb, 6.0 * bb, 0.5).avec_primes(1300.0 * prime)
            } else {
                Modele::jetons((4.0 + prime) / 100.0, 0.5)
            };
            let ligne = vec![Act::Raise(2.1), Act::Fold, Act::Fold, Act::Fold];
            let cfg = Config { tapis: vec![bb; 6], primes: vec![prime; 6], ligne, ..Default::default() };
            let mut s = Solver::new(cfg, Arc::new(m));
            s.resout(300);
            for d in s.decisions() {
                if d.joueur != 0 && d.joueur != 3 { continue; }
                affiche(&d);
                for n in ["AA", "KK", "QQ", "AKs", "AQo", "99", "76s", "A5s"] {
                    let k = (0..169).find(|&k| nom_classe(k) == n).unwrap();
                    print!("  {n}");
                    for x in 0..d.acts.len() { print!(" {:.0}%/{:.2}", d.strategie[x][k] * 100.0, d.ev[x][k]); }
                }
                println!();
            }
            println!("ev {:.2?}", s.ev_joueurs());
        }
        Some("vitesse") => {
            // iterations par seconde et convergence, avec ou sans compression 16 bits
            use labo_poker::postflop::*;
            use postflop_solver::*;
            let bb: f64 = a[2].parse().unwrap();
            let ligne = vec![Act::Fold, Act::Fold, Act::Fold, Act::Raise(2.1), Act::Fold, Act::Call(2.1)];
            let mut s = Solver::new(Config { tapis: vec![bb; 6], ligne, ..Default::default() }, Arc::new(Modele::jetons(1.0, 0.5)));
            s.resout(100);
            let i = s.issue(&s.decisions()).unwrap();
            let (btn, bbr) = (range_combos(&i.ranges[0].1), range_combos(&i.ranges[1].1));
            let p: Vec<u8> = ["Ks", "7d", "2c"].iter().map(|x| lire_carte(x).unwrap()).collect();
            for comp in [false, true] {
                let d = Demande { plateau: &p, ranges: [&bbr, &btn], pot: 545, effectif: ((bb - 2.225) * 100.0) as i32, gains: None, ligne: &[], finesse: Finesse::Eclair, agresseur_oop: false };
                let (mut j, _) = construit(&d).unwrap();
                j.allocate_memory(comp);
                let t = std::time::Instant::now();
                for k in 0..40 {
                    solve_step(&j, k);
                    if k % 10 == 9 { println!("comp {comp} it {} {:?} expl {:.4}", k + 1, t.elapsed(), compute_exploitability(&j) / 545.0); }
                }
            }
        }
        Some("position") => {
            // valeurs de `tournoi::EV_POSITION`
            let bb: f64 = a[2].parse().unwrap();
            let mut s = Solver::new(Config { tapis: vec![bb; 6], ligne: vec![Act::Fold], ..Default::default() }, Arc::new(Modele::jetons(1.0, 0.5)));
            s.resout(500);
            println!("{:.3?}", s.ev_joueurs());
        }
        Some("lire") => {
            for f in &a[2..] {
                let t = labo_poker::winamax::decode(&std::fs::read(f).unwrap());
                let m = labo_poker::winamax::lire_mains(&t);
                let r = labo_poker::winamax::lire_resume(&t);
                println!("{} mains={}/{} joueurs={:?} resume={:?}", f.rsplit('/').next().unwrap(), m.len(), t.matches("HandId").count(), m.first().map(|m| m.joueurs.len()), r.map(|r| (r.buyin, r.inscrits, r.place, r.gain, r.primes, r.niveaux.len())));
                for x in &m {
                    let mis: f64 = x.joueurs.iter().map(|j| j.gagne).sum();
                    if mis <= 0.0 { println!("  ? main {} sans gagnant", x.id); }
                }
            }
        }
        Some("main") => {
            let t = labo_poker::winamax::decode(&std::fs::read(&a[2]).unwrap());
            let mains = labo_poker::winamax::lire_mains(&t);
            let resume = a.get(3).and_then(|f| labo_poker::winamax::lire_resume(&labo_poker::winamax::decode(&std::fs::read(f).unwrap())));
            let t = labo_poker::tournoi::Tournoi { id: "x".into(), nom: mains[0].nom_tournoi.clone(), mains, resume };
            let corr = Default::default();
            let cadre = t.cadre(&corr, Default::default());
            for m in &t.mains {
                let o = labo_poker::analyse::Options { passe: 1, memoire_max: 6 << 30, economie: std::env::var("ECO").ok().map(|x| x.parse().unwrap()), ..labo_poker::analyse::Options::new(1, 0) };
                match labo_poker::analyse::analyse(&t, m, &cadre, &corr, &o) {
                    Ok(x) => {
                        println!("== {} perte {:.2} bb en {} ms {:?} {:?}", x.main, x.perte, x.duree_ms, x.infos, x.alertes);
                        for d in x.decisions {
                            println!("- {} [{}] {:?} perte {:.2} precision {:?}", d.titre, d.main, d.verdict, d.perte, d.precision);
                            for (i, c) in d.choix.iter().enumerate() {
                                println!("   {}{} {:.0}% ev {:.2} (range {:.0}%)", if i == d.jouee { ">" } else { " " }, c.nom, c.freq * 100.0, c.ev, c.freq_range * 100.0);
                            }
                            for t in d.textes { println!("   . {t}"); }
                        }
                    }
                    Err(e) => println!("== {} : {e}", m.id),
                }
            }
        }
        Some("vif") => {
            use labo_poker::{analyse::*, winamax::*};
            let n: usize = a[3].parse().unwrap();
            let mut m = labo_poker::magasin::Magasin::memoire();
            let v: Vec<(String, String)> = std::fs::read_dir(&a[2]).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), decode(&std::fs::read(e.path()).unwrap()))).collect();
            m.ajoute_textes(v, false);
            let mut l = vec![];
            for t in m.tournois.values() {
                for x in &t.mains {
                    let Some(i) = x.gestes.iter().position(|g| g.rue > Rue::Preflop && g.joueur == x.heros) else { continue };
                    let hors = x.gestes.iter().filter(|g| g.rue == Rue::Preflop && g.coup == Coup::Fold).count();
                    if x.gestes[i].rue != Rue::Flop || x.joueurs.len() - hors != 2 { continue }
                    let agr = x.gestes[..i].iter().rev().find(|g| g.coup == Coup::Relance).map(|g| g.joueur);
                    if x.gestes[i - 1].rue != Rue::Flop && agr != Some(x.heros) { continue }
                    let mut x = x.clone();
                    x.gestes.truncate(i + 1);
                    x.plateau.truncate(3);
                    l.push((t.clone(), x));
                }
            }
            l.sort_by(|x, y| x.1.id.cmp(&y.1.id));
            eprintln!("{} flops", l.len());
            let pas = (l.len() / n).max(1);
            let sortie = std::sync::Mutex::new(());
            let instinct = instinct_de_travail();
            let passe: u8 = a[4].parse().unwrap();
            let eco: Option<u64> = a.get(5).map(|x| x.parse().unwrap()).filter(|&x| x > 0);
            let (part, sur): (usize, usize) = (a.get(6).map_or(0, |x| x.parse().unwrap()), a.get(7).map_or(1, |x| x.parse().unwrap()));
            for (_, (t, x)) in l.iter().step_by(pas).take(n).enumerate().filter(|(k, _)| k % sur == part) {
                let c = Default::default();
                let o = Options { economie: eco, instinct: instinct.as_ref(), ..Options::new(passe, 3 << 30) };
                let t0 = std::time::Instant::now();
                let r = analyse(t, x, &t.cadre(&c, Default::default()), &c, &o);
                let _g = sortie.lock();
                match r {
                    Ok(r) => println!("{}", serde_json::json!({"s": t0.elapsed().as_secs_f64(), "d": r.decisions.iter().find(|d| d.rue > Rue::Preflop), "id": x.id})),
                    Err(e) => println!("{}", serde_json::json!({"id": x.id, "e": e})),
                }
            }
        }
        // apprend <savoir.bin> <releve.csv...> : réunit les relevés de « ecole »
        Some("apprend") => {
            use labo_poker::instinct::*;
            let mut flops: Vec<Vec<Exemple>> = vec![];
            for f in &a[3..] {
                let t = std::fs::read_to_string(f).unwrap();
                let n = t.matches("#\n").count();
                flops.extend(t.split("#\n").take(n).map(|b| {
                    b.lines()
                        .map(|l| {
                            let v: Vec<f32> = l.split(',').map(|x| x.parse().unwrap()).collect();
                            Exemple { x: Indices { e: v[0], h: v[1], c: v[2], position: v[3], s: v[4], agresseur: v[5], m: v[6], couleur: v[7], paire: v[8], suite: v[9], rang: v[12], forme: [Forme { etale: v[13], forte: v[15] }, Forme { etale: v[14], forte: v[16] }] }, y: v[10], poids: v[11] }
                        })
                        .collect::<Vec<_>>()
                }).filter(|v| !v.is_empty()));
            }
            // courbe d'apprentissage : l'erreur sur chaque flop est mesurée avant de l'apprendre
            let mut s = Savoir::default();
            let (mut p, mut e) = (s.poids(), vec![]);
            for (k, f) in flops.iter().enumerate() {
                let l = Savoir::lecon(f, &p);
                e.push(l.erreurs);
                s.ajoute(&l);
                if k % 5 == 4 { p = s.poids() }
            }
            for c in e.chunks(e.len().div_ceil(8)) { print!("{:.1} % ", 100.0 * c.iter().sum::<f32>() / c.len() as f32) }
            println!("({} flops)", flops.len());
            std::fs::write(&a[2], s.octets()).unwrap();
        }
        // relit <historiques> <dossier de relevés> <part> <sur> : apprend de tous les flops à deux
        // joueurs d'historiques réels, même ceux où le héros s'était couché. Un relevé par main.
        Some("relit") => {
            use labo_poker::{analyse::*, winamax::*};
            let mut m = labo_poker::magasin::Magasin::memoire();
            let v: Vec<(String, String)> = std::fs::read_dir(&a[2]).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), decode(&std::fs::read(e.path()).unwrap()))).collect();
            m.ajoute_textes(v, false);
            let mut l = vec![];
            for t in m.tournois.values() {
                for x in &t.mains {
                    let hors = x.gestes.iter().filter(|g| g.rue == Rue::Preflop && g.coup == Coup::Fold).count();
                    if x.plateau.len() < 3 || x.joueurs.len() - hors != 2 { continue }
                    let premier = |p: Option<usize>| x.gestes.iter().position(|g| g.rue == Rue::Flop && p.is_none_or(|p| g.joueur == p));
                    let Some(i) = premier(Some(x.heros)).or(premier(None)) else { continue };
                    let mut x = x.clone();
                    let sien = x.gestes[i].joueur == x.heros;
                    x.heros = x.gestes[i].joueur;
                    x.gestes.truncate(i + 1);
                    x.plateau.truncate(3);
                    if !sien {
                        // seules les ranges comptent : ses cartes ne servent qu'à poser la question
                        let mut c = (0..52).filter(|c| !x.plateau.contains(c));
                        x.joueurs[x.heros].cartes = Some([c.next().unwrap(), c.next().unwrap()]);
                    }
                    l.push((t.clone(), x, sien));
                }
            }
            // les mains du joueur d'abord
            l.sort_by(|x, y| (!x.2, &x.1.id).cmp(&(!y.2, &y.1.id)));
            let (part, sur): (usize, usize) = (a[4].parse().unwrap(), a[5].parse().unwrap());
            let modele = instinct_de_travail();
            eprintln!("{} flops, dont {} au joueur", l.len(), l.iter().filter(|x| x.2).count());
            for (_, (t, x, sien)) in l.iter().enumerate().filter(|(k, _)| k % sur == part) {
                let f = format!("{}/{}.csv", a[3], x.id);
                if std::path::Path::new(&f).exists() { continue }
                let c = Default::default();
                let ecrit = |v: Vec<labo_poker::instinct::Exemple>| releve_csv(&f, &v);
                let o = Options { apprend: Some(&ecrit), economie: Some(180), instinct: modele.as_ref(), ..Options::new(9, 1500 << 20) };
                let t0 = std::time::Instant::now();
                match analyse(t, x, &t.cadre(&c, Default::default()), &c, &o) {
                    Ok(r) => println!("{}", serde_json::json!({"s": t0.elapsed().as_secs_f64(), "sien": sien, "d": r.decisions.iter().find(|d| d.rue == Rue::Flop), "id": x.id})),
                    Err(e) => println!("{}", serde_json::json!({"id": x.id, "e": e})),
                }
            }
        }
        // ecole <graine> <nombre> <releve.csv> : flops fictifs variés, pour apprendre
        Some("ecole") => {
            use labo_poker::{analyse::*, question::*};
            let mut g: u64 = a[2].parse::<u64>().unwrap() * 7919 + 13;
            let mut u = || {
                g ^= g << 13;
                g ^= g >> 7;
                g ^= g << 17;
                (g >> 11) as f64 / (1u64 << 53) as f64
            };
            let pos = positions(6);
            let modele = instinct_de_travail();
            let mut fait = 0;
            while fait < a[3].parse::<usize>().unwrap() {
                let bb = 10.0 * (8.0f64).powf(u());
                let (p, q) = ((u() * 5.0) as usize, (u() * 6.0) as usize);
                if p == q || (q != 5 && q < p) { continue }
                let c = |qui: usize, coup: &str| Coupe { rue: "preflop".into(), qui: pos[qui].into(), coup: coup.into(), montant: None, unite: None };
                let mut coups = vec![c(p, "relance"), c(q, "call")];
                if u() < 0.2 { coups = vec![c(p, "relance"), c(q, "relance"), c(p, "call")] }
                let mut paquet: Vec<u8> = (0..52).collect();
                for i in 0..5 { let j = i + (u() * (52 - i) as f64) as usize; paquet.swap(i, j); }
                let q = Question {
                    heros: pos[q].into(),
                    cartes: format!("{}{}", ecrire_carte(paquet[3]), ecrire_carte(paquet[4])),
                    plateau: paquet[..3].iter().map(|x| ecrire_carte(*x)).collect(),
                    tapis: pos.iter().map(|p| (p.to_string(), bb * (0.6 + 0.8 * u()))).collect(),
                    moment: if u() < 0.6 { "jetons" } else { ["debut", "milieu", "bulle"][(u() * 3.0) as usize] }.into(),
                    coups,
                    ..Default::default()
                };
                let Ok(s) = construit(&q) else { continue };
                let t0 = std::time::Instant::now();
                let ecrit = |v: Vec<labo_poker::instinct::Exemple>| releve_csv(&a[4], &v);
                let o = Options { apprend: Some(&ecrit), economie: Some(180), instinct: modele.as_ref(), ..Options::new(9, 1500 << 20) };
                let r = analyse(&s.tournoi, &s.main, &s.tournoi.cadre(&s.corrections, Default::default()), &s.corrections, &o);
                fait += 1;
                println!("{} {bb:.0} bb {:?} {:.0} s", q.plateau.concat(), r.map(|r| r.alertes), t0.elapsed().as_secs_f64());
            }
        }
        // plusieurs <historiques> <part> <sur> <nombre max> : vraies décisions à 3 joueurs et plus, réponse rapide contre calcul long
        Some("plusieurs") => {
            use labo_poker::{analyse::*, winamax::*};
            let mut m = labo_poker::magasin::Magasin::memoire();
            let v: Vec<(String, String)> = std::fs::read_dir(&a[2]).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), decode(&std::fs::read(e.path()).unwrap()))).collect();
            m.ajoute_textes(v, false);
            let mut l = vec![];
            for t in m.tournois.values() {
                for x in &t.mains {
                    // première décision du joueur après le flop, s'ils sont encore 3 ou plus
                    let Some(i) = x.gestes.iter().position(|g| g.rue == Rue::Flop && g.joueur == x.heros) else { continue };
                    let partis = x.gestes[..i].iter().filter(|g| g.coup == Coup::Fold).count();
                    if x.joueurs.len() - partis < 3 { continue }
                    let mut x = x.clone();
                    x.gestes.truncate(i + 1);
                    x.plateau.truncate(3);
                    l.push((t.clone(), x));
                }
            }
            l.sort_by(|x, y| x.1.id.cmp(&y.1.id));
            let (part, sur, max): (usize, usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap());
            println!("{} mains", l.len());
            for (_, (t, x)) in l.iter().enumerate().filter(|(k, _)| k % sur == part).take(max) {
                let c = Default::default();
                let cadre = t.cadre(&c, Default::default());
                let r: Vec<Analyse> = [0, 2].iter().map(|&p| analyse(t, x, &cadre, &c, &Options::new(p, 2 << 30)).unwrap()).collect();
                let [a, b] = [0, 1].map(|k| r[k].decisions.iter().find(|d| d.rue == Rue::Flop));
                let (Some(a), Some(b)) = (a, b) else { println!("{} rien : {:?}", x.id, r[1].alertes); continue };
                let mieux = b.choix[b.meilleure].ev;
                let perte: f32 = a.choix.iter().zip(&b.choix).map(|(x, y)| x.freq * (mieux - y.ev)).sum::<f32>() / b.pot;
                let f = |d: &DecisionVue| d.choix.iter().map(|c| format!("{} {:.0} ({:.2})", c.nom, 100.0 * c.freq, c.ev)).collect::<Vec<_>>().join(" | ");
                println!("{} | {} {} | {} ms, {} ms | perte {:.2} %\n   {}\n   {}", b.titre, b.main, x.plateau.iter().map(|c| ecrire_carte(*c)).collect::<String>(), r[0].duree_ms, r[1].duree_ms, 100.0 * perte, f(a), f(b));
            }
        }
        // plusieurs-apprend <sortie> <première graine> <pas> <secondes> <tours> : situations fictives à 3 joueurs et plus, versées dans l'acquis
        Some("plusieurs-apprend") => {
            use labo_poker::multi;
            let (mut g, pas): (u64, u64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
            let mut acquis = multi::Acquis::default();
            let t = std::time::Instant::now();
            let mut n = 0;
            while t.elapsed().as_secs() < a[5].parse().unwrap() {
                let s = fictive(g);
                g += pas;
                let Some(s) = s else { continue };
                let gain = |i: usize, t: &[f64], _: &[usize]| t[i] - s.tapis;
                let mut m = multi::Solveur::new(&s.partie(&gain, None));
                if m.nb_noeuds() > 9000 { continue }
                m.itere(a[6].parse().unwrap());
                m.enseigne(&mut acquis);
                n += 1;
                if n % 10 == 0 {
                    let o: Vec<u8> = acquis.sommes.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
                    std::fs::write(&a[2], o).unwrap();
                    println!("{n} situations, graine {g}, {:.0} s", t.elapsed().as_secs_f64());
                }
            }
        }
        // fusionne <sortie> <morceaux...> : réunit des apprentissages
        Some("fusionne") => {
            let mut q = labo_poker::multi::Acquis::default();
            for f in &a[3..] {
                let o = std::fs::read(f).unwrap();
                q.sommes.iter_mut().flatten().zip(o.chunks(4)).for_each(|(x, y)| *x += f32::from_le_bytes(y.try_into().unwrap()));
            }
            println!("{:.0} % des cases vues", 100.0 * q.sommes.iter().filter(|x| x.iter().sum::<f32>() > 1e-4).count() as f64 / q.sommes.len() as f64);
            std::fs::write(&a[2], q.octets()).unwrap();
        }
        // juge <acquis> <graine> <tours de référence> <tours...> : avec et sans acquis, contre un calcul long
        Some("juge") => {
            use labo_poker::multi;
            let acquis = multi::Acquis::lit(&std::fs::read(&a[2]).unwrap()).unwrap();
            let Some(s) = fictive(a[3].parse().unwrap()) else { return };
            let gain = |i: usize, t: &[f64], _: &[usize]| t[i] - s.tapis;
            let long: usize = a[4].parse().unwrap();
            let mut r = multi::Solveur::new(&s.partie(&gain, None));
            if r.nb_noeuds() > 5000 { return }
            r.itere(long);
            let r = r.vue(0, 1).unwrap();
            let n = r.mains.len();
            let tot: f32 = r.presence.iter().sum();
            for (nom, q) in [("sans", None), ("avec", Some(&acquis))] {
                let mut m = multi::Solveur::new(&s.partie(&gain, q));
                let mut fait = 0;
                for t in &a[5..] {
                    let t: usize = t.parse().unwrap();
                    m.itere(t - fait);
                    fait = t;
                    let v = m.vue(0, 1).unwrap();
                    let (mut perte, mut dev) = (0.0, 0.0);
                    for h in 0..n {
                        let mieux = (0..r.coups.len()).map(|a| r.ev[a * n + h]).fold(f32::MIN, f32::max);
                        let vrai: f32 = (0..r.coups.len()).map(|a| r.strategie[a * n + h] * r.ev[a * n + h]).sum();
                        let dit: f32 = (0..r.coups.len()).map(|a| v.strategie[a * n + h] * v.ev[a * n + h]).sum();
                        dev += r.presence[h] * (vrai - dit).abs();
                        perte += (0..r.coups.len()).map(|a| r.presence[h] * v.strategie[a * n + h] * (mieux - r.ev[a * n + h])).sum::<f32>();
                    }
                    println!("{nom} {t} {:.3} {:.3}", 100.0 * perte / tot / s.pot as f32, 100.0 * dev / tot / s.pot as f32);
                }
            }
        }
        // demande <question en JSON> [passe] : ce que répondrait l'application
        Some("demande") => {
            use labo_poker::analyse::*;
            let q: labo_poker::question::Question = serde_json::from_str(&a[2]).unwrap();
            let s = labo_poker::question::construit(&q).unwrap();
            let o = Options::new(a.get(3).map_or(1, |x| x.parse().unwrap()), 2 << 30);
            let r = analyse(&s.tournoi, &s.main, &s.tournoi.cadre(&s.corrections, Default::default()), &s.corrections, &o).unwrap();
            let d = r.decisions.last().unwrap();
            println!("{} {} équité {:?} pot {:.2} : {}", d.titre, d.main, d.equite, d.pot, d.choix.iter().map(|c| format!("{} {:.0} % ({:.2})", c.nom, 100.0 * c.freq, c.ev)).collect::<Vec<_>>().join(" | "));
        }
        // multi <plateau> <pot> <tapis> <tours> : le solver à plusieurs contre l'exact, à deux joueurs
        Some("multi") => {
            use labo_poker::{multi, postflop::*};
            let p: Vec<u8> = (0..a[2].len() / 2).map(|k| lire_carte(&a[2][2 * k..2 * k + 2]).unwrap()).collect();
            let (pot, tapis): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
            let cfg = Config { tapis: vec![30.0; 6], ligne: vec![Act::Fold, Act::Fold, Act::Fold, Act::Fold, Act::Raise(2.5), Act::Call(2.5)], ..Default::default() };
            let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
            s.resout(200);
            let mut r: Vec<_> = s.issue(&s.decisions()).unwrap().ranges;
            r.sort_by_key(|(p, _)| rang_postflop(6, *p));
            let c = [range_combos(&r[0].1), range_combos(&r[1].1)];
            let d = Demande { plateau: &p, ranges: [&c[0], &c[1]], pot: (pot * 100.0) as i32, effectif: (tapis * 100.0) as i32, gains: None, ligne: &[], finesse: Finesse::Minimale, agresseur_oop: true };
            let t = std::time::Instant::now();
            let (mut j, _) = construit(&d).unwrap();
            let e = resout(&mut j, 0.004, 300, 6 << 30, std::time::Duration::from_secs(100), &|| false, |_| {}).unwrap();
            println!("exact {:.2} % en {:?}", 100.0 * e, t.elapsed());
            let gain = |i: usize, t: &[f64], _: &[usize]| t[i] - tapis;
            for ligne in [vec![], vec![multi::Jeu::Check]] {
                let partie = multi::Partie { plateau: &p, joueurs: (0..2).map(|q| multi::Joueur { tapis, range: c[q].clone() }).collect(), pot, ligne: ligne.clone(), utilite: &gain, acquis: None };
                let t = std::time::Instant::now();
                let mut m = multi::Solveur::new(&partie);
                j.back_to_root();
                if !ligne.is_empty() { j.play(0) }
                j.cache_normalized_weights();
                let q = j.current_player();
                let acts = j.available_actions();
                let (nh, w) = (j.private_cards(q).len(), j.normalized_weights(q).to_vec());
                let (ev, st) = (j.expected_values_detail(q), j.strategy());
                // le coup de l'arbre exact le plus proche
                let vers = |c: &multi::Jeu| match c {
                    multi::Jeu::Mise(x) | multi::Jeu::Tapis(x) => (0..acts.len()).filter_map(|a| match acts[a] {
                        postflop_solver::Action::Bet(y) | postflop_solver::Action::AllIn(y) => Some((a, (y as f64 - 100.0 * x).abs())), _ => None }).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0,
                    _ => 0,
                };
                let mieux: Vec<f32> = (0..nh).map(|h| (0..acts.len()).map(|a| ev[a * nh + h]).fold(f32::MIN, f32::max)).collect();
                let tot: f32 = w.iter().sum();
                let mut fait = 0;
                for cible in [1usize, 4, 16].map(|k| a[5].parse::<usize>().unwrap() * k) {
                    m.itere(cible - fait);
                    fait = cible;
                    let dt = t.elapsed();
                    let v = m.vue(ligne.len(), 300).unwrap();
                    let ici: std::collections::HashMap<_, _> = v.mains.iter().enumerate().map(|(k, m)| (*m, k)).collect();
                    let (mut perte, mut sienne, mut dev, mut deq, mut moy) = (0.0, 0.0, 0.0, 0.0, [0.0; 2]);
                    let mut fr = vec![[0.0f32; 2]; acts.len()];
                    let eq = j.equity(q);
                    for (h, m) in j.private_cards(q).iter().enumerate() {
                        let k = ici[m];
                        let n = v.mains.len();
                        let (mut a1, mut a2) = (0.0, 0.0);
                        for a in 0..acts.len() {
                            let x: f32 = (0..v.coups.len()).filter(|&b| vers(&v.coups[b]) == a).map(|b| v.strategie[b * n + k]).sum();
                            fr[a][0] += w[h] * st[a * nh + h] / tot;
                            fr[a][1] += w[h] * x / tot;
                            perte += w[h] * x * (mieux[h] - ev[a * nh + h]);
                            sienne += w[h] * st[a * nh + h] * (mieux[h] - ev[a * nh + h]);
                            a1 += st[a * nh + h] * ev[a * nh + h] / 100.0;
                        }
                        for b in 0..v.coups.len() { a2 += v.strategie[b * n + k] * v.ev[b * n + k] }
                        dev += w[h] * (a1 - a2).powi(2);
                        moy[0] += w[h] * a1 / tot;
                        moy[1] += w[h] * a2 / tot;
                        deq += w[h] * (eq[h] - v.equite[k]).abs();
                    }
                    let f = |x: f32| 100.0 * x / tot / pot as f32;
                    println!("{ligne:?} {fait} tours {dt:?} {} nœuds : perte {:.2} (exact {:.2}) % du pot, EV {:.2}/{:.2}, écart type EV {:.1} %, écart d'équité {:.3}, fréquences {}", m.nb_noeuds(), f(perte) / 100.0, f(sienne) / 100.0, moy[0], moy[1], 100.0 * (dev / tot).sqrt() / pot as f32, deq / tot,
                        fr.iter().zip(&acts).map(|(f, a)| format!("{a:?} {:.0}/{:.0}", 100.0 * f[0], 100.0 * f[1])).collect::<Vec<_>>().join(", "));
                }
            }
        }
        // trois <flop> <bb> <tours...> : BTN ouvre, SB et BB paient ; stabilité et vitesse
        Some("trois") => {
            use labo_poker::{multi, postflop::*};
            let p: Vec<u8> = (0..a[2].len() / 2).map(|k| lire_carte(&a[2][2 * k..2 * k + 2]).unwrap()).collect();
            let bb: f64 = a[3].parse().unwrap();
            let cfg = Config { tapis: vec![bb; 6], ligne: vec![Act::Fold, Act::Fold, Act::Fold, Act::Raise(2.0), Act::Call(2.0), Act::Call(2.0)], ..Default::default() };
            let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
            s.resout(200);
            let mut r: Vec<_> = s.issue(&s.decisions()).unwrap().ranges;
            r.sort_by_key(|(p, _)| rang_postflop(6, *p));
            let tapis = bb - 2.125;
            let gain = |i: usize, t: &[f64], _: &[usize]| t[i] - tapis;
            use multi::Jeu::*;
            for ligne in [vec![], vec![Check, Check], vec![Check, Check, Mise(3.4)]] {
                let partie = multi::Partie { plateau: &p, joueurs: r.iter().map(|x| multi::Joueur { tapis, range: range_combos(&x.1) }).collect(), pot: 6.75, ligne: ligne.clone(), utilite: &gain, acquis: None };
                let mut m = multi::Solveur::new(&partie);
                let mut fait = 0;
                let mut vues: Vec<multi::Vue> = vec![];
                let mut temps = vec![];
                for t in &a[4..] {
                    let t: usize = t.parse().unwrap();
                    let d = std::time::Instant::now();
                    m.itere(t - fait);
                    fait = t;
                    temps.push(format!("{t} : {:.1?}", d.elapsed()));
                    vues.push(m.vue(ligne.len(), 1).unwrap());
                }
                println!("{ligne:?} {} nœuds, mains {:?}, {}", m.nb_noeuds(), r.iter().map(|x| range_combos(&x.1).iter().filter(|x| **x > 0.003).count()).collect::<Vec<_>>(), temps.join(", "));
                let f = vues.last().unwrap();
                let n = f.mains.len();
                let tot: f32 = f.presence.iter().sum();
                for v in &vues {
                    let (mut perte, mut fr) = (0.0, vec![0.0; f.coups.len()]);
                    for h in 0..n {
                        let mieux = (0..f.coups.len()).map(|a| f.ev[a * n + h]).fold(f32::MIN, f32::max);
                        for a in 0..f.coups.len() {
                            perte += f.presence[h] * v.strategie[a * n + h] * (mieux - f.ev[a * n + h]);
                            fr[a] += v.strategie[a * n + h] * f.presence[h] / tot;
                        }
                    }
                    println!("  perte {:.2} % du pot ; {}", 100.0 * perte / tot / 6.75, fr.iter().zip(&f.coups).map(|(f, c)| format!("{c:?} {:.0} %", 100.0 * f)).collect::<Vec<_>>().join(", "));
                }
            }
        }
        // calibre <csv> [premier flop] [spr...]
        Some("calibre") => calibre(&a[2], a.get(3).map_or(0, |x| x.parse().unwrap()), &a.get(4..).unwrap_or(&[]).iter().map(|x| x.parse().unwrap()).collect::<Vec<f64>>()),
        Some("ranges") => {
            let c = ranges();
            std::fs::write("data/ranges.json", serde_json::to_string(&c).unwrap()).unwrap();
            println!("{} charts", c.len());
        }
        _ => eprintln!("usage : atelier equites | calibre <csv> | ranges | rfi <bb> <iterations> | spot | lire | main | chrono"),
    }
}

/// Résout des flops types et mesure, classe par classe, l'écart entre la part du pot obtenue et
/// l'équité brute. Une ligne CSV par (contexte, profondeur, flop, joueur, classe).
fn calibre(sortie: &str, premier: usize, sprs: &[f64]) {
    let sprs = if sprs.is_empty() { &[1.0, 2.5, 5.0, 10.0][..] } else { sprs };
    use labo_poker::postflop::*;
    use std::io::Write;
    let flops = [
        "Kd8h3c", "Ac9c4d", "8s7d5s", "QhJd5h", "7c7h3d", "KsQs6d", "Jh8h6c", "9h6d2c", "AhKd7s", "Td9s4d", "Qc7d2s", "5d4h2d",
    ];
    // (nom, ligne préflop, index du joueur OOP dans l'issue, agresseur OOP)
    let btn_bb = |x: f64| vec![Act::Fold, Act::Fold, Act::Fold, Act::Raise(x), Act::Fold, Act::Call(x)];
    let hj_btn = |x: f64| vec![Act::Fold, Act::Raise(x), Act::Fold, Act::Call(x), Act::Fold, Act::Fold];
    let sb_bb = |x: f64| vec![Act::Fold, Act::Fold, Act::Fold, Act::Fold, Act::Raise(x), Act::Call(x)];
    let mut f = std::fs::File::create(sortie).unwrap();
    writeln!(f, "ctx,spr,flop,oop,agresseur,classe,eq_pre,eq_flop,part,poids,tapis").unwrap();
    for (nf, flop) in flops.iter().enumerate().skip(premier) {
        for &spr in sprs {
            for (nom, agr_oop) in [("btn_bb", false), ("hj_btn", true), ("sb_bb", true)] {
                // chaque contexte voit un flop sur deux à grande profondeur (coût)
                if spr > 6.0 && nf % 2 == 1 {
                    continue;
                }
                let x = if nom == "sb_bb" { 2.5 } else { 2.0 };
                let pot = match nom { "btn_bb" => 2.0 * x + 1.25, "hj_btn" => 2.0 * x + 2.25, _ => 2.0 * x + 0.75 };
                let bb = spr * pot + x + 0.125;
                let ligne = match nom { "btn_bb" => btn_bb(x), "hj_btn" => hj_btn(x), _ => sb_bb(x) };
                let cfg = Config { tapis: vec![bb; 6], ligne, ..Default::default() };
                let mut s = Solver::new(cfg, Arc::new(Modele::jetons(1.0, 0.5)));
                s.resout(200);
                let i = s.issue(&s.decisions()).unwrap();
                // OOP = celui qui parle en premier postflop
                let mut r: Vec<_> = i.ranges.clone();
                r.sort_by_key(|(p, _)| rang_postflop(6, *p));
                let combos = [range_combos(&r[0].1), range_combos(&r[1].1)];
                let p: Vec<u8> = (0..3).map(|k| lire_carte(&flop[2 * k..2 * k + 2]).unwrap()).collect();
                let d = Demande {
                    plateau: &p,
                    ranges: [&combos[0], &combos[1]],
                    pot: (pot * 100.0) as i32,
                    effectif: (spr * pot * 100.0) as i32,
                    gains: None,
                    ligne: &[],
                    finesse: Finesse::Minimale,
                    agresseur_oop: agr_oop,
                };
                let t = std::time::Instant::now();
                let (mut j, _) = construit(&d).unwrap();
                let e = resout(&mut j, 0.02, 60, 6 << 30, std::time::Duration::from_secs(600), &|| false, |_| {}).unwrap();
                let tapis = freq_tapis(&mut j, 200, nf as u64);
                j.back_to_root();
                j.cache_normalized_weights();
                for q in 0..2 {
                    let (eq, ev, w) = (j.equity(q), j.expected_values(q), j.normalized_weights(q).to_vec());
                    let mut acc = vec![[0.0f64; 3]; 169];
                    for (k, &(c1, c2)) in j.private_cards(q).iter().enumerate() {
                        let a = &mut acc[classe(c1, c2)];
                        a[0] += w[k] as f64 * eq[k] as f64;
                        a[1] += w[k] as f64 * ev[k] as f64 / d.pot as f64;
                        a[2] += w[k] as f64;
                    }
                    let tb = labo_poker::equites::tables();
                    for (c, a) in acc.iter().enumerate().filter(|(_, a)| a[2] > 1e-6) {
                        let (mut x, mut n) = (0.0, 1e-9);
                        for z in 0..169 {
                            x += tb.poids_eq[c * 169 + z] * r[1 - q].1[z];
                            n += tb.poids[c * 169 + z] * r[1 - q].1[z];
                        }
                        writeln!(f, "{nom},{spr},{flop},{},{},{c},{:.4},{:.4},{:.4},{:.5},{:.3}", (q == 0) as u8, ((q == 0) == agr_oop) as u8, x / n, a[0] / a[2], a[1] / a[2], a[2], tapis).unwrap();
                    }
                }
                f.flush().unwrap();
                eprintln!("{nom} spr {spr} {flop} expl {e:.4} tapis {tapis:.2} {:?}", t.elapsed());
            }
        }
    }
}

/// Fréquence des tapis payés, par tirage de parties selon la stratégie trouvée.
fn freq_tapis(j: &mut postflop_solver::PostFlopGame, n: usize, graine: u64) -> f64 {
    use postflop_solver::Action;
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ (graine + 1);
    let mut alea = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    let eff = j.tree_config().effective_stack;
    let mut nb = 0;
    for _ in 0..n {
        j.back_to_root();
        while !j.is_terminal_node() {
            if j.is_chance_node() {
                let m = j.possible_cards();
                let c: Vec<usize> = (0..52).filter(|k| m >> k & 1 == 1).collect();
                j.play(c[(alea() * c.len() as f64) as usize]);
                continue;
            }
            j.cache_normalized_weights();
            let p = j.current_player();
            let (s, w) = (j.strategy(), j.normalized_weights(p).to_vec());
            let na = j.available_actions().len();
            let tot: f64 = w.iter().map(|&v| v as f64).sum();
            let mut u = alea() * tot;
            let mut choix = 0;
            'a: for a in 0..na {
                for k in 0..w.len() {
                    u -= (s[a * w.len() + k] * w[k]) as f64;
                    if u <= 0.0 {
                        choix = a;
                        break 'a;
                    }
                }
            }
            if j.available_actions()[choix] == Action::Fold {
                break;
            }
            j.play(choix);
        }
        if j.is_terminal_node() && j.total_bet_amount().iter().all(|&m| m >= eff) {
            nb += 1;
        }
    }
    nb as f64 / n as f64
}

/// Charts de référence : jetons purs, tapis égaux, ante 12,5 %, 6 joueurs.
fn ranges() -> std::collections::BTreeMap<String, labo_poker::references::Chart> {
    use labo_poker::analyse::{coder, nom_act};
    use labo_poker::references::*;
    use rayon::prelude::*;
    let chart = |d: &Decision, tapis: bool| {
        // mains jamais arrivées jusqu'ici : laissées vides
        let ici = |i: usize, f: f32| if d.range[i] > 0.05 { f } else { 0.0 };
        let (actions, genres) = d.acts.iter().map(|a| nom_act(a)).map(|(n, g)| (n, g.to_string())).unzip();
        Chart { actions, genres, grille: d.strategie.iter().map(|s| coder(&s.iter().enumerate().map(|(i, &f)| ici(i, f)).collect::<Vec<_>>())).collect(), tapis }
    };
    let solve = |prof: u32, ligne: Vec<Act>| {
        let mut s = Solver::new(Config { tapis: vec![prof as f64; 6], ligne, ..Default::default() }, Arc::new(Modele::jetons(1.0, 0.5)));
        s.resout(600);
        let e = s.exploitabilite().iter().fold(0.0f64, |a, &b| a.max(b));
        if e > 0.02 {
            eprintln!("précision faible : {prof} bb, {e:.3} bb");
        }
        s
    };
    // relance « normale » si la théorie s'en sert vraiment, sinon tapis
    let relance = |d: &Decision| {
        let k = d.acts.iter().position(|a| matches!(a, Act::Raise(_)));
        let k = k.filter(|&k| !action_rare(&d.range, &d.strategie[k])).unwrap_or(d.acts.len() - 1);
        d.acts[k]
    };
    PROFONDEURS
        .par_iter()
        .flat_map(|&prof| (0..5usize).into_par_iter().map(move |o| (prof, o)))
        .flat_map_iter(|(prof, o)| {
            let mut v = vec![];
            let mut base = vec![Act::Fold; o + 1];
            let s = solve(prof, base.clone());
            let d = s.decisions().pop().unwrap();
            assert_eq!(d.joueur, o);
            v.push((format!("{prof}/rfi/{}", POS[o]), chart(&d, false)));
            base[o] = relance(&d);
            let mut l = base.clone();
            l.resize(6, Act::Fold);
            let s = solve(prof, l);
            for d in s.decisions().iter().filter(|d| d.joueur > o) {
                let r = d.joueur;
                v.push((format!("{prof}/vs_open/{}/{}", POS[r], POS[o]), chart(d, matches!(base[o], Act::AllIn(_)))));
                let mut l = base.clone();
                l.resize(r, Act::Fold);
                let contre = relance(d);
                if !matches!(contre, Act::Raise(_) | Act::AllIn(_)) {
                    continue; // personne ne relance ici (ouverture à tapis : payer ou jeter)
                }
                l.push(contre);
                l.resize(6, Act::Fold);
                l.push(Act::Fold);
                let s = solve(prof, l);
                let d3 = s.decisions();
                let d3 = d3.iter().rev().find(|x| x.joueur == o).unwrap();
                v.push((format!("{prof}/vs_3bet/{}/{}", POS[o], POS[r]), chart(d3, matches!(contre, Act::AllIn(_)))));
            }
            v
        })
        .collect()
}

fn releve_csv(f: &str, v: &[labo_poker::instinct::Exemple]) {
    use std::io::Write;
    let mut t = String::new();
    for x in v {
        let i = &x.x;
        t += &format!("{:.4},{:.4},{:.4},{},{:.4},{},{:.4},{},{},{},{:.4},{:.6},{:.4},{:.4},{:.4},{:.4},{:.4}\n", i.e, i.h, i.c, i.position, i.s, i.agresseur, i.m, i.couleur, i.paire, i.suite, x.y, x.poids, i.rang, i.forme[0].etale, i.forme[1].etale, i.forme[0].forte, i.forme[1].forte);
    }
    std::fs::OpenOptions::new().append(true).create(true).open(f).unwrap().write_all((t + "#\n").as_bytes()).unwrap();
}

/// Modèle désigné par la variable INSTINCT. Pour les leçons, le flop est alors joué à sa façon.
fn instinct_de_travail() -> Option<labo_poker::instinct::Poids> {
    let f = std::env::var("INSTINCT").ok()?;
    Some(labo_poker::instinct::Savoir::lit(&std::fs::read(f).unwrap()).unwrap().poids())
}

/// Situation inventée à trois ou quatre joueurs au flop, toujours la même pour une graine donnée.
struct Fictive {
    plateau: Vec<Carte>,
    ranges: Vec<Vec<f32>>,
    tapis: f64,
    pot: f64,
    ligne: Vec<labo_poker::multi::Jeu>,
}
impl Fictive {
    fn partie<'a>(&'a self, utilite: &'a labo_poker::multi::Utilite<'a>, acquis: Option<&'a labo_poker::multi::Acquis>) -> labo_poker::multi::Partie<'a> {
        labo_poker::multi::Partie {
            plateau: &self.plateau,
            joueurs: self.ranges.iter().map(|r| labo_poker::multi::Joueur { tapis: self.tapis, range: r.clone() }).collect(),
            pot: self.pot,
            ligne: self.ligne.clone(),
            utilite,
            acquis,
        }
    }
}
fn fictive(graine: u64) -> Option<Fictive> {
    let mut x = graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D;
    let mut alea = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..5).for_each(|_| { alea(); });
    let bb = 9.0 * 6.0f64.powf(alea());
    // un joueur relance (parfois le pot est seulement complété), un ou deux paient, la grosse blinde aussi
    let (limp, trois) = (alea() < 0.2, alea() < 0.8);
    let ouvre = (alea() * 4.0) as usize;
    let taille = if limp { 1.0 } else { 2.0 + (alea() * 2.0).floor() * 0.25 };
    let mut reste = if trois { 1 } else { 2 };
    let mut ligne = vec![Act::Fold; ouvre];
    ligne.push(if limp { Act::Call(1.0) } else { Act::Raise(taille) });
    for p in ouvre + 1..5 {
        let places = 5 - p;
        if reste > 0 && alea() < reste as f64 / places as f64 {
            ligne.push(Act::Call(taille));
            reste -= 1;
        } else {
            ligne.push(Act::Fold);
        }
    }
    ligne.push(if limp { Act::Check } else { Act::Call(taille) });
    let blinde = if matches!(ligne[4], Act::Fold) { 0.5 } else { 0.0 };
    let joueurs = ligne.iter().filter(|a| !matches!(a, Act::Fold)).count();
    let mut s = Solver::new(Config { tapis: vec![bb; 6], ligne, ..Default::default() }, Arc::new(Modele::jetons(1.0, 0.5)));
    s.resout(60);
    let mut r = s.issue(&s.decisions())?.ranges;
    r.sort_by_key(|(p, _)| rang_postflop(6, *p));
    let mut plateau: Vec<Carte> = vec![];
    while plateau.len() < 3 {
        let c = (alea() * 52.0) as Carte;
        if !plateau.contains(&c) { plateau.push(c) }
    }
    Some(Fictive { plateau, ranges: r.iter().map(|x| labo_poker::postflop::range_combos(&x.1)).collect(), tapis: bb - taille - 0.125, pot: taille * joueurs as f64 + blinde + 0.75, ligne: vec![] })
}
