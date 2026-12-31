//! Jamais en même temps que Winamax.
//!
//! Le règlement de Winamax range les solvers et les outils ICM parmi les logiciels interdits et
//! prévoit l'inspection des processus quand leur logiciel est ouvert. Cette application refuse
//! donc de démarrer si Winamax tourne, et se ferme d'elle-même dès qu'il est lancé. Il n'y a
//! volontairement aucune option pour désactiver ce comportement.

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub fn est_winamax(nom: &str) -> bool {
    nom.to_lowercase().contains("winamax")
}

pub fn winamax_ouvert(s: &mut System) -> bool {
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    s.processes().values().any(|p| est_winamax(&p.name().to_string_lossy()))
}

/// Surveille en continu et coupe l'application (calculs compris) si Winamax s'ouvre.
pub fn surveille() {
    std::thread::spawn(|| {
        let mut s = System::new();
        loop {
            if winamax_ouvert(&mut s) {
                println!("\nWinamax vient d'être ouvert : Labo Poker se ferme. Relance-le après ta session.");
                std::process::exit(0);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnait_le_client() {
        assert!(est_winamax("Winamax Poker.exe") && est_winamax("winamax"));
        assert!(!est_winamax("labo-poker.exe"));
        // et aucun faux positif sur notre propre processus
        assert!(!winamax_ouvert(&mut System::new()));
    }
}
