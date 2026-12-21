//! Fiches des objets et des flèches : nom, modèle, réseau, câblage…
//! et ce qu'on en tire : nom affiché, contrôles, liste du matériel (BOM),
//! tableau des connexions, plan d'adressage IP, fichiers CSV.
//!
//! Aucune dépendance à l'interface : tout est testé en bas du fichier.

use crate::board::{Board, Edge, End, Id, Kind, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Ce que contient un champ : sert aux contrôles de saisie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Text,
    Ip,
    Mask,
    IpList,
    Mac,
    Price,
    Notes,
    /// Nombre entier (connecteurs, câbles) : dessiné, pas écrit.
    Count,
    /// Ports TCP/UDP : « 53000/udp, 80/tcp ».
    PortList,
    /// Famille de câbles, parmi celles des réglages du schéma.
    Famille,
}

pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    /// Préfixe sur le schéma (vide : la valeur seule).
    pub short: &'static str,
    pub hint: &'static str,
    pub sort: Sort,
}

const fn field(key: &'static str, label: &'static str, short: &'static str, hint: &'static str, sort: Sort) -> Field {
    Field { key, label, short, hint, sort }
}

/// Champs d'un objet, dans l'ordre de la fenêtre et de l'affichage.
pub const NODE_FIELDS: &[Field] = &[
    field("nom", "Nom", "", "vide : modèle + numéro", Sort::Text),
    field("fabricant", "Fabricant", "", "ex. Panasonic", Sort::Text),
    field("modele", "Modèle", "", "ex. AW-UE150", Sort::Text),
    field("emplacement", "Emplacement", "", "ex. régie, plateau cour", Sort::Text),
    field("entrees", "Entrées", "", "nombre de connecteurs à gauche", Sort::Count),
    field("sorties", "Sorties", "", "nombre de connecteurs à droite", Sort::Count),
    field("ports_reseau", "Prises réseau", "", "connecteurs en haut ; vide : une par carte", Sort::Count),
    field("serie", "N° de série", "S/N ", "", Sort::Text),
    field("code_barre", "Code-barre", "CB ", "étiquette d'inventaire", Sort::Text),
    field("ref_gdm", "Réf. GDM", "GDM ", "identifiant dans la base GDM", Sort::Text),
    field("prix", "Prix (CHF)", "", "prix unitaire HT", Sort::Price),
    field("notes", "Notes", "", "", Sort::Notes),
];

/// Champs d'une carte réseau (un appareil peut en avoir plusieurs).
pub const CARD_FIELDS: &[Field] = &[
    field("nom", "Nom", "", "ex. Dante primaire, Contrôle", Sort::Text),
    field("reseau", "Réseau", "", "ex. Dante A, Lumière", Sort::Text),
    field("ip", "Adresse IP", "IP ", "ex. 192.168.10.21", Sort::Ip),
    field("masque", "Masque", "Masque ", "255.255.255.0 ou /24", Sort::Mask),
    field("passerelle", "Passerelle", "GW ", "ex. 192.168.10.1", Sort::Ip),
    field("dns", "DNS", "DNS ", "une ou plusieurs adresses", Sort::IpList),
    field("vlan", "VLAN", "VLAN ", "ex. 10", Sort::Text),
    field("mac", "Adresse MAC", "MAC ", "ex. 00:1A:2B:3C:4D:5E", Sort::Mac),
    field("ports", "Ports", "Ports ", "ex. 53000/udp, 80/tcp (OSC, web…)", Sort::PortList),
];

/// Clés réseau rangées dans la fiche elle-même avant la 0.15 : elles
/// vont dans la première carte.
const LEGACY_NET: &[&str] = &["ip", "masque", "passerelle", "dns", "vlan", "mac"];

/// Champs d'une flèche (l'étiquette, elle, reste le texte de la flèche).
pub const EDGE_FIELDS: &[Field] = &[
    field("famille", "Famille", "", "vidéo, son, réseau… : donne la couleur", Sort::Famille),
    field("quantite", "Nombre de câbles", "", "1 ; ex. 10 pour un multipaire", Sort::Count),
    field("port_depart", "Port de départ", "", "ex. SDI OUT 1", Sort::Text),
    field("port_arrivee", "Port d'arrivée", "", "ex. IN 3", Sort::Text),
    field("cable", "Câble", "", "ex. SDI 12G, Cat6A", Sort::Text),
    field("longueur", "Longueur", "", "ex. 45 m", Sort::Text),
    field("repere", "Repère", "", "ex. V-012", Sort::Text),
    field("notes", "Notes", "", "", Sort::Notes),
];

fn zero(n: &u32) -> bool {
    *n == 0
}

/// Une carte réseau : ses champs (`CARD_FIELDS`) et ceux affichés sur le
/// schéma.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Carte {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub champs: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub afficher: BTreeSet<String>,
}

impl Carte {
    pub fn get(&self, key: &str) -> &str {
        self.champs.get(key).map(|s| s.trim()).unwrap_or("")
    }

    pub fn set(&mut self, key: &str, value: &str) {
        if value.trim().is_empty() {
            self.champs.remove(key);
        } else {
            self.champs.insert(key.to_string(), value.trim().to_string());
        }
    }

    pub fn shows(&self, key: &str) -> bool {
        self.afficher.contains(key)
    }

    pub fn show(&mut self, key: &str, on: bool) {
        if on {
            self.afficher.insert(key.to_string());
        } else {
            self.afficher.remove(key);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.champs.values().all(|v| v.trim().is_empty())
    }

    /// A-t-elle une donnée réseau (pas seulement un nom) ?
    pub fn has_network_data(&self) -> bool {
        CARD_FIELDS.iter().filter(|d| d.key != "nom").any(|d| !self.get(d.key).is_empty())
    }

    /// Nom pour les tableaux : le sien, sinon « Carte N » (N à partir de 1).
    pub fn label(&self, index: usize) -> String {
        let n = self.get("nom");
        if n.is_empty() { format!("Carte {}", index + 1) } else { n.to_string() }
    }

    /// Clé du réseau pour les doublons : le nom du réseau, sans la casse.
    fn net_key(&self) -> String {
        self.get("reseau").to_lowercase()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "FicheDisk")]
pub struct Fiche {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub champs: BTreeMap<String, String>,
    /// Champs affichés sur le schéma.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub afficher: BTreeSet<String>,
    /// Numéro donné à la pose (nom par défaut « Modèle N »), figé ensuite.
    #[serde(default, skip_serializing_if = "zero")]
    pub numero: u32,
    /// Pas compté dans la liste du matériel (instrument d'un musicien…).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hors_liste: bool,
    /// Cartes réseau, dans l'ordre des ports réseau.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cartes: Vec<Carte>,
}

/// Fiche telle qu'enregistrée : avant la 0.15, l'adresse IP et le reste
/// étaient dans les champs de l'appareil ; ils passent dans la 1re carte.
#[derive(Deserialize)]
struct FicheDisk {
    #[serde(default)]
    champs: BTreeMap<String, String>,
    #[serde(default)]
    afficher: BTreeSet<String>,
    #[serde(default)]
    numero: u32,
    #[serde(default)]
    hors_liste: bool,
    #[serde(default)]
    cartes: Vec<Carte>,
}

impl From<FicheDisk> for Fiche {
    fn from(d: FicheDisk) -> Fiche {
        let FicheDisk { mut champs, mut afficher, numero, hors_liste, mut cartes } = d;
        let mut old = Carte::default();
        for k in LEGACY_NET {
            if let Some(v) = champs.remove(*k) {
                old.set(k, &v);
            }
            if afficher.remove(*k) {
                old.show(k, true);
            }
        }
        if !old.is_empty() {
            cartes.insert(0, old);
        }
        Fiche { champs, afficher, numero, hors_liste, cartes }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Catégories de la bibliothèque dont les objets ne comptent pas, par
/// défaut, dans la liste du matériel.
pub const NOT_EQUIPMENT: &[&str] = &["Instruments"];

impl Fiche {
    pub fn get(&self, key: &str) -> &str {
        self.champs.get(key).map(|s| s.trim()).unwrap_or("")
    }

    pub fn set(&mut self, key: &str, value: &str) {
        if value.trim().is_empty() {
            self.champs.remove(key);
        } else {
            self.champs.insert(key.to_string(), value.trim().to_string());
        }
    }

    pub fn shows(&self, key: &str) -> bool {
        self.afficher.contains(key)
    }

    pub fn show(&mut self, key: &str, on: bool) {
        if on {
            self.afficher.insert(key.to_string());
        } else {
            self.afficher.remove(key);
        }
    }

    /// Garde les cartes remplies (une carte vide n'a pas de raison d'être).
    pub fn drop_empty_cards(&mut self) {
        self.cartes.retain(|c| !c.is_empty());
    }

    /// Base de la numérotation : le modèle, sinon « Objet ».
    pub fn base(&self) -> String {
        let m = self.get("modele");
        if m.is_empty() { "Objet".to_string() } else { m.to_string() }
    }

    /// Nom de l'objet : le nom saisi, sinon « Modèle N ».
    pub fn name(&self) -> String {
        let n = self.get("nom");
        if !n.is_empty() {
            n.to_string()
        } else if self.numero > 0 {
            format!("{} {}", self.base(), self.numero)
        } else {
            self.base()
        }
    }
}

/// Prochain numéro libre pour la base `base` (« Caméra PTZ » → 3 s'il y a
/// déjà 1 et 2), en ignorant le bloc `except`.
pub fn next_number(b: &Board, base: &str, except: Option<Id>) -> u32 {
    let key = base.to_lowercase();
    b.nodes
        .iter()
        .filter(|n| Some(n.id) != except)
        .filter_map(|n| n.fiche.as_ref())
        .filter(|f| f.base().to_lowercase() == key)
        .map(|f| f.numero)
        .max()
        .unwrap_or(0)
        + 1
}

/// Fiche neuve d'un objet posé depuis la bibliothèque : modèle pré-rempli
/// avec le nom du symbole, numéro suivant, nom affiché.
/// `model` : la fiche type rangée dans l'image du symbole, s'il en a une
/// (fabricant, modèle, connecteurs, cartes réseau).
pub fn for_library_object(b: &Board, object_name: &str, category: &str, model: Option<&Fiche>) -> Fiche {
    let mut f = model.and_then(crate::fiche_type::model_of).unwrap_or_default();
    let shows = !f.afficher.is_empty();
    if f.get("modele").is_empty() {
        f.set("modele", object_name);
    }
    // « Instruments », ou l'un de ses sous-dossiers (« Instruments/Cordes »).
    f.hors_liste |= category.split('/').any(|part| NOT_EQUIPMENT.iter().any(|c| c.eq_ignore_ascii_case(part)));
    f.numero = next_number(b, &f.base(), None);
    // Une fiche type garde ce qu'on affichait ; sinon le nom, comme toujours.
    if !shows {
        f.show("nom", true);
    }
    f
}

/// Copies (coller, dupliquer) : une fiche dont le numéro est déjà pris
/// reçoit le suivant. (Couper-coller garde donc son numéro.)
pub fn renumber(b: &mut Board, ids: &[Id]) {
    for id in ids {
        let Some((base, num)) = b.node(*id).and_then(|n| n.fiche.as_ref()).map(|f| (f.base(), f.numero)) else { continue };
        let key = base.to_lowercase();
        let taken = num > 0
            && b.nodes.iter().any(|n| n.id != *id && n.fiche.as_ref().is_some_and(|f| f.numero == num && f.base().to_lowercase() == key));
        if !taken {
            continue;
        }
        let num = next_number(b, &base, Some(*id));
        if let Some(f) = b.node_mut(*id).and_then(|n| n.fiche.as_mut()) {
            f.numero = num;
        }
    }
}

/// Nom d'un bloc dans les tableaux : sa fiche, sinon la 1re ligne de son texte.
pub fn node_name(n: &Node) -> String {
    match n.kind {
        Kind::Eclatement => return "point d'éclatement".into(),
        Kind::Renvoi => return format!("renvoi « {} »", n.text.trim()),
        _ => {}
    }
    // Fiche sans nom ni modèle (un rectangle « Switch ») : son texte d'abord.
    if let Some(f) = &n.fiche
        && (!f.get("nom").is_empty() || !f.get("modele").is_empty() || n.text.trim().is_empty())
    {
        return f.name();
    }
    let first = n.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    let first = first.trim_start_matches(['•', '◦', '▪', '-']).trim();
    if !first.is_empty() {
        return first.to_string();
    }
    let kind = match n.kind {
        Kind::Image => "Image",
        Kind::Table => "Tableau",
        Kind::Text => "Texte",
        _ => "Bloc",
    };
    format!("{kind} n° {}", n.id)
}

/// Morceau d'une ligne affichée sous un objet : son texte et le champ
/// dont il vient (clé de la fiche, ou « carte.<clé> »), qui donne sa
/// taille et sa graisse (voir `Reglages`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    pub text: String,
    pub key: String,
}

/// Une ligne sous un objet : un ou plusieurs morceaux côte à côte.
pub type Line = Vec<Part>;

fn part(text: String, key: &str) -> Part {
    Part { text, key: key.to_string() }
}

/// Texte d'une ligne, sans les styles.
#[cfg(test)]
pub fn line_text(l: &Line) -> String {
    l.iter().map(|p| p.text.as_str()).collect()
}

/// Lignes affichées sous un objet sur le schéma.
/// Réseau : une seule carte sans nom garde une ligne par champ ; sinon une
/// ligne par carte, « Dante A : IP 10.0.0.5 · VLAN 10 ».
pub fn node_lines(n: &Node) -> Vec<Line> {
    let Some(f) = &n.fiche else { return Vec::new() };
    let mut out: Vec<Line> = Vec::new();
    let push_fields = |out: &mut Vec<Line>, fields: &[Field]| {
        for d in fields {
            if !f.shows(d.key) {
                continue;
            }
            let v = if d.key == "nom" { f.name() } else { f.get(d.key).replace('\n', " ") };
            if !v.is_empty() {
                out.push(vec![part(format!("{}{}", d.short, v), d.key)]);
            }
        }
    };
    // Champs de l'appareil jusqu'aux prises, puis les cartes, puis le reste.
    let split = NODE_FIELDS.iter().position(|d| d.key == "ports_reseau").map(|i| i + 1).unwrap_or(NODE_FIELDS.len());
    push_fields(&mut out, &NODE_FIELDS[..split]);
    let shown = |c: &Carte| -> Vec<Part> {
        CARD_FIELDS
            .iter()
            .filter(|d| d.key != "nom" && c.shows(d.key) && !c.get(d.key).is_empty())
            .map(|d| part(format!("{}{}", d.short, if d.key == "masque" { mask_text(c.get(d.key)) } else { c.get(d.key).to_string() }), &format!("carte.{}", d.key)))
            .collect()
    };
    let named = f.cartes.len() > 1 || f.cartes.iter().any(|c| !c.get("nom").is_empty());
    for (i, c) in f.cartes.iter().enumerate() {
        let mut parts = shown(c);
        if parts.is_empty() {
            continue;
        }
        if named {
            // « · » entre deux champs, au style du champ qui précède.
            let last = parts.len() - 1;
            for p in &mut parts[..last] {
                p.text.push_str(" · ");
            }
            let mut line = vec![part(format!("{} : ", c.label(i)), "carte.nom")];
            line.extend(parts);
            out.push(line);
        } else {
            out.extend(parts.into_iter().map(|p| vec![p]));
        }
    }
    push_fields(&mut out, &NODE_FIELDS[split..]);
    out
}

/// Hauteur d'une ligne : celle de son plus grand morceau.
pub fn line_height(l: &Line, r: &crate::reglages::Reglages) -> f32 {
    l.iter().map(|p| r.font(&p.key).0).fold(0.0, f32::max) * 1.25
}

/// Hauteur des lignes affichées sous un objet (0 s'il n'y en a pas).
pub fn lines_height(n: &Node, r: &crate::reglages::Reglages) -> f32 {
    let lines = node_lines(n);
    if lines.is_empty() { 0.0 } else { crate::text::FICHE_GAP + lines.iter().map(|l| line_height(l, r)).sum::<f32>() }
}

/// Port d'un bout de lien : celui écrit dans la fiche, sinon le
/// connecteur où il est accroché (« OUT 3 », « IN 1-10 »).
pub fn port_text(e: &Edge, start: bool) -> String {
    let key = if start { "port_depart" } else { "port_arrivee" };
    let typed = e.fiche.as_ref().map(|f| f.get(key)).unwrap_or("");
    let on_ports = (if start { e.from } else { e.to }).port_side().is_some();
    // Des numéros tapés sur un objet à connecteurs : « IN 1-4, 7 ».
    if !typed.is_empty() && !(on_ports && matches!(crate::board::parse_port_list(typed), Ok(Some(_)))) {
        return typed.to_string();
    }
    e.port_label_at(!start).unwrap_or_default()
}

/// Port d'un bout de lien pour les tableaux : comme `port_text`, avec le
/// nom de la carte réseau au bout d'un port réseau (« NET 1 · Dante A »).
pub fn port_text_on(b: &Board, e: &Edge, start: bool) -> String {
    // Sur un point d'éclatement ou un renvoi : ses paires (lignes).
    if b.passage_at(e, !start).is_some() {
        return b.end_label(e, !start).unwrap_or_default();
    }
    let t = port_text(e, start);
    let end = if start { e.from } else { e.to };
    if let End::Port { id, net: true, index, span, .. } = end
        && span <= 1
        && t == end.port_label().unwrap_or_default()
        && let Some(c) = b.node(id).and_then(|n| n.fiche.as_ref()).and_then(|f| f.cartes.get(index as usize))
    {
        let name = if !c.get("nom").is_empty() { c.get("nom") } else { c.get("reseau") };
        if !name.is_empty() {
            return format!("{t} · {name}");
        }
    }
    t
}

/// Texte d'une flèche : l'étiquette, puis les champs cochés de sa fiche.
pub fn edge_text(e: &Edge) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !e.label.trim().is_empty() {
        parts.push(e.label.trim().to_string());
    }
    if let Some(f) = &e.fiche {
        let (pa, pb) = (port_text(e, true), port_text(e, false));
        let ports = (f.shows("port_depart") || f.shows("port_arrivee")) && (!pa.is_empty() || !pb.is_empty());
        if ports {
            let a = if f.shows("port_depart") { pa.as_str() } else { "" };
            let b = if f.shows("port_arrivee") { pb.as_str() } else { "" };
            parts.push(match (a.is_empty(), b.is_empty()) {
                (false, false) => format!("{a} → {b}"),
                (false, true) => a.to_string(),
                _ => format!("→ {b}"),
            });
        }
        for key in ["cable", "longueur", "repere"] {
            if f.shows(key) && !f.get(key).is_empty() {
                parts.push(f.get(key).to_string());
            }
        }
    }
    parts.join(" · ")
}

// ---------------------------------------------------------------- Contrôles

pub fn parse_ip(s: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = s.trim().split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || p.len() > 3 || !p.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out[i] = p.parse().ok()?;
    }
    Some(out)
}

/// Longueur de préfixe d'un masque : « 255.255.255.0 », « /24 » ou « 24 ».
pub fn parse_mask(s: &str) -> Option<u8> {
    let t = s.trim().trim_start_matches('/');
    if let Ok(n) = t.parse::<u8>() {
        return (n <= 32).then_some(n);
    }
    let ip = parse_ip(t)?;
    let bits = u32::from_be_bytes(ip);
    let n = bits.leading_ones();
    // Les 1 doivent être contigus.
    (bits.checked_shl(n).unwrap_or(0) == 0).then_some(n as u8)
}

fn parse_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split([':', '-']).collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Message d'erreur d'une valeur, ou rien si elle convient (vide compris).
pub fn check(sort: Sort, value: &str) -> Option<&'static str> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    match sort {
        Sort::Ip if parse_ip(v).is_none() => Some("adresse IPv4 attendue (4 nombres de 0 à 255)"),
        Sort::Mask if parse_mask(v).is_none() => Some("masque attendu : 255.255.255.0 ou /24"),
        Sort::IpList if v.split([',', ';', ' ']).filter(|p| !p.is_empty()).any(|p| parse_ip(p).is_none()) => {
            Some("adresses IPv4 séparées par des virgules")
        }
        Sort::Mac if !parse_mac(v) => Some("6 paires hexadécimales, ex. 00:1A:2B:3C:4D:5E"),
        Sort::Price if crate::table::parse_number(v).is_none() => Some("nombre attendu, ex. 2400 ou 1'200.50"),
        Sort::Count if !v.parse::<u16>().is_ok_and(|n| n <= 512) => Some("nombre entier de 0 à 512"),
        Sort::PortList if parse_ports(v).is_none() => Some("ports de 1 à 65535, ex. 53000/udp, 80/tcp"),
        _ => None,
    }
}

/// Ports TCP/UDP : « 53000, 53001/udp, 80/tcp » → (n°, protocole). Les
/// séparateurs : virgule, point-virgule ou espace.
pub fn parse_ports(v: &str) -> Option<Vec<(u16, Option<&'static str>)>> {
    v.split([',', ';', ' '])
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let p = p.trim().to_lowercase();
            let (n, proto) = match p.split_once('/') {
                Some((n, "udp")) => (n.to_string(), Some("udp")),
                Some((n, "tcp")) => (n.to_string(), Some("tcp")),
                Some(_) => return None,
                None => (p, None),
            };
            let n: u16 = n.trim().parse().ok()?;
            (n > 0).then_some((n, proto))
        })
        .collect()
}

/// Masque écrit des deux façons : « 255.255.255.0 /24 ».
pub fn mask_text(s: &str) -> String {
    match parse_mask(s) {
        Some(p) => {
            let m = if p == 0 { 0 } else { u32::MAX << (32 - p as u32) };
            let [a, b, c, d] = m.to_be_bytes();
            format!("{a}.{b}.{c}.{d} /{p}")
        }
        None => s.trim().to_string(),
    }
}

/// Même réseau ? (IP, IP, longueur de préfixe)
fn same_net(a: [u8; 4], b: [u8; 4], prefix: u8) -> bool {
    let m = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix as u32) };
    u32::from_be_bytes(a) & m == u32::from_be_bytes(b) & m
}

/// Remarques réseau sur chaque carte de la fiche `f` du bloc `id` (qui
/// peut être un brouillon pas encore enregistré) : IP en double dans le
/// même réseau, passerelle hors du sous-réseau. (n° de carte, remarque)
pub fn card_remarks(b: &Board, id: Id, f: &Fiche) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, c) in f.cartes.iter().enumerate() {
        let Some(ip) = parse_ip(c.get("ip")) else { continue };
        let key = c.net_key();
        // Les autres objets (pas le brouillon lu sur le tableau)…
        let mut twins: Vec<String> = b
            .nodes
            .iter()
            .filter(|m| m.id != id)
            .flat_map(|m| {
                let cards = m.fiche.as_ref().map(|g| g.cartes.as_slice()).unwrap_or(&[]);
                cards.iter().filter(|o| o.net_key() == key && parse_ip(o.get("ip")) == Some(ip)).map(move |_| node_name(m)).collect::<Vec<_>>()
            })
            .collect();
        // …et les autres cartes du même appareil.
        for (j, o) in f.cartes.iter().enumerate() {
            if j != i && o.net_key() == key && parse_ip(o.get("ip")) == Some(ip) {
                twins.push(format!("sa carte « {} »", o.label(j)));
            }
        }
        twins.dedup();
        if !twins.is_empty() {
            let net = if key.is_empty() { String::new() } else { format!(" (réseau {})", c.get("reseau")) };
            out.push((i, format!("IP en double avec {}{net}", twins.join(", "))));
        }
        if let (Some(gw), Some(p)) = (parse_ip(c.get("passerelle")), parse_mask(c.get("masque")))
            && !same_net(ip, gw, p)
        {
            out.push((i, "passerelle hors du réseau".into()));
        }
    }
    out
}

/// Remarques réseau d'une fiche, une phrase par problème, en nommant la
/// carte quand il y en a plusieurs.
pub fn remarks_for(b: &Board, id: Id, f: &Fiche) -> Vec<String> {
    let many = f.cartes.len() > 1;
    card_remarks(b, id, f)
        .into_iter()
        .map(|(i, r)| if many { format!("{} : {r}", f.cartes[i].label(i)) } else { r })
        .collect()
}

/// Remarques réseau de tous les objets.
pub fn network_remarks(b: &Board) -> HashMap<Id, Vec<String>> {
    b.nodes
        .iter()
        .filter_map(|n| Some((n.id, remarks_for(b, n.id, n.fiche.as_ref()?))))
        .filter(|(_, r)| !r.is_empty())
        .collect()
}

// ---------------------------------------------------------------- Tableaux

/// Un tableau prêt à mettre en page (PDF) ou à écrire (CSV).
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub title: &'static str,
    pub file_suffix: &'static str,
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
    /// Ligne de total, en gras, si elle a un sens.
    pub total: Option<Vec<String>>,
    /// Lignes à signaler (en rouge).
    pub flagged: Vec<usize>,
    /// Colonnes de nombres (alignées à droite).
    pub numeric: Vec<usize>,
    /// Remarque sous le titre (ce qui manque, ce qui n'est pas compté).
    pub note: Option<String>,
    /// Message quand il n'y a aucune ligne.
    pub empty: &'static str,
}

fn equipment(b: &Board) -> impl Iterator<Item = &Node> {
    b.nodes.iter().filter(|n| n.fiche.is_some())
}

fn counted(b: &Board) -> impl Iterator<Item = &Node> {
    equipment(b).filter(|n| !n.fiche.as_ref().is_some_and(|f| f.hors_liste))
}

/// Liste du matériel, regroupée par fabricant et modèle.
pub fn bom(b: &Board) -> Report {
    struct Group {
        fabricant: String,
        modele: String,
        names: Vec<String>,
        places: BTreeSet<String>,
        prices: Vec<f64>,
        count: usize,
    }
    let mut groups: Vec<Group> = Vec::new();
    for n in counted(b) {
        let f = n.fiche.as_ref().expect("filtré");
        let (fab, model) = (f.get("fabricant").to_string(), if f.get("modele").is_empty() { "—".to_string() } else { f.get("modele").to_string() });
        let g = match groups.iter_mut().position(|g| g.fabricant.to_lowercase() == fab.to_lowercase() && g.modele.to_lowercase() == model.to_lowercase()) {
            Some(i) => &mut groups[i],
            None => {
                groups.push(Group { fabricant: fab, modele: model, names: Vec::new(), places: BTreeSet::new(), prices: Vec::new(), count: 0 });
                groups.last_mut().expect("vient d'être ajouté")
            }
        };
        g.count += 1;
        g.names.push(node_name(n));
        if !f.get("emplacement").is_empty() {
            g.places.insert(f.get("emplacement").to_string());
        }
        if let Some(p) = crate::table::parse_number(f.get("prix")) {
            g.prices.push(p);
        }
    }
    groups.sort_by_key(|g| (g.fabricant.to_lowercase(), g.modele.to_lowercase()));
    let any_price = groups.iter().any(|g| !g.prices.is_empty());
    let mut grand = 0.0;
    let rows: Vec<Vec<String>> = groups
        .iter()
        .map(|g| {
            let mut r = vec![g.count.to_string(), g.fabricant.clone(), g.modele.clone(), g.names.join(", "), g.places.iter().cloned().collect::<Vec<_>>().join(", ")];
            if any_price {
                let total: f64 = g.prices.iter().sum();
                grand += total;
                let same = g.prices.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-9);
                let unit = match g.prices.first() {
                    Some(p) if same && g.prices.len() == g.count => crate::table::format_num(*p),
                    Some(_) => "variable".into(),
                    None => String::new(),
                };
                r.push(unit);
                r.push(if g.prices.is_empty() { String::new() } else { crate::table::format_num(total) });
            }
            r
        })
        .collect();
    let mut headers = vec!["Qté", "Fabricant", "Modèle", "Noms", "Emplacement"];
    let mut numeric = vec![0];
    let total = if any_price {
        headers.extend(["Prix unitaire", "Total"]);
        numeric.extend([5, 6]);
        let count: usize = groups.iter().map(|g| g.count).sum();
        Some(vec![count.to_string(), "Total".into(), String::new(), String::new(), String::new(), String::new(), crate::table::format_num(grand)])
    } else {
        None
    };
    let bare = b.nodes.iter().filter(|n| n.kind == Kind::Image && n.fiche.is_none()).count();
    let out = equipment(b).count() - counted(b).count();
    let mut notes = Vec::new();
    if bare > 0 {
        notes.push(format!("{bare} image(s) sans fiche ne sont pas comptée(s) : double-clic dessus pour en remplir une."));
    }
    if out > 0 {
        notes.push(format!("{out} objet(s) marqué(s) « hors liste du matériel » (instruments…) ne sont pas compté(s)."));
    }
    let note = (!notes.is_empty()).then(|| notes.join(" "));
    Report {
        title: "Liste du matériel",
        file_suffix: "materiel",
        headers,
        rows,
        total,
        flagged: Vec::new(),
        numeric,
        note,
        empty: "Aucun objet n'a de fiche.",
    }
}

/// Bloc au bout d'une extrémité de flèche (une branche remonte à sa source).
fn end_node(b: &Board, end: &End, depth: u8) -> Option<Id> {
    match end {
        End::Node(id) | End::Pin { id, .. } | End::Port { id, .. } => Some(*id),
        End::Edge { id, .. } if depth < 8 => {
            let e = b.edges.iter().find(|e| e.id == *id)?;
            end_node(b, &e.from, depth + 1)
        }
        _ => None,
    }
}

/// Liste de câblage : une ligne par lien (avec le nombre de câbles).
/// À travers un point d'éclatement ou un renvoi, chaque fil est remonté
/// jusqu'à l'appareil d'où il part : une ligne par trajet complet
/// (« MP1 · paires 9-12 : Patch OUT 9-12 → Ampli IN 1-4 »), plus les paires
/// qui ne repartent nulle part.
pub fn connections(b: &Board) -> Report {
    let name = |end: &End| end_node(b, end, 0).and_then(|id| b.node(id)).map(node_name).unwrap_or_else(|| "—".into());
    let clash: BTreeSet<Id> = b.used_ports(None).into_values().filter(|v| v.len() > 1).flatten().collect();
    // Colonne Famille seulement si un lien en a une (tableaux d'avant inchangés).
    let with_family = b.edges.iter().any(|e| e.fiche.as_ref().is_some_and(|f| !f.get("famille").is_empty()));
    // Colonne Paires seulement s'il y a des points d'éclatement ou des renvois.
    let with_pairs = b.nodes.iter().any(|n| n.kind.is_passage());
    struct Row {
        repere: String,
        paires: String,
        qty: u32,
        de: String,
        port_de: String,
        vers: String,
        port_vers: String,
        signal: String,
        famille: String,
        cable: String,
        longueur: String,
        flagged: bool,
        broken: bool,
    }
    let field = |chain: &[Id], key: &str| -> String {
        chain.iter().filter_map(|id| b.edge(*id)).filter_map(|e| e.fiche.as_ref()).map(|f| f.get(key).trim().to_string()).find(|v| !v.is_empty()).unwrap_or_default()
    };
    let label = |chain: &[Id]| chain.iter().filter_map(|id| b.edge(*id)).map(|e| e.label.trim().to_string()).find(|v| !v.is_empty()).unwrap_or_default();
    let side_list = |end: End, list: &[u16]| match end.port_side() {
        Some(side) if !list.is_empty() => format!("{} {}", side.name(), crate::board::compress_ports(list)),
        _ => String::new(),
    };
    let mut rows: Vec<Row> = Vec::new();
    /// Où arrivent des fils (rangs dans le lien) : nom, connecteurs, alerte.
    type Vers<'a> = dyn Fn(&[usize]) -> (String, String, bool) + 'a;
    // Fils d'un lien regroupés par trajet ; `vers` : où ils arrivent.
    let traced = |e: &Edge, ranks: Vec<usize>, vers: &Vers| -> Vec<Row> {
        let mut out = Vec::new();
        let mut groups: Vec<(crate::passage::Trace, Vec<usize>, Vec<usize>)> = Vec::new();
        for r in ranks {
            let t = b.trace_line(e.id, r);
            let src_rank = t.first.map(|f| f.1).unwrap_or(0);
            let key = (t.first.map(|f| f.0), t.chain.clone(), t.broken.clone());
            match groups.iter_mut().find(|(g, ..)| (g.first.map(|f| f.0), g.chain.clone(), g.broken.clone()) == key) {
                Some((_, rs, srs)) => {
                    rs.push(r);
                    srs.push(src_rank);
                }
                None => groups.push((t, vec![r], vec![src_rank])),
            }
        }
        for (t, rs, srs) in groups {
            let (vers_name, port_vers, dangling_flag) = vers(&rs);
            let here: Vec<u16> = rs.iter().filter_map(|r| e.ports_at(b.passage_at(e, false).is_none()).get(*r).copied()).collect();
            let pairs: Vec<u16> = if b.passage_at(e, false).is_some() { rs.iter().filter_map(|r| e.ports_at(false).get(*r).copied()).collect() } else { here };
            let (de, port_de) = match t.first.and_then(|(id, _)| b.edge(id)) {
                Some(src) => {
                    let ports = src.ports_at(false);
                    let list: Vec<u16> = srs.iter().filter_map(|r| ports.get(*r).copied()).collect();
                    let p = side_list(src.from, &list);
                    (name(&src.from), if p.is_empty() { port_text_on(b, src, true) } else { p })
                }
                None => (format!("? ({})", t.broken.clone().unwrap_or_default()), String::new()),
            };
            out.push(Row {
                repere: field(&t.chain, "repere"),
                paires: crate::board::compress_ports(&pairs),
                qty: rs.len() as u32,
                de,
                port_de,
                vers: vers_name,
                port_vers,
                signal: label(&t.chain),
                famille: field(&t.chain, "famille"),
                cable: field(&t.chain, "cable"),
                longueur: field(&t.chain, "longueur"),
                flagged: t.broken.is_some() || dangling_flag || t.chain.iter().any(|id| clash.contains(id)),
                broken: t.broken.is_some() || dangling_flag,
            });
        }
        out
    };
    for e in &b.edges {
        let from_passage = b.passage_at(e, false).is_some();
        if let Some(p) = b.passage_at(e, true) {
            // S'arrête sur un point ou un renvoi : seulement les fils qui
            // n'en repartent pas (paires libres, renvoi sans entrée).
            let dangling = b.dangling_lines(e.id);
            if dangling.is_empty() {
                continue;
            }
            let (what, alone) = match p.kind {
                Kind::Eclatement => ("point d'éclatement : paires libres".to_string(), false),
                _ if b.renvoi_partners(p.id).is_empty() => (format!("renvoi « {} » sans entrée", p.text.trim()), true),
                _ => (format!("renvoi « {} » : lignes libres", p.text.trim()), false),
            };
            rows.extend(traced(e, dangling, &|_| (what.clone(), String::new(), alone)));
            continue;
        }
        if from_passage {
            let ranks: Vec<usize> = (0..e.quantity() as usize).collect();
            let to_ports = e.ports_at(true);
            let to_end = e.to;
            let vers_name = name(&e.to);
            let fallback = port_text_on(b, e, false);
            rows.extend(traced(e, ranks, &|rs| {
                let list: Vec<u16> = rs.iter().filter_map(|r| to_ports.get(*r).copied()).collect();
                let p = side_list(to_end, &list);
                (vers_name.clone(), if p.is_empty() { fallback.clone() } else { p }, false)
            }));
            continue;
        }
        // Lien ordinaire : une ligne, comme toujours.
        let f = e.fiche.clone().unwrap_or_default();
        rows.push(Row {
            repere: f.get("repere").to_string(),
            paires: String::new(),
            qty: e.quantity() as u32,
            de: name(&e.from),
            port_de: port_text_on(b, e, true),
            vers: name(&e.to),
            port_vers: port_text_on(b, e, false),
            signal: e.label.trim().to_string(),
            famille: f.get("famille").to_string(),
            cable: f.get("cable").to_string(),
            longueur: f.get("longueur").to_string(),
            flagged: clash.contains(&e.id),
            broken: false,
        });
    }
    let broken_any = rows.iter().any(|r| r.broken);
    rows.sort_by_key(|r| (r.de.to_lowercase(), r.vers.to_lowercase(), r.repere.clone(), r.paires.clone()));
    let flagged = rows.iter().enumerate().filter(|(_, r)| r.flagged).map(|(i, _)| i).collect();
    let cables: u32 = rows.iter().map(|r| r.qty).sum();
    let mut notes = Vec::new();
    if !clash.is_empty() {
        notes.push("En rouge : un connecteur utilisé par plusieurs liens.");
    }
    if broken_any {
        notes.push("En rouge : un fil qu'on ne peut pas suivre jusqu'au bout (point d'éclatement ou renvoi incomplet).");
    }
    let note = (!notes.is_empty()).then(|| notes.join(" "));
    let mut headers = vec!["Repère"];
    if with_pairs {
        headers.push("Paires");
    }
    headers.extend(["Qté", "De", "Port", "Vers", "Port", "Signal"]);
    if with_family {
        headers.push("Famille");
    }
    headers.extend(["Câble", "Longueur"]);
    let n_rows = rows.len();
    let qty_col = if with_pairs { 2 } else { 1 };
    Report {
        title: "Tableau des connexions",
        file_suffix: "connexions",
        rows: rows
            .into_iter()
            .map(|r| {
                let mut row = vec![r.repere];
                if with_pairs {
                    row.push(r.paires);
                }
                row.extend([r.qty.to_string(), r.de, r.port_de, r.vers, r.port_vers, r.signal]);
                if with_family {
                    row.push(r.famille);
                }
                row.extend([r.cable, r.longueur]);
                row
            })
            .collect(),
        total: (cables as usize > n_rows).then(|| {
            let mut t = vec![String::new(); headers.len()];
            t[qty_col] = cables.to_string();
            t[qty_col + 1] = "câbles".into();
            t
        }),
        headers,
        flagged,
        numeric: vec![qty_col],
        note,
        empty: "Aucune flèche.",
    }
}

/// Plan d'adressage : une ligne par carte réseau qui a une donnée réseau,
/// rangées par réseau puis par adresse.
pub fn ip_plan(b: &Board) -> Report {
    struct Row<'a> {
        n: &'a Node,
        c: &'a Carte,
        i: usize,
        ip: Option<[u8; 4]>,
    }
    let mut items: Vec<Row> = equipment(b)
        .flat_map(|n| {
            let f = n.fiche.as_ref().expect("filtré");
            f.cartes.iter().enumerate().filter(|(_, c)| c.has_network_data()).map(move |(i, c)| Row { n, c, i, ip: parse_ip(c.get("ip")) })
        })
        .collect();
    // Par réseau (sans nom à la fin), puis par adresse (sans adresse à la fin).
    items.sort_by_key(|r| (r.c.get("reseau").is_empty(), r.c.net_key(), r.ip.is_none(), r.ip.map(u32::from_be_bytes), node_name(r.n).to_lowercase()));
    let remarks: HashMap<(Id, usize), Vec<String>> = equipment(b).fold(HashMap::new(), |mut m, n| {
        for (i, r) in card_remarks(b, n.id, n.fiche.as_ref().expect("filtré")) {
            m.entry((n.id, i)).or_default().push(r);
        }
        m
    });
    let many_cards = items.iter().any(|r| r.n.fiche.as_ref().is_some_and(|f| f.cartes.len() > 1) || !r.c.get("nom").is_empty());
    let any_net = items.iter().any(|r| !r.c.get("reseau").is_empty());
    let mut flagged = Vec::new();
    let rows = items
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let f = r.n.fiche.as_ref().expect("filtré");
            let rem = remarks.get(&(r.n.id, r.i)).map(|v| v.join(" ; ")).unwrap_or_default();
            if !rem.is_empty() {
                flagged.push(k);
            }
            let mut row = Vec::new();
            if any_net {
                row.push(r.c.get("reseau").to_string());
            }
            row.push(node_name(r.n));
            if many_cards {
                row.push(r.c.label(r.i));
            }
            row.extend([
                r.c.get("ip").to_string(),
                mask_text(r.c.get("masque")),
                r.c.get("passerelle").to_string(),
                r.c.get("dns").to_string(),
                r.c.get("vlan").to_string(),
                r.c.get("mac").to_string(),
                r.c.get("ports").to_string(),
                f.get("emplacement").to_string(),
                rem,
            ]);
            row
        })
        .collect();
    let mut headers = Vec::new();
    if any_net {
        headers.push("Réseau");
    }
    headers.push("Nom");
    if many_cards {
        headers.push("Carte");
    }
    headers.extend(["IP", "Masque", "Passerelle", "DNS", "VLAN", "MAC", "Ports", "Emplacement", "Remarque"]);
    let vlan = headers.iter().position(|h| *h == "VLAN").expect("présent");
    Report {
        title: "Plan d'adressage IP",
        file_suffix: "adresses-ip",
        headers,
        rows,
        total: None,
        flagged,
        numeric: vec![vlan],
        note: None,
        empty: "Aucune adresse renseignée dans les fiches.",
    }
}

/// CSV pour Excel en français : séparateur « ; », UTF-8 avec BOM, fins de
/// ligne Windows.
pub fn to_csv(r: &Report) -> String {
    let cell = |s: &str| {
        if s.contains([';', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
    };
    let mut out = String::from("\u{feff}");
    // Nombres sans séparateur de milliers (1'200 → 1200) : Excel les reconnaît.
    let line = |cells: Vec<String>| {
        cells
            .iter()
            .enumerate()
            .map(|(i, c)| if r.numeric.contains(&i) && crate::table::parse_number(c).is_some() { cell(&c.replace(['\'', '’'], "")) } else { cell(c) })
            .collect::<Vec<_>>()
            .join(";")
            + "\r\n"
    };
    out += &line(r.headers.iter().map(|h| h.to_string()).collect());
    for row in &r.rows {
        out += &line(row.clone());
    }
    if let Some(t) = &r.total {
        out += &line(t.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::EdgeStyle;
    use egui::{Rect, pos2, vec2};

    fn obj(b: &mut Board, model: &str) -> Id {
        let id = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(100., 60.)), [0, 0, 0, 255]);
        let f = for_library_object(b, model, "", None);
        b.node_mut(id).unwrap().fiche = Some(f);
        id
    }

    /// Champ de la carte réseau n° `i` (créée au besoin).
    fn card(b: &mut Board, id: Id, i: usize, k: &str, v: &str) {
        let f = b.node_mut(id).unwrap().fiche.as_mut().unwrap();
        while f.cartes.len() <= i {
            f.cartes.push(Carte::default());
        }
        f.cartes[i].set(k, v);
    }

    fn set(b: &mut Board, id: Id, k: &str, v: &str) {
        b.node_mut(id).unwrap().fiche.as_mut().unwrap().set(k, v);
    }

    #[test]
    fn default_names_are_numbered_per_model_and_frozen() {
        let mut b = Board::default();
        let c1 = obj(&mut b, "Caméra PTZ");
        let c2 = obj(&mut b, "Caméra PTZ");
        let m = obj(&mut b, "Mélangeur vidéo");
        let c3 = obj(&mut b, "caméra ptz");
        let name = |b: &Board, id| b.node(id).unwrap().fiche.as_ref().unwrap().name();
        assert_eq!(name(&b, c1), "Caméra PTZ 1");
        assert_eq!(name(&b, c2), "Caméra PTZ 2");
        assert_eq!(name(&b, m), "Mélangeur vidéo 1");
        assert_eq!(name(&b, c3), "caméra ptz 3", "même modèle, casse différente");
        // Supprimer la 2 ne renumérote pas la 3.
        b.delete_nodes(&[c2]);
        assert_eq!(name(&b, c3), "caméra ptz 3");
        set(&mut b, c1, "nom", "Cam cour");
        assert_eq!(name(&b, c1), "Cam cour");
        // Une copie reçoit un nouveau numéro.
        let copy = b.duplicate(&[c3], vec2(20., 20.));
        assert_eq!(name(&b, copy[0]), "caméra ptz 4");
    }

    #[test]
    fn instruments_are_not_equipment() {
        let mut b = Board::default();
        let g = b.add_node(Kind::Image, Rect::from_min_size(pos2(0., 0.), vec2(50., 100.)), [0; 4]);
        b.node_mut(g).unwrap().fiche = Some(for_library_object(&b, "Guitare", "Instruments", None));
        obj(&mut b, "DI");
        let r = bom(&b);
        assert_eq!(r.rows.len(), 1, "la guitare n'est pas comptée");
        assert!(r.note.unwrap().contains("hors liste"));
    }

    #[test]
    fn checks() {
        assert_eq!(check(Sort::Ip, "192.168.1.10"), None);
        assert!(check(Sort::Ip, "192.168.1.256").is_some());
        assert!(check(Sort::Ip, "192.168.1").is_some());
        assert_eq!(parse_mask("255.255.255.0"), Some(24));
        assert_eq!(parse_mask("/16"), Some(16));
        assert_eq!(parse_mask("255.0.255.0"), None);
        assert_eq!(mask_text("/24"), "255.255.255.0 /24");
        assert_eq!(check(Sort::IpList, "8.8.8.8, 1.1.1.1"), None);
        assert!(check(Sort::IpList, "8.8.8.8, dns").is_some());
        assert_eq!(check(Sort::Mac, "00:1a:2B:3c:4d:5e"), None);
        assert!(check(Sort::Mac, "001a2b3c4d5e").is_some());
        assert_eq!(check(Sort::Price, "1'200.50"), None);
        assert_eq!(check(Sort::Ip, ""), None, "vide accepté");
    }

    #[test]
    fn network_problems_are_reported() {
        let mut b = Board::default();
        let a = obj(&mut b, "Caméra PTZ");
        let c = obj(&mut b, "Caméra PTZ");
        let d = obj(&mut b, "Switch");
        for (id, ip) in [(a, "10.0.0.5"), (c, "10.0.0.5"), (d, "10.0.1.2")] {
            card(&mut b, id, 0, "ip", ip);
            card(&mut b, id, 0, "masque", "/24");
            card(&mut b, id, 0, "passerelle", "10.0.0.1");
        }
        let r = network_remarks(&b);
        assert!(r[&a][0].contains("Caméra PTZ 2"));
        assert!(r[&d].iter().any(|m| m.contains("passerelle")));
        let plan = ip_plan(&b);
        assert_eq!(plan.headers[..2], ["Nom", "IP"], "ni réseau ni carte nommés : colonnes d'avant");
        assert_eq!(plan.rows[0][1], "10.0.0.5");
        assert_eq!(plan.rows[2][0], "Switch 1");
        assert_eq!(plan.flagged, vec![0, 1, 2]);
    }

    #[test]
    fn several_cards_and_named_networks() {
        let mut b = Board::default();
        let con = obj(&mut b, "Console son");
        let lum = obj(&mut b, "Console lumière");
        // La console son : Dante primaire et secondaire, et un contrôle.
        for (i, (nom, net, ip)) in [("Dante primaire", "Dante A", "10.104.0.10"), ("Dante secondaire", "Dante B", "10.105.0.10"), ("Contrôle", "Régie", "192.168.1.10")].iter().enumerate() {
            card(&mut b, con, i, "nom", nom);
            card(&mut b, con, i, "reseau", net);
            card(&mut b, con, i, "ip", ip);
        }
        // Même IP que le contrôle de la console son, mais dans un autre réseau : pas un doublon.
        card(&mut b, lum, 0, "reseau", "Lumière");
        card(&mut b, lum, 0, "ip", "192.168.1.10");
        assert!(network_remarks(&b).is_empty(), "{:?}", network_remarks(&b));
        // Dans le même réseau (la casse ne compte pas) : doublon.
        card(&mut b, lum, 0, "reseau", "régie");
        let r = network_remarks(&b);
        assert!(r[&con][0].starts_with("Contrôle : IP en double avec Console lumière 1"), "{r:?}");
        // Deux cartes du même appareil dans le même réseau, même IP : doublon aussi.
        card(&mut b, con, 1, "reseau", "Dante A");
        card(&mut b, con, 1, "ip", "10.104.0.10");
        assert!(network_remarks(&b)[&con].iter().any(|m| m.contains("sa carte « Dante secondaire »")));
        // Plan IP : une ligne par carte, rangé par réseau.
        let plan = ip_plan(&b);
        assert_eq!(plan.headers[..4], ["Réseau", "Nom", "Carte", "IP"]);
        assert!(plan.headers.contains(&"Ports"));
        assert_eq!(plan.rows.len(), 4);
        assert_eq!(plan.rows[0][..4], ["Dante A", "Console son 1", "Dante primaire", "10.104.0.10"]);
        assert_eq!(plan.rows[3][0].to_lowercase(), "régie");
        // Un port réseau par carte, sauf nombre saisi (un switch : 24 prises, 1 IP).
        assert_eq!(b.node(con).unwrap().port_counts().net, 3);
        set(&mut b, lum, "ports_reseau", "24");
        assert_eq!(b.node(lum).unwrap().port_counts().net, 24);
        // Sous l'objet : une ligne par carte, préfixée de son nom.
        let f = b.node_mut(con).unwrap().fiche.as_mut().unwrap();
        f.cartes[0].show("ip", true);
        f.cartes[0].show("vlan", true);
        f.cartes[0].set("vlan", "104");
        f.cartes[2].show("ip", true);
        let lines = node_lines(b.node(con).unwrap());
        let text: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(text[1..], ["Dante primaire : IP 10.104.0.10 · VLAN 104", "Contrôle : IP 192.168.1.10"]);
        // Chaque morceau garde son champ, pour sa taille et son gras.
        let keys: Vec<&str> = lines[1].iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["carte.nom", "carte.ip", "carte.vlan"]);
        let mut r = crate::reglages::Reglages::default();
        r.set_style("carte.vlan", crate::reglages::StyleChamp { taille: 0, gras: false });
        r.set_style("nom", crate::reglages::StyleChamp { taille: 3, gras: true });
        let n = b.node(con).unwrap();
        assert!(lines_height(n, &r) > lines_height(n, &crate::reglages::Reglages::default()), "le nom en très grand prend plus de place");
    }

    #[test]
    fn ports_list() {
        assert_eq!(parse_ports("53000/udp, 80/TCP 8000"), Some(vec![(53000, Some("udp")), (80, Some("tcp")), (8000, None)]));
        for bad in ["0", "70000", "53000/osc", "abc"] {
            assert!(check(Sort::PortList, bad).is_some(), "{bad}");
        }
        assert!(check(Sort::PortList, "53000; 53001").is_none());
    }

    #[test]
    fn old_files_move_the_address_into_card_one() {
        let old = r#"{"champs":{"modele":"AW-UE150","ip":"10.0.0.5","masque":"/24","vlan":"10"},"afficher":["nom","ip"],"numero":1}"#;
        let f: Fiche = serde_json::from_str(old).unwrap();
        assert_eq!(f.get("ip"), "", "plus dans les champs de l'appareil");
        assert_eq!(f.cartes.len(), 1);
        assert_eq!((f.cartes[0].get("ip"), f.cartes[0].get("vlan")), ("10.0.0.5", "10"));
        assert!(f.cartes[0].shows("ip") && f.shows("nom") && !f.shows("ip"));
        // Et ça repart tel quel.
        let again: Fiche = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(again, f);
    }

    #[test]
    fn bill_of_materials() {
        let mut b = Board::default();
        let a = obj(&mut b, "Caméra PTZ");
        let c = obj(&mut b, "Caméra PTZ");
        let m = obj(&mut b, "ATEM 2 M/E");
        for id in [a, c] {
            set(&mut b, id, "fabricant", "Panasonic");
            set(&mut b, id, "prix", "2400");
            set(&mut b, id, "emplacement", "Plateau");
        }
        set(&mut b, m, "fabricant", "Blackmagic");
        set(&mut b, m, "prix", "1'200.50");
        // Un rectangle sans fiche (une zone) n'est pas du matériel.
        b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(10., 10.)), [0; 4]);
        let r = bom(&b);
        assert_eq!(r.rows.len(), 2);
        assert_eq!(r.rows[0][1], "Blackmagic");
        assert_eq!(r.rows[1], vec!["2", "Panasonic", "Caméra PTZ", "Caméra PTZ 1, Caméra PTZ 2", "Plateau", "2'400", "4'800"]);
        assert_eq!(r.total.as_ref().unwrap()[6], "6'000.50");
        let csv = to_csv(&r);
        assert!(csv.starts_with("\u{feff}Qté;Fabricant;Modèle"));
        assert!(!csv.contains("\"Caméra PTZ 1, Caméra PTZ 2\""), "virgule sans guillemets : le séparateur est ;");
        assert!(csv.ends_with("6000.50\r\n"), "{csv}");
    }

    #[test]
    fn connections_and_edge_text() {
        let mut b = Board::default();
        let cam = obj(&mut b, "Caméra PTZ");
        let atem = obj(&mut b, "ATEM");
        let e = b.add_edge(End::Node(cam), End::Node(atem), [0; 4], EdgeStyle::Elbow);
        let edge = b.edge_mut(e).unwrap();
        edge.label = "SDI".into();
        let mut f = Fiche::default();
        f.set("port_depart", "SDI OUT");
        f.set("port_arrivee", "IN 3");
        f.set("longueur", "45 m");
        f.set("repere", "V-012");
        f.show("port_arrivee", true);
        f.show("longueur", true);
        edge.fiche = Some(f);
        assert_eq!(edge_text(b.edges.last().unwrap()), "SDI · → IN 3 · 45 m");
        let r = connections(&b);
        assert_eq!(r.rows[0], vec!["V-012", "1", "Caméra PTZ 1", "SDI OUT", "ATEM 1", "IN 3", "SDI", "", "45 m"]);
        // Branche : le départ est celui de la flèche mère.
        let br = b.add_edge(End::Edge { id: e, t: 0.5 }, End::Node(atem), [0; 4], EdgeStyle::Elbow);
        let r = connections(&b);
        assert!(r.rows.iter().any(|row| row[2] == "Caméra PTZ 1" && row[4] == "ATEM 1" && row[6].is_empty()), "{br}");
    }

    #[test]
    fn lines_under_an_object() {
        let mut b = Board::default();
        let c = obj(&mut b, "Caméra PTZ");
        card(&mut b, c, 0, "ip", "10.0.0.5");
        b.node_mut(c).unwrap().fiche.as_mut().unwrap().cartes[0].show("ip", true);
        b.node_mut(c).unwrap().fiche.as_mut().unwrap().cartes[0].show("dns", true); // vide : rien
        let lines = node_lines(b.node(c).unwrap());
        assert_eq!(lines.iter().map(line_text).collect::<Vec<_>>(), ["Caméra PTZ 1", "IP 10.0.0.5"]);
        assert_eq!((lines[0][0].key.as_str(), lines[1][0].key.as_str()), ("nom", "carte.ip"));
    }
}
