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
    /// Onglet : 0 liens et texte, 1 familles de câbles.
    tab: u8,
    /// Câbles types de chaque famille, tels que tapés (« SDI, HDMI »).
    cables: Vec<String>,
    /// Pour chaque famille affichée : sa place à l'ouverture (None :
    /// ajoutée depuis). Sert à faire suivre les liens d'une famille
    /// renommée ou recolorée.
    origin: Vec<Option<usize>>,
}

fn cables_text(r: &Reglages) -> Vec<String> {
    r.familles.iter().map(|f| f.cables.join(", ")).collect()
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
        let cables = cables_text(&self.board.reglages);
        let origin = (0..self.board.reglages.familles.len()).map(Some).collect();
        self.reglages_edit = Some(ReglagesEdit { before: self.board.clone(), note: String::new(), tab: 0, cables, origin });
    }

    pub(super) fn reglages_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.reglages_edit.take() else { return };
        // Échap ferme d'abord un menu ou un sélecteur de couleur ouvert.
        let popup_open = egui::Popup::is_any_open(ctx);
        let mut r = self.board.reglages.clone();
        let (mut apply, mut cancel, mut save_mine, mut factory) = (false, false, false, false);
        egui::Modal::new(egui::Id::unique("reglages-schema")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.heading("Réglages du schéma");
            ui.label(egui::RichText::new("Enregistrés dans ce schéma : il s'affiche et s'imprime pareil chez tout le monde.").small().weak());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.selectable_label(ed.tab == 0, "Liens et texte").clicked() {
                    ed.tab = 0;
                }
                if ui.selectable_label(ed.tab == 1, "Familles de câbles").clicked() {
                    ed.tab = 1;
                }
            });
            ui.separator();
            if ed.tab == 1 {
                families_editor(ui, &mut r, &mut ed.cables, &mut ed.origin);
            } else {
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
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Appliquer").clicked() {
                    apply = true;
                }
                if ui.button("Annuler").clicked() || (!popup_open && ui.input(|i| i.key_pressed(Key::Escape))) {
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
            ed.cables = cables_text(&r);
            ed.origin = vec![None; r.familles.len()];
        }
        if save_mine {
            ed.note = match reglages::save_mine(&r) {
                Ok(()) => "Enregistré : tes nouveaux schémas démarreront avec ces réglages.".into(),
                Err(e) => format!("Impossible d'enregistrer : {e}"),
            };
        }
        // Effet immédiat sur le schéma derrière la fenêtre.
        if r != self.board.reglages {
            self.board.edges = followed_edges(&ed.before, &r, &ed.origin);
            self.board.reglages = r;
        }
        if cancel {
            // Couleurs et familles des liens comprises.
            self.board = ed.before.clone();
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

    /// Menu « Famille » de la barre d'un lien : vidéo, son… (couleur).
    pub(super) fn family_menu(&mut self, ui: &mut Ui, eid: Id) {
        let Some(e) = self.board.edge(eid) else { return };
        let current = e.fiche.as_ref().map(|f| f.get("famille").to_string()).unwrap_or_default();
        let fams: Vec<(String, [u8; 4])> = self.board.reglages.familles.iter().map(|f| (f.nom.clone(), f.couleur)).collect();
        let shown = self.board.reglages.famille(&current).map(|f| f.nom.clone()).unwrap_or_else(|| "Famille".into());
        let r = ui.menu_button(shown, |ui| {
            if ui.selectable_label(current.is_empty(), "Aucune").clicked() {
                self.set_edge_family(eid, None);
                ui.close();
            }
            ui.separator();
            for (nom, c) in &fams {
                let r = ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 10.0), Sense::hover());
                    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(4.0, c32(*c)));
                    ui.selectable_label(nom.to_lowercase() == current.to_lowercase(), nom)
                });
                if r.inner.clicked() {
                    self.set_edge_family(eid, Some((nom.clone(), *c)));
                    ui.close();
                }
            }
        });
        r.response.on_hover_text("Famille du câble : donne sa couleur au lien ; les liens suivants la reprennent (Réglages pour les modifier)");
    }

    fn set_edge_family(&mut self, eid: Id, fam: Option<(String, [u8; 4])>) {
        self.checkpoint();
        // Tout le câble : tronc et branches d'une pieuvre, morceaux d'un renvoi.
        for id in self.board.cable_edges(eid) {
            if let Some(e) = self.board.edge_mut(id) {
                let f = e.fiche.get_or_insert_with(Default::default);
                f.set("famille", fam.as_ref().map_or("", |(n, _)| n.as_str()));
                e.color = fam.as_ref().map_or(DEFAULT_TEXT_COLOR, |(_, c)| *c);
                if e.fiche.as_ref().is_some_and(|f| *f == crate::fiche::Fiche::default()) {
                    e.fiche = None;
                }
            }
            // Les points et étiquettes prennent la couleur du câble.
            let ends: Vec<Id> = self.board.edge(id).map(|e| [e.from, e.to].iter().filter_map(|x| x.node_id()).filter(|n| self.board.is_passage(*n)).collect()).unwrap_or_default();
            for n in ends {
                if let Some(n) = self.board.node_mut(n) {
                    n.color = fam.as_ref().map_or(DEFAULT_TEXT_COLOR, |(_, c)| *c);
                }
            }
        }
        self.new_family = fam.map(|(n, _)| n);
    }
}

/// Éditeur des familles : couleur, nom, câbles types.
fn families_editor(ui: &mut Ui, r: &mut Reglages, cables: &mut Vec<String>, origin: &mut Vec<Option<usize>>) {
    ui.label(egui::RichText::new("La famille donne sa couleur au lien et propose ses câbles dans la fiche. Un nouveau lien reprend la famille du dernier lien choisi.").small().weak());
    ui.add_space(6.0);
    cables.resize(r.familles.len(), String::new());
    origin.resize(r.familles.len(), None);
    let mut remove = None;
    let max_h = (ui.ctx().content_rect().height() - 360.0).max(200.0);
    egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("reglages-familles").num_columns(4).spacing([8.0, 6.0]).striped(true).show(ui, |ui| {
            ui.label("");
            ui.label(egui::RichText::new("Famille").small().weak());
            ui.label(egui::RichText::new("Câbles proposés (séparés par des virgules)").small().weak());
            ui.label("");
            ui.end_row();
            for (i, f) in r.familles.iter_mut().enumerate() {
                let mut c = Color32::from_rgba_unmultiplied(f.couleur[0], f.couleur[1], f.couleur[2], 255);
                if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
                    f.couleur = [c.r(), c.g(), c.b(), 255];
                }
                ui.add_sized([130.0, 22.0], egui::TextEdit::singleline(&mut f.nom).hint_text("ex. Intercom"));
                if ui.add_sized([280.0, 22.0], egui::TextEdit::singleline(&mut cables[i]).hint_text("ex. XLR 4 broches")).changed() {
                    f.cables = cables[i].split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                }
                if ui.small_button("Retirer").on_hover_text("Les liens de cette famille gardent leur couleur").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    });
    if let Some(i) = remove {
        r.familles.remove(i);
        cables.remove(i);
        origin.remove(i);
    }
    if ui.button("+ Ajouter une famille").clicked() {
        r.familles.push(crate::reglages::Famille { nom: String::new(), couleur: [90, 90, 90, 255], cables: Vec::new() });
        cables.push(String::new());
        origin.push(None);
    }
}

/// Les liens du schéma d'origine, avec leurs familles renommées ou
/// recolorées comme dans `new`. Un lien recoloré à la main (autre couleur
/// que celle de sa famille) garde la sienne ; un nom vidé ne touche à rien.
fn followed_edges(before: &Board, new: &Reglages, origin: &[Option<usize>]) -> Vec<board::Edge> {
    let mut edges = before.edges.clone();
    for (k, o) in origin.iter().enumerate() {
        let (Some(o), Some(n)) = (o, new.familles.get(k)) else { continue };
        let Some(a) = before.reglages.familles.get(*o) else { continue };
        if a.nom.trim().is_empty() {
            continue;
        }
        for e in &mut edges {
            let Some(f) = e.fiche.as_mut() else { continue };
            if f.get("famille").to_lowercase() != a.nom.trim().to_lowercase() {
                continue;
            }
            if !n.nom.trim().is_empty() && n.nom.trim() != a.nom.trim() {
                f.set("famille", n.nom.trim());
            }
            if e.color == a.couleur {
                e.color = n.couleur;
            }
        }
    }
    edges
}
