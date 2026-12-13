//! Fenêtre « Réglages du schéma » et choix de l'épaisseur d'un lien.
//!
//! Les changements s'appliquent tout de suite au schéma derrière la
//! fenêtre (on voit l'effet) ; « Annuler » remet l'état d'avant,
//! « Appliquer » le garde (et il s'annule d'un Cmd+Z).

use super::*;
use crate::fiche::{CARD_FIELDS, NODE_FIELDS, Sort};
use crate::reglages::{self, EPAISSEURS, NOMS_TAILLE, NOMS_TAILLE_F, Reglages};

pub(super) struct ReglagesEdit {
    /// Le schéma tel qu'à l'ouverture de la fenêtre.
    before: Board,
    /// Message sous les boutons (« Enregistré pour les nouveaux schémas »).
    note: String,
}

/// Petit trait d'exemple d'une épaisseur, dessiné dans `r`.
fn line_sample(ui: &Ui, r: Rect, w: f32, color: Color32) {
    let y = r.center().y;
    ui.painter().line_segment([pos2(r.min.x + 10.0, y), pos2(r.max.x - 10.0, y)], Stroke::new(w, color));
}

/// Bouton « cran d'épaisseur » : un trait à la bonne épaisseur.
fn width_button(ui: &mut Ui, selected: bool, k: usize) -> egui::Response {
    let r = ui.add(egui::Button::selectable(selected, "").min_size(vec2(46.0, 26.0)));
    let color = if selected { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
    line_sample(ui, r.rect, EPAISSEURS[k], color);
    r.on_hover_text(format!("{} (cran {})", fmt_w(EPAISSEURS[k]), k + 1))
}

fn fmt_w(w: f32) -> String {
    format!("{w}").replace('.', ",")
}

impl SkemzApp {
    pub(super) fn open_reglages(&mut self) {
        self.stop_editing();
        self.reglages_edit = Some(ReglagesEdit { before: self.board.clone(), note: String::new() });
    }

    pub(super) fn reglages_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.reglages_edit.take() else { return };
        let mut r = self.board.reglages.clone();
        let (mut apply, mut cancel, mut save_mine, mut factory) = (false, false, false, false);
        egui::Modal::new(egui::Id::unique("reglages-schema")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.heading("Réglages du schéma");
            ui.label(egui::RichText::new("Enregistrés dans ce schéma : il s'affiche et s'imprime pareil chez tout le monde.").small().weak());
            ui.add_space(8.0);
            ui.strong("Liens");
            egui::Grid::new("reglages-liens").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Épaisseur par défaut");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for k in 0..EPAISSEURS.len() {
                        if width_button(ui, r.epaisseur as usize == k, k).clicked() {
                            r.epaisseur = k as u8;
                        }
                    }
                });
                ui.end_row();
                ui.label("");
                ui.label(egui::RichText::new("Un lien réglé à la main (barre du lien) garde son épaisseur.").small().weak());
                ui.end_row();
                ui.label("Taille des étiquettes");
                ui.horizontal(|ui| {
                    for (k, name) in NOMS_TAILLE_F.iter().enumerate() {
                        if ui.selectable_label(r.etiquettes as usize == k, *name).clicked() {
                            r.etiquettes = k as u8;
                        }
                    }
                });
                ui.end_row();
            });
            ui.add_space(10.0);
            ui.strong("Texte sous les objets");
            ui.label(egui::RichText::new("Ce qui s'affiche se choisit dans chaque fiche (case « Sur le schéma ») ; ici, la taille et le gras de chaque champ.").small().weak());
            ui.add_space(4.0);
            let max_h = (ctx.content_rect().height() - 420.0).max(200.0);
            egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("reglages-champs").num_columns(3).spacing([12.0, 4.0]).striped(true).show(ui, |ui| {
                    let mut row = |ui: &mut Ui, key: String, label: &str| {
                        ui.label(label);
                        let mut s = r.style(&key);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (k, name) in NOMS_TAILLE.iter().enumerate() {
                                if ui.selectable_label(s.taille as usize == k, *name).clicked() {
                                    s.taille = k as u8;
                                }
                            }
                        });
                        ui.checkbox(&mut s.gras, "Gras");
                        ui.end_row();
                        r.set_style(&key, s);
                    };
                    for d in NODE_FIELDS.iter().filter(|d| d.sort != Sort::Count) {
                        row(ui, d.key.to_string(), d.label);
                    }
                    ui.label(egui::RichText::new("Cartes réseau").strong());
                    ui.end_row();
                    row(ui, "carte.nom".into(), "Nom de la carte");
                    for d in CARD_FIELDS.iter().filter(|d| d.key != "nom") {
                        row(ui, format!("carte.{}", d.key), d.label);
                    }
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Appliquer").clicked() {
                    apply = true;
                }
                if ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    cancel = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Réglages d'usine").on_hover_text("Tout en normal, le nom en gras, trait le plus fin").clicked() {
                        factory = true;
                    }
                    if ui.button("Utiliser pour mes nouveaux schémas").on_hover_text("Tes prochains schémas démarreront avec ces réglages (sur cet ordinateur)").clicked() {
                        save_mine = true;
                    }
                });
            });
            if !ed.note.is_empty() {
                ui.label(egui::RichText::new(&ed.note).small().weak());
            }
        });
        if factory {
            r = Reglages::default();
        }
        if save_mine {
            ed.note = match reglages::save_mine(&r) {
                Ok(()) => "Enregistré : tes nouveaux schémas démarreront avec ces réglages.".into(),
                Err(e) => format!("Impossible d'enregistrer : {e}"),
            };
        }
        // Effet immédiat sur le schéma derrière la fenêtre.
        if r != self.board.reglages {
            self.board.reglages = r;
        }
        if cancel {
            self.board.reglages = ed.before.reglages.clone();
            self.status = "Réglages inchangés".into();
        } else if apply {
            if self.board.reglages != ed.before.reglages {
                self.history.push(ed.before);
                self.changed();
                self.status = "Réglages du schéma appliqués".into();
            }
        } else {
            self.reglages_edit = Some(ed);
        }
    }

    /// Menu « Épaisseur » de la barre d'un lien.
    pub(super) fn width_menu(&mut self, ui: &mut Ui, eid: Id) {
        let Some(own) = self.board.edge(eid).map(|e| e.epaisseur) else { return };
        let current = self.board.reglages.width(own);
        let r = ui.menu_button(format!("Épaisseur {}", fmt_w(current)), |ui| {
            let schema = self.board.reglages.epaisseur as usize;
            if ui.selectable_label(own.is_none(), format!("Comme le schéma ({})", fmt_w(EPAISSEURS[schema]))).clicked() {
                self.set_edge_width(eid, None);
                ui.close();
            }
            ui.separator();
            for k in 0..EPAISSEURS.len() {
                if width_button(ui, own == Some(k as u8), k).clicked() {
                    self.set_edge_width(eid, Some(k as u8));
                    ui.close();
                }
            }
        });
        r.response.on_hover_text("Épaisseur du trait (6 crans) ; « Comme le schéma » suit les Réglages");
    }

    fn set_edge_width(&mut self, eid: Id, w: Option<u8>) {
        if self.board.edge(eid).is_some_and(|e| e.epaisseur != w) {
            self.checkpoint();
            if let Some(e) = self.board.edge_mut(eid) {
                e.epaisseur = w;
            }
            self.new_width = w;
        }
    }
}
