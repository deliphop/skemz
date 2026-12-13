//! Fenêtre « Base GDM » (importer un export, poser un rack) et recherche
//! d'un modèle depuis la fiche d'un objet.

use super::*;
use crate::fiche;
use crate::gdm::{self, Base, Model, Unit};

/// Bases chargées et modèles calculés (gardés en mémoire tant qu'on ne
/// réimporte pas).
#[derive(Default)]
pub(super) struct GdmCache {
    pub bases: Vec<Base>,
    pub models: Vec<Model>,
}

#[derive(Default)]
pub(super) struct GdmDialog {
    rack: Option<String>,
    with_cables: bool,
    note: String,
}

/// Câbles : posés sur un schéma, ils l'encombrent sans rien dire.
fn is_cable(u: &Unit) -> bool {
    let c = u.categorie.to_lowercase();
    c.contains("câbl") || c.contains("cabl") || c.contains("câble") || c.contains("cable")
}

impl SkemzApp {
    pub(super) fn gdm(&mut self) -> &GdmCache {
        if self.gdm.is_none() {
            let bases = gdm::load();
            let models = gdm::models(&bases);
            self.gdm = Some(GdmCache { bases, models });
        }
        self.gdm.as_ref().expect("chargé")
    }

    pub(super) fn open_gdm(&mut self) {
        self.stop_editing();
        self.gdm_dialog = Some(GdmDialog::default());
    }

    fn import_gdm(&mut self, d: &mut GdmDialog) {
        if self.dialogs_missing() {
            return;
        }
        let Some(p) = files::pick_any(&[("Export GDM", &["xlsx", "xls", "csv"])]) else { return };
        match gdm::read(&p) {
            Ok(base) => {
                let n = base.unites.len();
                let mut bases = gdm::load();
                gdm::merge(&mut bases, base);
                d.note = match gdm::save(&bases) {
                    Ok(()) => format!("{} importée{}.", unites(n), if n > 1 { "s" } else { "" }),
                    Err(e) => format!("Import lu mais pas enregistré : {e}"),
                };
                self.gdm = None;
            }
            Err(e) => d.note = e,
        }
    }

    pub(super) fn gdm_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.gdm_dialog.take() else { return };
        let (mut close, mut import, mut remove, mut place) = (false, false, None, None);
        let bases: Vec<(String, String, String, usize)> =
            self.gdm().bases.iter().map(|b| (b.fichier.clone(), b.secteurs.join(", "), b.edite_le.clone(), b.unites.len())).collect();
        let racks: Vec<(String, usize, usize)> = gdm::racks(&self.gdm().bases)
            .into_iter()
            .map(|(k, v)| {
                let cables = v.iter().filter(|u| is_cable(u)).count();
                (k, v.len(), cables)
            })
            .collect();
        egui::Modal::new(egui::Id::unique("base-gdm")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.heading("Base GDM");
            ui.label(
                egui::RichText::new("Un export de GDM (.xlsx ou .csv), gardé sur cet ordinateur et jamais envoyé en ligne. Sont lus : description, marque, catégorie, n° de série, code-barre, prix d'achat, hashtags ; ni factures ni fournisseurs.")
                    .small()
                    .weak(),
            );
            ui.add_space(8.0);
            if bases.is_empty() {
                ui.label("Aucune base importée.");
            }
            for (i, (file, sect, date, n)) in bases.iter().enumerate() {
                ui.horizontal(|ui| {
                    let sect = if sect.is_empty() { String::new() } else { format!("{sect} · ") };
                    let date = if date.is_empty() { String::new() } else { format!(" · édité le {date}") };
                    ui.label(format!("{sect}{}{date}", unites(*n)));
                    ui.label(egui::RichText::new(file).small().weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Retirer").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            ui.add_space(4.0);
            if ui.button("Importer un export GDM…").on_hover_text("Un nouvel export du même secteur remplace l'ancien ; un autre secteur s'ajoute").clicked() {
                import = true;
            }
            if !racks.is_empty() {
                ui.add_space(12.0);
                ui.strong("Poser un rack ou une liste (hashtag)");
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for (tag, n, cables) in &racks {
                        let label = if *cables > 0 { format!("{tag}   {}, dont {cables} câble{}", unites(*n), if *cables > 1 { "s" } else { "" }) } else { format!("{tag}   {}", unites(*n)) };
                        if ui.selectable_label(d.rack.as_deref() == Some(tag), label).clicked() {
                            d.rack = Some(tag.clone());
                        }
                    }
                });
                ui.checkbox(&mut d.with_cables, "Poser aussi les câbles");
                ui.add_enabled_ui(d.rack.is_some(), |ui| {
                    if ui.button("Poser sur le schéma").on_hover_text("Chaque unité devient un rectangle avec sa fiche, regroupés dans une zone de fond").clicked() {
                        place = d.rack.clone();
                    }
                });
            }
            if !d.note.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&d.note).small());
            }
            ui.add_space(8.0);
            if ui.button("Fermer").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                close = true;
            }
        });
        if import {
            self.import_gdm(&mut d);
        }
        if let Some(i) = remove {
            let mut bases = gdm::load();
            if i < bases.len() {
                bases.remove(i);
                d.note = match gdm::save(&bases) {
                    Ok(()) => "Base retirée.".into(),
                    Err(e) => format!("Impossible : {e}"),
                };
            }
            self.gdm = None;
        }
        if let Some(tag) = place {
            let n = self.place_rack(&tag, d.with_cables);
            self.status = format!("{tag} : {n} objet(s) posé(s)");
            close = true;
        }
        if !close {
            self.gdm_dialog = Some(d);
        }
    }

    /// Pose les unités d'un hashtag : une zone de fond titrée et un
    /// rectangle par unité, en grille, au centre de la vue.
    fn place_rack(&mut self, tag: &str, with_cables: bool) -> usize {
        let cache = self.gdm();
        let units: Vec<Unit> = gdm::racks(&cache.bases)
            .get(tag)
            .map(|v| v.iter().filter(|u| with_cables || !is_cable(u)).map(|u| (*u).clone()).collect())
            .unwrap_or_default();
        let prices: Vec<Option<f64>> = units.iter().map(|u| gdm::model_price(&cache.models, u).or(u.prix)).collect();
        if units.is_empty() {
            return 0;
        }
        self.checkpoint();
        let (w, h, gap) = (200.0, 90.0, 40.0);
        let cols = (units.len() as f32).sqrt().ceil().max(1.0) as usize;
        let rows = units.len().div_ceil(cols);
        let size = vec2(cols as f32 * (w + gap) - gap, rows as f32 * (h + gap) - gap);
        // À droite de ce qui existe déjà (jamais par-dessus), sinon au centre.
        let existing = self.board.nodes.iter().map(|n| n.rect).reduce(|a, b| a.union(b));
        let origin = match existing {
            Some(b) => pos2(b.max.x + 160.0, b.min.y + 80.0),
            None => self.cam.to_world(Pos2::ZERO, (self.canvas_size / 2.0).to_pos2()) - size / 2.0,
        };
        let zone = Rect::from_min_size(origin - vec2(40.0, 80.0), size + vec2(80.0, 120.0));
        let z = self.board.add_node(Kind::Rect, zone, PALETTE[4].1);
        if let Some(n) = self.board.node_mut(z) {
            n.fond = true;
            n.opacity.fill = 0.35;
        }
        let title = self.board.add_node(Kind::Text, Rect::from_min_size(zone.min + vec2(20.0, 14.0), vec2(size.x.max(200.0), 36.0)), DEFAULT_TEXT_COLOR);
        if let Some(n) = self.board.node_mut(title) {
            n.text = tag.trim_start_matches('#').replace('_', " ");
            n.style.size = Some(24.0);
            n.style.bold = true;
        }
        let mut ids = vec![z, title];
        for (i, (u, prix)) in units.iter().zip(prices).enumerate() {
            let at = origin + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (h + gap));
            let id = self.board.add_node(Kind::Rect, Rect::from_min_size(at, vec2(w, h)), PALETTE[0].1);
            let mut f = fiche::Fiche::default();
            fill_from_unit(&mut f, u, prix);
            f.numero = fiche::next_number(&self.board, &f.base(), None);
            if let Some(n) = self.board.node_mut(id) {
                n.text = u.description.clone();
                n.fiche = Some(f);
            }
            ids.push(id);
        }
        self.selection = ids;
        self.fit(Some(zone));
        self.changed();
        units.len()
    }
}

/// Fiche remplie depuis une unité de la base.
pub(super) fn fill_from_unit(f: &mut fiche::Fiche, u: &Unit, prix: Option<f64>) {
    f.set("fabricant", &u.marque);
    f.set("modele", &u.description);
    f.set("serie", &u.serie);
    f.set("code_barre", &u.code_barre);
    if let Some(id) = u.id {
        f.set("ref_gdm", &id.to_string());
    }
    if let Some(p) = prix {
        f.set("prix", &crate::table::format_num(p));
    }
}

/// Fiche remplie depuis un modèle du catalogue (pas d'unité précise).
pub(super) fn fill_from_model(f: &mut fiche::Fiche, m: &Model) {
    // Autre modèle : le n° de série, le code-barre et la référence GDM
    // désignaient un appareil précis, ils ne valent plus.
    if f.get("fabricant") != m.marque.trim() || f.get("modele") != m.description.trim() {
        for k in ["serie", "code_barre", "ref_gdm"] {
            f.set(k, "");
        }
    }
    f.set("fabricant", &m.marque);
    f.set("modele", &m.description);
    f.set("prix", &m.prix.map(crate::table::format_num).unwrap_or_default());
}

/// Une ligne de résultat de recherche.
pub(super) fn model_line(m: &Model) -> String {
    let marque = if m.marque.is_empty() { String::new() } else { format!("{} · ", m.marque) };
    let prix = m.prix.map(|p| format!(" · {} CHF", crate::table::format_num(p))).unwrap_or_default();
    format!("{marque}{}   ({}, {} en stock{prix})", m.description, m.categorie, m.count)
}

fn unites(n: usize) -> String {
    format!("{n} unité{}", if n > 1 { "s" } else { "" })
}
