//! Remplacer l'apparence d'un objet posé : un autre symbole de la
//! bibliothèque, une image de l'ordinateur, ou redevenir un rectangle.
//! L'objet garde son numéro, sa place, ses liens, sa fiche et ses
//! connecteurs : seule l'apparence change.

use super::*;

impl SkemzApp {
    /// Objets dont on peut changer l'apparence.
    pub(super) fn replaceable(&self, id: Id) -> bool {
        self.board.node(id).is_some_and(|n| !n.fond && matches!(n.kind, Kind::Image | Kind::Rect | Kind::Ellipse | Kind::Sticky))
    }

    pub(super) fn replace_menu(&mut self, ui: &mut Ui, id: Id) {
        let is_image = self.board.node(id).is_some_and(|n| n.kind == Kind::Image);
        ui.menu_button("Remplacer", |ui| {
            if ui.button("Par un symbole de la bibliothèque…").on_hover_text("Puis cliquer le symbole voulu dans la bibliothèque").clicked() {
                self.replace_target = Some(id);
                self.lib.open = true;
                self.status = "Cliquer un symbole de la bibliothèque pour remplacer l'objet (Échap : annuler)".into();
                ui.close();
            }
            if ui.button("Par une image de l'ordinateur…").on_hover_text("PNG, JPEG ou SVG").clicked() {
                ui.close();
                if !self.dialogs_missing()
                    && let Some(p) = files::pick_images().into_iter().next()
                {
                    self.replace_with_file(id, &p, None);
                }
            }
            if is_image && ui.button("Par un rectangle").clicked() {
                self.replace_with_shape(id);
                ui.close();
            }
        })
        .response
        .on_hover_text("Changer l'apparence en gardant les liens, la fiche et les connecteurs");
    }

    /// Clic sur un symbole de la bibliothèque pendant un remplacement.
    pub(super) fn replace_with_library(&mut self, path: &Path) {
        let Some(id) = self.replace_target.take() else { return };
        let item = self.lib.item_info(path);
        self.replace_with_file(id, path, item);
    }

    /// `item` : (nom, catégorie) du symbole, pour une fiche encore vide.
    pub(super) fn replace_with_file(&mut self, id: Id, path: &Path, item: Option<(String, String)>) {
        self.stop_editing();
        let im = match images::import_file(path) {
            Ok(im) => im,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        if self.board.node(id).is_none() {
            return;
        }
        self.checkpoint();
        let key = self.board.add_asset(&im.bytes, im.mime);
        self.broken_images.remove(&key);
        self.board.replace_with_image(id, key, im.size);
        // Symbole de la bibliothèque sur un objet sans fiche : la fiche
        // habituelle de ce symbole.
        if let Some((name, category)) = item
            && self.board.node(id).and_then(|n| n.fiche.as_ref()).is_none_or(|f| f.get("modele").is_empty() && f.get("nom").is_empty())
        {
            let model = crate::fiche_type::read(path);
            let f = crate::fiche::for_library_object(&self.board, &name, &category, model.as_ref());
            if let Some(n) = self.board.node_mut(id) {
                n.fiche = Some(f);
                n.fit_ports();
            }
        }
        self.selection = vec![id];
        self.selected_edge = None;
        self.changed();
        self.status = "Objet remplacé : liens, fiche et connecteurs conservés (Cmd/Ctrl+Z pour revenir)".into();
    }

    /// Une image redevient un rectangle, titré du nom de sa fiche.
    pub(super) fn replace_with_shape(&mut self, id: Id) {
        self.stop_editing();
        if self.board.node(id).is_none() {
            return;
        }
        self.checkpoint();
        self.board.replace_with_shape(id, PALETTE[0].1);
        self.changed();
        self.status = "L'image est devenue un rectangle : liens, fiche et connecteurs conservés".into();
    }
}
