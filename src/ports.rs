//! Connecteurs numérotés des objets et marque des liens de plusieurs
//! câbles : géométrie commune à l'écran et au PDF.

use crate::board::{Board, End, Node, PortSide, UsedPorts, port_point};
use egui::{Pos2, Vec2, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Free,
    Used,
    /// Utilisé par plusieurs liens.
    Clash,
}

pub struct Pin {
    pub at: Pos2,
    pub side: PortSide,
    /// Numéro affiché (à partir de 1).
    pub number: u16,
    pub state: State,
    /// Où écrire le numéro (à l'intérieur de l'objet), et sa taille.
    pub label_at: Pos2,
    pub label_size: f32,
}

impl Pin {
    /// Comment caler le numéro sur `label_at` : 0 = son bord gauche,
    /// 0.5 = son milieu, 1 = son bord droit (et en haut pour le réseau).
    pub fn label_anchor(&self) -> f32 {
        match self.side {
            PortSide::In => 0.0,
            PortSide::Out => 1.0,
            PortSide::Net => 0.5,
        }
    }
}

/// Rayon d'un connecteur (unités du tableau).
pub const PIN_R: f32 = 2.6;

/// Les connecteurs d'un objet. `used` : voir `Board::used_ports`.
pub fn pins(n: &Node, used: &UsedPorts) -> Vec<Pin> {
    // Les lignes d'un nœud de passage ne se dessinent pas une à une.
    if n.kind.is_passage() {
        return Vec::new();
    }
    let p = n.port_counts();
    let mut v = Vec::with_capacity(p.total() as usize);
    for side in [PortSide::In, PortSide::Out, PortSide::Net] {
        let count = p.count(side);
        let length = if side == PortSide::Net { n.rect.width() } else { n.rect.height() };
        let pitch = length / count.max(1) as f32;
        let size = (pitch * 0.72).min(9.0);
        for i in 0..count {
            let at = port_point(n.rect, side, i, count);
            let state = match used.get(&(n.id, side, i)).map(Vec::len).unwrap_or(0) {
                0 => State::Free,
                1 => State::Used,
                _ => State::Clash,
            };
            let label_at = match side {
                PortSide::In => pos2(at.x + PIN_R + 2.0, at.y),
                PortSide::Out => pos2(at.x - (PIN_R + 2.0), at.y),
                PortSide::Net => pos2(at.x, at.y + PIN_R + 2.0 + size / 2.0),
            };
            v.push(Pin { at, side, number: i + 1, state, label_at, label_size: size });
        }
    }
    v
}

/// Marque d'un lien de plusieurs câbles : trait oblique en travers du
/// tracé, au quart de sa longueur, et place du nombre.
pub struct BusMark {
    pub a: Pos2,
    pub b: Pos2,
    pub text_at: Pos2,
}

pub fn bus_mark(path: &[Pos2]) -> Option<BusMark> {
    if path.len() < 2 {
        return None;
    }
    let total: f32 = path.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if total < 30.0 {
        return None;
    }
    // Sur le premier long segment après le départ, à 30 unités de son début.
    for w in path.windows(2) {
        let d = w[1] - w[0];
        let l = d.length();
        if l >= 34.0 {
            let dir = d / l;
            let c = w[0] + dir * 30.0_f32.min(l / 2.0);
            let normal = vec2(-dir.y, dir.x);
            let slash: Vec2 = (normal + dir * 0.6).normalized() * 7.0;
            return Some(BusMark { a: c - slash, b: c + slash, text_at: c + normal * 12.0 + dir * 5.0 });
        }
    }
    None
}

/// Barre qui regroupe, au bord de l'objet, les connecteurs d'un lien de
/// plusieurs câbles (un peu à l'extérieur).
pub fn bracket(b: &Board, end: End) -> Option<(Pos2, Pos2)> {
    let End::Port { id, out, net, index, span } = end else { return None };
    if span < 2 {
        return None;
    }
    let n = b.node(id).filter(|n| !n.kind.is_passage())?;
    let side = PortSide::of(out, net);
    let count = n.port_counts().count(side);
    let first = port_point(n.rect, side, index, count);
    let last = port_point(n.rect, side, index + span - 1, count);
    let gap = PIN_R + 2.5;
    Some(match side {
        PortSide::Out => (first + vec2(gap, -PIN_R), last + vec2(gap, PIN_R)),
        PortSide::In => (first + vec2(-gap, -PIN_R), last + vec2(-gap, PIN_R)),
        PortSide::Net => (first + vec2(-PIN_R, -gap), last + vec2(PIN_R, -gap)),
    })
}

/// Lien de plusieurs câbles ouvert sur ses connecteurs : en **peigne**
/// (lien coudé : un tronc parallèle au bord, un départ droit par fil) ou en
/// **éventail** (lien droit : les fils partent d'un point éloigné). Sert
/// quand les connecteurs ne se suivent pas, ou quand les fils sont numérotés.
pub struct Fan {
    /// Où arrive le trait du lien.
    pub junction: Pos2,
    /// Tronc du peigne (absent pour l'éventail).
    pub trunk: Option<(Pos2, Pos2)>,
    /// Un tracé par fil, du tronc (ou de la jonction) au connecteur.
    pub wires: Vec<Vec<Pos2>>,
    /// Numéro de chaque fil (1, 2…) et le centre où l'écrire, si numérotés.
    pub numbers: Vec<(Pos2, u16)>,
    /// Vers l'extérieur de l'objet.
    pub dir: Vec2,
    /// Bout du lien sur l'objet (milieu des connecteurs).
    pub anchor: Pos2,
}

/// Distance du tronc d'un peigne au bord de l'objet.
pub const COMB_DEPTH: f32 = 44.0;
/// Taille des numéros de fils.
pub const WIRE_NUMBER_SIZE: f32 = 8.0;

pub fn fan(b: &Board, e: &crate::board::Edge, to: bool) -> Option<Fan> {
    let list = e.port_list(to);
    let numbered = e.numbered();
    if list.is_empty() && !numbered {
        return None;
    }
    let End::Port { id, out, net, index, span } = (if to { e.to } else { e.from }) else { return None };
    if list.is_empty() && span < 2 {
        return None;
    }
    let n = b.node(id).filter(|n| !n.kind.is_passage())?;
    let side = PortSide::of(out, net);
    let count = n.port_counts().count(side);
    let anchor = crate::board::port_anchor(n.rect, side, index, span, count);
    let dir = match side {
        PortSide::Out => vec2(1.0, 0.0),
        PortSide::In => vec2(-1.0, 0.0),
        PortSide::Net => vec2(0.0, -1.0),
    };
    let ports = e.ports_at(to);
    let pins: Vec<Pos2> = ports.iter().map(|k| port_point(n.rect, side, *k, count) + dir * PIN_R).collect();
    let (first, last) = (*pins.first()?, *pins.last()?);
    let mut numbers = Vec::new();
    let mut wires = Vec::new();
    if e.style == crate::board::EdgeStyle::Straight {
        // Éventail : plus il couvre de connecteurs, plus il s'ouvre loin.
        let depth = ((last - first).length() * 0.45).clamp(30.0, 140.0);
        let junction = anchor + dir * depth;
        let lead = 18.0;
        for (i, p) in pins.iter().enumerate() {
            wires.push(vec![junction, *p + dir * lead, *p]);
            if numbered {
                numbers.push((*p + dir * (lead / 2.0), b.wire_number(e, i)));
            }
        }
        return Some(Fan { junction, trunk: None, wires, numbers, dir, anchor });
    }
    // Peigne : tronc parallèle au bord, un départ droit par fil.
    let junction = anchor + dir * COMB_DEPTH;
    let foot = |p: Pos2| p + dir * (junction - p).dot(dir);
    for (i, p) in pins.iter().enumerate() {
        let f = foot(*p);
        wires.push(vec![f, *p]);
        if numbered {
            numbers.push((pos2((f.x + p.x) / 2.0, (f.y + p.y) / 2.0), b.wire_number(e, i)));
        }
    }
    Some(Fan { junction, trunk: Some((foot(first), foot(last))), wires, numbers, dir, anchor })
}

/// Le trait d'un lien en peigne ou en éventail s'arrête à sa jonction. Un
/// tracé coudé dont le dernier coude est plus près de l'objet que le tronc
/// est repoussé jusqu'au tronc (sinon il reviendrait en arrière).
pub fn trim_to_fan(path: &[Pos2], fan_from: Option<&Fan>, fan_to: Option<&Fan>) -> Vec<Pos2> {
    fn end(p: &mut [Pos2], f: &Fan) {
        let n = p.len();
        p[n - 1] = f.junction;
        let depth = (f.junction - f.anchor).dot(f.dir);
        if n >= 3 {
            let k = n - 2;
            let short = depth - (p[k] - f.anchor).dot(f.dir);
            if short > 0.5 {
                let shift = f.dir * short;
                // Le segment d'avant est perpendiculaire au bord : on le décale entier.
                if (p[k] - p[k - 1]).dot(f.dir).abs() < 0.5 {
                    p[k - 1] += shift;
                }
                p[k] += shift;
            }
        }
    }
    let mut p = path.to_vec();
    if p.len() >= 2 {
        if let Some(f) = fan_to {
            end(&mut p, f);
        }
        if let Some(f) = fan_from {
            p.reverse();
            end(&mut p, f);
            p.reverse();
        }
    }
    p
}

/// Marque du nombre de câbles d'un lien. Une branche qui part d'un point
/// d'éclatement (ou d'un renvoi) l'a près de son arrivée : les branches
/// partagent souvent le début de leur tracé, leurs marques s'y chevaucheraient.
pub fn edge_bus_mark(b: &Board, e: &crate::board::Edge, path: &[Pos2]) -> Option<BusMark> {
    if b.passage_at(e, false).is_some() {
        let rev: Vec<Pos2> = path.iter().rev().copied().collect();
        bus_mark(&rev)
    } else {
        bus_mark(path)
    }
}

/// Le tracé tel qu'il est dessiné (arrêté aux peignes et aux éventails) :
/// c'est sur lui que se placent l'étiquette et sa poignée.
pub fn visible_path(b: &Board, e: &crate::board::Edge, path: &[Pos2]) -> Vec<Pos2> {
    let (f, t) = (fan(b, e, false), fan(b, e, true));
    trim_to_fan(path, f.as_ref(), t.as_ref())
}
