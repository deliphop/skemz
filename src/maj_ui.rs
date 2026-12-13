//! Bandeau discret « mise à jour disponible », en bas à droite.
//!
//! Rien ne s'affiche tant qu'il n'y a rien à dire : pas de connexion, pas de
//! nouvelle version → pas de bandeau, pas de message.

use super::*;
use crate::maj::{self, State};

impl SkemzApp {
    pub(super) fn check_updates(&mut self, manual: bool) {
        // Pas deux recherches à la fois, ni pendant un téléchargement.
        let busy = matches!(*self.maj.lock().expect("verrou"), State::Checking { .. } | State::Downloading(_));
        if busy {
            return;
        }
        self.maj_manual = manual;
        self.maj_hidden = false;
        let ctx = self.last_ctx.clone();
        maj::check(self.maj.clone(), manual, move || ctx.request_repaint());
    }

    pub(super) fn update_banner(&mut self, ctx: &egui::Context) {
        let state = self.maj.lock().expect("verrou").clone();
        let show = match &state {
            State::Idle => false,
            State::Checking { manual } => *manual,
            State::UpToDate => self.maj_manual,
            State::Available(_) | State::Failed(..) => !self.maj_hidden,
            State::Downloading(_) | State::Installed(_) => true,
        };
        if !show {
            return;
        }
        let mut next: Option<State> = None;
        let mut install: Option<maj::Release> = None;
        let mut restart = false;
        egui::Area::new(egui::Id::unique("mise-a-jour"))
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-14.0, -38.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(10.0).show(ui, |ui| {
                    ui.set_max_width(320.0);
                    match &state {
                        State::Checking { .. } => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Recherche d'une mise à jour…");
                            });
                        }
                        State::UpToDate => {
                            ui.label(format!("SKEMZ {} est à jour.", maj::VERSION));
                            if ui.button("OK").clicked() {
                                next = Some(State::Idle);
                            }
                        }
                        State::Available(r) => {
                            ui.strong(format!("SKEMZ {} est disponible", r.version));
                            ui.weak(format!("Vous avez la {}.", maj::VERSION));
                            ui.horizontal(|ui| {
                                if maj::can_install(r) {
                                    if ui.button("Mettre à jour").on_hover_text("Télécharge, vérifie la signature et remplace SKEMZ. Vos schémas ne sont pas touchés.").clicked() {
                                        install = Some(r.clone());
                                    }
                                } else if ui.button("Télécharger").on_hover_text("Ouvre la page de la version dans le navigateur").clicked() {
                                    maj::open_page(&r.page);
                                }
                                if ui.button("Nouveautés").clicked() {
                                    maj::open_page(&r.page);
                                }
                                if ui.button("Plus tard").clicked() {
                                    self.maj_hidden = true;
                                }
                            });
                        }
                        State::Downloading(r) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(format!("Téléchargement de SKEMZ {}…", r.version));
                            });
                            ui.weak("Vous pouvez continuer à travailler.");
                        }
                        State::Installed(r) => {
                            ui.strong(format!("SKEMZ {} est installé", r.version));
                            ui.weak("Il démarrera au prochain lancement. Votre travail en cours est conservé.");
                            ui.horizontal(|ui| {
                                if ui.button("Redémarrer maintenant").clicked() {
                                    restart = true;
                                }
                                if ui.button("Plus tard").clicked() {
                                    self.maj_hidden = true;
                                    next = Some(State::Idle);
                                }
                            });
                        }
                        State::Failed(r, msg) => {
                            ui.strong("La mise à jour n'a pas pu se faire");
                            ui.add(egui::Label::new(msg.as_str()).wrap());
                            ui.horizontal(|ui| {
                                if let Some(r) = r
                                    && ui.button("Télécharger à la main").clicked()
                                {
                                    maj::open_page(&r.page);
                                }
                                if ui.button("Fermer").clicked() {
                                    self.maj_hidden = true;
                                }
                            });
                        }
                        State::Idle => {}
                    }
                });
            });
        if let Some(s) = next {
            *self.maj.lock().expect("verrou") = s;
        }
        if let Some(r) = install {
            let ctx = ctx.clone();
            maj::install(self.maj.clone(), r, move || ctx.request_repaint());
        }
        if restart {
            self.stop_editing();
            self.write_session();
            match maj::relaunch() {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => *self.maj.lock().expect("verrou") = State::Failed(None, format!("Relance impossible ({e}). Fermez et rouvrez SKEMZ.")),
            }
        }
    }
}
