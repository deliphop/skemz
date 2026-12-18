//! Nœuds de passage : points d'éclatement (pieuvre) et renvois.
//!
//! Un nœud de passage a des « lignes » numérotées : les paires d'un multi.
//! Les liens y arrivent sur ses lignes d'entrée et en repartent sur ses
//! lignes de sortie, comme sur les connecteurs d'un appareil ; la ligne k
//! qui entre ressort en k. Un point d'éclatement fait les deux au même
//! endroit (le tronc arrive, les branches repartent). Un renvoi est coupé en
//! étiquettes de même nom : la sortie, où le câble s'arrête sur le dessin,
//! et l'entrée, où il reprend, ailleurs, sans trait entre les deux.
//!
//! Le tableau des connexions remonte chaque fil à travers ces nœuds jusqu'à
//! l'appareil d'où il part (`trace_line`).

use crate::board::{Board, ECLATEMENT_SIZE, Edge, End, Id, Kind, Node, PortSide, compress_ports, parse_port_list};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// Nom d'un renvoi tel qu'on le compare : sans majuscules ni espaces autour.
pub fn name_key(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Taille d'une étiquette de renvoi d'après son nom.
pub fn renvoi_size(name: &str) -> Vec2 {
    vec2((name.trim().chars().count() as f32 * 8.6 + 36.0).max(58.0), 28.0)
}

/// Longueur de la pointe d'une étiquette de renvoi.
pub fn renvoi_point(r: Rect) -> f32 {
    r.height() * 0.5
}

/// Contour d'une étiquette de renvoi (dans le repère de `r`) : pointe à
/// droite ; l'entrée a en plus une encoche à gauche (le câble arrive d'ailleurs).
pub fn renvoi_outline(r: Rect, entree: bool) -> Vec<Pos2> {
    let p = renvoi_point(r);
    let c = r.center().y;
    let mut v = vec![r.left_top(), pos2(r.max.x - p, r.min.y), pos2(r.max.x, c), pos2(r.max.x - p, r.max.y), r.left_bottom()];
    if entree {
        v.push(pos2(r.min.x + p * 0.7, c));
    }
    v
}

/// Même contour en morceaux convexes (pour le remplir à l'écran).
pub fn renvoi_pieces(r: Rect, entree: bool) -> Vec<Vec<Pos2>> {
    let p = renvoi_point(r);
    let c = r.center().y;
    let tip = vec![pos2(r.max.x - p, r.min.y), pos2(r.max.x, c), pos2(r.max.x - p, r.max.y)];
    if !entree {
        return vec![vec![r.left_top(), pos2(r.max.x - p, r.min.y), pos2(r.max.x, c), pos2(r.max.x - p, r.max.y), r.left_bottom()]];
    }
    let notch = pos2(r.min.x + p * 0.7, c);
    vec![
        vec![r.left_top(), pos2(r.max.x - p, r.min.y), pos2(r.max.x - p, c), notch],
        vec![notch, pos2(r.max.x - p, c), pos2(r.max.x - p, r.max.y), r.left_bottom()],
        tip,
    ]
}

/// Où se trouve un fil : la chaîne des liens qu'il emprunte depuis
/// l'appareil d'où il part.
#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    /// Liens traversés, du départ jusqu'au lien demandé compris.
    pub chain: Vec<Id>,
    /// Premier lien de la chaîne et rang du fil dans ce lien (sa source
    /// est le départ de ce lien), si on a pu remonter jusque-là.
    pub first: Option<(Id, usize)>,
    /// Ce qui a coupé la remontée (« renvoi « MP1 » sans sortie »…).
    pub broken: Option<String>,
}

impl Board {
    /// Bloc de passage (point d'éclatement ou renvoi) ?
    pub fn is_passage(&self, id: Id) -> bool {
        self.node(id).is_some_and(|n| n.kind.is_passage())
    }

    /// Nœud de passage au départ (`to` = false) ou à l'arrivée d'un lien.
    pub fn passage_at(&self, e: &Edge, to: bool) -> Option<&Node> {
        let end = if to { e.to } else { e.from };
        end.node_id().and_then(|id| self.node(id)).filter(|n| n.kind.is_passage())
    }

    /// Étiquettes d'un renvoi (même nom).
    pub fn renvoi_tags(&self, name: &str) -> Vec<&Node> {
        let key = name_key(name);
        self.nodes.iter().filter(|n| n.kind == Kind::Renvoi && name_key(&n.text) == key).collect()
    }

    /// Étiquettes qui répondent à celle-ci : même nom, autre sens.
    pub fn renvoi_partners(&self, id: Id) -> Vec<Id> {
        let Some(n) = self.node(id).filter(|n| n.kind == Kind::Renvoi) else { return Vec::new() };
        self.renvoi_tags(&n.text).iter().filter(|t| t.entree != n.entree).map(|t| t.id).collect()
    }

    /// Endroits d'un même câble : le point lui-même, ou toutes les
    /// étiquettes du renvoi (même nom).
    fn spots(&self, id: Id) -> Vec<Id> {
        match self.node(id) {
            Some(n) if n.kind == Kind::Renvoi => self.renvoi_tags(&n.text).iter().map(|t| t.id).collect(),
            Some(_) => vec![id],
            None => Vec::new(),
        }
    }

    /// Lien qui amène le câble à un point ou à un renvoi (sinon un lien qui
    /// en part) : une nouvelle branche reprend son allure, sa famille, sa couleur.
    pub fn cable_parent(&self, id: Id) -> Option<Id> {
        let spots = self.spots(id);
        let on = |end: End| end.node_id().is_some_and(|n| spots.contains(&n));
        self.edges.iter().find(|e| on(e.to)).or_else(|| self.edges.iter().find(|e| on(e.from))).map(|e| e.id)
    }

    /// Nombre de lignes qu'un point ou un renvoi ne peut pas perdre : la
    /// plus haute paire où un lien est branché.
    pub fn lines_in_use(&self, id: Id) -> u16 {
        let spots = self.spots(id);
        let mut top = 0;
        for e in &self.edges {
            for to in [false, true] {
                let end = if to { e.to } else { e.from };
                if end.node_id().is_some_and(|n| spots.contains(&n)) {
                    top = top.max(e.ports_at(to).iter().map(|l| l + 1).max().unwrap_or(0));
                }
            }
        }
        top
    }

    /// Un lien ne part pas d'une étiquette de sortie (le câble s'y arrête)
    /// et n'arrive pas sur une étiquette d'entrée (il en repart).
    pub fn passage_direction_error(&self, from: End, to: End) -> Option<String> {
        let tag = |end: End| end.node_id().and_then(|id| self.node(id)).filter(|n| n.kind == Kind::Renvoi);
        if let Some(n) = tag(from).filter(|n| !n.entree) {
            return Some(format!("« {} » est une sortie de renvoi : le câble y arrive. Il repart de l'étiquette d'entrée du même nom.", n.text.trim()));
        }
        if let Some(n) = tag(to).filter(|n| n.entree) {
            return Some(format!("« {} » est une entrée de renvoi : le câble en repart. Pour l'y amener, relier à l'étiquette de sortie du même nom.", n.text.trim()));
        }
        None
    }

    /// Petit texte sous une étiquette de renvoi : la zone où se trouve sa
    /// partenaire (« → RÉGIE »), ou l'alerte d'une étiquette seule
    /// (« sans entrée »). Le booléen dit si c'est une alerte.
    pub fn renvoi_hint(&self, id: Id) -> Option<(String, bool)> {
        let n = self.node(id).filter(|n| n.kind == Kind::Renvoi)?;
        let partners = self.renvoi_partners(id);
        if partners.is_empty() {
            return Some((if n.entree { "sans sortie".into() } else { "sans entrée".into() }, true));
        }
        let zone = |p: Pos2| {
            self.nodes
                .iter()
                .rev()
                .find(|z| z.fond && z.rect.contains(p))
                .map(|z| z.text.lines().next().unwrap_or("").trim().to_string())
                .filter(|t| !t.is_empty())
        };
        let mine = zone(n.rect.center());
        let mut zones: Vec<String> = Vec::new();
        for z in partners.iter().filter_map(|p| self.node(*p)).filter_map(|p| zone(p.rect.center())) {
            if Some(&z) != mine.as_ref() && !zones.contains(&z) {
                zones.push(z);
            }
        }
        (!zones.is_empty()).then(|| (format!("{} {}", if n.entree { "←" } else { "→" }, zones.join(", ")), false))
    }

    /// Nom pour un nouveau renvoi : `wanted` s'il n'est pas déjà pris,
    /// sinon R1, R2…
    pub fn free_renvoi_name(&self, wanted: &str) -> String {
        let wanted = wanted.trim();
        if !wanted.is_empty() && self.renvoi_tags(wanted).is_empty() {
            return wanted.to_string();
        }
        (1..).map(|k| format!("R{k}")).find(|n| self.renvoi_tags(n).is_empty()).expect("infini")
    }

    /// Étiquettes de renvoi copiées (dupliquer, coller) : une copie qui
    /// contient une sortie ferait deux sorties du même nom, donc elle prend
    /// un nom libre (MP1 → MP1-2), le même pour toutes ses étiquettes. Des
    /// entrées seules gardent leur nom : une entrée de plus pour le même renvoi.
    pub fn rename_copied_renvois(&mut self, copies: &[Id]) {
        let mut names: Vec<String> = Vec::new();
        for id in copies {
            if let Some(n) = self.node(*id).filter(|n| n.kind == Kind::Renvoi)
                && !names.iter().any(|x| name_key(x) == name_key(&n.text))
            {
                names.push(n.text.clone());
            }
        }
        for name in names {
            let key = name_key(&name);
            let mine: Vec<Id> = copies.iter().copied().filter(|id| self.node(*id).is_some_and(|n| n.kind == Kind::Renvoi && name_key(&n.text) == key)).collect();
            if mine.iter().all(|id| self.node(*id).is_some_and(|n| n.entree)) {
                continue;
            }
            let others = |b: &Board, cand: &str| b.nodes.iter().any(|n| n.kind == Kind::Renvoi && !mine.contains(&n.id) && name_key(&n.text) == name_key(cand));
            if !others(self, &name) {
                continue;
            }
            let fresh = (2..).map(|k| format!("{}-{k}", name.trim())).find(|c| !others(self, c)).expect("infini");
            for id in &mine {
                if let Some(n) = self.node_mut(*id) {
                    n.text = fresh.clone();
                }
            }
        }
    }

    /// Nouveau nom pour l'étiquette `id` (son nom d'avant : `old`). Vide :
    /// elle garde l'ancien. Sinon ses partenaires suivent — sauf si le
    /// nouveau nom est celui d'un autre renvoi : l'étiquette passe alors à ce
    /// renvoi. Renvoie un message pour la barre d'état, s'il y a lieu.
    pub fn rename_tag(&mut self, id: Id, old: &str, new: &str) -> Option<String> {
        let new = new.replace('\n', " ").trim().to_string();
        if new.is_empty() {
            if let Some(n) = self.node_mut(id) {
                n.text = old.to_string();
            }
            self.rename_renvoi(old, old);
            return None;
        }
        let (ko, kn) = (name_key(old), name_key(&new));
        let other = self.nodes.iter().any(|t| t.id != id && t.kind == Kind::Renvoi && name_key(&t.text) == kn && kn != ko);
        if ko == kn || other {
            // Seulement cette étiquette (même nom, ou rattachée à un autre renvoi).
            if let Some(n) = self.node_mut(id) {
                n.text = new.clone();
            }
            self.rename_renvoi(&new, &new);
            return other.then(|| format!("Étiquette rattachée au renvoi « {new} »"));
        }
        if let Some(n) = self.node_mut(id) {
            n.text = old.to_string();
        }
        let k = self.rename_renvoi(old, &new);
        (k > 1).then(|| format!("Renvoi renommé « {new} » ({k} étiquettes)"))
    }

    /// Renomme toutes les étiquettes d'un renvoi ; renvoie leur nombre.
    pub fn rename_renvoi(&mut self, old: &str, new: &str) -> usize {
        let key = name_key(old);
        let new = new.trim();
        let mut k = 0;
        for n in self.nodes.iter_mut().filter(|n| n.kind == Kind::Renvoi && name_key(&n.text) == key) {
            n.text = new.to_string();
            let c = if n.entree { pos2(n.rect.max.x, n.rect.center().y) } else { pos2(n.rect.min.x, n.rect.center().y) };
            let size = renvoi_size(new);
            n.rect = if n.entree { Rect::from_min_size(pos2(c.x - size.x, c.y - size.y / 2.0), size) } else { Rect::from_min_size(pos2(c.x, c.y - size.y / 2.0), size) };
            k += 1;
        }
        k
    }

    /// Nombre de lignes d'un point d'éclatement, ou d'un renvoi (toutes ses
    /// étiquettes : c'est le même câble).
    pub fn set_lignes(&mut self, id: Id, lignes: u16) {
        let lignes = lignes.clamp(1, 999);
        let Some(n) = self.node(id) else { return };
        if n.kind == Kind::Renvoi {
            let key = name_key(&n.text);
            for t in self.nodes.iter_mut().filter(|t| t.kind == Kind::Renvoi && name_key(&t.text) == key) {
                t.lignes = lignes;
            }
        } else if let Some(n) = self.node_mut(id) {
            n.lignes = lignes;
        }
    }

    /// Tous les morceaux d'un même câble : les liens reliés par des points
    /// d'éclatement et des renvois (le lien lui-même compris).
    pub fn cable_edges(&self, edge: Id) -> Vec<Id> {
        let mut out = vec![edge];
        let mut i = 0;
        while i < out.len() {
            let Some(e) = self.edge(out[i]) else { break };
            for to in [false, true] {
                let Some(p) = self.passage_at(e, to) else { continue };
                // Le point lui-même, ou toutes les étiquettes du renvoi.
                let spots: Vec<Id> = if p.kind == Kind::Renvoi { self.renvoi_tags(&p.text).iter().map(|t| t.id).collect() } else { vec![p.id] };
                for o in &self.edges {
                    let touches = [o.from, o.to].iter().any(|x| x.node_id().is_some_and(|id| spots.contains(&id)));
                    if touches && !out.contains(&o.id) {
                        out.push(o.id);
                    }
                }
            }
            i += 1;
        }
        out
    }

    /// Nom des connecteurs d'un bout pour la fiche et les tableaux : les
    /// paires d'un point d'éclatement, les lignes d'un renvoi.
    pub fn end_label(&self, e: &Edge, to: bool) -> Option<String> {
        let Some(p) = self.passage_at(e, to) else { return e.port_label_at(to) };
        let what = if p.kind == Kind::Eclatement { "paires" } else { "lignes" };
        let lines = e.ports_at(to);
        Some(if lines.is_empty() { format!("{what} à choisir") } else { format!("{what} {}", compress_ports(&lines)) })
    }

    /// Pointes à dessiner (départ, arrivée) : aucune sur un nœud de passage,
    /// le câble y continue.
    pub fn heads_of(&self, e: &Edge) -> (bool, bool) {
        use crate::board::Heads;
        // Un embranchement n'a pas de pointe à son départ (le point de jonction).
        let start = e.heads == Heads::Both && self.passage_at(e, false).is_none() && e.from.edge_id().is_none();
        let end = e.heads != Heads::None && self.passage_at(e, true).is_none();
        (start, end)
    }

    /// Numéro (à partir de 1) du fil de rang `rank` d'un lien : la paire du
    /// nœud de passage où il est branché, sinon son rang.
    pub fn wire_number(&self, e: &Edge, rank: usize) -> u16 {
        for to in [false, true] {
            if self.passage_at(e, to).is_some()
                && let Some(l) = e.ports_at(to).get(rank)
            {
                return l + 1;
            }
        }
        rank as u16 + 1
    }

    /// Remonte le fil de rang `rank` du lien `edge` jusqu'à l'appareil d'où
    /// il part, à travers les points d'éclatement et les renvois.
    pub fn trace_line(&self, edge: Id, rank: usize) -> Trace {
        let mut chain = vec![edge];
        let (mut cur, mut r) = (edge, rank);
        let broken = |chain: Vec<Id>, why: String| Trace { chain, first: None, broken: Some(why) };
        for _ in 0..64 {
            let Some(e) = self.edge(cur) else { return broken(chain, "lien disparu".into()) };
            let Some(p) = self.passage_at(e, false) else { return Trace { chain, first: Some((cur, r)), broken: None } };
            let Some(&line) = e.ports_at(false).get(r) else {
                return broken(chain, if p.kind == Kind::Eclatement { "paires à choisir".into() } else { format!("renvoi « {} » : lignes à choisir", p.text.trim()) });
            };
            // Où le fil est entré : le point lui-même, ou l'étiquette de sortie du renvoi.
            let entries: Vec<Id> = match p.kind {
                Kind::Eclatement => vec![p.id],
                Kind::Renvoi if p.entree => self.renvoi_tags(&p.text).iter().filter(|t| !t.entree).map(|t| t.id).collect(),
                _ => return broken(chain, format!("part de l'étiquette de sortie « {} »", p.text.trim())),
            };
            if entries.is_empty() {
                return broken(chain, format!("renvoi « {} » sans étiquette de sortie", p.text.trim()));
            }
            let up = self.edges.iter().find(|u| u.to.node_id().is_some_and(|id| entries.contains(&id)) && u.ports_at(true).contains(&line));
            let Some(u) = up else {
                // Sans n° de paire : les fils voisins dans le même cas font une seule ligne du tableau.
                return broken(chain, match p.kind {
                    Kind::Eclatement => "rien n'arrive au point d'éclatement".to_string(),
                    _ => format!("renvoi « {} » : lignes non branchées à la sortie", p.text.trim()),
                });
            };
            if chain.contains(&u.id) {
                return broken(chain, "boucle".into());
            }
            r = u.ports_at(true).iter().position(|l| *l == line).expect("contient");
            cur = u.id;
            chain.insert(0, cur);
        }
        broken(chain, "trop de passages".into())
    }

    /// Lignes d'un nœud de passage par où rien ne repart (paires libres, ou
    /// renvoi sans entrée), pour un lien qui y arrive : leurs rangs dans ce lien.
    pub fn dangling_lines(&self, edge: Id) -> Vec<usize> {
        let Some(e) = self.edge(edge) else { return Vec::new() };
        let Some(p) = self.passage_at(e, true) else { return Vec::new() };
        let exits: Vec<Id> = match p.kind {
            Kind::Eclatement => vec![p.id],
            _ => self.renvoi_tags(&p.text).iter().filter(|t| t.entree).map(|t| t.id).collect(),
        };
        let leaving: Vec<u16> = self.edges.iter().filter(|d| d.from.node_id().is_some_and(|id| exits.contains(&id))).flat_map(|d| d.ports_at(false)).collect();
        let lines = e.ports_at(true);
        if lines.is_empty() {
            return (0..e.quantity() as usize).collect();
        }
        lines.iter().enumerate().filter(|(_, l)| !leaving.contains(l)).map(|(r, _)| r).collect()
    }

    /// Point du tracé d'un lien à `dist` de son départ (ou de son arrivée),
    /// en dehors des peignes.
    fn point_along(&self, edge: Id, from_start: bool, dist: f32) -> Option<Pos2> {
        let routes = crate::route::route_all(self);
        let e = self.edge(edge)?;
        let mut path = crate::ports::visible_path(self, e, routes.get(&edge)?);
        if !from_start {
            path.reverse();
        }
        let total: f32 = path.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        // Pas plus loin que les deux cinquièmes du lien.
        let mut left = dist.min(total * 0.4);
        for w in path.windows(2) {
            let l = (w[1] - w[0]).length();
            if l >= left && l > 0.0 {
                return Some(w[0] + (w[1] - w[0]) * (left / l));
            }
            left -= l;
        }
        path.last().copied()
    }

    /// Fiche du morceau ajouté en coupant un lien : sa famille (pour la
    /// couleur), sa quantité, et les connecteurs tapés du bout qu'il reprend.
    fn piece_fiche(e: &Edge, keep_key: &str) -> Option<crate::fiche::Fiche> {
        let src = e.fiche.as_ref()?;
        let mut f = crate::fiche::Fiche::default();
        for k in ["famille", "quantite", keep_key] {
            if !src.get(k).is_empty() {
                f.set(k, src.get(k));
                f.show(k, src.shows(k));
            }
        }
        Some(f)
    }

    /// Ajoute une copie de `e` (même allure, couleur, famille…) avec ses
    /// propres bouts ; renvoie son numéro.
    fn add_piece(&mut self, e: &Edge, from: End, to: End, keep_key: &str) -> Id {
        let id = self.alloc_id();
        let piece = Edge {
            id,
            from,
            to,
            points: Vec::new(),
            label: String::new(),
            label_t: None,
            fiche: Self::piece_fiche(e, keep_key),
            ports_depart: if keep_key == "port_depart" { e.ports_depart.clone() } else { Vec::new() },
            ports_arrivee: if keep_key == "port_arrivee" { e.ports_arrivee.clone() } else { Vec::new() },
            ..e.clone()
        };
        self.edges.push(piece);
        id
    }

    /// Le bout `to` d'un lien passe sur un nœud de passage : ses
    /// connecteurs tapés partent avec le morceau qui reprend ce bout.
    fn cut_end(&mut self, edge: Id, to: bool, new_end: End) {
        let Some(e) = self.edge_mut(edge) else { return };
        let key = if to { "port_arrivee" } else { "port_depart" };
        if let Some(f) = e.fiche.as_mut() {
            f.set(key, "");
        }
        if to {
            e.to = new_end;
            e.ports_arrivee.clear();
        } else {
            e.from = new_end;
            e.ports_depart.clear();
        }
        e.points.clear();
        e.label_t = None;
    }

    /// Coupe un lien par un point d'éclatement, près de son arrivée (ou de
    /// son départ si `at_start`) : le tronc garde la fiche du câble, le
    /// morceau coupé devient la première branche et porte toutes les paires.
    /// Renvoie (point, branche).
    pub fn split_edge(&mut self, edge: Id, at_start: bool) -> Option<(Id, Id)> {
        let e = self.edge(edge)?.clone();
        if matches!(e.from, End::Edge { .. }) || matches!(e.to, End::Edge { .. }) {
            return None;
        }
        let qty = e.quantity();
        let at = self.point_along(edge, at_start, 120.0)?;
        let dot = self.add_node(Kind::Eclatement, Rect::from_center_size(at, vec2(ECLATEMENT_SIZE, ECLATEMENT_SIZE)), e.color);
        self.node_mut(dot)?.lignes = qty;
        let (ins, outs) = (End::port(dot, PortSide::In, 0, qty), End::port(dot, PortSide::Out, 0, qty));
        let piece = if at_start {
            let p = self.add_piece(&e, e.from, ins, "port_depart");
            self.cut_end(edge, false, outs);
            p
        } else {
            let p = self.add_piece(&e, outs, e.to, "port_arrivee");
            self.cut_end(edge, true, ins);
            p
        };
        Some((dot, piece))
    }

    /// Coupe un lien par un renvoi : une étiquette de sortie près du départ,
    /// une d'entrée près de l'arrivée, sans trait entre les deux. Le premier
    /// morceau garde la fiche du câble ; l'étiquette du lien est reprise des
    /// deux côtés. Renvoie (sortie, entrée, second morceau).
    pub fn renvoi_edge(&mut self, edge: Id, name: &str) -> Option<(Id, Id, Id)> {
        let e = self.edge(edge)?.clone();
        if matches!(e.from, End::Edge { .. }) || matches!(e.to, End::Edge { .. }) {
            return None;
        }
        let qty = e.quantity();
        let name = self.free_renvoi_name(name);
        // Assez loin des bouts pour que l'étiquette du lien tienne entre
        // l'objet et le renvoi.
        let (ps, pe) = (self.point_along(edge, true, 170.0)?, self.point_along(edge, false, 170.0)?);
        let size = renvoi_size(&name);
        let tag = |b: &mut Board, rect: Rect, entree: bool| {
            let id = b.add_node(Kind::Renvoi, rect, e.color);
            let n = b.node_mut(id).expect("vient d'être créée");
            n.text = name.clone();
            n.lignes = qty;
            n.entree = entree;
            n.style.bold = true;
            id
        };
        let sortie = tag(self, Rect::from_min_size(pos2(ps.x, ps.y - size.y / 2.0), size), false);
        let entree = tag(self, Rect::from_min_size(pos2(pe.x - size.x, pe.y - size.y / 2.0), size), true);
        let piece = self.add_piece(&e, End::port(entree, PortSide::Out, 0, qty), e.to, "port_arrivee");
        if let Some(p) = self.edge_mut(piece) {
            p.label = e.label.clone();
        }
        self.cut_end(edge, true, End::port(sortie, PortSide::In, 0, qty));
        Some((sortie, entree, piece))
    }

    /// Retire un point d'éclatement ou un renvoi qui ne fait que couper un
    /// lien en deux : le lien est recousu. Renvoie le lien recousu.
    pub fn rejoin(&mut self, node: Id) -> Result<Id, String> {
        let n = self.node(node).ok_or("Objet introuvable")?.clone();
        let (entries, exits): (Vec<Id>, Vec<Id>) = match n.kind {
            Kind::Eclatement => (vec![node], vec![node]),
            Kind::Renvoi => {
                let tags = self.renvoi_tags(&n.text);
                (tags.iter().filter(|t| !t.entree).map(|t| t.id).collect(), tags.iter().filter(|t| t.entree).map(|t| t.id).collect())
            }
            _ => return Err("Ce n'est ni un point d'éclatement ni un renvoi".into()),
        };
        let ins: Vec<Id> = self.edges.iter().filter(|e| e.to.node_id().is_some_and(|id| entries.contains(&id))).map(|e| e.id).collect();
        let outs: Vec<Id> = self.edges.iter().filter(|e| e.from.node_id().is_some_and(|id| exits.contains(&id))).map(|e| e.id).collect();
        let what = if n.kind == Kind::Eclatement { "Le point" } else { "Le renvoi" };
        if n.kind == Kind::Renvoi && (entries.len() != 1 || exits.len() != 1) {
            return Err(format!("{what} « {} » a {} étiquette(s) de sortie et {} d'entrée : il en faut une de chaque pour le retirer.", n.text.trim(), entries.len(), exits.len()));
        }
        if outs.len() > 1 {
            return Err(format!("{what} a {} branches : n'en garder qu'une (supprimer les autres) pour le retirer.", outs.len()));
        }
        if ins.len() > 1 {
            return Err(format!("{} liens arrivent sur {} : n'en garder qu'un pour le retirer.", ins.len(), if n.kind == Kind::Eclatement { "le point" } else { "le renvoi" }));
        }
        if ins.is_empty() || outs.is_empty() {
            return Err(format!("{what} ne coupe aucun lien : le supprimer suffit (touche Suppr)."));
        }
        let (u, d) = (self.edge(ins[0]).expect("trouvé").clone(), self.edge(outs[0]).expect("trouvé").clone());
        if u.ports_at(true) != d.ports_at(false) {
            return Err("Les paires ne se suivent pas d'un bout à l'autre : le lien ne peut pas être recousu.".into());
        }
        if let Some(e) = self.edge_mut(u.id) {
            e.to = d.to;
            e.ports_arrivee = d.ports_arrivee.clone();
            e.points.clear();
            e.label_t = None;
            if e.label.trim().is_empty() {
                e.label = d.label.clone();
            }
            e.numeroter |= d.numeroter;
            if let Some(df) = &d.fiche {
                let f = e.fiche.get_or_insert_with(Default::default);
                f.set("port_arrivee", df.get("port_arrivee"));
                f.show("port_arrivee", df.shows("port_arrivee"));
            }
        }
        self.delete_edge(d.id);
        let gone: Vec<Id> = entries.iter().chain(exits.iter()).copied().collect();
        self.delete_nodes(&gone);
        Ok(u.id)
    }

    /// Bout d'un lien posé sur un nœud de passage sans lignes choisies :
    /// il prend des lignes libres. Une nouvelle branche qui part d'un point
    /// (ou d'une entrée de renvoi) sans nombre de câbles fixé prend toutes
    /// les paires encore libres ; sinon autant que de câbles. Rien de libre :
    /// le bout reste « à choisir » (on tape ses paires dans la fiche).
    pub fn seat_on_passage(&mut self, edge: Id, to: bool) {
        let Some(e) = self.edge(edge) else { return };
        let End::Node(pid) = (if to { e.to } else { e.from }) else { return };
        let Some(p) = self.node(pid).filter(|n| n.kind.is_passage()) else { return };
        // Point ou renvoi posé sans nombre de lignes (par l'agent) : il prend
        // celui du premier câble qui y arrive.
        if p.lignes == 0 {
            let q = e.quantity();
            self.set_lignes(pid, q);
        }
        let Some(e) = self.edge(edge) else { return };
        let Some(p) = self.node(pid) else { return };
        let side = if to { PortSide::In } else { PortSide::Out };
        let count = p.port_counts().count(side);
        let used = self.used_ports(Some(edge));
        let free: Vec<u16> = (0..count).filter(|k| !used.contains_key(&(pid, side, *k))).collect();
        let fixed = e.fiche.as_ref().is_some_and(|f| !f.get("quantite").is_empty());
        let take: Vec<u16> = if !to && !fixed {
            free.clone()
        } else if free.len() >= e.quantity() as usize {
            free[..e.quantity() as usize].to_vec()
        } else {
            Vec::new()
        };
        if take.is_empty() {
            return;
        }
        if !fixed && take.len() > 1 {
            let n = take.len().to_string();
            if let Some(e) = self.edge_mut(edge) {
                e.fiche.get_or_insert_with(Default::default).set("quantite", &n);
            }
        }
        self.set_end_ports(edge, to, &take);
        self.sync_bus(edge);
    }

    /// Met les lignes (ou connecteurs) `list` au bout `to` d'un lien.
    pub fn set_end_ports(&mut self, edge: Id, to: bool, list: &[u16]) {
        let passage = self.edge(edge).and_then(|e| self.passage_at(e, to)).map(|n| n.id);
        let Some(e) = self.edge_mut(edge) else { return };
        let end = if to { &mut e.to } else { &mut e.from };
        let (Some(&lo), Some(&hi)) = (list.iter().min(), list.iter().max()) else {
            if let Some(p) = passage {
                *end = End::Node(p);
            }
            return;
        };
        let contiguous = (hi - lo) as usize + 1 == list.len() && list.windows(2).all(|w| w[1] == w[0] + 1);
        match *end {
            End::Port { id, out, net, .. } => *end = End::Port { id, out, net, index: lo, span: hi - lo + 1 },
            // Nœud de passage sans lignes choisies : on arrive sur ses
            // entrées, on repart de ses sorties.
            End::Node(id) if Some(id) == passage => *end = End::port(id, if to { PortSide::In } else { PortSide::Out }, lo, hi - lo + 1),
            _ => return,
        }
        let slot = if to { &mut e.ports_arrivee } else { &mut e.ports_depart };
        *slot = if contiguous { Vec::new() } else { list.to_vec() };
    }

    /// Lignes choisies pour le bout `to` d'un lien sur un nœud de passage :
    /// ce lien les prend (sa quantité suit) et les autres liens branchés du
    /// même côté de ce nœud les lâchent (ils raccourcissent, avec leurs
    /// connecteurs à l'autre bout). Renvoie les liens raccourcis.
    pub fn claim_lines(&mut self, edge: Id, to: bool, lines: &[u16]) -> Vec<Id> {
        let Some(e) = self.edge(edge) else { return Vec::new() };
        let Some(pid) = self.passage_at(e, to).map(|n| n.id) else { return Vec::new() };
        let others: Vec<Id> = self
            .edges
            .iter()
            .filter(|o| o.id != edge && (if to { o.to } else { o.from }).node_id() == Some(pid))
            .map(|o| o.id)
            .collect();
        let mut changed = Vec::new();
        for oid in others {
            let o = self.edge(oid).expect("trouvé").clone();
            let mine = o.ports_at(to);
            if !mine.iter().any(|l| lines.contains(l)) {
                continue;
            }
            let keep: Vec<usize> = (0..mine.len()).filter(|r| !lines.contains(&mine[*r])).collect();
            let new_mine: Vec<u16> = keep.iter().map(|r| mine[*r]).collect();
            let far = o.ports_at(!to);
            let new_far: Vec<u16> = keep.iter().filter_map(|r| far.get(*r).copied()).collect();
            self.set_end_ports(oid, to, &new_mine);
            if matches!(if to { o.from } else { o.to }, End::Port { .. }) && !new_far.is_empty() && self.passage_at(&o, !to).is_none() {
                self.set_end_ports(oid, !to, &new_far);
            }
            if let Some(oe) = self.edge_mut(oid) {
                let f = oe.fiche.get_or_insert_with(Default::default);
                f.set("quantite", &new_mine.len().max(1).to_string());
                // Connecteurs tapés : mis à jour pour rester vrais.
                for (key, list) in [(if to { "port_arrivee" } else { "port_depart" }, &new_mine), (if to { "port_depart" } else { "port_arrivee" }, &new_far)] {
                    if matches!(parse_port_list(f.get(key)), Ok(Some(_))) {
                        f.set(key, &if list.is_empty() { String::new() } else { compress_ports(list) });
                    }
                }
            }
            changed.push(oid);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::EdgeStyle;

    /// Patch (12 sorties) → Console (12 entrées), Ampli (4 entrées) à côté.
    fn stage() -> (Board, Id, Id, Id, Id) {
        let mut b = Board::default();
        let dev = |b: &mut Board, name: &str, x: f32, y: f32, ins: u16, outs: u16| {
            let id = b.add_node(Kind::Rect, Rect::from_min_size(pos2(x, y), vec2(120., 220.)), [200; 4]);
            let mut f = crate::fiche::Fiche::default();
            f.set("nom", name);
            f.set("entrees", &ins.to_string());
            f.set("sorties", &outs.to_string());
            b.node_mut(id).unwrap().fiche = Some(f);
            id
        };
        let patch = dev(&mut b, "Patch", 0., 0., 0, 12);
        let console = dev(&mut b, "Console", 700., 0., 12, 0);
        let ampli = dev(&mut b, "Ampli", 700., 400., 4, 0);
        let e = b.add_edge(End::port(patch, PortSide::Out, 0, 12), End::port(console, PortSide::In, 0, 12), [0; 4], EdgeStyle::Elbow);
        let mut f = crate::fiche::Fiche::default();
        f.set("quantite", "12");
        f.set("repere", "MP1");
        f.set("cable", "Multipaire 12");
        b.edge_mut(e).unwrap().fiche = Some(f);
        b.edge_mut(e).unwrap().label = "Analogique".into();
        (b, patch, console, ampli, e)
    }

    #[test]
    fn split_then_branch_takes_pairs_from_the_first() {
        let (mut b, patch, console, ampli, trunk) = stage();
        let (dot, b1) = b.split_edge(trunk, false).unwrap();
        assert_eq!(b.node(dot).unwrap().lignes, 12);
        let t = b.edge(trunk).unwrap();
        assert_eq!(t.to, End::port(dot, PortSide::In, 0, 12));
        assert_eq!(t.label, "Analogique", "le tronc garde le câble");
        let br = b.edge(b1).unwrap();
        assert_eq!((br.from, br.to), (End::port(dot, PortSide::Out, 0, 12), End::port(console, PortSide::In, 0, 12)));
        assert!(br.label.is_empty());
        // Tous les fils remontent au patch, même n° de paire.
        let tr = b.trace_line(b1, 9);
        assert_eq!((tr.first, tr.chain.clone(), tr.broken), (Some((trunk, 9)), vec![trunk, b1], None));
        assert_eq!(b.wire_number(b.edge(b1).unwrap(), 9), 10);
        // Pas de pointe sur le point.
        assert_eq!(b.heads_of(b.edge(trunk).unwrap()), (false, false));
        assert_eq!(b.heads_of(b.edge(b1).unwrap()), (false, true));
        // Branche vers l'ampli : paires 9-12, prises à la première branche.
        let b2 = b.add_edge(End::Node(dot), End::port(ampli, PortSide::In, 0, 1), [0; 4], EdgeStyle::Elbow);
        b.set_end_ports(b2, false, &[8, 9, 10, 11]);
        let shortened = b.claim_lines(b2, false, &[8, 9, 10, 11]);
        assert_eq!(shortened, vec![b1]);
        let br = b.edge(b1).unwrap();
        assert_eq!(br.quantity(), 8);
        assert_eq!((br.ports_at(false), br.ports_at(true)), ((0..8).collect::<Vec<u16>>(), (0..8).collect::<Vec<u16>>()));
        assert_eq!(b.edge(b2).unwrap().from, End::port(dot, PortSide::Out, 8, 4));
        let tr = b.trace_line(b2, 2);
        assert_eq!(tr.first, Some((trunk, 10)), "fil 3 de la branche = paire 11 = OUT 11 du patch");
        assert_eq!(b.wire_number(b.edge(b2).unwrap(), 0), 9);
        assert!(b.dangling_lines(trunk).is_empty());
        assert_eq!(b.cable_edges(b2).len(), 3, "tronc et branches : un seul câble");
        let _ = patch;
        // Format 6, et relu tel quel.
        let json = b.to_json();
        assert!(json.contains("\"version\": 6"));
        let back = Board::from_json(&json).unwrap();
        assert!(back.same_content(&b));
    }

    #[test]
    fn renvoi_cuts_and_rejoins() {
        let (mut b, _patch, console, _ampli, e) = stage();
        let (s, n, piece) = b.renvoi_edge(e, "MP1").unwrap();
        let (ts, tn) = (b.node(s).unwrap(), b.node(n).unwrap());
        assert_eq!((ts.text.as_str(), ts.entree, tn.entree, ts.lignes), ("MP1", false, true, 12));
        assert_eq!(b.renvoi_partners(s), vec![n]);
        assert_eq!(b.edge(piece).unwrap().to, End::port(console, PortSide::In, 0, 12));
        assert_eq!(b.edge(piece).unwrap().label, "Analogique", "on lit le câble des deux côtés");
        assert_eq!(b.trace_line(piece, 4).first, Some((e, 4)));
        // Un second renvoi ne reprend pas le même nom.
        assert_eq!(b.free_renvoi_name("MP1"), "R1");
        // Renommer : les deux étiquettes suivent.
        assert_eq!(b.rename_renvoi("mp1", "MP7"), 2);
        assert_eq!(b.renvoi_tags("MP7").len(), 2);
        // Renommer une étiquette depuis l'interface : sa partenaire suit.
        b.node_mut(n).unwrap().text = "MP9".into();
        assert!(b.rename_tag(n, "MP7", "MP9").is_some());
        assert_eq!(b.renvoi_tags("MP9").len(), 2);
        // Copier les deux étiquettes : la copie prend un autre nom.
        let copies = b.duplicate(&[s, n], vec2(0., 300.));
        assert!(copies.iter().all(|c| b.node(*c).unwrap().text == "MP9-2"));
        b.delete_nodes(&copies);
        // Sans sortie : la remontée le dit.
        let mut lone = b.clone();
        lone.delete_nodes(&[s]);
        assert_eq!(lone.trace_line(piece, 0).broken.as_deref(), Some("renvoi « MP9 » sans étiquette de sortie"));
        // Recoudre : on retrouve un seul lien, sans étiquette.
        let id = b.rejoin(n).unwrap();
        assert_eq!(id, e);
        assert!(b.nodes.iter().all(|n| n.kind != Kind::Renvoi));
        assert_eq!(b.edges.len(), 1);
        assert_eq!(b.edge(e).unwrap().to, End::port(console, PortSide::In, 0, 12));
    }

    #[test]
    fn connections_follow_the_pairs() {
        let (mut b, _p, _c, ampli, trunk) = stage();
        let (dot, _b1) = b.split_edge(trunk, false).unwrap();
        let b2 = b.add_edge(End::Node(dot), End::port(ampli, PortSide::In, 0, 1), [0; 4], EdgeStyle::Elbow);
        let mut f = crate::fiche::Fiche::default();
        f.set("port_depart", "9-12");
        b.edge_mut(b2).unwrap().fiche = Some(f);
        b.apply_port_lists(b2).unwrap();
        b.sync_bus(b2);
        assert_eq!(b.edge(b2).unwrap().quantity(), 4, "les paires tapées font le nombre de câbles");
        assert_eq!(b.edge(b2).unwrap().to, End::port(ampli, PortSide::In, 0, 4));
        let rep = crate::fiche::connections(&b);
        assert_eq!(rep.headers[..4], ["Repère", "Paires", "Qté", "De"]);
        let rows: Vec<String> = rep.rows.iter().map(|r| r[..8].join(" | ")).collect();
        assert_eq!(
            rows,
            vec![
                "MP1 | 9-12 | 4 | Patch | OUT 9-12 | Ampli | IN 1-4 | Analogique".to_string(),
                "MP1 | 1-8 | 8 | Patch | OUT 1-8 | Console | IN 1-8 | Analogique".to_string(),
            ]
        );
        assert!(rep.flagged.is_empty());
        assert_eq!(rep.total.as_ref().unwrap()[2], "12");
        // Un renvoi sur le tronc : mêmes trajets.
        let (s, n, _) = b.renvoi_edge(trunk, "MP1").unwrap();
        let again: Vec<String> = crate::fiche::connections(&b).rows.iter().map(|r| r[..8].join(" | ")).collect();
        assert_eq!(again, rows);
        // L'entrée disparaît (avec le lien qui en partait) : les paires
        // s'arrêtent au renvoi, et les branches ne remontent plus à rien.
        b.delete_nodes(&[n]);
        let rep = crate::fiche::connections(&b);
        let rows: Vec<String> = rep.rows.iter().map(|r| r[..6].join(" | ")).collect();
        assert_eq!(
            rows,
            vec![
                " | 9-12 | 4 | ? (rien n'arrive au point d'éclatement) |  | Ampli".to_string(),
                " | 1-8 | 8 | ? (rien n'arrive au point d'éclatement) |  | Console".to_string(),
                "MP1 | 1-12 | 12 | Patch | OUT 1-12 | renvoi « MP1 » sans entrée".to_string(),
            ]
        );
        assert_eq!(rep.flagged, vec![0, 1, 2]);
        assert!(rep.note.unwrap().contains("incomplet"));
        let _ = s;
    }

    #[test]
    fn rejoin_refuses_a_real_split() {
        let (mut b, _p, _c, ampli, trunk) = stage();
        let (dot, _b1) = b.split_edge(trunk, false).unwrap();
        let b2 = b.add_edge(End::Node(dot), End::port(ampli, PortSide::In, 0, 1), [0; 4], EdgeStyle::Elbow);
        b.set_end_ports(b2, false, &[11]);
        b.claim_lines(b2, false, &[11]);
        assert!(b.rejoin(dot).unwrap_err().contains("2 branches"));
        b.delete_edge(b2);
        // Les paires ne se suivent plus (la branche n'en a que 11) : refusé aussi.
        assert!(b.rejoin(dot).is_err());
    }
}
