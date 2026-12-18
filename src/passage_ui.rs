//! Interface des points d'éclatement et des renvois : couper un lien
//! (barre du lien), régler un point ou une étiquette (sa barre), renommer
//! un renvoi.

use super::*;

impl SkemzApp {
    /// Boutons « Diviser » et « Renvoi » dans la barre d'un lien.
    pub(super) fn cut_controls(&mut self, ui: &mut Ui, eid: Id) {
        let Some(e) = self.board.edge(eid) else { return };
        if matches!(e.from, End::Edge { .. }) || matches!(e.to, End::Edge { .. }) {
            return;
        }
        let multi = e.quantity() > 1;
        if multi {
            ui.menu_button("Diviser", |ui| {
                if ui.button("Pieuvre à l'arrivée").on_hover_text("Le multi s'arrête sur un point près de l'arrivée ; ses paires repartent en branches vers plusieurs machines").clicked() {
                    ui.close();
                    self.split(eid, false);
                }
                if ui.button("Pieuvre au départ").on_hover_text("Plusieurs câbles se rassemblent sur un point près du départ, puis le multi part").clicked() {
                    ui.close();
                    self.split(eid, true);
                }
            })
            .response
            .on_hover_text("Envoyer les paires de ce multi vers plusieurs machines");
        }
        if ui.button("Renvoi").on_hover_text("Couper le lien : une étiquette ici, la même plus loin, sans trait entre les deux").clicked() {
            self.checkpoint();
            let wanted = self.board.edge(eid).and_then(|e| e.fiche.as_ref()).map(|f| f.get("repere").to_string()).unwrap_or_default();
            if let Some((s, _, _)) = self.board.renvoi_edge(eid, &wanted) {
                let name = self.board.node(s).map(|n| n.text.clone()).unwrap_or_default();
                self.selection = vec![s];
                self.selected_edge = None;
                self.status = format!("Renvoi « {name} » : les deux étiquettes portent ce nom ; double-clic sur l'une pour le changer, glisser pour les placer.");
            }
        }
    }

    fn split(&mut self, eid: Id, at_start: bool) {
        self.checkpoint();
        if let Some((dot, _)) = self.board.split_edge(eid, at_start) {
            self.selection = vec![dot];
            self.selected_edge = None;
            self.status = "Point d'éclatement ajouté : tirer une branche depuis son « + » vers une autre machine, puis taper ses paires dans la fiche de la branche (9-12).".into();
        }
    }

    /// Barre d'un point d'éclatement ou d'une étiquette de renvoi.
    pub(super) fn passage_controls(&mut self, ui: &mut Ui, id: Id) {
        let Some(n) = self.board.node(id).cloned() else { return };
        let links = self.board.edges.iter().filter(|e| e.from.node_id() == Some(id) || e.to.node_id() == Some(id)).count();
        let renvoi = n.kind == Kind::Renvoi;
        if renvoi {
            ui.label(egui::RichText::new(format!("Renvoi « {} »", n.text.trim())).strong());
            if ui.button("Renommer").on_hover_text("Ses étiquettes partenaires suivent (ou double-clic sur l'étiquette)").clicked() {
                self.start_editing(id);
            }
            ui.separator();
            for (entree, label, tip) in [(false, "Sortie", "Le câble s'arrête ici sur le dessin"), (true, "Entrée", "Le câble reprend ici")] {
                let can = links == 0 || n.entree == entree;
                let r = ui.add_enabled(can, egui::Button::selectable(n.entree == entree, label)).on_hover_text(tip).on_disabled_hover_text("Retirer d'abord ses liens pour changer de sens");
                if r.clicked() && n.entree != entree {
                    self.checkpoint();
                    if let Some(t) = self.board.node_mut(id) {
                        t.entree = entree;
                    }
                }
            }
        } else {
            ui.label(egui::RichText::new("Point d'éclatement").strong());
        }
        ui.separator();
        ui.label(if renvoi { "Lignes" } else { "Paires" });
        let mut lignes = n.lignes.max(1);
        // Pas moins que la plus haute paire branchée.
        let floor = self.board.lines_in_use(id).max(1);
        let r = ui.add(egui::DragValue::new(&mut lignes).range(floor..=999).speed(0.1)).on_hover_text(if renvoi { "Nombre de lignes du renvoi (toutes ses étiquettes)" } else { "Nombre de paires qui passent par le point" });
        if r.changed() && lignes != n.lignes {
            if !self.lignes_dragging {
                self.checkpoint();
            }
            self.lignes_dragging = r.dragged();
            self.board.set_lignes(id, lignes);
        } else if !r.dragged() {
            self.lignes_dragging = false;
        }
        if renvoi {
            let partners = self.board.renvoi_partners(id);
            ui.separator();
            let tip = if n.entree { "Montrer l'étiquette de sortie" } else { "Montrer l'étiquette d'entrée" };
            if ui.add_enabled(!partners.is_empty(), egui::Button::new("Aller à l'autre")).on_hover_text(tip).on_disabled_hover_text("Pas d'étiquette partenaire : même nom, autre sens").clicked() {
                let k = self.partner_cycle % partners.len();
                self.partner_cycle += 1;
                if let Some(r) = self.board.node(partners[k]).map(|p| p.rect) {
                    self.selection = vec![partners[k]];
                    self.ensure_visible(r);
                }
            }
        }
        ui.separator();
        let tip = if renvoi { "Recoudre le lien : une seule sortie et une seule entrée" } else { "Recoudre le lien : une seule arrivée et une seule branche" };
        if ui.button(if renvoi { "Retirer le renvoi" } else { "Retirer le point" }).on_hover_text(tip).clicked() {
            let before = self.board.clone();
            match self.board.rejoin(id) {
                Ok(e) => {
                    self.history.push(before);
                    self.changed();
                    self.selection.clear();
                    self.selected_edge = Some(e);
                    self.status = "Lien recousu".into();
                }
                Err(msg) => self.status = msg,
            }
        }
    }

    /// Fin de l'édition du nom d'un renvoi (voir `Board::rename_tag`).
    pub(super) fn renvoi_renamed(&mut self, id: Id, before: &Board) {
        let Some(old) = before.node(id).filter(|n| n.kind == Kind::Renvoi).map(|n| n.text.clone()) else { return };
        let Some(new) = self.board.node(id).map(|n| n.text.clone()) else { return };
        if let Some(msg) = self.board.rename_tag(id, &old, &new) {
            self.status = msg;
        }
    }
}
