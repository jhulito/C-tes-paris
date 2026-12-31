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
                let o = labo_poker::analyse::Options { passe: 1, memoire_max: 6 << 30, economie: std::env::var("ECO").ok().map(|x| x.parse().unwrap()), stop: &|| false };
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
