//! Fenêtre « Fiche » d'un objet ou d'une flèche, et lignes de fiche
//! dessinées sous les objets.

use super::*;
use crate::fiche::{self, CARD_FIELDS, EDGE_FIELDS, Fiche, Field, NODE_FIELDS, Sort};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FicheTarget {
    Node(Id),
    Edge(Id),
}

pub(crate) struct FicheEdit {
    target: FicheTarget,
    draft: Fiche,
    /// Étiquette d'une flèche (son texte habituel).
    label: String,
    focus: bool,
    /// Recherche dans la base GDM, ouverte depuis la fiche.
    gdm_query: Option<String>,
}

const WARN: Color32 = Color32::from_rgb(176, 96, 0);
const FIELD_W: f32 = 290.0;

/// Une ligne de la grille : libellé, saisie, case « sur le schéma », et
/// l'erreur dessous. Renvoie la réponse de la saisie.
/// Choix proposés dans une ligne : familles de câbles (nom, couleur) pour
/// le champ Famille, câbles types pour le champ Câble.
#[derive(Default)]
struct Choices {
    familles: Vec<(String, [u8; 4])>,
    cables: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
fn field_row(
    ui: &mut egui::Ui,
    d: &Field,
    champs: &mut BTreeMap<String, String>,
    afficher: &mut BTreeSet<String>,
    hint: &str,
    err: Option<&str>,
    check: bool,
    choices: &Choices,
) -> egui::Response {
    ui.label(d.label);
    let mut v = champs.get(d.key).cloned().unwrap_or_default();
    let r = if d.sort == Sort::Famille {
        // Une liste, pas une saisie : les familles viennent des Réglages.
        let swatch = |ui: &mut egui::Ui, c: [u8; 4]| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 10.0), egui::Sense::hover());
            ui.painter().line_segment([r.left_center(), r.right_center()], egui::Stroke::new(4.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])));
        };
        let current = choices.familles.iter().find(|(n, _)| n.to_lowercase() == v.trim().to_lowercase()).cloned();
        let mut picked: Option<String> = None;
        let r = ui
            .allocate_ui_with_layout(egui::vec2(FIELD_W, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some((_, c)) = &current {
                    swatch(ui, *c);
                }
                egui::ComboBox::from_id_salt(("famille", d.key))
                    .width(FIELD_W - 34.0)
                    .selected_text(if v.trim().is_empty() { "Aucune".to_string() } else { v.clone() })
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(v.trim().is_empty(), "Aucune").clicked() {
                            picked = Some(String::new());
                        }
                        for (n, c) in &choices.familles {
                            let r = ui.horizontal(|ui| {
                                swatch(ui, *c);
                                ui.selectable_label(current.as_ref().is_some_and(|(m, _)| m == n), n)
                            });
                            if r.inner.clicked() {
                                picked = Some(n.clone());
                            }
                        }
                    })
                    .response
            })
            .inner;
        if let Some(p) = picked {
            v = p;
            let mut r = r.clone();
            r.mark_changed();
            if v.is_empty() {
                champs.remove(d.key);
            } else {
                champs.insert(d.key.to_string(), v.clone());
            }
        }
        r
    } else if d.sort == Sort::Notes {
        ui.add_sized([FIELD_W, 48.0], TextEdit::multiline(&mut v).hint_text(hint))
    } else if d.key == "cable" && !choices.cables.is_empty() {
        // Saisie libre, plus les câbles types de la famille.
        let mut picked = None;
        let r = ui
            .allocate_ui_with_layout(egui::vec2(FIELD_W, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let r = ui.add_sized([FIELD_W - 58.0, 22.0], TextEdit::singleline(&mut v).hint_text(hint));
                ui.menu_button("Liste", |ui| {
                    for c in &choices.cables {
                        if ui.button(c).clicked() {
                            picked = Some(c.clone());
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("Câbles types de cette famille (modifiables dans Réglages)");
                r
            })
            .inner;
        if let Some(c) = picked {
            v = c;
            champs.insert(d.key.to_string(), v.clone());
        }
        r
    } else {
        ui.add_sized([FIELD_W, 22.0], TextEdit::singleline(&mut v).hint_text(hint))
    };
    if r.changed() {
        // On garde la saisie telle quelle (espaces compris) pendant la frappe.
        if v.is_empty() {
            champs.remove(d.key);
        } else {
            champs.insert(d.key.to_string(), v);
        }
    }
    if !check {
        ui.label("");
    } else if d.sort == Sort::Count {
        // Connecteurs et nombre de câbles : toujours dessinés.
        ui.add_enabled(false, egui::Checkbox::new(&mut true, "")).on_disabled_hover_text("Toujours dessiné sur le schéma");
    } else {
        let mut shown = afficher.contains(d.key);
        if ui.checkbox(&mut shown, "").on_hover_text("Afficher ce champ sur le schéma et dans le PDF").changed() {
            if shown {
                afficher.insert(d.key.to_string());
            } else {
                afficher.remove(d.key);
            }
        }
    }
    ui.end_row();
    if let Some(err) = err {
        ui.label("");
        ui.label(egui::RichText::new(err).small().color(text::ERROR_RED));
        ui.end_row();
    }
    r
}

impl SkemzApp {
    pub(super) fn open_fiche(&mut self, target: FicheTarget) {
        self.stop_editing();
        let (draft, label) = match target {
            FicheTarget::Node(id) => {
                let Some(n) = self.board.node(id) else { return };
                self.selection = vec![id];
                self.selected_edge = None;
                (n.fiche.clone().unwrap_or_default(), String::new())
            }
            FicheTarget::Edge(id) => {
                let Some(e) = self.board.edge(id) else { return };
                self.selection.clear();
                self.selected_edge = Some(id);
                (e.fiche.clone().unwrap_or_default(), e.label.clone())
            }
        };
        self.fiche_edit = Some(FicheEdit { target, draft, label, focus: true, gdm_query: None });
    }

    /// Bloc qui peut avoir une fiche (pas les textes ni les tableaux).
    pub(super) fn fiche_capable(&self, id: Id) -> bool {
        self.board.node(id).is_some_and(|n| matches!(n.kind, Kind::Image | Kind::Rect | Kind::Ellipse | Kind::Sticky))
    }

    /// Nom proposé quand le champ Nom est vide (numéro compris).
    fn default_name(&self, id: Id, f: &Fiche, original: Option<&Fiche>) -> String {
        let mut g = f.clone();
        g.set("nom", "");
        let same_base = original.is_some_and(|o| o.numero > 0 && o.base().to_lowercase() == g.base().to_lowercase());
        g.numero = if same_base { original.map_or(0, |o| o.numero) } else { fiche::next_number(&self.board, &g.base(), Some(id)) };
        g.name()
    }

    pub(super) fn fiche_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.fiche_edit.take() else { return };
        // Échap ferme d'abord un menu ouvert (famille, câbles types), pas la fiche.
        let popup_open = egui::Popup::is_any_open(ctx);
        // Objet disparu (annulation, rechargement) : on ferme.
        let exists = match ed.target {
            FicheTarget::Node(id) => self.board.node(id).is_some(),
            FicheTarget::Edge(id) => self.board.edge(id).is_some(),
        };
        if !exists {
            return;
        }
        let (title, defs, original) = match ed.target {
            FicheTarget::Node(id) => {
                let n = self.board.node(id).expect("vérifié");
                (String::new(), NODE_FIELDS, n.fiche.clone())
            }
            FicheTarget::Edge(id) => {
                let e = self.board.edge(id).expect("vérifié");
                let end = |end: &board::End| end.node_id().and_then(|i| self.board.node(i)).map(fiche::node_name).unwrap_or_else(|| "—".into());
                (format!("Flèche — {} → {}", end(&e.from), end(&e.to)), EDGE_FIELDS, e.fiche.clone())
            }
        };
        let default_name = match ed.target {
            FicheTarget::Node(id) => self.default_name(id, &ed.draft, original.as_ref()),
            FicheTarget::Edge(_) => String::new(),
        };
        let title = match ed.target {
            FicheTarget::Node(_) => {
                let n = ed.draft.get("nom");
                format!("Fiche — {}", if n.is_empty() { default_name.as_str() } else { n })
            }
            FicheTarget::Edge(_) => title,
        };
        let mut errors: Vec<Option<String>> = defs.iter().map(|d| fiche::check(d.sort, ed.draft.get(d.key)).map(str::to_string)).collect();
        // Lien de plusieurs câbles : les connecteurs tapés (« 1-4, 7 ») doivent
        // exister et être aussi nombreux que les câbles.
        if let FicheTarget::Edge(eid) = ed.target
            && let Some(e) = self.board.edge(eid)
        {
            let qty = ed.draft.get("quantite").parse::<u16>().unwrap_or(1).clamp(1, 999);
            for (i, d) in defs.iter().enumerate() {
                let end = match d.key {
                    "port_depart" => e.from,
                    "port_arrivee" => e.to,
                    _ => continue,
                };
                if let Err(msg) = self.board.check_port_list(end, d.key == "port_arrivee", ed.draft.get(d.key), qty) {
                    errors[i] = Some(msg);
                }
            }
        }
        let card_errors: Vec<Vec<Option<&'static str>>> =
            ed.draft.cartes.iter().map(|c| CARD_FIELDS.iter().map(|d| fiche::check(d.sort, c.get(d.key))).collect()).collect();
        let has_errors = errors.iter().any(Option::is_some) || card_errors.iter().flatten().any(Option::is_some);
        let card_remarks = match ed.target {
            FicheTarget::Node(id) => fiche::card_remarks(&self.board, id, &ed.draft),
            FicheTarget::Edge(_) => Vec::new(),
        };
        let is_node = matches!(ed.target, FicheTarget::Node(_));
        // Les cartes réseau s'insèrent après les connecteurs.
        let split = if is_node { defs.iter().position(|d| d.key == "ports_reseau").map_or(defs.len(), |i| i + 1) } else { defs.len() };
        let net_ports_auto = ed.draft.cartes.len();
        // Base GDM : modèles trouvés pour la recherche en cours.
        let gdm_ready = is_node && !self.gdm().models.is_empty();
        let gdm_found: Vec<crate::gdm::Model> = match (&ed.gdm_query, gdm_ready) {
            (Some(q), true) if !q.trim().is_empty() => crate::gdm::search(&self.gdm().models, q).into_iter().take(60).cloned().collect(),
            _ => Vec::new(),
        };

        let mut save = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique("fiche")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.heading(title);
            ui.add_space(6.0);
            if is_node {
                match &mut ed.gdm_query {
                    None => {
                        let b = ui.add_enabled(gdm_ready, egui::Button::new("Choisir dans la base GDM…"));
                        let b = if gdm_ready { b.on_hover_text("Fabricant, modèle et prix d'achat d'après la base") } else { b.on_disabled_hover_text("Fichier › Base GDM… pour importer un export") };
                        if b.clicked() {
                            ed.gdm_query = Some(String::new());
                        }
                    }
                    Some(q) => {
                        let mut pick = None;
                        let mut close_search = false;
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let r = ui.add_sized([330.0, 22.0], TextEdit::singleline(q).hint_text("ex. RZ970, PTZ, mélangeur…"));
                                if !r.has_focus() && q.is_empty() {
                                    r.request_focus();
                                }
                                if ui.small_button("Fermer").clicked() {
                                    close_search = true;
                                }
                            });
                            if !q.trim().is_empty() {
                                if gdm_found.is_empty() {
                                    ui.label(egui::RichText::new("Rien trouvé.").weak());
                                }
                                egui::ScrollArea::vertical().id_salt("gdm-resultats").max_height(200.0).show(ui, |ui| {
                                    for m in &gdm_found {
                                        if ui.selectable_label(false, super::gdm_ui::model_line(m)).clicked() {
                                            pick = Some(m.clone());
                                        }
                                    }
                                });
                            }
                        });
                        if let Some(m) = pick {
                            super::gdm_ui::fill_from_model(&mut ed.draft, &m);
                            close_search = true;
                        }
                        if close_search {
                            ed.gdm_query = None;
                        }
                    }
                }
                ui.add_space(6.0);
            }
            // Ce qui précède (titre, recherche GDM) est déduit : la fenêtre tient à l'écran.
            let used = ui.min_rect().height();
            let max_h = (ctx.content_rect().height() - 150.0 - used).max(160.0);
            egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            let mut first = true;
            // Familles de câbles du schéma, et les câbles types de celle choisie.
            let familles: Vec<(String, [u8; 4])> = self.board.reglages.familles.iter().map(|f| (f.nom.clone(), f.couleur)).collect();
            let cables: Vec<String> = self.board.reglages.famille(ed.draft.get("famille")).map(|f| f.cables.clone()).unwrap_or_default();
            let mut grid = |ui: &mut egui::Ui, name: &str, range: std::ops::Range<usize>, ed: &mut FicheEdit, header: bool| {
                egui::Grid::new(name).num_columns(3).min_col_width(90.0).spacing([10.0, 5.0]).show(ui, |ui| {
                    if header {
                        ui.label("");
                        ui.label("");
                        ui.label(egui::RichText::new("Sur le schéma").small().weak());
                        ui.end_row();
                        if matches!(ed.target, FicheTarget::Edge(_)) {
                            ui.label("Étiquette");
                            let r = ui.add_sized([FIELD_W, 22.0], TextEdit::singleline(&mut ed.label).hint_text("ex. SDI, HDMI, Dante"));
                            if ed.focus {
                                r.request_focus();
                                ed.focus = false;
                            }
                            ui.add_enabled(false, egui::Checkbox::new(&mut true, "")).on_disabled_hover_text("L'étiquette est toujours affichée sur la flèche");
                            ui.end_row();
                        }
                    }
                    for i in range {
                        let d = &defs[i];
                        let auto = match (ed.target, d.key) {
                            (FicheTarget::Edge(id), "port_depart") => self.board.edge(id).and_then(|e| self.port_hint(e, false)),
                            (FicheTarget::Edge(id), "port_arrivee") => self.board.edge(id).and_then(|e| self.port_hint(e, true)),
                            (FicheTarget::Node(_), "ports_reseau") if net_ports_auto > 0 => Some(format!("{net_ports_auto} (un par carte réseau)")),
                            _ => None,
                        };
                        let hint = if d.key == "nom" { default_name.as_str() } else { auto.as_deref().unwrap_or(d.hint) };
                        let choices = Choices {
                            familles: if d.sort == Sort::Famille { familles.clone() } else { Vec::new() },
                            cables: if d.key == "cable" { cables.clone() } else { Vec::new() },
                        };
                        let r = field_row(ui, d, &mut ed.draft.champs, &mut ed.draft.afficher, hint, errors[i].as_deref(), d.sort != Sort::Famille, &choices);
                        if ed.focus && first {
                            r.request_focus();
                            ed.focus = false;
                        }
                        first = false;
                    }
                });
            };
            grid(ui, "fiche-champs", 0..split, &mut ed, true);
            if is_node {
                // Cartes réseau : chacune son IP, son masque, son VLAN…
                ui.add_space(8.0);
                let mut remove = None;
                for (k, errs) in card_errors.iter().enumerate() {
                    egui::Frame::group(ui.style()).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("Carte réseau {}", k + 1)).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Retirer").on_hover_text("Retirer cette carte réseau").clicked() {
                                    remove = Some(k);
                                }
                            });
                        });
                        egui::Grid::new(("fiche-carte", k)).num_columns(3).min_col_width(80.0).spacing([10.0, 5.0]).show(ui, |ui| {
                            let c = &mut ed.draft.cartes[k];
                            // Le nom de la carte n'a pas sa case : il préfixe la ligne affichée.
                            for (j, d) in CARD_FIELDS.iter().enumerate() {
                                field_row(ui, d, &mut c.champs, &mut c.afficher, d.hint, errs[j], d.key != "nom", &Choices::default());
                            }
                        });
                        for (_, r) in card_remarks.iter().filter(|(i, _)| *i == k) {
                            ui.label(egui::RichText::new(format!("⚠ {r}")).color(WARN));
                        }
                    });
                    ui.add_space(4.0);
                }
                if let Some(k) = remove {
                    ed.draft.cartes.remove(k);
                }
                let label = if ed.draft.cartes.is_empty() { "+ Ajouter une carte réseau (IP)" } else { "+ Ajouter une carte réseau" };
                if ui.button(label).on_hover_text("Une carte par réseau : Dante primaire, secondaire, contrôle…").clicked() {
                    let mut c = fiche::Carte::default();
                    // Par défaut, on affiche l'IP comme la carte d'avant.
                    if ed.draft.cartes.last().is_none_or(|p| p.shows("ip")) {
                        c.show("ip", true);
                    }
                    ed.draft.cartes.push(c);
                }
                ui.add_space(8.0);
            }
            grid(ui, "fiche-champs-fin", split..defs.len(), &mut ed, false);
            });
            if matches!(ed.target, FicheTarget::Node(_)) {
                ui.add_space(4.0);
                let mut counted = !ed.draft.hors_liste;
                ui.checkbox(&mut counted, "Compter dans la liste du matériel")
                    .on_hover_text("Décocher pour un instrument de musicien, un accessoire prêté…");
                ed.draft.hors_liste = !counted;
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let ok = ui.add_enabled(!has_errors, egui::Button::new("Enregistrer")).on_hover_text(format!("{CMD}+Entrée"));
                if ok.clicked() {
                    save = true;
                }
                if ui.button("Annuler").clicked() {
                    cancel = true;
                }
                if has_errors {
                    ui.label(egui::RichText::new("Corriger les champs en rouge").small().color(text::ERROR_RED));
                }
            });
            if !popup_open && ui.input(|i| i.key_pressed(Key::Escape)) {
                cancel = true;
            }
            if !has_errors && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
                save = true;
            }
        });
        if save {
            self.apply_fiche(ed);
        } else if !cancel {
            self.fiche_edit = Some(ed);
        }
    }

    fn apply_fiche(&mut self, ed: FicheEdit) {
        let mut f = ed.draft;
        // Espaces autour des valeurs retirés à l'enregistrement.
        let champs: Vec<(String, String)> = f.champs.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (k, v) in champs {
            f.set(&k, &v);
        }
        for c in &mut f.cartes {
            let champs: Vec<(String, String)> = c.champs.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            for (k, v) in champs {
                c.set(&k, &v);
            }
        }
        f.drop_empty_cards();
        let before = self.board.clone();
        match ed.target {
            FicheTarget::Node(id) => {
                let original = self.board.node(id).and_then(|n| n.fiche.clone());
                let same_base = original.as_ref().is_some_and(|o| o.numero > 0 && o.base().to_lowercase() == f.base().to_lowercase());
                f.numero = if same_base { original.map_or(0, |o| o.numero) } else { fiche::next_number(&self.board, &f.base(), Some(id)) };
                let empty = f.champs.is_empty() && f.afficher.is_empty() && f.cartes.is_empty();
                let keep = !empty || self.board.node(id).is_some_and(|n| n.kind == Kind::Image);
                if let Some(n) = self.board.node_mut(id) {
                    n.fiche = keep.then_some(f);
                    n.fit_ports();
                }
                // Moins de connecteurs qu'avant : les liens accrochés suivent.
                let attached: Vec<Id> = self.board.edges.iter().filter(|e| e.from.node_id() == Some(id) || e.to.node_id() == Some(id)).map(|e| e.id).collect();
                for e in attached {
                    self.board.sync_bus(e);
                    self.board.reseat_ports(e);
                }
            }
            FicheTarget::Edge(id) => {
                let old = self.board.edge(id).and_then(|e| e.fiche.as_ref()).map(|o| o.get("famille").to_string()).unwrap_or_default();
                let new = f.get("famille").to_string();
                let color = self.board.reglages.famille(&new).map(|fa| fa.couleur);
                if let Some(e) = self.board.edge_mut(id) {
                    e.label = ed.label.trim().to_string();
                    e.fiche = (f != Fiche::default()).then_some(f);
                    // Nouvelle famille : sa couleur (une couleur choisie à la
                    // main ensuite l'emporte).
                    if new != old
                        && let Some(c) = color
                    {
                        e.color = c;
                    }
                }
                if new != old {
                    // Le lien suivant sera de la même famille.
                    self.new_family = Some(new);
                }
                self.board.sync_bus(id);
                // Connecteurs tapés un par un (vérifiés dans la fenêtre).
                if let Err(e) = self.board.apply_port_lists(id) {
                    self.status = e;
                }
                self.board.sync_bus(id);
            }
        }
        if !before.same_content(&self.board) {
            self.history.push(before);
            self.changed();
            self.status = "Fiche enregistrée".into();
        }
    }

    /// Lignes de fiche sous un objet (nom, IP…), à l'écran.
    pub(super) fn draw_fiche_lines(&self, painter: &egui::Painter, origin: Pos2, n: &board::Node) {
        if n.fiche.is_none() {
            return;
        }
        let z = self.cam.zoom;
        let measure = |line: &str, size: f32, bold: bool| {
            let g = painter.layout_job(text::fiche_job(line, bold, size, Color32::BLACK));
            (g.size(), text::baseline(&g))
        };
        let color = text::fade(text::FICHE_COLOR, if n.parts().contains(&board::Part::Text) { n.opacity.text } else { 1.0 });
        let cx = self.cam.to_screen(origin, n.rect.center()).x;
        for line in text::fiche_placed(n, &self.board.reglages, &measure) {
            let Some(first) = line.first() else { continue };
            // Remis en page à la taille de l'écran : centré et aligné sur la
            // ligne de base à toutes les échelles.
            let top = self.cam.to_screen(origin, first.rect.min).y.min(line.iter().map(|p| self.cam.to_screen(origin, p.rect.min).y).fold(f32::MAX, f32::min));
            let parts: Vec<(String, f32, bool)> = line.iter().map(|p| (p.text.clone(), p.size * z, p.bold)).collect();
            let (placed, _) = text::place_line(&parts, cx, top, &measure);
            for p in placed {
                let g = painter.layout_job(text::fiche_job(&p.text, p.bold, p.size, color));
                painter.galley(p.rect.min, g, color);
            }
        }
    }

    /// Connecteurs numérotés d'un objet (entrées à gauche, sorties à droite).
    /// Aide sous le champ « Port de départ / d'arrivée » d'un lien.
    fn port_hint(&self, e: &board::Edge, to: bool) -> Option<String> {
        let label = self.board.end_label(e, to)?;
        if self.board.passage_at(e, to).is_some() {
            return Some(format!("{label} ; ex. 9-12 (retirées des autres liens)"));
        }
        Some(if e.quantity() > 1 { format!("{label} ; ou n° choisis : 1-4, 7…") } else { label })
    }

    pub(super) fn draw_pins(&self, painter: &egui::Painter, origin: Pos2, n: &board::Node, used: &board::UsedPorts) {
        if n.port_counts().total() == 0 {
            return;
        }
        let z = self.cam.zoom;
        for p in crate::ports::pins(n, used) {
            let at = self.cam.to_screen(origin, p.at);
            let (fill, ring) = match p.state {
                crate::ports::State::Free => (Color32::WHITE, Color32::from_rgb(124, 130, 144)),
                crate::ports::State::Used => (Color32::from_rgb(43, 46, 54), Color32::from_rgb(43, 46, 54)),
                crate::ports::State::Clash => (text::ERROR_RED, text::ERROR_RED),
            };
            let r = (crate::ports::PIN_R * z).max(2.0);
            painter.circle(at, r, fill, Stroke::new((1.2 * z).clamp(0.8, 2.0), ring));
            let size = p.label_size * z;
            if size >= 7.0 {
                let col = if p.state == crate::ports::State::Clash { text::ERROR_RED } else { Color32::from_rgb(43, 46, 54) };
                let g = painter.layout_no_wrap(p.number.to_string(), FontId::proportional(size), col);
                let c = self.cam.to_screen(origin, p.label_at);
                let x = c.x - g.size().x * p.label_anchor();
                let r = Rect::from_min_size(pos2(x, c.y - g.size().y / 2.0), g.size()).expand2(vec2(2.0, 0.0));
                painter.rect_filled(r, CornerRadius::same(3), Color32::from_white_alpha(215));
                painter.galley(pos2(x, c.y - g.size().y / 2.0), g, col);
            }
        }
    }
}
