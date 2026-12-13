//! Schéma modifié sur le disque par un autre programme (un agent via le
//! serveur MCP, un collègue sur un dossier partagé) : SKEMZ le recharge.
//! Sans modification en cours, c'est immédiat et Cmd+Z revient en arrière ;
//! sinon on demande.

use super::*;
use std::time::{Duration, SystemTime};

/// Empreinte d'un fichier : date de modification + taille (certains disques
/// ne datent qu'à la seconde près).
pub(super) type Stamp = Option<(SystemTime, u64)>;

pub(super) fn stamp(p: &std::path::Path) -> Stamp {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

impl SkemzApp {
    /// À appeler après avoir lu ou écrit le fichier courant.
    pub(super) fn remember_disk(&mut self) {
        self.disk_stamp = self.path.as_deref().and_then(stamp);
    }

    pub(super) fn watch_disk(&mut self, ctx: &egui::Context) {
        let Some(p) = self.path.clone() else { return };
        ctx.request_repaint_after(Duration::from_secs(1));
        if self.now - self.last_disk_check < 1.0 || self.reload_prompt {
            return;
        }
        self.last_disk_check = self.now;
        let now = stamp(&p);
        if now.is_none() || now == self.disk_stamp {
            return;
        }
        // Pas en pleine saisie ni en plein glisser : on réessaiera.
        if self.is_editing() || !matches!(self.drag, Drag::None) || self.pending.is_some() {
            return;
        }
        self.disk_stamp = now;
        if self.dirty {
            self.reload_prompt = true;
        } else {
            self.reload_from_disk();
        }
    }

    fn reload_from_disk(&mut self) {
        let Some(p) = self.path.clone() else { return };
        match files::load(&p) {
            Ok(b) => {
                if !self.board.same_content(&b) {
                    self.history.push(std::mem::replace(&mut self.board, b));
                }
                self.clean_selection();
                self.table_cursor = None;
                self.dirty = false;
                self.session_dirty = true;
                self.remember_disk();
                self.status = format!("« {} » modifié par un autre programme : rechargé ({CMD}+Z pour revenir)", file_label(&p));
            }
            Err(e) => self.status = format!("Rechargement impossible : {e}"),
        }
    }

    pub(super) fn reload_dialog(&mut self, ctx: &egui::Context) {
        if !self.reload_prompt {
            return;
        }
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("recharger")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Fichier modifié ailleurs");
            ui.label(format!(
                "« {} » vient d'être modifié par un autre programme (un agent, un collègue…), alors que tu as des modifications non enregistrées.",
                self.file_name()
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Recharger").on_hover_text(format!("Prendre la version du disque ; {CMD}+Z rend la tienne")).clicked() {
                    choice = Some(true);
                }
                if ui.button("Garder ma version").on_hover_text("Le prochain enregistrement remplacera la version du disque").clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => {
                self.reload_prompt = false;
                self.reload_from_disk();
            }
            Some(false) => {
                self.reload_prompt = false;
                self.status = "Version du disque ignorée : ta version sera enregistrée par-dessus".into();
            }
            None => {}
        }
    }
}

// ------------------------------------------------------------ Verrou de présence

/// « Marie a ce schéma ouvert » : question posée avant d'ouvrir.
pub(super) struct LockPrompt {
    pub path: PathBuf,
    pub lock: crate::verrou::Lock,
    /// Schéma déjà chargé (session restaurée au démarrage).
    pub loaded: bool,
}

impl SkemzApp {
    /// Pose, rafraîchit ou retire notre verrou selon le schéma ouvert.
    pub(super) fn sync_lock(&mut self) {
        let want = if self.read_only || self.lock_prompt.is_some() { None } else { self.path.clone() };
        if self.lock_held.as_ref().map(|(p, _)| p) != want.as_ref() {
            if let Some((p, _)) = self.lock_held.take() {
                crate::verrou::release(&p);
            }
            self.lock_held = want.map(|p| (p, crate::verrou::now()));
            self.last_beat = f64::NEG_INFINITY;
        }
        if let Some((p, since)) = &self.lock_held
            && self.now - self.last_beat >= crate::verrou::BATTEMENT as f64
        {
            crate::verrou::hold(p, *since);
            self.last_beat = self.now;
        }
    }

    pub(super) fn lock_dialog(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.lock_prompt else { return };
        let name = file_label(&prompt.path);
        let message = prompt.lock.message(crate::verrou::now());
        let loaded = prompt.loaded;
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("verrou")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading("Schéma déjà ouvert");
            ui.label(format!("« {name} » : {message}"));
            ui.weak("Si vous l'ouvrez aussi, le dernier qui enregistre écrase le travail de l'autre.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Lecture seule").on_hover_text("Voir le schéma (il se met à jour quand le collègue enregistre) ; « Enregistrer » propose un autre nom").clicked() {
                    choice = Some(0);
                }
                // Session restaurée : le schéma est déjà là (peut-être avec des
                // modifications non enregistrées), on ne propose pas de le fermer.
                if ui.button(if loaded { "Continuer à modifier" } else { "Ouvrir quand même" }).clicked() {
                    choice = Some(1);
                }
                if !loaded && (ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(Key::Escape))) {
                    choice = Some(2);
                }
            });
        });
        let Some(choice) = choice else { return };
        let prompt = self.lock_prompt.take().expect("question en cours");
        match choice {
            2 => {}
            _ => {
                if !prompt.loaded {
                    self.load_path(prompt.path.clone());
                }
                if self.path.as_ref() == Some(&prompt.path) {
                    self.read_only = choice == 0;
                    self.status = if choice == 0 {
                        format!("Lecture seule : {}", prompt.lock.message(crate::verrou::now()))
                    } else {
                        format!("Ouvert alors que {} l'a aussi ouvert : attention aux enregistrements croisés", prompt.lock.utilisateur)
                    };
                }
            }
        }
    }
}
