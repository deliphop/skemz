//! Modèle de données du tableau : éléments, flèches, historique, caméra.
//!
//! Ce module ne dessine rien. Il est indépendant de l'interface, ce qui
//! permet de le tester (voir les tests en bas du fichier).

use crate::fonts::FontChoice;
use crate::route::{self, Side};
use crate::table::Table;
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub type Id = u64;

/// Version du format de fichier. À incrémenter si la structure change.
/// 2 : images, styles de texte. 3 : tableaux. 4 : cartes réseau (0.15).
/// 5 : câbles sur des connecteurs choisis (0.18). 6 : points d'éclatement
/// et renvois (0.19).
/// Une version plus ancienne de l'app refuse ces fichiers avec un message
/// clair au lieu d'une erreur obscure — ou, pour le 4, au lieu de perdre
/// les adresses IP sans rien dire (la 0.14 ignorerait les cartes).
pub const FORMAT_VERSION: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Sticky,
    Rect,
    Ellipse,
    Text,
    Image,
    Table,
    /// Point d'éclatement d'un multi : les paires entrent d'un côté et
    /// repartent, chacune avec son numéro, vers plusieurs machines (pieuvre).
    Eclatement,
    /// Renvoi : étiquette où un câble s'arrête (sortie) ou reprend
    /// (entrée), sans trait entre les deux ; les étiquettes de même nom
    /// sont reliées.
    Renvoi,
}

impl Kind {
    /// Nœud de passage : les fils le traversent (point d'éclatement,
    /// renvoi) ; ce n'est pas un appareil.
    pub fn is_passage(self) -> bool {
        matches!(self, Kind::Eclatement | Kind::Renvoi)
    }

    /// Taille par défaut quand on crée l'élément d'un simple clic.
    pub fn default_size(self) -> Vec2 {
        match self {
            Kind::Sticky => vec2(180.0, 180.0),
            Kind::Rect => vec2(200.0, 120.0),
            Kind::Ellipse => vec2(160.0, 120.0),
            Kind::Text => vec2(220.0, 40.0),
            Kind::Image => vec2(200.0, 200.0),
            Kind::Table => vec2(360.0, 96.0),
            Kind::Eclatement => vec2(ECLATEMENT_SIZE, ECLATEMENT_SIZE),
            Kind::Renvoi => vec2(96.0, 30.0),
        }
    }

    /// Ce type de forme peut-il porter du texte ?
    pub fn has_text(self) -> bool {
        !matches!(self, Kind::Image | Kind::Table | Kind::Eclatement)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Mise en forme du texte d'une forme (s'applique au bloc entier).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub font: FontChoice,
    /// Taille en unités du tableau ; `None` = taille par défaut du type.
    pub size: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// `None` = alignement par défaut du type.
    pub align: Option<TextAlign>,
}

pub const FONT_SIZES: [f32; 10] = [10.0, 12.0, 14.0, 16.0, 20.0, 24.0, 32.0, 40.0, 56.0, 72.0];

/// Image importée, gardée dans le fichier pour qu'il reste autonome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub mime: String,
    /// Contenu en base64. `Arc` : l'historique d'annulation copie le tableau
    /// à chaque étape, sans dupliquer les images.
    pub data: Arc<str>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: Id,
    pub kind: Kind,
    /// Position et taille en coordonnées "monde" (indépendantes du zoom).
    pub rect: Rect,
    pub text: String,
    /// RGBA
    pub color: [u8; 4],
    #[serde(default, skip_serializing_if = "is_default_style")]
    pub style: TextStyle,
    /// Clé de l'image dans `Board::assets` (formes de type `Image`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Contenu des formes de type `Table`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<Table>,
    /// Opacité du fond, du contour et du texte (1 = opaque).
    /// Absente des fichiers quand tout est opaque ; une version plus
    /// ancienne de l'app ignore ce champ et affiche le bloc opaque.
    #[serde(default, skip_serializing_if = "Opacity::is_opaque")]
    pub opacity: Opacity,
    /// Fiche de l'objet (nom, modèle, réseau…), absente si jamais remplie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fiche: Option<crate::fiche::Fiche>,
    /// Forme de fond (zone) : pas de « + », pas de lien accroché, les
    /// liens la traversent sans la contourner.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fond: bool,
    /// Proportions d'une image agrandie pour ses connecteurs : elle est
    /// alors dessinée sans déformation, centrée dans un boîtier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<f32>,
    /// Nœud de passage : nombre de lignes (paires) qu'il fait passer.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lignes: u16,
    /// Renvoi : étiquette d'entrée (le câble reprend ici) ; sinon de sortie.
    #[serde(default, skip_serializing_if = "is_false")]
    pub entree: bool,
}

/// Diamètre d'un point d'éclatement.
pub const ECLATEMENT_SIZE: f32 = 14.0;

fn is_zero(v: &u16) -> bool {
    *v == 0
}

/// Opacité de chaque partie d'un bloc, de 0 (invisible) à 1 (opaque).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opacity {
    #[serde(default = "one")]
    pub fill: f32,
    #[serde(default = "one")]
    pub stroke: f32,
    #[serde(default = "one")]
    pub text: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for Opacity {
    fn default() -> Self {
        Opacity { fill: 1.0, stroke: 1.0, text: 1.0 }
    }
}

impl Opacity {
    pub fn is_opaque(&self) -> bool {
        *self == Opacity::default()
    }
}

/// Partie d'un bloc dont on règle l'opacité.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Fill,
    Stroke,
    Text,
}

impl Opacity {
    pub fn get(&self, p: Part) -> f32 {
        match p {
            Part::Fill => self.fill,
            Part::Stroke => self.stroke,
            Part::Text => self.text,
        }
    }

    pub fn set(&mut self, p: Part, v: f32) {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 };
        match p {
            Part::Fill => self.fill = v,
            Part::Stroke => self.stroke = v,
            Part::Text => self.text = v,
        }
    }
}

/// Déplacement dans l'ordre des calques.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Tout devant.
    Front,
    /// Un cran vers l'avant.
    Forward,
    /// Un cran vers l'arrière.
    Backward,
    /// Tout derrière.
    Back,
}

fn is_default_style(s: &TextStyle) -> bool {
    *s == TextStyle::default()
}

/// Côté d'un connecteur : entrées à gauche, sorties à droite, réseau en
/// haut (le réseau n'a pas de sens).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortSide {
    In,
    Out,
    Net,
}

impl PortSide {
    /// D'après les deux drapeaux enregistrés dans `End::Port`.
    pub fn of(out: bool, net: bool) -> PortSide {
        if net {
            PortSide::Net
        } else if out {
            PortSide::Out
        } else {
            PortSide::In
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PortSide::In => "IN",
            PortSide::Out => "OUT",
            PortSide::Net => "NET",
        }
    }

    /// Côté du bloc d'où part le tracé.
    pub fn side(self) -> Side {
        match self {
            PortSide::In => Side::Left,
            PortSide::Out => Side::Right,
            PortSide::Net => Side::Top,
        }
    }
}

/// Nombre de connecteurs de chaque côté d'un objet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ports {
    pub ins: u16,
    pub outs: u16,
    pub net: u16,
}

impl Ports {
    pub fn count(&self, side: PortSide) -> u16 {
        match side {
            PortSide::In => self.ins,
            PortSide::Out => self.outs,
            PortSide::Net => self.net,
        }
    }

    pub fn total(&self) -> u16 {
        self.ins + self.outs + self.net
    }
}

impl Node {
    /// Connecteurs d'après la fiche. Ports réseau : le nombre saisi, sinon
    /// un par carte réseau.
    pub fn port_counts(&self) -> Ports {
        // Nœud de passage : une ligne par paire, de part et d'autre.
        match self.kind {
            Kind::Eclatement => return Ports { ins: self.lignes, outs: self.lignes, net: 0 },
            Kind::Renvoi if self.entree => return Ports { outs: self.lignes, ..Ports::default() },
            Kind::Renvoi => return Ports { ins: self.lignes, ..Ports::default() },
            _ => {}
        }
        let Some(f) = &self.fiche else { return Ports::default() };
        let get = |k: &str| f.get(k).parse::<u16>().ok().map(|n| n.min(512));
        Ports {
            ins: get("entrees").unwrap_or(0),
            outs: get("sorties").unwrap_or(0),
            net: get("ports_reseau").unwrap_or(f.cartes.len().min(512) as u16),
        }
    }

    /// Agrandit l'objet si ses connecteurs n'y tiennent pas : en hauteur
    /// pour les entrées/sorties, en largeur pour le réseau (une image garde
    /// ses proportions). Renvoie vrai s'il a changé.
    /// Taille minimale pour que ses connecteurs ne se chevauchent pas :
    /// hauteur pour les entrées et sorties, largeur pour les prises réseau
    /// (0 là où il n'y en a pas).
    pub fn min_size_for_ports(&self) -> Vec2 {
        if self.kind.is_passage() {
            return Vec2::ZERO;
        }
        let p = self.port_counts();
        let side = p.ins.max(p.outs);
        vec2(if p.net > 0 { p.net as f32 * PORT_PITCH + 8.0 } else { 0.0 }, if side > 0 { side as f32 * PORT_PITCH + 8.0 } else { 0.0 })
    }

    /// A-t-il des connecteurs (entrées, sorties ou prises réseau) ?
    pub fn has_ports(&self) -> bool {
        self.min_size_for_ports() != Vec2::ZERO
    }

    /// Image qui va changer de proportions : elle passe dans un boîtier, où
    /// elle reste dessinée sans déformation (proportions d'avant).
    pub fn keep_image_shape(&mut self) {
        if self.kind == Kind::Image && self.aspect.is_none() {
            self.aspect = Some(self.rect.width() / self.rect.height().max(1.0));
        }
    }

    pub fn fit_ports(&mut self) -> bool {
        if self.kind.is_passage() {
            return false;
        }
        let need = self.min_size_for_ports();
        let (need_w, need_h) = (need.x, need.y);
        let (w, h) = (self.rect.width(), self.rect.height());
        let grow_h = need_h > 0.0 && h < need_h;
        let grow_w = need_w > 0.0 && w < need_w;
        if !grow_h && !grow_w {
            return false;
        }
        self.keep_image_shape();
        // Agrandi autour de son centre.
        let c = self.rect.center();
        self.rect = Rect::from_center_size(c, vec2(if grow_w { need_w } else { w }, if grow_h { need_h } else { h }));
        true
    }

    /// Où dessiner l'image : tout le bloc, ou centrée sans déformation s'il
    /// a été agrandi pour ses connecteurs.
    pub fn image_rect(&self) -> Rect {
        match self.aspect {
            Some(a) if a > 0.0 => {
                let r = self.rect;
                let (w, h) = if r.width() / r.height() > a { (r.height() * a, r.height()) } else { (r.width(), r.width() / a) };
                Rect::from_center_size(r.center(), vec2(w, h))
            }
            _ => self.rect,
        }
    }

    /// Parties de ce bloc dont l'opacité a un sens.
    pub fn parts(&self) -> &'static [Part] {
        match self.kind {
            Kind::Rect | Kind::Ellipse | Kind::Table => &[Part::Fill, Part::Stroke, Part::Text],
            Kind::Sticky => &[Part::Fill, Part::Text],
            Kind::Text => &[Part::Text],
            Kind::Image => &[Part::Fill],
            Kind::Eclatement | Kind::Renvoi => &[],
        }
    }

    pub fn font_size(&self) -> f32 {
        self.style.size.unwrap_or(match self.kind {
            Kind::Text => 20.0,
            Kind::Table | Kind::Renvoi => 14.0,
            _ => 16.0,
        })
    }

    pub fn align(&self) -> TextAlign {
        self.style.align.unwrap_or(match self.kind {
            Kind::Rect | Kind::Ellipse | Kind::Renvoi => TextAlign::Center,
            _ => TextAlign::Left,
        })
    }

    /// Texte centré verticalement (sinon collé en haut).
    pub fn valign_center(&self) -> bool {
        matches!(self.kind, Kind::Rect | Kind::Ellipse | Kind::Renvoi)
    }

    /// Marge intérieure du texte, en unités du tableau.
    pub fn padding(&self) -> f32 {
        match self.kind {
            Kind::Text => 4.0,
            Kind::Ellipse => 22.0,
            Kind::Renvoi => 5.0,
            _ => 12.0,
        }
    }


    pub fn contains(&self, p: Pos2) -> bool {
        match self.kind {
            // Petit point : on l'attrape d'un peu plus loin.
            Kind::Eclatement => (p - self.rect.center()).length() <= (self.rect.width() / 2.0).max(9.0),
            Kind::Ellipse => {
                let c = self.rect.center();
                let r = self.rect.size() / 2.0;
                if r.x <= 0.0 || r.y <= 0.0 {
                    return false;
                }
                let d = (p - c) / r;
                d.x * d.x + d.y * d.y <= 1.0
            }
            _ => self.rect.contains(p),
        }
    }
}

/// Extrémité d'une flèche.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum End {
    /// Attachée à une forme ; le côté est choisi automatiquement.
    Node(Id),
    /// Libre, dans le vide.
    Point(Pos2),
    /// Fixée sur le bord d'une forme, à la fraction `t` du côté
    /// (0 = gauche ou haut, 1 = droite ou bas).
    Pin { id: Id, side: Side, t: f32 },
    /// Sur une autre flèche, à la fraction `t` de sa longueur : embranchement.
    Edge { id: Id, t: f32 },
    /// Sur un connecteur numéroté d'un objet : entrée (à gauche), sortie
    /// (à droite) ou réseau (en haut, `net`), à partir du n° `index`
    /// (0 = le premier) et sur `span` connecteurs de suite pour un lien de
    /// plusieurs câbles. (`net` à part : un fichier lu par une version
    /// d'avant la 0.15 s'ouvre quand même.)
    Port {
        id: Id,
        out: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        net: bool,
        index: u16,
        span: u16,
    },
}

impl End {
    /// Forme à laquelle cette extrémité est accrochée.
    pub fn node_id(self) -> Option<Id> {
        match self {
            End::Node(id) | End::Pin { id, .. } | End::Port { id, .. } => Some(id),
            _ => None,
        }
    }

    /// Extrémité sur un connecteur.
    pub fn port(id: Id, side: PortSide, index: u16, span: u16) -> End {
        End::Port { id, out: side == PortSide::Out, net: side == PortSide::Net, index, span }
    }

    /// Côté du connecteur, si l'extrémité est sur un connecteur.
    pub fn port_side(self) -> Option<PortSide> {
        match self {
            End::Port { out, net, .. } => Some(PortSide::of(out, net)),
            _ => None,
        }
    }

    /// Nom du ou des connecteurs : « OUT 3 », « IN 1-10 », « NET 2 »
    /// (numérotés à partir de 1).
    pub fn port_label(self) -> Option<String> {
        let End::Port { out, net, index, span, .. } = self else { return None };
        let name = PortSide::of(out, net).name();
        let (a, b) = (index as u32 + 1, index as u32 + span.max(1) as u32);
        Some(if a == b { format!("{name} {a}") } else { format!("{name} {a}-{b}") })
    }

    /// Flèche sur laquelle cette extrémité est branchée.
    pub fn edge_id(self) -> Option<Id> {
        match self {
            End::Edge { id, .. } => Some(id),
            _ => None,
        }
    }

    fn remap_node(self, map: &std::collections::HashMap<Id, Id>) -> End {
        match self {
            End::Node(id) => End::Node(map[&id]),
            End::Pin { id, side, t } => End::Pin { id: map[&id], side, t },
            End::Port { id, out, net, index, span } => End::Port { id: map[&id], out, net, index, span },
            other => other,
        }
    }
}

/// Pointes d'un lien : vers l'arrivée (flèche), aux deux bouts, ou aucune
/// (simple trait, quand le lien n'a pas de sens : réseau, alimentation…).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Heads {
    #[default]
    End,
    Both,
    None,
}

impl Edge {
    /// Connecteurs choisis un par un à un bout (vide : à la suite).
    pub fn port_list(&self, to: bool) -> &[u16] {
        if to { &self.ports_arrivee } else { &self.ports_depart }
    }

    /// Nom des connecteurs d'un bout : « IN 1-4, 7, 9-13 », « OUT 3 ».
    pub fn port_label_at(&self, to: bool) -> Option<String> {
        let end = if to { self.to } else { self.from };
        let list = self.port_list(to);
        if list.is_empty() {
            return end.port_label();
        }
        let side = end.port_side()?;
        Some(format!("{} {}", side.name(), compress_ports(list)))
    }

    /// Connecteurs occupés par un bout accroché à des connecteurs.
    pub fn ports_at(&self, to: bool) -> Vec<u16> {
        let list = self.port_list(to);
        if !list.is_empty() {
            return list.to_vec();
        }
        match if to { self.to } else { self.from } {
            End::Port { index, span, .. } => (index..index.saturating_add(span.max(1))).collect(),
            _ => Vec::new(),
        }
    }

    /// Nombre de câbles que représente ce lien (au moins 1).
    /// Place de l'étiquette le long du tracé.
    pub fn label_at(&self) -> f32 {
        self.label_t.unwrap_or(0.5).clamp(0.02, 0.98)
    }

    /// Fils numérotés (en peigne aux deux bouts).
    pub fn numbered(&self) -> bool {
        self.numeroter && self.quantity() > 1
    }

    pub fn quantity(&self) -> u16 {
        self.fiche.as_ref().and_then(|f| f.get("quantite").parse::<u16>().ok()).unwrap_or(1).clamp(1, 999)
    }
}

/// Position du connecteur n° `index` sur `count` le long d'un côté de `r`.
pub fn port_point(r: Rect, side: PortSide, index: u16, count: u16) -> Pos2 {
    let k = index as f32 + 0.5;
    match side {
        PortSide::Net => pos2(r.min.x + r.width() / count.max(1) as f32 * k, r.min.y),
        _ => pos2(if side == PortSide::Out { r.max.x } else { r.min.x }, r.min.y + r.height() / count.max(1) as f32 * k),
    }
}

/// Point d'accroche d'un lien sur une plage de connecteurs (son milieu).
pub fn port_anchor(r: Rect, side: PortSide, index: u16, span: u16, count: u16) -> Pos2 {
    let a = port_point(r, side, index, count);
    let b = port_point(r, side, index + span.max(1) - 1, count);
    pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// n° 0 à 3, 6, 8 à 12 → « 1-4, 7, 9-13 ».
pub fn compress_ports(list: &[u16]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < list.len() {
        let mut j = i;
        while j + 1 < list.len() && list[j + 1] == list[j] + 1 {
            j += 1;
        }
        parts.push(if i == j { format!("{}", list[i] + 1) } else { format!("{}-{}", list[i] + 1, list[j] + 1) });
        i = j + 1;
    }
    parts.join(", ")
}

/// « 1-4, 7, 9-13 » → n° 0 à 3, 6, 8 à 12, dans l'ordre. `None` : ce
/// n'est pas une liste de numéros (texte libre).
/// « paires 9-12 » → « 9-12 » (et « paire », « lignes », « ligne »).
pub fn strip_line_word(text: &str) -> &str {
    let t = text.trim();
    for w in ["paires", "paire", "lignes", "ligne"] {
        if t.len() > w.len() && t.is_char_boundary(w.len()) && t[..w.len()].eq_ignore_ascii_case(w) && t[w.len()..].starts_with(char::is_whitespace) {
            return t[w.len()..].trim();
        }
    }
    t
}

pub fn parse_port_list(text: &str) -> Result<Option<Vec<u16>>, String> {
    let t = text.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | ';' | '-' | '–' | ' ')) || !t.chars().any(|c| c.is_ascii_digit()) {
        return Ok(None);
    }
    let mut out: Vec<u16> = Vec::new();
    for part in t.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let nums: Vec<&str> = part.split(['-', '–']).map(str::trim).collect();
        let n = |s: &str| s.parse::<u16>().ok().filter(|v| *v >= 1).ok_or_else(|| format!("« {part} » : numéros à partir de 1"));
        let (a, b) = match nums.as_slice() {
            [a] if !a.contains(' ') => (n(a)?, n(a)?),
            [a, b] => (n(a)?, n(b)?),
            _ => return Err(format!("« {part} » : écrire par exemple 1-4, 7, 9-13")),
        };
        if b < a {
            return Err(format!("« {part} » : du plus petit au plus grand"));
        }
        if b - a > 998 {
            return Err(format!("« {part} » : trop de connecteurs"));
        }
        for k in a..=b {
            if out.contains(&(k - 1)) {
                return Err(format!("{k} est en double"));
            }
            out.push(k - 1);
        }
    }
    out.sort_unstable();
    Ok(Some(out))
}

/// Espace minimal par connecteur (unités du tableau).
pub const PORT_PITCH: f32 = 12.0;

/// Connecteurs occupés : (objet, côté, n°) → liens qui y arrivent.
pub type UsedPorts = std::collections::HashMap<(Id, PortSide, u16), Vec<Id>>;

impl Heads {
    pub fn is_end(&self) -> bool {
        *self == Heads::End
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Forme du tracé d'une flèche.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeStyle {
    /// Angles droits, côtés choisis automatiquement.
    #[default]
    Elbow,
    /// Ligne droite de bord à bord.
    Straight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: Id,
    pub from: End,
    pub to: End,
    pub color: [u8; 4],
    /// Absent des fichiers de la version 0.1 : coudé par défaut.
    #[serde(default)]
    pub style: EdgeStyle,
    /// Coudes posés à la main (vide = routage automatique).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Pos2>,
    /// Texte affiché au milieu de la flèche.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Fiche de câblage (ports, câble, longueur, repère).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fiche: Option<crate::fiche::Fiche>,
    /// Pointes (absent : une pointe à l'arrivée, comme avant la 0.13).
    #[serde(default, skip_serializing_if = "Heads::is_end")]
    pub heads: Heads,
    /// Trait en pointillés (liaison sans fil, secours…).
    #[serde(default, skip_serializing_if = "is_false")]
    pub dashed: bool,
    /// Cran d'épaisseur (`reglages::EPAISSEURS`) ; absent : celui du schéma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epaisseur: Option<u8>,
    /// Plusieurs câbles sur des connecteurs qui ne se suivent pas (n° à
    /// partir de 0), au départ et à l'arrivée ; vide : `index`..`span` de
    /// suite. Dessinés en éventail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports_depart: Vec<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports_arrivee: Vec<u16>,
    /// Plusieurs câbles : numéro de chaque fil (paire) dessiné aux deux
    /// bouts, en peigne. Ignoré par les versions d'avant la 0.18.1.
    #[serde(default, skip_serializing_if = "is_false")]
    pub numeroter: bool,
    /// Place de l'étiquette le long du tracé (0 = départ, 1 = arrivée) ;
    /// absent : au milieu. Ignoré par les versions d'avant la 0.18.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_t: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub version: u32,
    pub next_id: Id,
    /// Ordre = ordre d'affichage (le dernier est au-dessus).
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Images importées, par clé de contenu (une image utilisée deux fois
    /// n'est stockée qu'une fois).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assets: BTreeMap<String, Asset>,
    /// Épaisseur des liens, tailles du texte (absent : réglages d'usine).
    #[serde(default, skip_serializing_if = "crate::reglages::Reglages::is_default")]
    pub reglages: crate::reglages::Reglages,
}

impl Default for Board {
    fn default() -> Self {
        Self { version: FORMAT_VERSION, next_id: 1, nodes: Vec::new(), edges: Vec::new(), assets: BTreeMap::new(), reglages: Default::default() }
    }
}

impl Board {
    pub(crate) fn alloc_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_node(&mut self, kind: Kind, rect: Rect, color: [u8; 4]) -> Id {
        let id = self.alloc_id();
        self.nodes.push(Node { id, kind, rect, text: String::new(), color, style: TextStyle::default(), image: None, table: None, opacity: Opacity::default(), fiche: None, fond: false, aspect: None, lignes: 0, entree: false });
        id
    }

    /// Ajoute une image (déjà encodée) et renvoie sa clé.
    pub fn add_asset(&mut self, bytes: &[u8], mime: &str) -> String {
        use base64::Engine;
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut h);
        let key = format!("{:016x}-{}", h.finish(), bytes.len());
        self.assets.entry(key.clone()).or_insert_with(|| Asset {
            mime: mime.to_owned(),
            data: base64::engine::general_purpose::STANDARD.encode(bytes).into(),
        });
        key
    }

    /// Ajoute une forme image.
    pub fn add_image(&mut self, key: String, rect: Rect) -> Id {
        let id = self.add_node(Kind::Image, rect, [255, 255, 255, 255]);
        self.node_mut(id).expect("vient d'être créée").image = Some(key);
        id
    }

    /// Change l'apparence d'un objet en image (`key` dans les images du
    /// schéma, `natural` sa taille naturelle) sans toucher à son numéro, ses
    /// liens, sa fiche ni ses connecteurs. Même centre, même hauteur que ce
    /// qu'on voyait ; la largeur suit les proportions de la nouvelle image.
    /// Le texte d'une forme devient le nom de sa fiche.
    pub fn replace_with_image(&mut self, id: Id, key: String, natural: Vec2) -> bool {
        let Some(n) = self.node_mut(id) else { return false };
        let seen = if n.kind == Kind::Image { n.image_rect() } else { n.rect };
        let ratio = if natural.y > 0.0 { natural.x / natural.y } else { 1.0 };
        // Même hauteur, sauf si l'image deviendrait démesurée en largeur :
        // tout est alors réduit, sans déformation.
        let mut h = seen.height().clamp(40.0, 600.0);
        if h * ratio > 900.0 {
            h = 900.0 / ratio;
        }
        let w = h * ratio;
        let was_shape = n.kind != Kind::Image;
        let label = if was_shape { n.text.trim().to_string() } else { String::new() };
        n.kind = Kind::Image;
        n.image = Some(key);
        n.aspect = None;
        n.table = None;
        n.color = [255, 255, 255, 255];
        n.rect = Rect::from_center_size(seen.center(), vec2(w, h));
        // Le texte d'une forme ne s'affiche pas dans une image : il passe
        // dessous, comme nom de l'objet.
        if was_shape && (!label.is_empty() || n.fiche.as_ref().is_some_and(|f| !f.get("nom").is_empty())) {
            let f = n.fiche.get_or_insert_with(Default::default);
            if f.get("nom").is_empty() {
                f.set("nom", &label);
            }
            f.show("nom", true);
        }
        n.fit_ports();
        self.gc_assets();
        true
    }

    /// Une image redevient une forme (rectangle), titrée du nom de sa fiche.
    pub fn replace_with_shape(&mut self, id: Id, color: [u8; 4]) -> bool {
        let Some(n) = self.node_mut(id) else { return false };
        let seen = n.image_rect();
        n.kind = Kind::Rect;
        n.image = None;
        n.aspect = None;
        n.color = color;
        n.rect = Rect::from_center_size(seen.center(), vec2(seen.width().max(160.0), seen.height().max(80.0)));
        // Le nom passe dans la forme : on ne le répète pas dessous.
        let name = n.fiche.as_ref().map(|f| f.name()).unwrap_or_default();
        if n.text.trim().is_empty() || n.text.trim() == name.trim() {
            n.text = name;
            if let Some(f) = n.fiche.as_mut() {
                f.show("nom", false);
            }
        }
        n.fit_ports();
        self.gc_assets();
        true
    }

    /// Retire les images que plus aucune forme n'utilise.
    pub fn gc_assets(&mut self) {
        let used: std::collections::HashSet<&String> = self.nodes.iter().filter_map(|n| n.image.as_ref()).collect();
        let unused: Vec<String> = self.assets.keys().filter(|k| !used.contains(k)).cloned().collect();
        for k in unused {
            self.assets.remove(&k);
        }
    }

    /// Le fichier a-t-il besoin du format 2 (images, texte mis en forme) ?
    /// Cartes réseau ou liens sur un port réseau : illisibles sans perte
    /// avant la 0.15.
    /// Câbles sur des connecteurs qui ne se suivent pas (0.18) : une
    /// version plus ancienne les dessinerait à la suite, donc faux.
    /// Points d'éclatement et renvois (0.19) : une version plus ancienne
    /// ne saurait pas les dessiner.
    fn needs_v6(&self) -> bool {
        self.nodes.iter().any(|n| n.kind.is_passage())
    }

    fn needs_v5(&self) -> bool {
        self.edges.iter().any(|e| !e.ports_depart.is_empty() || !e.ports_arrivee.is_empty())
    }

    fn needs_v4(&self) -> bool {
        self.nodes.iter().any(|n| n.fiche.as_ref().is_some_and(|f| !f.cartes.is_empty()))
            || self.edges.iter().any(|e| [e.from, e.to].iter().any(|x| x.port_side() == Some(PortSide::Net)))
    }

    fn needs_v3(&self) -> bool {
        self.nodes.iter().any(|n| n.kind == Kind::Table)
    }

    /// Ajoute un tableau ; le cadre prend la taille de la grille.
    pub fn add_table(&mut self, at: Pos2, table: Table, color: [u8; 4]) -> Id {
        let id = self.alloc_id();
        let rect = Rect::from_min_size(at, table.size());
        self.nodes.push(Node { id, kind: Kind::Table, rect, text: String::new(), color, style: TextStyle::default(), image: None, table: Some(table), opacity: Opacity::default(), fiche: None, fond: false, aspect: None, lignes: 0, entree: false });
        id
    }

    fn needs_v2(&self) -> bool {
        self.nodes.iter().any(|n| n.kind == Kind::Image || !is_default_style(&n.style))
    }

    pub fn add_edge(&mut self, from: End, to: End, color: [u8; 4], style: EdgeStyle) -> Id {
        let id = self.alloc_id();
        self.edges.push(Edge { id, from, to, color, style, points: Vec::new(), label: String::new(), fiche: None, heads: Heads::End, dashed: false, epaisseur: None, ports_depart: Vec::new(), ports_arrivee: Vec::new(), numeroter: false, label_t: None });
        id
    }

    /// Inverse le sens d'un lien (départ ↔ arrivée). Refusé pour un
    /// embranchement, qui part forcément de sa flèche mère.
    pub fn reverse_edge(&mut self, id: Id) -> bool {
        let Some(e) = self.edge_mut(id) else { return false };
        if matches!(e.from, End::Edge { .. }) || matches!(e.to, End::Edge { .. }) {
            return false;
        }
        std::mem::swap(&mut e.from, &mut e.to);
        std::mem::swap(&mut e.ports_depart, &mut e.ports_arrivee);
        e.points.reverse();
        e.label_t = e.label_t.map(|t| 1.0 - t);
        if let Some(f) = e.fiche.as_mut() {
            let (a, b) = (f.get("port_depart").to_string(), f.get("port_arrivee").to_string());
            f.set("port_depart", &b);
            f.set("port_arrivee", &a);
            let (sa, sb) = (f.shows("port_depart"), f.shows("port_arrivee"));
            f.show("port_depart", sb);
            f.show("port_arrivee", sa);
        }
        true
    }

    pub fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: Id) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    /// Élément le plus haut sous le point.
    /// Change la place de `ids` dans l'ordre des calques (le dernier bloc
    /// de la liste est dessiné devant). Plusieurs blocs gardent leur ordre
    /// entre eux. Renvoie vrai si quelque chose a bougé.
    pub fn reorder(&mut self, ids: &[Id], order: Order) -> bool {
        let before: Vec<Id> = self.nodes.iter().map(|n| n.id).collect();
        let sel = |n: &Node| ids.contains(&n.id);
        match order {
            Order::Front | Order::Back => {
                let (mut moved, mut rest): (Vec<Node>, Vec<Node>) = std::mem::take(&mut self.nodes).into_iter().partition(sel);
                self.nodes = if order == Order::Front {
                    rest.append(&mut moved);
                    rest
                } else {
                    moved.append(&mut rest);
                    moved
                };
            }
            Order::Forward => {
                // Du haut vers le bas : chaque bloc choisi passe au-dessus du
                // premier bloc non choisi qui le recouvre (ou du suivant).
                for i in (0..self.nodes.len()).rev() {
                    if !sel(&self.nodes[i]) {
                        continue;
                    }
                    let r = self.nodes[i].rect;
                    let above = (i + 1..self.nodes.len()).filter(|j| !sel(&self.nodes[*j]));
                    let target = above.clone().find(|j| self.nodes[*j].rect.intersects(r)).or_else(|| above.clone().next());
                    if let Some(j) = target {
                        let n = self.nodes.remove(i);
                        self.nodes.insert(j, n);
                    }
                }
            }
            Order::Backward => {
                for i in 0..self.nodes.len() {
                    if !sel(&self.nodes[i]) {
                        continue;
                    }
                    let r = self.nodes[i].rect;
                    let below = (0..i).rev().filter(|j| !sel(&self.nodes[*j]));
                    let target = below.clone().find(|j| self.nodes[*j].rect.intersects(r)).or_else(|| below.clone().next());
                    if let Some(j) = target {
                        let n = self.nodes.remove(i);
                        self.nodes.insert(j, n);
                    }
                }
            }
        }
        self.nodes.iter().map(|n| n.id).ne(before)
    }

    pub fn node_at(&self, p: Pos2) -> Option<Id> {
        self.nodes.iter().rev().find(|n| n.contains(p)).map(|n| n.id)
    }

    /// Nombre de connecteurs d'un bloc (sa fiche).
    pub fn port_counts(&self, id: Id) -> Ports {
        self.node(id).map(Node::port_counts).unwrap_or_default()
    }

    /// Met la plage d'un lien de plusieurs câbles à sa quantité (et dans
    /// les limites des connecteurs de l'objet).
    pub fn sync_bus(&mut self, edge: Id) {
        let Some(e) = self.edge(edge) else { return };
        let qty = e.quantity();
        let fix = |b: &Board, end: End| match end {
            End::Port { id, out, net, index, .. } => {
                let side = PortSide::of(out, net);
                let count = b.port_counts(id).count(side);
                if count == 0 {
                    return End::Node(id);
                }
                // Plus de câbles qu'il ne reste de connecteurs après le
                // premier : la plage recule pour les loger tous.
                let index = index.min(count - 1).min(count.saturating_sub(qty));
                End::port(id, side, index, qty.min(count - index).max(1))
            }
            other => other,
        };
        let (from, to) = (fix(self, e.from), fix(self, e.to));
        // Connecteurs choisis un par un : gardés s'ils existent encore et
        // si leur nombre est celui des câbles, sinon retour « à la suite ».
        let keep = |b: &Board, end: End, list: &[u16]| -> bool {
            let End::Port { id, out, net, .. } = end else { return false };
            let count = b.port_counts(id).count(PortSide::of(out, net));
            list.len() == qty as usize && list.iter().all(|k| *k < count)
        };
        let (kf, kt) = (keep(self, from, &e.ports_depart), keep(self, to, &e.ports_arrivee));
        // La plage couvre du premier au dernier connecteur choisi : le lien
        // arrive en son milieu, l'éventail s'ouvre de là.
        let cover = |end: End, list: &[u16], kept: bool| match end {
            End::Port { id, out, net, .. } if kept => End::Port { id, out, net, index: list[0], span: list[list.len() - 1] - list[0] + 1 },
            other => other,
        };
        let (from, to) = (cover(from, &e.ports_depart, kf), cover(to, &e.ports_arrivee, kt));
        if let Some(e) = self.edge_mut(edge) {
            e.from = from;
            e.to = to;
            if !kf {
                e.ports_depart.clear();
            }
            if !kt {
                e.ports_arrivee.clear();
            }
        }
    }

    /// Lit les connecteurs tapés dans la fiche d'un lien de plusieurs
    /// câbles (« 1-4, 7, 9-13 ») et les applique. Un texte qui n'est pas une
    /// liste de numéros (« SDI OUT 1 ») reste un simple texte.
    pub fn apply_port_lists(&mut self, edge: Id) -> Result<(), String> {
        // D'abord les bouts sur un point d'éclatement ou un renvoi : les
        // paires tapées donnent le nombre de câbles, et les autres liens
        // branchés au même endroit les lâchent.
        let mut passage_len: Option<usize> = None;
        for to in [false, true] {
            let Some(e) = self.edge(edge) else { return Ok(()) };
            if self.passage_at(e, to).is_none() {
                continue;
            }
            let key = if to { "port_arrivee" } else { "port_depart" };
            let text = e.fiche.as_ref().map(|f| f.get(key).to_string()).unwrap_or_default();
            let end = if to { e.to } else { e.from };
            let Some(list) = self.check_port_list(end, to, &text, 0)? else { continue };
            if passage_len.is_some_and(|n| n != list.len()) {
                return Err("Pas autant de paires aux deux bouts du lien".into());
            }
            passage_len = Some(list.len());
            if let Some(e) = self.edge_mut(edge) {
                e.fiche.get_or_insert_with(Default::default).set("quantite", &list.len().to_string());
            }
            self.claim_lines(edge, to, &list);
            self.set_end_ports(edge, to, &list);
        }
        for to in [false, true] {
            let Some(e) = self.edge(edge) else { return Ok(()) };
            if self.passage_at(e, to).is_some() {
                continue;
            }
            let key = if to { "port_arrivee" } else { "port_depart" };
            let text = e.fiche.as_ref().map(|f| f.get(key).to_string()).unwrap_or_default();
            let end = if to { e.to } else { e.from };
            let list = self.check_port_list(end, to, &text, e.quantity())?;
            let Some(e) = self.edge_mut(edge) else { return Ok(()) };
            let slot = if to { &mut e.ports_arrivee } else { &mut e.ports_depart };
            slot.clear();
            if let Some(list) = list {
                let (lo, hi) = (*list.first().expect("non vide"), *list.last().expect("non vide"));
                let contiguous = (hi - lo) as usize + 1 == list.len();
                let target = if to { &mut e.to } else { &mut e.from };
                if let End::Port { index, span, .. } = target {
                    *index = lo;
                    *span = hi - lo + 1;
                }
                if !contiguous {
                    let slot = if to { &mut e.ports_arrivee } else { &mut e.ports_depart };
                    *slot = list;
                }
            }
        }
        Ok(())
    }

    /// Connecteurs tapés pour un bout : `None` si le texte n'est pas une
    /// liste de numéros ou si le bout n'est pas sur des connecteurs ; une
    /// erreur si la liste ne colle pas (nombre de câbles, n° inexistant).
    pub fn check_port_list(&self, end: End, to: bool, text: &str, qty: u16) -> Result<Option<Vec<u16>>, String> {
        // Sur un point ou un renvoi, « paires 9-12 » ou « lignes 1-4 » (comme
        // la fiche les affiche) : la liste seule.
        let text = match end.node_id().filter(|id| self.is_passage(*id)) {
            Some(_) => strip_line_word(text),
            None => text,
        };
        let Some(list) = parse_port_list(text)? else { return Ok(None) };
        // Sur un nœud de passage pas encore branché : ses entrées à
        // l'arrivée d'un lien, ses sorties au départ.
        let (id, side) = match end {
            End::Port { id, out, net, .. } => (id, PortSide::of(out, net)),
            End::Node(id) if self.is_passage(id) => (id, if to { PortSide::In } else { PortSide::Out }),
            _ => return Ok(None),
        };
        let count = self.port_counts(id).count(side);
        let kind = self.node(id).map(|n| n.kind);
        if let Some(k) = list.iter().find(|k| **k >= count) {
            return Err(match kind {
                Some(Kind::Eclatement) => format!("paire {} : le point n'en a que {count}", k + 1),
                Some(Kind::Renvoi) => format!("ligne {} : le renvoi n'en a que {count}", k + 1),
                _ => format!("{} {} n'existe pas ({count} sur cet objet)", side.name(), k + 1),
            });
        }
        // Sur un nœud de passage, le nombre de paires tapées fait le nombre de câbles.
        if kind.is_some_and(Kind::is_passage) {
            return Ok(Some(list));
        }
        if list.len() != qty as usize {
            return Err(format!("{} connecteur(s) pour {qty} câble(s)", list.len()));
        }
        Ok(Some(list))
    }

    /// Accroche aux connecteurs libres les bouts d'un lien posés sur un
    /// objet qui a des connecteurs : le départ sur une sortie, l'arrivée
    /// sur une entrée (ou l'inverse s'il n'y a que ça). Entre deux objets
    /// qui ont du réseau, dont l'un n'a que ça (un switch), le lien va de
    /// réseau à réseau.
    pub fn auto_ports(&mut self, edge: Id) {
        let Some(e) = self.edge(edge) else { return };
        let qty = e.quantity();
        let counts = |end: End| end.node_id().map(|id| self.port_counts(id)).unwrap_or_default();
        let (pa, pb) = (counts(e.from), counts(e.to));
        let only_net = |p: Ports| p.net > 0 && p.ins + p.outs == 0;
        let network = pa.net > 0 && pb.net > 0 && (only_net(pa) || only_net(pb));
        let pick = |b: &Board, end: End, prefer_out: bool| -> End {
            let End::Node(id) = end else { return end };
            if b.is_passage(id) {
                return end;
            }
            let p = b.port_counts(id);
            if p.ins + p.outs == 0 && !network {
                // Seulement du réseau, mais l'autre bout n'en a pas : bord libre.
                return end;
            }
            let side = if network {
                PortSide::Net
            } else if prefer_out {
                if p.outs > 0 { PortSide::Out } else { PortSide::In }
            } else if p.ins == 0 && p.outs > 0 {
                PortSide::Out
            } else {
                PortSide::In
            };
            let count = p.count(side);
            if count == 0 {
                return end;
            }
            let used = b.used_ports(Some(edge));
            let free = (0..count).find(|k| (0..qty.min(count - k)).all(|d| !used.contains_key(&(id, side, k + d)))).unwrap_or(0);
            End::port(id, side, free, qty.min(count - free).max(1))
        };
        let (from, to) = (pick(self, e.from, true), pick(self, e.to, false));
        if let Some(e) = self.edge_mut(edge) {
            e.from = from;
            e.to = to;
        }
        self.seat_on_passage(edge, false);
        self.seat_on_passage(edge, true);
    }

    /// Après un changement de fiche : les liens déjà là suivent les
    /// entrées et sorties, mais un lien qui n'était pas sur une prise réseau
    /// n'en devient jamais une tout seul. Donner une IP à deux appareils déjà
    /// reliés en SDI ne fait pas passer le câble SDI sur le réseau. Pour
    /// mettre un lien existant sur le réseau : lâcher son bout sur la prise.
    pub fn reseat_ports(&mut self, edge: Id) {
        let Some(e) = self.edge(edge) else { return };
        let (from, to) = (e.from, e.to);
        let was_net = [from, to].iter().any(|x| x.port_side() == Some(PortSide::Net));
        self.auto_ports(edge);
        if was_net {
            return;
        }
        let Some(e) = self.edge(edge) else { return };
        let undo = |old: End, new: End| if new.port_side() == Some(PortSide::Net) { old } else { new };
        let (nf, nt) = (undo(from, e.from), undo(to, e.to));
        if let Some(e) = self.edge_mut(edge) {
            e.from = nf;
            e.to = nt;
        }
    }

    /// Lien de réseau : branché sur un port réseau, et sur aucun autre
    /// genre de connecteur. Il n'a pas de sens : pas de pointe par défaut.
    pub fn is_network_link(&self, edge: Id) -> bool {
        let Some(e) = self.edge(edge) else { return false };
        let sides: Vec<PortSide> = [e.from, e.to].iter().filter_map(|x| x.port_side()).collect();
        !sides.is_empty() && sides.iter().all(|s| *s == PortSide::Net)
    }

    /// Connecteurs occupés : (objet, côté, n°) → liens qui y arrivent.
    pub fn used_ports(&self, except: Option<Id>) -> UsedPorts {
        let mut m: UsedPorts = std::collections::HashMap::new();
        for e in self.edges.iter().filter(|e| Some(e.id) != except) {
            for (to, end) in [(false, e.from), (true, e.to)] {
                if let End::Port { id, out, net, .. } = end {
                    for k in e.ports_at(to) {
                        m.entry((id, PortSide::of(out, net), k)).or_default().push(e.id);
                    }
                }
            }
        }
        m
    }

    /// Bloc où l'on peut accrocher un lien sous le point (les fonds ne
    /// comptent pas : on vise ce qui est posé dessus, ou rien).
    pub fn linkable_at(&self, p: Pos2) -> Option<Id> {
        self.nodes.iter().rev().find(|n| !n.fond && n.kind != Kind::Text && n.contains(p)).map(|n| n.id)
    }

    /// Rang d'affichage (plus grand = devant).
    pub fn layer_of(&self, id: Id) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }

    /// Flèche la plus proche du point, à moins de `tolerance` unités monde.
    #[cfg(test)]
    pub fn edge_at(&self, p: Pos2, tolerance: f32) -> Option<Id> {
        let routes = route::route_all(self);
        self.edges
            .iter()
            .rev()
            .filter_map(|e| {
                let path = routes.get(&e.id)?;
                let d = route::dist_to_polyline(p, path);
                (d <= tolerance).then_some((e.id, d))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(id, _)| id)
    }

    pub fn nodes_in(&self, area: Rect) -> Vec<Id> {
        self.nodes.iter().filter(|n| area.intersects(n.rect)).map(|n| n.id).collect()
    }

    /// Tracé isolé d'une flèche (les tests s'en servent).
    #[cfg(test)]
    pub fn edge_route(&self, e: &Edge) -> Option<Vec<Pos2>> {
        route::route(self, e.from, e.to, e.style)
    }

    /// Emplacement libre pour un nouvel élément de même taille, du côté `side`
    /// de l'élément `id`, à `gap` de distance. Décale perpendiculairement
    /// tant que la place est prise.
    pub fn next_slot(&self, id: Id, side: Side, gap: f32, size: Vec2) -> Option<Rect> {
        let src = self.node(id)?.rect;
        let n = side.normal();
        // Centré sur l'axe de la forme de départ, à `gap` de son bord.
        let along = vec2(n.x * ((src.width() + size.x) / 2.0 + gap), n.y * ((src.height() + size.y) / 2.0 + gap));
        let base = Rect::from_center_size(src.center() + along, size);
        let perp = vec2(n.y.abs(), n.x.abs());
        let step = perp * ((perp.x * size.x + perp.y * size.y) + gap * 0.5);
        let free = |r: Rect| !self.nodes.iter().any(|o| o.rect.expand(gap * 0.25).intersects(r));
        (0..12)
            .map(|k: i32| {
                // 0, +1, -1, +2, -2, ...
                let m = if k % 2 == 1 { (k + 1) / 2 } else { -(k / 2) };
                base.translate(step * m as f32)
            })
            .find(|r| free(*r))
            .or(Some(base))
    }

    /// Forme créée par un « + » depuis `id` : même type, taille, couleur et
    /// style. Depuis une image (un logo, un appareil), un rectangle standard
    /// de couleur `shape_color` : recopier l'image serait rarement utile.
    pub fn next_shape(&self, id: Id, shape_color: [u8; 4]) -> Option<(Kind, Vec2, [u8; 4], TextStyle)> {
        let n = self.node(id)?;
        Some(match n.kind {
            Kind::Image | Kind::Table | Kind::Eclatement | Kind::Renvoi => (Kind::Rect, Kind::Rect.default_size(), shape_color, TextStyle::default()),
            k => (k, n.rect.size(), n.color, n.style.clone()),
        })
    }

    /// Crée l'élément suivant relié par une flèche (voir `next_shape`).
    /// Renvoie (nouvel élément, nouvelle flèche).
    pub fn spawn_next(&mut self, id: Id, side: Side, gap: f32, edge_color: [u8; 4], shape_color: [u8; 4]) -> Option<(Id, Id)> {
        let (kind, size, color, style) = self.next_shape(id, shape_color)?;
        let rect = self.next_slot(id, side, gap, size)?;
        let new = self.add_node(kind, rect, color);
        // La forme suivante garde la mise en forme du texte.
        self.node_mut(new).expect("vient d'être créée").style = style;
        let edge = self.add_edge(End::Node(id), End::Node(new), edge_color, EdgeStyle::Elbow);
        Some((new, edge))
    }

    /// Supprime des éléments et toutes les flèches qui y sont attachées.
    pub fn delete_nodes(&mut self, ids: &[Id]) {
        let gone = |end: End| end.node_id().is_some_and(|id| ids.contains(&id));
        let removed: Vec<Id> = self.edges.iter().filter(|e| gone(e.from) || gone(e.to)).map(|e| e.id).collect();
        self.detach_branches(&removed);
        self.nodes.retain(|n| !ids.contains(&n.id));
        self.edges.retain(|e| !removed.contains(&e.id));
    }

    pub fn delete_edge(&mut self, id: Id) {
        self.detach_branches(&[id]);
        self.edges.retain(|e| e.id != id);
    }

    pub fn edge(&self, id: Id) -> Option<&Edge> {
        self.edges.iter().find(|e| e.id == id)
    }

    pub fn edge_mut(&mut self, id: Id) -> Option<&mut Edge> {
        self.edges.iter_mut().find(|e| e.id == id)
    }

    /// `ancestor` est-elle `id` ou une flèche dont `id` descend par embranchement ?
    /// Sert à interdire les boucles (brancher une flèche sur sa propre branche).
    pub fn descends_from(&self, id: Id, ancestor: Id) -> bool {
        let mut cur = Some(id);
        let mut guard = 0;
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            guard += 1;
            if guard > self.edges.len() {
                return false;
            }
            cur = self.edge(c).and_then(|e| e.from.edge_id().or(e.to.edge_id()));
        }
        false
    }

    /// Les branches posées sur des flèches qui vont disparaître deviennent
    /// des points libres, à l'endroit exact où elles étaient.
    fn detach_branches(&mut self, removed: &[Id]) {
        let hit = |end: End| end.edge_id().is_some_and(|id| removed.contains(&id));
        if !self.edges.iter().any(|e| hit(e.from) || hit(e.to)) {
            return;
        }
        let routes = route::route_all(self);
        for e in &mut self.edges {
            for end in [&mut e.from, &mut e.to] {
                if let End::Edge { id, t } = *end
                    && removed.contains(&id)
                    && let Some(path) = routes.get(&id)
                {
                    *end = End::Point(route::point_at(path, t));
                }
            }
        }
    }


    /// Duplique des éléments (et les flèches entre eux), décalés de `offset`.
    /// Renvoie les nouveaux identifiants.
    pub fn duplicate(&mut self, ids: &[Id], offset: Vec2) -> Vec<Id> {
        let mut map = std::collections::HashMap::new();
        let originals: Vec<Node> = self.nodes.iter().filter(|n| ids.contains(&n.id)).cloned().collect();
        for mut n in originals {
            let new_id = self.alloc_id();
            map.insert(n.id, new_id);
            n.id = new_id;
            n.rect = n.rect.translate(offset);
            self.nodes.push(n);
        }
        let inside = |end: End| end.node_id().is_some_and(|id| map.contains_key(&id));
        let inner: Vec<Edge> = self.edges.iter().filter(|e| inside(e.from) && inside(e.to)).cloned().collect();
        for e in inner {
            self.copy_edge(&e, &map, offset);
        }
        let new: Vec<Id> = ids.iter().filter_map(|id| map.get(id).copied()).collect();
        crate::fiche::renumber(self, &new);
        self.rename_copied_renvois(&new);
        new
    }

    /// Copie les formes d'un autre tableau, décalées de `offset`, avec les
    /// flèches qui relient deux de ces formes. Renvoie les nouvelles formes.
    pub fn import(&mut self, other: &Board, offset: Vec2) -> Vec<Id> {
        let mut map = std::collections::HashMap::new();
        for n in &other.nodes {
            let id = self.alloc_id();
            self.nodes.push(Node { id, rect: n.rect.translate(offset), ..n.clone() });
            if let Some(key) = &n.image
                && let Some(asset) = other.assets.get(key)
            {
                self.assets.entry(key.clone()).or_insert_with(|| asset.clone());
            }
            map.insert(n.id, id);
        }
        let inside = |end: End| end.node_id().is_some_and(|id| map.contains_key(&id));
        for e in other.edges.iter().filter(|e| inside(e.from) && inside(e.to)) {
            self.copy_edge(e, &map, offset);
        }
        let new: Vec<Id> = other.nodes.iter().map(|n| map[&n.id]).collect();
        crate::fiche::renumber(self, &new);
        self.rename_copied_renvois(&new);
        new
    }

    /// Copie d'un lien entre des blocs copiés (`map` : ancien → nouveau),
    /// avec tout ce qu'il porte (fiche, connecteurs choisis, épaisseur…).
    fn copy_edge(&mut self, e: &Edge, map: &std::collections::HashMap<Id, Id>, offset: Vec2) -> Id {
        let id = self.alloc_id();
        self.edges.push(Edge {
            id,
            from: e.from.remap_node(map),
            to: e.to.remap_node(map),
            points: e.points.iter().map(|p| *p + offset).collect(),
            ..e.clone()
        });
        id
    }

    /// Même contenu visible (ignore le compteur interne d'identifiants).
    pub fn same_content(&self, other: &Board) -> bool {
        self.nodes == other.nodes && self.edges == other.edges
    }

    pub fn to_json(&self) -> String {
        let mut b = self.clone();
        b.gc_assets();
        // Format 1 tant que possible : l'ancienne version de l'app peut encore l'ouvrir.
        b.version = if b.needs_v6() {
            6
        } else if b.needs_v5() {
            5
        } else if b.needs_v4() {
            4
        } else if b.needs_v3() {
            3
        } else if b.needs_v2() {
            2
        } else {
            1
        };
        serde_json::to_string_pretty(&b).expect("la sérialisation d'un Board ne peut pas échouer")
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        // La version d'abord : un fichier plus récent donne un message clair.
        #[derive(Deserialize)]
        struct Header {
            version: u32,
        }
        if let Ok(h) = serde_json::from_str::<Header>(s)
            && h.version > FORMAT_VERSION
        {
            return Err(format!(
                "Ce fichier vient d'une version plus récente de SKEMZ (format {}, celle-ci lit jusqu'au format {FORMAT_VERSION}).",
                h.version
            ));
        }
        let b: Board = serde_json::from_str(s).map_err(|e| format!("Fichier illisible : {e}"))?;
        // Protège contre un fichier modifié à la main avec des ids incohérents.
        let max = b.nodes.iter().map(|n| n.id).chain(b.edges.iter().map(|e| e.id)).max().unwrap_or(0);
        let mut b = b;
        b.reglages.clamp();
        // En mémoire, un tableau est toujours au format courant.
        Ok(Board { next_id: b.next_id.max(max + 1), version: FORMAT_VERSION, ..b })
    }
}

/// Rectangle normalisé à partir de deux coins quelconques.
pub fn rect_from_points(a: Pos2, b: Pos2) -> Rect {
    Rect::from_two_pos(a, b)
}

// ---------------------------------------------------------------- Historique

/// Annuler / rétablir par instantanés complets. Simple et fiable ;
/// suffisant tant qu'un tableau fait moins de quelques milliers d'éléments.
#[derive(Default)]
pub struct History {
    undo: Vec<Board>,
    redo: Vec<Board>,
}

const HISTORY_LIMIT: usize = 200;

impl History {
    /// À appeler avec l'état AVANT une modification.
    pub fn push(&mut self, before: Board) {
        if self.undo.last() == Some(&before) {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: &mut Board) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(current, prev));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self, current: &mut Board) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(current, next));
                true
            }
            None => false,
        }
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

// ---------------------------------------------------------------- Caméra

/// écran = origine_canvas + offset + monde * zoom
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub offset: Vec2,
    pub zoom: f32,
}

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 8.0;

impl Default for Camera {
    fn default() -> Self {
        Self { offset: Vec2::ZERO, zoom: 1.0 }
    }
}

impl Camera {
    pub fn to_screen(self, origin: Pos2, p: Pos2) -> Pos2 {
        origin + self.offset + p.to_vec2() * self.zoom
    }

    pub fn to_world(self, origin: Pos2, s: Pos2) -> Pos2 {
        ((s - origin - self.offset) / self.zoom).to_pos2()
    }

    pub fn rect_to_screen(self, origin: Pos2, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(origin, r.min), self.to_screen(origin, r.max))
    }

    /// Zoome en gardant fixe le point du monde situé sous `screen_pos`.
    pub fn zoom_at(&mut self, origin: Pos2, screen_pos: Pos2, factor: f32) {
        let world = self.to_world(origin, screen_pos);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.offset = screen_pos - origin - world.to_vec2() * self.zoom;
    }

    /// Centre la vue sur `world` dans un canvas de taille `size`.
    pub fn center_on(&mut self, world: Pos2, size: Vec2) {
        self.offset = size / 2.0 - world.to_vec2() * self.zoom;
    }
}

// ---------------------------------------------------------------- Tests

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn p(x: f32, y: f32) -> Pos2 {
        pos2(x, y)
    }

    const Y: [u8; 4] = [255, 230, 120, 255];

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(p(x, y), vec2(w, h))
    }

    #[test]
    fn topmost_node_wins() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 100., 100.), Y);
        let c = b.add_node(Kind::Sticky, r(50., 50., 100., 100.), Y);
        assert_eq!(b.node_at(p(75., 75.)), Some(c));
        assert_eq!(b.node_at(p(10., 10.)), Some(a));
        assert_eq!(b.node_at(p(500., 500.)), None);
        b.reorder(&[a], Order::Front);
        assert_eq!(b.node_at(p(75., 75.)), Some(a));
    }

    #[test]
    fn ellipse_corners_are_outside() {
        let mut b = Board::default();
        b.add_node(Kind::Ellipse, r(0., 0., 100., 100.), Y);
        assert!(b.node_at(p(50., 50.)).is_some());
        assert!(b.node_at(p(3., 3.)).is_none(), "le coin du rectangle englobant n'est pas dans l'ellipse");
    }

    #[test]
    fn deleting_node_removes_attached_edges() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 10., 10.), Y);
        let c = b.add_node(Kind::Rect, r(100., 0., 10., 10.), Y);
        b.add_edge(End::Node(a), End::Node(c), Y, EdgeStyle::Elbow);
        b.add_edge(End::Point(p(0., 200.)), End::Point(p(50., 200.)), Y, EdgeStyle::Elbow);
        b.delete_nodes(&[a]);
        assert_eq!(b.nodes.len(), 1);
        assert_eq!(b.edges.len(), 1, "seule la flèche libre doit rester");
    }

    #[test]
    fn edge_is_clipped_to_borders() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 100., 100.), Y);
        let c = b.add_node(Kind::Rect, r(300., 0., 100., 100.), Y);
        let e = b.add_edge(End::Node(a), End::Node(c), Y, EdgeStyle::Straight);
        let path = b.edge_route(b.edges.iter().find(|x| x.id == e).unwrap()).unwrap();
        let (s, t) = (path[0], path[1]);
        assert!((s.x - 100.).abs() < 0.01 && (s.y - 50.).abs() < 0.01, "{s:?}");
        assert!((t.x - 300.).abs() < 0.01 && (t.y - 50.).abs() < 0.01, "{t:?}");
        assert_eq!(b.edge_at(p(200., 52.), 5.), Some(e));
        assert_eq!(b.edge_at(p(200., 80.), 5.), None);
    }

    #[test]
    fn ellipse_clip_lands_on_ellipse() {
        let n = Node { id: 1, kind: Kind::Ellipse, rect: r(0., 0., 200., 100.), text: String::new(), color: Y, style: TextStyle::default(), image: None, table: None, opacity: Opacity::default(), fiche: None, fond: false, aspect: None, lignes: 0, entree: false };
        let q = route::clip_to_border(&n, n.rect.center(), p(1000., 400.));
        let d = (q - n.rect.center()) / vec2(100., 50.);
        assert!((d.x * d.x + d.y * d.y - 1.0).abs() < 1e-3);
    }

    #[test]
    fn json_roundtrip_and_id_repair() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Sticky, r(1., 2., 3., 4.), Y);
        b.node_mut(a).unwrap().text = "Accents éàü & \"guillemets\"\nligne 2".into();
        b.add_edge(End::Node(a), End::Point(p(9., 9.)), Y, EdgeStyle::Elbow);
        let back = Board::from_json(&b.to_json()).unwrap();
        assert_eq!(back, b);

        let mut broken = b.clone();
        broken.next_id = 1;
        let fixed = Board::from_json(&broken.to_json()).unwrap();
        assert!(fixed.next_id > 2, "les nouveaux ids ne doivent pas entrer en collision");
    }

    #[test]
    fn rejects_garbage_and_future_versions() {
        assert!(Board::from_json("pas du json").is_err());
        let future = Board { version: FORMAT_VERSION + 1, ..Board::default() };
        assert!(Board::from_json(&serde_json::to_string(&future).unwrap()).is_err());
    }

    #[test]
    fn duplicate_copies_inner_edges_only() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 10., 10.), Y);
        let c = b.add_node(Kind::Rect, r(50., 0., 10., 10.), Y);
        let outside = b.add_node(Kind::Rect, r(200., 0., 10., 10.), Y);
        b.add_edge(End::Node(a), End::Node(c), Y, EdgeStyle::Elbow);
        b.add_edge(End::Node(c), End::Node(outside), Y, EdgeStyle::Elbow);
        let new = b.duplicate(&[a, c], vec2(20., 20.));
        assert_eq!(new.len(), 2);
        assert_eq!(b.nodes.len(), 5);
        assert_eq!(b.edges.len(), 3, "seule la flèche interne est dupliquée");
        assert_eq!(b.node(new[0]).unwrap().rect.min, p(20., 20.));
    }

    #[test]
    fn deleting_a_trunk_frees_its_branches_in_place() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 100., 100.), Y);
        let c = b.add_node(Kind::Rect, r(500., 0., 100., 100.), Y);
        let d = b.add_node(Kind::Rect, r(500., 300., 100., 100.), Y);
        let trunk = b.add_edge(End::Node(a), End::Node(c), Y, EdgeStyle::Elbow);
        let branch = b.add_edge(End::Edge { id: trunk, t: 0.5 }, End::Node(d), Y, EdgeStyle::Elbow);
        b.delete_edge(trunk);
        assert_eq!(b.edge(branch).unwrap().from, End::Point(p(300., 50.)));
        assert!(b.descends_from(branch, branch));
    }

    #[test]
    fn duplicate_remaps_pins_and_keeps_labels() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 10., 10.), Y);
        let c = b.add_node(Kind::Rect, r(50., 0., 10., 10.), Y);
        let e = b.add_edge(End::Pin { id: a, side: Side::Right, t: 0.2 }, End::Node(c), Y, EdgeStyle::Elbow);
        b.edge_mut(e).unwrap().label = "MIDI".into();
        let new = b.duplicate(&[a, c], vec2(0., 100.));
        let copy = b.edges.last().unwrap();
        assert_eq!(copy.from, End::Pin { id: new[0], side: Side::Right, t: 0.2 });
        assert_eq!(copy.label, "MIDI");
    }

    #[test]
    fn plain_boards_stay_readable_by_the_previous_version() {
        let mut b = Board::default();
        b.add_node(Kind::Rect, r(0., 0., 10., 10.), Y);
        assert!(b.to_json().contains("\"version\": 1"));
        b.nodes[0].style.bold = true;
        assert!(b.to_json().contains("\"version\": 2"));
    }

    #[test]
    fn future_versions_get_a_clear_message_even_with_unknown_content() {
        let json = r#"{"version": 9, "nodes": [{"kind": "Hologramme"}]}"#;
        assert!(Board::from_json(json).unwrap_err().contains("plus récente"));
    }

    #[test]
    fn images_are_deduplicated_copied_and_collected() {
        let mut b = Board::default();
        let k1 = b.add_asset(b"png-bytes", "image/png");
        let k2 = b.add_asset(b"png-bytes", "image/png");
        assert_eq!(k1, k2);
        let a = b.add_image(k1.clone(), r(0., 0., 50., 50.));
        b.add_asset(b"orphan", "image/png");
        let back = Board::from_json(&b.to_json()).unwrap();
        assert_eq!(back.assets.len(), 1, "l'image orpheline n'est pas enregistrée");
        assert_eq!(back.node(a).unwrap().image.as_deref(), Some(k1.as_str()));

        let mut other = Board::default();
        let new = other.import(&b, vec2(10., 10.));
        assert_eq!(other.node(new[0]).unwrap().kind, Kind::Image);
        assert!(other.assets.contains_key(&k1), "le coller emporte l'image avec lui");
    }

    #[test]
    fn styles_roundtrip() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Sticky, r(0., 0., 10., 10.), Y);
        b.nodes[0].style = TextStyle {
            font: FontChoice::Serif,
            size: Some(32.),
            bold: true,
            italic: true,
            underline: true,
            strike: false,
            align: Some(TextAlign::Right),
        };
        let back = Board::from_json(&b.to_json()).unwrap();
        assert_eq!(back.node(a).unwrap().style, b.nodes[0].style);
        assert_eq!(back.node(a).unwrap().font_size(), 32.);
    }

    #[test]
    fn create_then_delete_is_same_content() {
        let mut b = Board::default();
        let before = b.clone();
        let id = b.add_node(Kind::Text, r(0., 0., 1., 1.), Y);
        b.delete_nodes(&[id]);
        assert_ne!(before, b, "le compteur d'ids a avancé");
        assert!(before.same_content(&b));
    }

    #[test]
    fn old_files_without_style_load_as_elbow() {
        let json = r#"{"version":1,"next_id":3,"nodes":[],"edges":[{"id":2,"from":{"Point":{"x":0.0,"y":0.0}},"to":{"Point":{"x":5.0,"y":5.0}},"color":[0,0,0,255]}]}"#;
        let b = Board::from_json(json).unwrap();
        assert_eq!(b.edges[0].style, EdgeStyle::Elbow);
    }

    #[test]
    fn spawn_next_places_a_linked_copy_without_overlap() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Sticky, r(0., 0., 100., 100.), Y);
        // La place naturelle à droite est déjà prise.
        b.add_node(Kind::Rect, r(200., 0., 100., 100.), Y);
        let (n, e) = b.spawn_next(a, Side::Right, 100., Y, Y).unwrap();
        let new = b.node(n).unwrap().clone();
        assert_eq!(new.kind, Kind::Sticky);
        assert_eq!(new.rect.size(), vec2(100., 100.));
        assert!(new.rect.min.x >= 200., "doit rester à droite");
        for o in b.nodes.iter().filter(|o| o.id != n) {
            assert!(!o.rect.intersects(new.rect), "chevauche {:?}", o.rect);
        }
        let edge = b.edges.iter().find(|x| x.id == e).unwrap();
        assert_eq!((edge.from, edge.to), (End::Node(a), End::Node(n)));

        let (up, _) = b.spawn_next(a, Side::Top, 100., Y, Y).unwrap();
        assert!(b.node(up).unwrap().rect.max.y <= -100. + 0.01);
    }

    #[test]
    fn plus_on_an_image_creates_a_linked_rectangle() {
        const BLUE: [u8; 4] = [150, 200, 255, 255];
        let mut b = Board::default();
        let key = b.add_asset(b"logo", "image/png");
        let img = b.add_image(key, r(0., 0., 120., 40.));
        let (n, e) = b.spawn_next(img, Side::Right, 100., Y, BLUE).unwrap();
        let new = b.node(n).unwrap();
        assert_eq!(new.kind, Kind::Rect);
        assert_eq!(new.color, BLUE);
        assert!(new.image.is_none());
        assert_eq!(new.rect.size(), Kind::Rect.default_size());
        assert_eq!(new.rect.min.x, 220., "à 100 du bord droit du logo");
        assert_eq!(new.rect.center().y, 20., "centré sur le logo");
        let edge = b.edge(e).unwrap();
        assert_eq!((edge.from, edge.to), (End::Node(img), End::Node(n)));
    }

    #[test]
    fn undo_redo() {
        let mut b = Board::default();
        let mut h = History::default();
        assert!(!h.undo(&mut b));
        h.push(b.clone());
        b.add_node(Kind::Rect, r(0., 0., 1., 1.), Y);
        h.push(b.clone());
        b.add_node(Kind::Rect, r(0., 0., 1., 1.), Y);
        assert!(h.undo(&mut b));
        assert_eq!(b.nodes.len(), 1);
        assert!(h.undo(&mut b));
        assert_eq!(b.nodes.len(), 0);
        assert!(h.redo(&mut b));
        assert_eq!(b.nodes.len(), 1);
        // Une nouvelle action efface le "rétablir".
        h.push(b.clone());
        b.nodes.clear();
        assert!(!h.can_redo());
    }

    #[test]
    fn camera_roundtrip_and_zoom_keeps_point_fixed() {
        let origin = p(10., 40.);
        let mut cam = Camera { offset: vec2(33., -12.), zoom: 1.7 };
        let w = p(123., -45.);
        let back = cam.to_world(origin, cam.to_screen(origin, w));
        assert!((back - w).length() < 1e-3);

        let screen = p(400., 300.);
        let before = cam.to_world(origin, screen);
        cam.zoom_at(origin, screen, 2.5);
        let after = cam.to_world(origin, screen);
        assert!((before - after).length() < 1e-3);

        cam.zoom_at(origin, screen, 1000.0);
        assert_eq!(cam.zoom, MAX_ZOOM);
    }

    #[test]
    fn tables_need_format_3_and_survive_a_round_trip() {
        let mut b = Board::default();
        b.add_node(Kind::Rect, r(0., 0., 10., 10.), Y);
        assert!(b.to_json().contains("\"version\": 1"));
        let mut t = crate::table::Table::new(2, 2, 100.0, 30.0);
        t.cells[1][1] = "=1+1".into();
        let id = b.add_table(Pos2::new(5.0, 5.0), t, Y);
        let json = b.to_json();
        assert!(json.contains("\"version\": 3"));
        let back = Board::from_json(&json).unwrap();
        let n = back.node(id).unwrap();
        assert_eq!(n.kind, Kind::Table);
        assert_eq!(n.rect.size(), vec2(200.0, 60.0));
        assert_eq!(n.table.as_ref().unwrap().cells[1][1], "=1+1");
    }


    #[test]
    fn layer_order() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 100., 100.), Y);
        let c = b.add_node(Kind::Rect, r(500., 0., 100., 100.), Y); // ne recouvre rien
        let d = b.add_node(Kind::Rect, r(50., 50., 100., 100.), Y); // recouvre a
        let order = |b: &Board| b.nodes.iter().map(|n| n.id).collect::<Vec<_>>();
        assert!(b.reorder(&[a], Order::Front));
        assert_eq!(order(&b), vec![c, d, a]);
        assert!(!b.reorder(&[a], Order::Front), "déjà devant");
        assert!(b.reorder(&[a], Order::Back));
        assert_eq!(order(&b), vec![a, c, d]);
        // Un cran : passe au-dessus du bloc qu'il chevauche (d), pas seulement de c.
        assert!(b.reorder(&[a], Order::Forward));
        assert_eq!(order(&b), vec![c, d, a]);
        assert!(b.reorder(&[a], Order::Backward));
        assert_eq!(order(&b), vec![c, a, d]);
        // Plusieurs blocs gardent leur ordre entre eux.
        b.reorder(&[d, c], Order::Back);
        assert_eq!(order(&b), vec![c, d, a]);
        // Le clic désigne le bloc du dessus.
        assert_eq!(b.node_at(Pos2::new(75., 75.)), Some(a));
    }

    #[test]
    fn opacity_saved_only_when_used() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, r(0., 0., 100., 100.), Y);
        assert!(!b.to_json().contains("opacity"));
        b.node_mut(a).unwrap().opacity.set(Part::Fill, 0.25);
        let json = b.to_json();
        assert!(json.contains("opacity"));
        let back = Board::from_json(&json).unwrap();
        assert_eq!(back.node(a).unwrap().opacity, Opacity { fill: 0.25, stroke: 1.0, text: 1.0 });
        // Valeur hors limites ramenée entre 0 et 1.
        b.node_mut(a).unwrap().opacity.set(Part::Text, 3.0);
        assert_eq!(b.node(a).unwrap().opacity.text, 1.0);
    }


    #[test]
    fn link_heads_and_dashes() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(100., 60.)), [0; 4]);
        let c = b.add_node(Kind::Rect, Rect::from_min_size(pos2(300., 0.), vec2(100., 60.)), [0; 4]);
        let e = b.add_edge(End::Node(a), End::Node(c), [0; 4], EdgeStyle::Elbow);
        // Par défaut : rien de nouveau dans le fichier (lisible par la 0.12).
        let json = serde_json::to_string(&b).unwrap();
        assert!(!json.contains("heads") && !json.contains("dashed"));
        let edge = b.edge_mut(e).unwrap();
        edge.heads = Heads::None;
        edge.dashed = true;
        let back: Board = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back.edges[0].heads, Heads::None);
        assert!(back.edges[0].dashed);
        let copy = b.duplicate(&[a, c], vec2(0., 100.));
        assert_eq!(copy.len(), 2);
        assert_eq!(b.edges.last().unwrap().heads, Heads::None);
        assert!(b.edges.last().unwrap().dashed);
        // Inverser échange aussi les ports de la fiche.
        let mut f = crate::fiche::Fiche::default();
        f.set("port_depart", "OUT 1");
        f.show("port_depart", true);
        b.edge_mut(e).unwrap().fiche = Some(f);
        assert!(b.reverse_edge(e));
        let edge = b.edge(e).unwrap();
        assert_eq!(edge.from, End::Node(c));
        let f = edge.fiche.as_ref().unwrap();
        assert_eq!((f.get("port_depart"), f.get("port_arrivee")), ("", "OUT 1"));
        assert!(f.shows("port_arrivee") && !f.shows("port_depart"));
    }

    #[test]
    fn ports_set_a_minimum_size_not_a_shape() {
        let mut b = Board::default();
        let id = b.add_node(Kind::Image, Rect::from_min_size(pos2(0., 0.), vec2(150., 100.)), [0; 4]);
        let mut n = b.node(id).unwrap().clone();
        n.fiche = Some(crate::fiche::Fiche::default());
        assert!(!n.has_ports() && n.min_size_for_ports() == Vec2::ZERO);
        n.fiche.as_mut().unwrap().set("entrees", "12");
        n.fiche.as_mut().unwrap().set("ports_reseau", "2");
        assert!(n.has_ports());
        assert_eq!(n.min_size_for_ports(), vec2(2.0 * PORT_PITCH + 8.0, 12.0 * PORT_PITCH + 8.0));
        // Changer de proportions : l'image passe dans un boîtier, dessinée comme avant.
        n.keep_image_shape();
        assert_eq!(n.aspect, Some(1.5));
        n.rect = Rect::from_min_size(pos2(0., 0.), vec2(400., 160.));
        let ir = n.image_rect();
        assert!((ir.width() / ir.height() - 1.5).abs() < 0.01 && ir.height() == 160.0, "élargie sans être déformée");
        // Une forme n'a pas de proportions à garder.
        let mut r = n.clone();
        r.kind = Kind::Rect;
        r.aspect = None;
        r.keep_image_shape();
        assert_eq!(r.aspect, None);
    }

    #[test]
    fn ports_follow_the_fiche() {
        let mut b = Board::default();
        let m = b.add_node(Kind::Image, Rect::from_min_size(pos2(0., 0.), vec2(260., 90.)), [0; 4]);
        let p = b.add_node(Kind::Rect, Rect::from_min_size(pos2(500., 0.), vec2(100., 60.)), [0; 4]);
        let mut f = crate::fiche::Fiche::default();
        f.set("sorties", "16");
        b.node_mut(m).unwrap().fiche = Some(f);
        assert!(b.node_mut(m).unwrap().fit_ports());
        let n = b.node(m).unwrap();
        assert_eq!(n.rect.width(), 260.0, "une image s'allonge, elle ne s'élargit pas");
        assert!(n.rect.height() >= 16.0 * PORT_PITCH);
        let ir = n.image_rect();
        assert!((ir.width() / ir.height() - 260.0 / 90.0).abs() < 0.01, "dessinée sans déformation");
        let e = b.add_edge(End::Node(m), End::Node(p), [0; 4], EdgeStyle::Elbow);
        b.auto_ports(e);
        assert_eq!(b.edge(e).unwrap().from, End::port(m, PortSide::Out, 0, 1));
        assert_eq!(b.edge(e).unwrap().to, End::Node(p), "pas de connecteurs : le côté reste automatique");
        assert_eq!(b.edge(e).unwrap().from.port_label().as_deref(), Some("OUT 1"));
        // Plus de sorties : le lien revient sur l'objet.
        b.node_mut(m).unwrap().fiche.as_mut().unwrap().set("sorties", "");
        b.sync_bus(e);
        assert_eq!(b.edge(e).unwrap().from, End::Node(m));
    }

    #[test]
    fn multicore_on_chosen_inputs() {
        assert_eq!(parse_port_list("1-4, 7, 9-13"), Ok(Some(vec![0, 1, 2, 3, 6, 8, 9, 10, 11, 12])));
        assert_eq!(parse_port_list("SDI OUT 1"), Ok(None), "texte libre");
        assert_eq!(parse_port_list(""), Ok(None));
        assert!(parse_port_list("3-1").is_err() && parse_port_list("0").is_err() && parse_port_list("2, 2").is_err());
        assert_eq!(compress_ports(&[0, 1, 2, 3, 6, 8, 9, 10, 11, 12]), "1-4, 7, 9-13");

        let mut b = Board::default();
        let patch = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(100., 300.)), [0; 4]);
        let con = b.add_node(Kind::Rect, Rect::from_min_size(pos2(500., 0.), vec2(100., 300.)), [0; 4]);
        for (id, k) in [(patch, "sorties"), (con, "entrees")] {
            let mut f = crate::fiche::Fiche::default();
            f.set(k, "16");
            b.node_mut(id).unwrap().fiche = Some(f);
            b.node_mut(id).unwrap().fit_ports();
        }
        let e = b.add_edge(End::Node(patch), End::Node(con), [0; 4], EdgeStyle::Elbow);
        let mut f = crate::fiche::Fiche::default();
        f.set("quantite", "10");
        b.edge_mut(e).unwrap().fiche = Some(f);
        b.auto_ports(e);
        assert_eq!(b.edge(e).unwrap().to.port_label().as_deref(), Some("IN 1-10"));
        // Trop ou pas assez de connecteurs, ou un n° qui n'existe pas : refusé.
        let to = b.edge(e).unwrap().to;
        assert!(b.check_port_list(to, true, "1-4", 10).is_err());
        assert!(b.check_port_list(to, true, "1-4, 7, 9-12, 17", 10).is_err());
        assert_eq!(b.check_port_list(End::Node(con), true, "1-4", 10), Ok(None), "pas sur des connecteurs : texte");
        b.edge_mut(e).unwrap().fiche.as_mut().unwrap().set("port_arrivee", "1-4, 7, 9-13");
        b.apply_port_lists(e).unwrap();
        b.sync_bus(e);
        let edge = b.edge(e).unwrap();
        assert_eq!(edge.ports_arrivee, vec![0, 1, 2, 3, 6, 8, 9, 10, 11, 12]);
        assert_eq!(edge.port_label_at(true).as_deref(), Some("IN 1-4, 7, 9-13"));
        assert!(matches!(edge.to, End::Port { index: 0, span: 13, .. }), "le lien arrive au milieu de 1 à 13");
        assert_eq!(edge.port_label_at(false).as_deref(), Some("OUT 1-10"), "le départ reste à la suite");
        // Les entrées 5, 6 et 8 restent libres ; la 7 est prise.
        let used = b.used_ports(None);
        assert!(!used.contains_key(&(con, PortSide::In, 4)) && used.contains_key(&(con, PortSide::In, 6)));
        // Lien coudé : peigne, un départ droit par fil, tronc écarté de l'objet.
        let comb = crate::ports::fan(&b, edge, true).unwrap();
        assert_eq!(comb.wires.len(), 10);
        let (ta, tb) = comb.trunk.unwrap();
        assert!((ta.x - tb.x).abs() < 0.01 && ta.x <= 500.0 - crate::ports::COMB_DEPTH + 0.5, "tronc vertical, à distance du bord");
        assert!(comb.wires.iter().all(|w| (w[0].y - w[1].y).abs() < 0.01), "départs horizontaux");
        assert!(comb.numbers.is_empty() && crate::ports::fan(&b, edge, false).is_none(), "sans numéros : départ en barre");
        // Le tracé ne revient pas en arrière : il s'arrête au tronc.
        let path = vec![pos2(100., 150.), pos2(480., 150.), pos2(480., comb.anchor.y), comb.anchor];
        let cut = crate::ports::trim_to_fan(&path, None, Some(&comb));
        assert!(cut.windows(2).all(|w| w[1].x >= w[0].x - 0.01), "toujours vers la droite : {cut:?}");
        // Fils numérotés : peigne aux deux bouts, 1 à 10.
        b.edge_mut(e).unwrap().numeroter = true;
        let edge = b.edge(e).unwrap();
        let from = crate::ports::fan(&b, edge, false).unwrap();
        let to = crate::ports::fan(&b, edge, true).unwrap();
        assert_eq!(from.numbers.iter().map(|n| n.1).collect::<Vec<_>>(), (1..=10).collect::<Vec<_>>());
        assert_eq!(to.numbers.len(), 10);
        assert!((to.numbers[4].0.y - to.wires[4][1].y).abs() < 0.01, "le fil 5 va à l'IN 7");
        // Lien droit : éventail qui s'ouvre loin, départs droits.
        b.edge_mut(e).unwrap().style = EdgeStyle::Straight;
        let f = crate::ports::fan(&b, b.edge(e).unwrap(), true).unwrap();
        assert!(f.trunk.is_none() && 500.0 - f.junction.x >= 30.0 && f.wires.iter().all(|w| w.len() == 3));
        b.edge_mut(e).unwrap().style = EdgeStyle::Elbow;
        b.edge_mut(e).unwrap().numeroter = false;
        assert!(b.to_json().contains("\"version\": 5"), "format 5 : une 0.17 le refuse");
        // Un câble de moins : retour « à la suite ».
        b.edge_mut(e).unwrap().fiche.as_mut().unwrap().set("quantite", "9");
        b.sync_bus(e);
        assert!(b.edge(e).unwrap().ports_arrivee.is_empty());
        assert!(!b.to_json().contains("\"version\": 5"));
    }

    #[test]
    fn label_position_survives_and_reverses() {
        let mut b = Board::default();
        let a = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(100., 60.)), [0; 4]);
        let c = b.add_node(Kind::Rect, Rect::from_min_size(pos2(400., 0.), vec2(100., 60.)), [0; 4]);
        let e = b.add_edge(End::Node(a), End::Node(c), [0; 4], EdgeStyle::Elbow);
        assert_eq!(b.edge(e).unwrap().label_at(), 0.5);
        let json = b.to_json();
        assert!(!json.contains("label_t") && !json.contains("numeroter"), "rien d'écrit par défaut");
        b.edge_mut(e).unwrap().label_t = Some(0.2);
        b.edge_mut(e).unwrap().numeroter = true;
        let back = Board::from_json(&b.to_json()).unwrap();
        assert_eq!(back.edge(e).unwrap().label_t, Some(0.2));
        assert!(back.edge(e).unwrap().numeroter);
        assert!(!b.to_json().contains("\"version\": 5"), "pas de nouveau format : une 0.18.0 l'ouvre");
        b.reverse_edge(e);
        assert!((b.edge(e).unwrap().label_at() - 0.8).abs() < 1e-4, "l'étiquette reste au même endroit");
    }

    #[test]
    fn replace_look_keeps_links_and_fiche() {
        let mut b = Board::default();
        let con = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(200., 300.)), [9; 4]);
        b.node_mut(con).unwrap().text = "Console son".into();
        let patch = b.add_node(Kind::Rect, Rect::from_min_size(pos2(-400., 0.), vec2(100., 60.)), [0; 4]);
        let mut f = crate::fiche::Fiche::default();
        f.set("entrees", "12");
        f.set("prix", "24000");
        b.node_mut(con).unwrap().fiche = Some(f);
        let e = b.add_edge(End::Node(patch), End::Node(con), [0; 4], EdgeStyle::Elbow);
        b.auto_ports(e);
        let to = b.edge(e).unwrap().to;
        assert_eq!(to.port_label().as_deref(), Some("IN 1"));
        let center = b.node(con).unwrap().rect.center();
        // Forme → image (plus large que haute).
        assert!(b.replace_with_image(con, "img".into(), vec2(400., 100.)));
        let n = b.node(con).unwrap();
        assert_eq!(n.kind, Kind::Image);
        assert_eq!(n.rect.center(), center, "à la même place");
        assert_eq!(b.edge(e).unwrap().to, to, "le lien reste sur son entrée");
        let fi = n.fiche.as_ref().unwrap();
        assert_eq!((fi.get("nom"), fi.get("prix")), ("Console son", "24000"), "le texte devient le nom ; la fiche reste");
        assert!(n.rect.height() >= 12.0 * PORT_PITCH, "les 12 entrées y tiennent");
        let ir = n.image_rect();
        assert!((ir.width() / ir.height() - 4.0).abs() < 0.01, "sans déformation");
        // Image → rectangle.
        assert!(b.replace_with_shape(con, [1; 4]));
        let n = b.node(con).unwrap();
        assert_eq!((n.kind, n.image.as_deref(), n.text.as_str()), (Kind::Rect, None, "Console son"));
        assert!(!n.fiche.as_ref().unwrap().shows("nom"), "le nom n'est pas répété sous la forme");
        assert_eq!(b.edge(e).unwrap().to, to);
    }

    #[test]
    fn network_ports_on_top() {
        let mut b = Board::default();
        let fiche_with_cards = |n: usize| {
            let mut f = crate::fiche::Fiche::default();
            for i in 0..n {
                let mut c = crate::fiche::Carte::default();
                c.set("ip", &format!("10.0.0.{}", i + 1));
                f.cartes.push(c);
            }
            f
        };
        let con = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(100., 60.)), [0; 4]);
        let sw = b.add_node(Kind::Rect, Rect::from_min_size(pos2(400., 0.), vec2(100., 40.)), [0; 4]);
        let mix = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 300.), vec2(100., 60.)), [0; 4]);
        let mut f = fiche_with_cards(2);
        f.set("sorties", "4");
        b.node_mut(con).unwrap().fiche = Some(f);
        let mut f = fiche_with_cards(1);
        f.set("ports_reseau", "24");
        b.node_mut(sw).unwrap().fiche = Some(f);
        let mut f = crate::fiche::Fiche::default();
        f.set("entrees", "4");
        b.node_mut(mix).unwrap().fiche = Some(f);
        assert_eq!(b.node(con).unwrap().port_counts(), Ports { ins: 0, outs: 4, net: 2 });
        // 24 prises en haut : le switch s'élargit (et garde sa hauteur).
        assert!(b.node_mut(sw).unwrap().fit_ports());
        let r = b.node(sw).unwrap().rect;
        assert!(r.width() >= 24.0 * PORT_PITCH && r.height() == 40.0);
        // En haut, de gauche à droite.
        let p0 = port_point(r, PortSide::Net, 0, 24);
        let p1 = port_point(r, PortSide::Net, 1, 24);
        assert!(p0.y == r.min.y && p1.x > p0.x);
        // Console vers switch : réseau à réseau, sur les premières prises libres.
        let e = b.add_edge(End::Node(con), End::Node(sw), [0; 4], EdgeStyle::Elbow);
        b.auto_ports(e);
        assert_eq!(b.edge(e).unwrap().from, End::port(con, PortSide::Net, 0, 1));
        assert_eq!(b.edge(e).unwrap().to, End::port(sw, PortSide::Net, 0, 1));
        assert!(b.is_network_link(e));
        assert_eq!(b.edge(e).unwrap().to.port_label().as_deref(), Some("NET 1"));
        let e2 = b.add_edge(End::Node(con), End::Node(sw), [0; 4], EdgeStyle::Elbow);
        b.auto_ports(e2);
        assert_eq!(b.edge(e2).unwrap().from, End::port(con, PortSide::Net, 1, 1), "2e carte");
        assert_eq!(b.edge(e2).unwrap().to, End::port(sw, PortSide::Net, 1, 1));
        // Console vers mélangeur (pas de réseau) : sortie vers entrée, comme avant.
        let e3 = b.add_edge(End::Node(con), End::Node(mix), [0; 4], EdgeStyle::Elbow);
        b.auto_ports(e3);
        assert_eq!(b.edge(e3).unwrap().from, End::port(con, PortSide::Out, 0, 1));
        assert!(!b.is_network_link(e3));
        // Une caméra qui n'a qu'une IP, vers le mélangeur : son bout reste libre.
        let cam = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 600.), vec2(100., 60.)), [0; 4]);
        b.node_mut(cam).unwrap().fiche = Some(fiche_with_cards(1));
        let e4 = b.add_edge(End::Node(cam), End::Node(mix), [0; 4], EdgeStyle::Elbow);
        b.auto_ports(e4);
        assert_eq!(b.edge(e4).unwrap().from, End::Node(cam));
        // Format 4 dès qu'il y a une carte réseau : une 0.14 refuse le fichier
        // au lieu de perdre les adresses en l'enregistrant.
        assert!(b.to_json().contains("\"version\": 4"));
        let mut plain = Board::default();
        plain.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(10., 10.)), [0; 4]);
        assert!(plain.to_json().contains("\"version\": 1"), "sans réseau : toujours lisible partout");
        // Un fichier d'avant la 0.15 (sans « net ») se lit toujours.
        let old: End = serde_json::from_str(r#"{"Port":{"id":3,"out":true,"index":2,"span":1}}"#).unwrap();
        assert_eq!(old, End::port(3, PortSide::Out, 2, 1));
        assert!(!serde_json::to_string(&old).unwrap().contains("net"), "rien de plus écrit pour les entrées/sorties");
    }
}
