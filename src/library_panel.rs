//! Panneau « Bibliothèque » : vignettes des images du dossier bibliothèque,
//! à glisser sur le schéma (ou à cliquer pour les poser au centre).

use super::*;
use crate::library::{self, Item};
use std::time::SystemTime;

/// Taille des vignettes, en points.
const THUMB: f32 = 92.0;
/// Plus grand côté d'un élément de bibliothèque posé sur le schéma.
const LIB_MAX: f32 = 240.0;
/// Délai entre deux vérifications du dossier (changements faits ailleurs).
const RESCAN_SECS: f64 = 2.0;

/// Élément tiré depuis la bibliothèque (charge utile du glisser-déposer).
#[derive(Clone)]
pub(super) struct LibDrag(pub PathBuf);

pub(super) enum LibDialog {
    Rename(Item, String),
    Delete(Item),
}

impl LibraryState {
    /// Nom et catégorie d'un symbole de la bibliothèque.
    pub fn item_info(&self, path: &Path) -> Option<(String, String)> {
        self.items.iter().find(|it| it.path == path).map(|it| (it.name.clone(), it.category.clone()))
    }
}

pub(super) struct LibraryState {
    pub open: bool,
    app_dir: PathBuf,
    pub dir: PathBuf,
    items: Vec<Item>,
    stamp: u64,
    last_check: f64,
    /// Délai entre deux relectures du dossier : 2 s en local, plus long si la
    /// lecture est lente (disque réseau), pour ne jamais figer l'interface.
    interval: f64,
    search: String,
    /// Dossier montré (« Son/Micros », sous-dossiers compris ; vide : la
    /// racine seule) ; None : tous. Gardé d'un lancement à l'autre.
    filter: Option<String>,
    /// Le champ de recherche a le clavier : les raccourcis du schéma se taisent.
    pub typing: bool,
    thumbs: HashMap<PathBuf, (Option<SystemTime>, egui::TextureHandle)>,
    /// Fiches types lues dans les images (avec la vignette, même lecture).
    models: HashMap<PathBuf, Option<crate::fiche::Fiche>>,
    broken: HashSet<PathBuf>,
    pub dialog: Option<LibDialog>,
}

impl LibraryState {
    pub fn new() -> Self {
        let app_dir = files::app_dir();
        let dir = library::current_dir(&app_dir);
        // Symboles de départ, une seule fois, et seulement dans le dossier par
        // défaut : jamais dans un dossier partagé choisi par l'utilisateur.
        if !library::is_custom(&app_dir) {
            let _ = library::seed(&app_dir, &dir);
        }
        let app_dir_for_filter = app_dir.clone();
        let mut s = LibraryState {
            open: false,
            app_dir,
            dir,
            items: Vec::new(),
            stamp: 0,
            last_check: f64::NEG_INFINITY,
            interval: RESCAN_SECS,
            search: String::new(),
            filter: library::filter(&app_dir_for_filter),
            typing: false,
            thumbs: HashMap::new(),
            models: HashMap::new(),
            broken: HashSet::new(),
            dialog: None,
        };
        s.rescan();
        s
    }

    fn rescan(&mut self) {
        self.items = library::scan(&self.dir);
        self.stamp = library::fingerprint(&self.dir);
    }

    fn matches(&self, it: &Item) -> bool {
        if let Some(f) = &self.filter
            && !library::in_category(&it.category, f)
        {
            return false;
        }
        let q = self.search.trim().to_lowercase();
        q.is_empty() || it.name.to_lowercase().contains(&q) || it.category.to_lowercase().contains(&q)
    }

    /// Dossier où ranger une image ajoutée : celui qu'on regarde.
    fn target_category(&self) -> String {
        self.filter.clone().unwrap_or_default()
    }

    /// Choix du dossier montré, gardé dans les réglages.
    fn set_filter(&mut self, filter: Option<String>) -> Result<(), String> {
        self.filter = filter;
        library::set_filter(&self.app_dir, self.filter.as_deref()).map_err(|e| format!("Réglage impossible à enregistrer : {e}"))
    }
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl SkemzApp {
    /// Vérifie de temps en temps si le dossier a changé (Finder, collègue…).
    fn library_poll(&mut self) {
        if self.now - self.lib.last_check < self.lib.interval {
            return;
        }
        self.lib.last_check = self.now;
        let t0 = std::time::Instant::now();
        let changed = library::fingerprint(&self.lib.dir) != self.lib.stamp;
        // Lecture qui coûte plus de 1 % du temps : on espace (jusqu'à 30 s).
        self.lib.interval = (t0.elapsed().as_secs_f64() * 100.0).clamp(RESCAN_SECS, 30.0);
        if changed {
            self.lib.rescan();
        }
    }

    fn library_thumb(&mut self, ctx: &egui::Context, it: &Item) -> Option<egui::TextureHandle> {
        let m = mtime(&it.path);
        if let Some((t, tex)) = self.lib.thumbs.get(&it.path)
            && *t == m
        {
            return Some(tex.clone());
        }
        if self.lib.broken.contains(&it.path) {
            return None;
        }
        let px = (THUMB * ctx.pixels_per_point() * 1.5) as u32;
        let svg = it.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let bytes = std::fs::read(&it.path).map_err(|e| e.to_string());
        if let Ok(b) = &bytes {
            self.lib.models.insert(it.path.clone(), crate::fiche_type::read_bytes(b, svg));
        }
        let img = bytes.and_then(|b| images::rasterize_bytes(&b, svg, px));
        match img {
            Ok(img) => {
                let tex = ctx.load_texture(format!("biblio-{}", it.path.display()), img, egui::TextureOptions::LINEAR);
                self.lib.thumbs.insert(it.path.clone(), (m, tex.clone()));
                Some(tex)
            }
            Err(_) => {
                self.lib.broken.insert(it.path.clone());
                None
            }
        }
    }

    /// Pose un élément de la bibliothèque sur le schéma (`at` : point du tableau).
    pub(super) fn insert_library_item(&mut self, path: &Path, at: Option<Pos2>) {
        let at = at.unwrap_or_else(|| self.cam.to_world(Pos2::ZERO, (self.canvas_size / 2.0).to_pos2()));
        let before = self.board.next_id;
        self.import_images_sized(vec![path.to_path_buf()], at, LIB_MAX);
        // L'objet posé reçoit sa fiche : modèle = nom du symbole, « Modèle N » affiché.
        let item = self.lib.items.iter().find(|it| it.path == path);
        let category = item.map(|it| it.category.clone()).unwrap_or_default();
        let name = item.map(|it| it.name.clone());
        let name = name.or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_default();
        let added: Vec<Id> = self.selection.iter().copied().filter(|id| *id >= before).collect();
        let model = crate::fiche_type::read(path);
        for id in added {
            let f = crate::fiche::for_library_object(&self.board, &name, &category, model.as_ref());
            if let Some(n) = self.board.node_mut(id) {
                n.fiche = Some(f);
                n.fit_ports();
            }
        }
        self.status = match &model {
            Some(m) => format!("« {name} » ajouté au schéma avec sa fiche type : {}", crate::fiche_type::summary(m)),
            None => format!("« {name} » ajouté au schéma (double-clic : sa fiche)"),
        };
    }

    /// Glisser-déposer depuis le panneau vers le canevas.
    pub(super) fn handle_library_drop(&mut self, resp: &egui::Response, origin: Pos2, painter: &egui::Painter) {
        if resp.dnd_hover_payload::<LibDrag>().is_some() {
            let area = resp.rect.shrink(6.0);
            painter.rect_stroke(area, CornerRadius::same(10), Stroke::new(2.0, ACCENT.gamma_multiply(0.7)), StrokeKind::Inside);
        }
        if let Some(p) = resp.dnd_release_payload::<LibDrag>() {
            let at = resp.ctx.pointer_interact_pos().map(|s| self.cam.to_world(origin, s));
            self.insert_library_item(&p.0.clone(), at);
        }
    }

    /// Ajoute à la bibliothèque l'image sélectionnée sur le schéma.
    fn add_selected_image_to_library(&mut self) {
        let Some(node) = self.selection.first().and_then(|id| self.board.node(*id)).filter(|n| n.kind == Kind::Image) else {
            return;
        };
        let Some(asset) = node.image.as_ref().and_then(|k| self.board.assets.get(k)).cloned() else { return };
        let model = node.fiche.as_ref().and_then(crate::fiche_type::model_of);
        let target = self.lib.target_category();
        let result = images::asset_bytes(&asset).and_then(|b| library::add_bytes(&self.lib.dir, &target, "Image du schéma", &asset.mime, &b));
        // La fiche de l'objet part avec l'image (un JPEG devient un PNG).
        let result = match (result, &model) {
            (Ok(p), Some(m)) => crate::fiche_type::write(&p, Some(m)),
            (r, _) => r,
        };
        self.status = match result {
            Ok(p) => {
                self.lib.rescan();
                // Nom générique : proposer tout de suite de le renommer.
                if let Some(it) = self.lib.items.iter().find(|it| it.path == p).cloned() {
                    self.lib.dialog = Some(LibDialog::Rename(it.clone(), it.name.clone()));
                }
                let with = if model.is_some() { ", avec sa fiche type" } else { "" };
                format!("Ajoutée à la bibliothèque ({}){with} : {}", library::category_label(&target), file_label(&p))
            }
            Err(e) => e,
        };
    }

    fn add_files_to_library(&mut self) {
        if self.dialogs_missing() {
            return;
        }
        let picked = files::pick_images();
        if picked.is_empty() {
            return;
        }
        let target = self.lib.target_category();
        self.status = match library::add_files(&self.lib.dir, &target, &picked) {
            Ok(v) => format!("{} image(s) ajoutée(s) dans « {} »", v.len(), library::category_label(&target)),
            Err(e) => e,
        };
        self.lib.rescan();
    }

    fn choose_library_folder(&mut self) {
        if self.dialogs_missing() {
            return;
        }
        if let Some(dir) = files::pick_folder(Some(&self.lib.dir)) {
            self.set_library_dir(Some(dir));
        }
    }

    fn set_library_dir(&mut self, dir: Option<PathBuf>) {
        if let Err(e) = library::set_dir(&self.lib.app_dir, dir) {
            self.status = format!("Réglage impossible à enregistrer : {e}");
            return;
        }
        self.lib.dir = library::current_dir(&self.lib.app_dir);
        if !library::is_custom(&self.lib.app_dir) {
            let _ = library::seed(&self.lib.app_dir, &self.lib.dir);
        }
        self.lib.thumbs.clear();
        self.lib.broken.clear();
        self.lib.rescan();
        self.status = format!("Bibliothèque : {}", self.lib.dir.display());
    }

    /// Contenu du panneau latéral.
    pub(super) fn library_panel(&mut self, ui: &mut Ui) {
        self.library_poll();
        // Sans cela, egui ne redessine pas au repos et un fichier ajouté
        // depuis le Finder (ou par un collègue) n'apparaîtrait qu'au prochain geste.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(self.lib.interval));
        let ctx = ui.ctx().clone();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading("Bibliothèque");
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui.button("×").on_hover_text(format!("Fermer ({CMD}+L)")).clicked() {
                    self.lib.open = false;
                }
                ui.menu_button("Options", |ui| self.library_menu(ui));
            });
        });
        // Remplacement en cours : le dire, et pouvoir l'abandonner.
        if let Some(id) = self.replace_target {
            let name = self.board.node(id).map(|n| n.fiche.as_ref().map(|f| f.name()).filter(|s| s != "Objet").unwrap_or_else(|| n.text.trim().to_string())).unwrap_or_default();
            egui::Frame::new().fill(ACCENT.gamma_multiply(0.15)).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(if name.is_empty() { "Remplacer l'objet sélectionné".to_string() } else { format!("Remplacer « {name} »") }).strong());
                ui.horizontal(|ui| {
                    ui.weak("Cliquer le nouveau symbole.");
                    if ui.small_button("Annuler").clicked() {
                        self.replace_target = None;
                        self.status = "Remplacement annulé".into();
                    }
                });
            });
            ui.add_space(4.0);
        }
        self.library_filter(ui);
        let r = ui.add(egui::TextEdit::singleline(&mut self.lib.search).hint_text("Rechercher…").desired_width(f32::INFINITY));
        self.lib.typing = r.has_focus();
        ui.add_space(4.0);

        let items: Vec<Item> = self.lib.items.iter().filter(|it| self.lib.matches(it)).cloned().collect();
        if self.lib.items.is_empty() {
            ui.add_space(12.0);
            ui.weak("La bibliothèque est vide.");
            if ui.button("Ajouter des images…").clicked() {
                self.add_files_to_library();
            }
            if ui.button("Remettre les symboles de départ").clicked() {
                self.restore_starter();
            }
        } else if items.is_empty() {
            ui.weak(match &self.lib.filter {
                Some(f) => format!("Aucun résultat dans « {} ».", library::category_label(f)),
                None => "Aucun résultat.".to_string(),
            });
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Groupes par dossier, dans l'ordre déjà trié par `scan`.
            let mut groups: Vec<(&str, std::ops::Range<usize>)> = Vec::new();
            for (i, it) in items.iter().enumerate() {
                match groups.last_mut() {
                    Some((c, r)) if *c == it.category.as_str() => r.end = i + 1,
                    _ => groups.push((it.category.as_str(), i..i + 1)),
                }
            }
            // Un seul dossier à l'écran (filtre sur un dossier sans
            // sous-dossier) : pas de titre, le menu le dit déjà.
            if let [(_, r)] = &groups[..]
                && self.lib.filter.is_some()
            {
                self.library_grid(ui, &ctx, &items[r.clone()]);
            } else {
                for (c, r) in &groups {
                    egui::CollapsingHeader::new(egui::RichText::new(library::category_label(c)).strong())
                        .id_salt(("categorie", *c))
                        .default_open(true)
                        .show(ui, |ui| self.library_grid(ui, &ctx, &items[r.clone()]));
                }
            }
            ui.add_space(8.0);
            ui.weak("Glisser une image sur le schéma, ou cliquer pour la poser au centre.");
        });
        self.library_drag_ghost(&ctx);
    }

    /// Menu « Toutes les catégories / Son / Son › Micros… » au-dessus de la liste.
    fn library_filter(&mut self, ui: &mut Ui) {
        if self.lib.items.is_empty() {
            return;
        }
        // Dossier disparu (renommé, vidé, autre bibliothèque) : retour à tous.
        if let Some(f) = &self.lib.filter
            && !self.lib.items.iter().any(|it| library::in_category(&it.category, f))
        {
            let gone = library::category_label(f);
            if let Err(e) = self.lib.set_filter(None) {
                self.status = e;
            } else {
                self.status = format!("Le dossier « {gone} » n'est plus dans la bibliothèque : toutes les catégories sont montrées.");
            }
        }
        let cats = library::categories(&self.lib.items);
        let total = self.lib.items.len();
        let root = self.lib.items.iter().filter(|it| it.category.is_empty()).count();
        let all = format!("Toutes les catégories ({total})");
        let count = |f: &str| if f.is_empty() { root } else { cats.iter().find(|(p, _)| p == f).map_or(0, |c| c.1) };
        let shown = match &self.lib.filter {
            None => all.clone(),
            Some(f) => format!("{} ({})", library::category_label(f), count(f)),
        };
        let mut chosen = self.lib.filter.clone();
        egui::ComboBox::from_id_salt("filtre-bibliotheque")
            .selected_text(shown)
            .width(ui.available_width())
            .height(420.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, all);
                if root > 0 {
                    ui.selectable_value(&mut chosen, Some(String::new()), format!("Sans catégorie ({root})"));
                }
                for (path, n) in &cats {
                    // Sous-dossier : décalé sous son parent, avec son seul nom.
                    let depth = path.matches('/').count();
                    let last = path.rsplit('/').next().unwrap_or(path);
                    ui.selectable_value(&mut chosen, Some(path.clone()), format!("{}{last} ({n})", "\u{2003}".repeat(depth)));
                }
            })
            .response
            .on_hover_text("Ne montrer qu'un dossier de la bibliothèque (avec ses sous-dossiers). Les images ajoutées y sont rangées.");
        if chosen != self.lib.filter
            && let Err(e) = self.lib.set_filter(chosen)
        {
            self.status = e;
        }
        ui.add_space(2.0);
    }

    fn library_menu(&mut self, ui: &mut Ui) {
        if ui.button("Ajouter des images…").clicked() {
            self.add_files_to_library();
        }
        let one_image = self.selection.len() == 1 && self.selection.first().and_then(|id| self.board.node(*id)).is_some_and(|n| n.kind == Kind::Image);
        if ui.add_enabled(one_image, egui::Button::new("Ajouter l'image sélectionnée")).clicked() {
            self.add_selected_image_to_library();
        }
        ui.separator();
        if ui.button("Ouvrir le dossier").clicked()
            && let Err(e) = files::reveal(&self.lib.dir)
        {
            self.status = e;
        }
        if ui.button("Changer d'emplacement…").on_hover_text("Par exemple un dossier partagé avec les collègues").clicked() {
            self.choose_library_folder();
        }
        let custom = library::is_custom(&self.lib.app_dir);
        if ui.add_enabled(custom, egui::Button::new("Revenir au dossier par défaut")).clicked() {
            self.set_library_dir(None);
        }
        ui.separator();
        if ui.button("Remettre les symboles de départ").clicked() {
            self.restore_starter();
        }
        ui.separator();
        ui.weak(self.lib.dir.display().to_string());
    }

    fn restore_starter(&mut self) {
        self.status = match library::add_starter(&self.lib.dir) {
            Ok(0) => "Les symboles de départ sont déjà tous là.".into(),
            Ok(n) => format!("{n} symbole(s) de départ remis"),
            Err(e) => format!("Impossible : {e}"),
        };
        self.lib.rescan();
    }

    fn library_grid(&mut self, ui: &mut Ui, ctx: &egui::Context, group: &[Item]) {
        let cols = ((ui.available_width() + 6.0) / (THUMB + 14.0)).floor().max(1.0) as usize;
        let cell = vec2((ui.available_width() - 6.0 * (cols as f32 - 1.0)) / cols as f32, THUMB + 22.0);
        for row in group.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for it in row {
                    self.library_tile(ui, ctx, it, cell);
                }
            });
            ui.add_space(4.0);
        }
    }

    fn library_tile(&mut self, ui: &mut Ui, ctx: &egui::Context, it: &Item, cell: Vec2) {
        let (rect, resp) = ui.allocate_exact_size(cell, Sense::click_and_drag());
        resp.dnd_set_drag_payload(LibDrag(it.path.clone()));
        let hovered = resp.hovered() || resp.dragged();
        if hovered {
            ui.painter().rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let img_area = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, THUMB - 6.0));
        match self.library_thumb(ctx, it) {
            Some(tex) => {
                let s = tex.size_vec2();
                let k = (img_area.width() / s.x).min(img_area.height() / s.y);
                let r = Rect::from_center_size(img_area.center(), s * k);
                ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                ui.painter().rect_stroke(img_area.shrink(10.0), CornerRadius::same(4), Stroke::new(1.0, Color32::GRAY), StrokeKind::Inside);
            }
        }
        let name_rect = Rect::from_min_max(pos2(rect.min.x + 2.0, rect.max.y - 20.0), pos2(rect.max.x - 2.0, rect.max.y));
        let mut job = egui::text::LayoutJob::simple_singleline(it.name.clone(), FontId::proportional(12.0), ui.visuals().text_color());
        job.wrap = egui::text::TextWrapping::truncate_at_width(name_rect.width());
        let g = ui.painter().layout_job(job);
        let clipped = ui.painter().with_clip_rect(name_rect);
        let x = if g.size().x <= name_rect.width() { name_rect.center().x - g.size().x / 2.0 } else { name_rect.min.x };
        clipped.galley(pos2(x, name_rect.min.y + 2.0), g, Color32::BLACK);

        // Fiche type rangée dans l'image : une pastille, et son résumé au survol.
        let model = self.lib.models.get(&it.path).cloned().flatten();
        if model.is_some() {
            let c = pos2(rect.max.x - 9.0, rect.min.y + 9.0);
            ui.painter().circle_filled(c, 7.0, ACCENT);
            ui.painter().text(c, egui::Align2::CENTER_CENTER, "i", FontId::proportional(11.0), Color32::WHITE);
        }
        let mut tip = if it.category.is_empty() { it.name.clone() } else { format!("{} · {}", it.name, library::category_label(&it.category)) };
        if let Some(m) = &model {
            tip.push_str(&format!("\nFiche type : {}", crate::fiche_type::summary(m)));
        }
        let resp = resp.on_hover_text(tip);
        if resp.clicked() {
            if self.replace_target.is_some() {
                self.replace_with_library(&it.path);
            } else {
                self.insert_library_item(&it.path, None);
            }
        }
        resp.context_menu(|ui| {
            if ui.button("Poser au centre du schéma").clicked() {
                self.insert_library_item(&it.path, None);
                ui.close();
            }
            if ui.button("Renommer…").clicked() {
                self.lib.dialog = Some(LibDialog::Rename(it.clone(), it.name.clone()));
                ui.close();
            }
            if ui.button("Afficher dans le dossier").clicked() {
                if let Err(e) = files::reveal(&it.path) {
                    self.status = e;
                }
                ui.close();
            }
            ui.separator();
            // Fiche type : prise sur l'objet sélectionné du schéma.
            let selected = match &self.selection[..] {
                [id] => self.board.node(*id).and_then(|n| n.fiche.as_ref()).and_then(crate::fiche_type::model_of),
                _ => None,
            };
            let tip = "Ranger dans l'image le fabricant, le modèle, les connecteurs et les cartes réseau (sans IP) de l'objet sélectionné sur le schéma : chaque objet posé depuis ce symbole les reprendra.";
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Prendre la fiche de l'objet sélectionné"))
                .on_hover_text(tip)
                .on_disabled_hover_text("Sélectionner d'abord sur le schéma un objet dont la fiche donne au moins le fabricant, le modèle ou les connecteurs.")
                .clicked()
            {
                self.set_library_model(it, selected);
                ui.close();
            }
            if ui.add_enabled(model.is_some(), egui::Button::new("Retirer la fiche type")).clicked() {
                self.set_library_model(it, None);
                ui.close();
            }
            ui.separator();
            if ui.button("Supprimer…").clicked() {
                self.lib.dialog = Some(LibDialog::Delete(it.clone()));
                ui.close();
            }
        });
    }

    /// Range (ou retire) la fiche type d'un symbole dans son image.
    fn set_library_model(&mut self, it: &Item, model: Option<crate::fiche::Fiche>) {
        match crate::fiche_type::write(&it.path, model.as_ref()) {
            Ok(p) => {
                // Relire l'image même si sa date n'a pas bougé (disques lents).
                self.lib.models.remove(&it.path);
                self.lib.thumbs.remove(&it.path);
                self.lib.rescan();
                self.status = match &model {
                    Some(m) => {
                        let converted = if p != it.path { " (converti en PNG pour garder la fiche)" } else { "" };
                        format!("Fiche type de « {} »{converted} : {}", it.name, crate::fiche_type::summary(m))
                    }
                    None => format!("Fiche type retirée de « {} »", it.name),
                };
            }
            Err(e) => self.status = e,
        }
    }

    /// Vignette qui suit le pointeur pendant un glisser depuis le panneau.
    fn library_drag_ghost(&self, ctx: &egui::Context) {
        let Some(p) = egui::DragAndDrop::payload::<LibDrag>(ctx) else { return };
        let Some(pos) = ctx.pointer_interact_pos() else { return };
        let Some((_, tex)) = self.lib.thumbs.get(&p.0) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("fantome-biblio")));
        let s = tex.size_vec2();
        let k = 72.0 / s.x.max(s.y);
        let r = Rect::from_center_size(pos, s * k);
        painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(200));
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    }

    /// Fenêtres « Renommer » et « Supprimer ».
    pub(super) fn library_dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.lib.dialog.take() else { return };
        let mut keep = true;
        let mut outcome: Option<Result<String, String>> = None;
        let dialog = match dialog {
            LibDialog::Rename(item, mut text) => {
                egui::Modal::new(egui::Id::unique("biblio-renommer")).show(ctx, |ui| {
                    ui.set_width(320.0);
                    ui.heading("Renommer");
                    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY));
                    r.request_focus();
                    let enter = ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Renommer").clicked() || enter {
                            outcome = Some(library::rename(&item, &text).map(|_| format!("Renommé en « {} »", text.trim())));
                            keep = false;
                        }
                        if ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            keep = false;
                        }
                    });
                });
                LibDialog::Rename(item, text)
            }
            LibDialog::Delete(item) => {
                let shared = library::is_custom(&self.lib.app_dir);
                egui::Modal::new(egui::Id::unique("biblio-supprimer")).show(ctx, |ui| {
                    ui.set_width(360.0);
                    ui.heading(format!("Supprimer « {} » ?", item.name));
                    ui.label("Le fichier est supprimé du dossier de la bibliothèque. Les schémas qui l'utilisent déjà ne changent pas.");
                    if shared {
                        ui.colored_label(Color32::from_rgb(200, 90, 20), "Ce dossier est peut-être partagé : l'image disparaîtra aussi pour les collègues.");
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Supprimer").clicked() {
                            outcome = Some(library::remove(&item).map(|_| format!("« {} » supprimé de la bibliothèque", item.name)));
                            keep = false;
                        }
                        if ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            keep = false;
                        }
                    });
                });
                LibDialog::Delete(item)
            }
        };
        if keep {
            self.lib.dialog = Some(dialog);
        }
        if let Some(r) = outcome {
            self.status = match r {
                Ok(m) | Err(m) => m,
            };
            self.lib.rescan();
        }
    }
}
