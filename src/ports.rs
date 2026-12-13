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
    // Sur le premier long segment après le départ, à 22 unités de son début.
    for w in path.windows(2) {
        let d = w[1] - w[0];
        let l = d.length();
        if l >= 34.0 {
            let dir = d / l;
            let c = w[0] + dir * 22.0_f32.min(l / 2.0);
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
    let n = b.node(id)?;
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
