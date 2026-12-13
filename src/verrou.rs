//! Verrou de présence : « Marie a ce schéma ouvert sur MAC-REGIE ».
//!
//! Un petit fichier caché à côté du schéma (`.mon-plan.board.verrou`) dit qui
//! l'a ouvert. Il est rafraîchi chaque minute ; au-delà de 5 minutes sans
//! nouvelles (plantage, machine éteinte, synchro coupée) il ne compte plus.
//! C'est un avertissement entre collègues, pas une protection : on peut
//! toujours ouvrir quand même.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Rafraîchissement du verrou tenu.
pub const BATTEMENT: u64 = 60;
/// Au-delà, le verrou est abandonné.
pub const PERIME: u64 = 5 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    pub utilisateur: String,
    pub machine: String,
    /// Ouverture et dernier signe de vie (secondes depuis 1970).
    pub depuis: u64,
    pub battement: u64,
    pub pid: u32,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn lock_path(board: &Path) -> PathBuf {
    let name = board.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    board.with_file_name(format!(".{name}.verrou"))
}

pub fn me() -> Lock {
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_else(|_| "quelqu'un".into());
    let machine = gethostname::gethostname().to_string_lossy().into_owned();
    let t = now();
    Lock { utilisateur: user, machine, depuis: t, battement: t, pid: std::process::id() }
}

impl Lock {
    /// Même personne sur la même machine (une autre fenêtre, ou un SKEMZ
    /// qui a planté) : ce n'est pas un collègue.
    pub fn is_mine(&self) -> bool {
        let m = me();
        self.utilisateur == m.utilisateur && self.machine == m.machine
    }

    pub fn fresh(&self, at: u64) -> bool {
        at.saturating_sub(self.battement) < PERIME
    }

    /// « Marie a ce schéma ouvert sur MAC-REGIE depuis 25 min »
    pub fn message(&self, at: u64) -> String {
        format!("{} a ce schéma ouvert sur {} depuis {}.", self.utilisateur, self.machine, duration(at.saturating_sub(self.depuis)))
    }
}

pub fn duration(s: u64) -> String {
    let m = s / 60;
    match m {
        0 => "moins d'une minute".into(),
        1..=59 => format!("{m} min"),
        _ if m.is_multiple_of(60) => format!("{} h", m / 60),
        _ => format!("{} h {:02}", m / 60, m % 60),
    }
}

pub fn read(board: &Path) -> Option<Lock> {
    serde_json::from_slice(&std::fs::read(lock_path(board)).ok()?).ok()
}

/// Le verrou d'un collègue, s'il est encore valable.
pub fn other(board: &Path) -> Option<Lock> {
    read(board).filter(|l| l.fresh(now()) && !l.is_mine())
}

/// Pose ou rafraîchit notre verrou, sauf si un collègue en tient un valable
/// (il a ouvert avant nous et on a choisi d'ouvrir quand même). Renvoie
/// vrai si le verrou est à nous.
pub fn hold(board: &Path, since: u64) -> bool {
    if other(board).is_some() {
        return false;
    }
    let mut l = me();
    l.depuis = since;
    // Dossier en lecture seule, disque plein… : tant pis, c'est facultatif.
    std::fs::write(lock_path(board), serde_json::to_vec_pretty(&l).unwrap_or_default()).is_ok()
}

/// Retire notre verrou (et seulement le nôtre).
pub fn release(board: &Path) {
    if read(board).is_some_and(|l| l.is_mine() && l.pid == std::process::id()) {
        let _ = std::fs::remove_file(lock_path(board));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_lifecycle() {
        let dir = std::env::temp_dir().join(format!("skemz-verrou-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let board = dir.join("plan régie.board");
        std::fs::write(&board, "{}").unwrap();
        assert_eq!(lock_path(&board), dir.join(".plan régie.board.verrou"));

        assert!(hold(&board, 100));
        let l = read(&board).unwrap();
        assert!(l.is_mine());
        assert_eq!(l.depuis, 100);
        assert!(other(&board).is_none(), "son propre verrou ne bloque pas");

        // Un collègue a le fichier ouvert.
        let marie = Lock { utilisateur: "marie".into(), machine: "MAC-REGIE".into(), depuis: now() - 1500, battement: now() - 30, pid: 1 };
        std::fs::write(lock_path(&board), serde_json::to_vec(&marie).unwrap()).unwrap();
        assert_eq!(other(&board), Some(marie.clone()));
        assert_eq!(marie.message(now()), "marie a ce schéma ouvert sur MAC-REGIE depuis 25 min.");
        assert!(!hold(&board, 0), "on ne vole pas le verrou d'un collègue");
        release(&board);
        assert!(read(&board).is_some(), "ni ne l'efface");

        // Marie a planté il y a 10 minutes : son verrou ne compte plus.
        let old = Lock { battement: now() - 600, ..marie };
        std::fs::write(lock_path(&board), serde_json::to_vec(&old).unwrap()).unwrap();
        assert!(other(&board).is_none());
        assert!(hold(&board, 5));
        release(&board);
        assert!(!lock_path(&board).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn durations() {
        assert_eq!(duration(20), "moins d'une minute");
        assert_eq!(duration(60 * 7), "7 min");
        assert_eq!(duration(3600 * 2), "2 h");
        assert_eq!(duration(3600 + 60 * 5), "1 h 05");
    }
}
