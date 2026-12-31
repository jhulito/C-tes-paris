//! Labo Poker : revoit tes tournois terminés avec un solver, depuis ton PC ou ton téléphone.

use labo_poker::analyse::{analyse, Options};
use labo_poker::magasin::*;
use labo_poker::{serveur, verrou};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const AIDE: &str = "Labo Poker

  labo-poker [options]

  --dossier <chemin>   dossier d'historique supplémentaire (répétable)
  --port <n>           port du serveur (8757 par défaut)
  --sans-navigateur    ne pas ouvrir la page au démarrage
  --aide               cette aide";

fn quitte(message: &str) -> ! {
    println!("\n{message}\n\nAppuie sur Entrée pour fermer.");
    let _ = std::io::stdin().read_line(&mut String::new());
    std::process::exit(1)
}

fn main() {
    let mut port = 8757u16;
    let mut dossiers = vec![];
    let mut navigateur = true;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--dossier" => match args.next() {
                Some(d) => dossiers.push(PathBuf::from(d)),
                None => quitte("--dossier attend un chemin"),
            },
            "--port" => match args.next().and_then(|p| p.parse().ok()) {
                Some(p) => port = p,
                None => quitte("--port attend un nombre"),
            },
            "--sans-navigateur" => navigateur = false,
            _ => {
                println!("{AIDE}");
                return;
            }
        }
    }
    println!("Labo Poker {}", env!("CARGO_PKG_VERSION"));
    if verrou::winamax_ouvert(&mut sysinfo::System::new()) {
        quitte("Winamax est ouvert. Leur règlement interdit les solvers : ferme Winamax, puis relance Labo Poker.");
    }
    verrou::surveille();

    let mut m = match Magasin::ouvre(dossier_donnees()) {
        Ok(m) => m,
        Err(e) => quitte(&format!("Impossible d'ouvrir les données : {e}")),
    };
    for d in dossiers {
        if !m.reglages.dossiers.contains(&d) {
            m.reglages.dossiers.push(d);
        }
    }
    m.actualise();
    println!("{} tournois trouvés dans :", m.tournois.len());
    for d in m.dossiers() {
        println!("  {}", d.display());
    }
    if m.dossiers().is_empty() {
        println!("  aucun dossier : indique-le dans l'onglet Réglages");
    }
    let cle = m.reglages.cle.clone();
    let magasin = Arc::new(Mutex::new(m));

    let http = match tiny_http::Server::http(("0.0.0.0", port)) {
        Ok(s) => Arc::new(s),
        Err(e) => quitte(&format!("Le port {port} est pris ({e}). Labo Poker tourne peut-être déjà ; sinon utilise --port.")),
    };
    let local = format!("http://localhost:{port}/#cle={cle}");
    println!("\nSur ce PC       : {local}");
    for a in serveur::adresses(port) {
        println!("Sur le téléphone : {a}/#cle={cle}");
    }
    println!("\n(Le QR code à scanner est dans l'onglet Réglages. Laisse cette fenêtre ouverte.)");
    if navigateur {
        ouvre(&local);
    }

    let x = magasin.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(20));
        x.lock().unwrap().actualise();
    });
    let x = magasin.clone();
    std::thread::spawn(move || travaille(x));
    serveur::sert(http, magasin, port);
}

fn ouvre(url: &str) {
    let r = if cfg!(target_os = "windows") {
        std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).stderr(std::process::Stdio::null()).spawn()
    };
    let _ = r;
}

fn travaille(magasin: Arc<Mutex<Magasin>>) {
    // Au plus la moitié de la mémoire libre pour un calcul
    let mut s = sysinfo::System::new();
    loop {
        let tache = {
            let mut m = magasin.lock().unwrap();
            let t = m.prochaine();
            m.en_cours = t.as_ref().map(|t| t.0.clone());
            t.and_then(|(id, passe)| {
                let t = m.tournoi_de(&id)?;
                let c = m.corrections(&t.id);
                Some((id, passe, t, c, m.reglages.structure, m.generation))
            })
        };
        let Some((id, passe, t, corr, structure, generation)) = tache else {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        s.refresh_memory();
        let memoire_max = (s.available_memory() / 2).clamp(400 << 20, 12 << 30);
        let main = t.mains.iter().find(|m| m.id == id).unwrap();
        let stop = || {
            let m = magasin.lock().unwrap();
            // une correction annule le calcul ; une demande de l'utilisateur passe avant l'automatique
            m.generation != generation || (passe == 2 && m.demandes.front().is_some_and(|d| d.0 != id && d.1 == 1))
        };
        let o = Options { passe, memoire_max, economie: None, stop: &stop };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            analyse(&t, main, &t.cadre(&corr, structure), &corr, &o)
        }))
        .unwrap_or_else(|_| Err("erreur interne pendant le calcul".into()));
        let mut m = magasin.lock().unwrap();
        m.en_cours = None;
        if m.generation != generation {
            continue;
        }
        match r {
            Ok(a) => m.ajoute(a),
            Err(e) if e == "interrompu" => {}
            Err(e) => {
                eprintln!("Main {id} : {e}");
                m.echecs.insert(id, e);
            }
        }
    }
}
