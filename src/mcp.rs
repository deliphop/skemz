//! Serveur MCP (Model Context Protocol) : un agent (Claude Desktop, par
//! exemple) dessine des schémas SKEMZ en langage courant.
//!
//! Lancement : `skemz mcp`. Le dialogue passe par l'entrée et la sortie
//! standard (JSON-RPC 2.0, un message par ligne) : aucun port, aucune
//! connexion réseau. Le serveur lit et écrit des fichiers .board ; si le
//! schéma est ouvert dans SKEMZ, l'app le recharge d'elle-même.
//!
//! Attention : ce que l'agent lit ici part chez le fournisseur de son
//! modèle. C'est l'utilisateur qui choisit de brancher un agent.

use crate::board::{Board, EdgeStyle, End, Heads, Id, Kind, Order, Part, PortSide};
use crate::export;
use crate::fiche::{self, Fiche};
use crate::files;
use crate::images;
use crate::library;
use crate::route::Side;
use crate::table::{self, Table};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// Écart entre deux blocs posés automatiquement.
const GAP: f32 = 80.0;
/// Taille maximale d'un objet de la bibliothèque posé sur le schéma.
const LIB_MAX: f32 = 240.0;
const ROW_H: f32 = 30.0;

const INSTRUCTIONS: &str = "SKEMZ dessine des schémas techniques (signal vidéo, son, réseau, régie). \
Chaque outil travaille sur un fichier .board désigné par son chemin absolu. \
Pour un schéma : poser les appareils (objet_ajouter pour un symbole de la bibliothèque, bloc_ajouter pour une forme), \
les relier (relier, avec une étiquette comme « SDI » ou « HDMI »), puis appeler disposer pour une mise en page propre. \
Ne pas calculer de coordonnées : laisser disposer ranger. Les identifiants renvoyés servent aux outils suivants. \
Si le fichier est ouvert dans SKEMZ, l'app se met à jour seule et l'utilisateur peut annuler avec Cmd+Z.";

/// Boucle principale : lit des requêtes sur l'entrée standard jusqu'à sa fermeture.
/// Dossiers où l'agent a le droit de travailler. Absent (aucun argument
/// après `mcp`) : partout. Présent mais vide (dossiers introuvables) : nulle part.
static ROOTS: std::sync::OnceLock<Option<Vec<PathBuf>>> = std::sync::OnceLock::new();

/// Dossier réel (liens et « .. » résolus) d'un chemin qui n'existe pas
/// forcément encore : on remonte jusqu'au premier parent existant.
fn real(p: &std::path::Path) -> Option<PathBuf> {
    let mut cur = p.to_path_buf();
    let mut tail = Vec::new();
    loop {
        if let Ok(c) = cur.canonicalize() {
            return Some(tail.into_iter().rev().fold(c, |acc, part| acc.join(part)));
        }
        tail.push(cur.file_name()?.to_owned());
        cur = cur.parent()?.to_path_buf();
    }
}

fn set_roots(roots: Vec<PathBuf>) {
    if roots.is_empty() {
        let _ = ROOTS.set(None);
        return;
    }
    let roots = roots
        .into_iter()
        .filter(|r| !r.as_os_str().is_empty())
        .filter_map(|r| {
            let r = match r.to_str().and_then(|s| s.strip_prefix("~/")) {
                Some(rest) => files::home().join(rest),
                None => r,
            };
            r.canonicalize().ok()
        })
        .collect();
    let _ = ROOTS.set(Some(roots));
}

fn allowed(p: &std::path::Path) -> Result<(), String> {
    match ROOTS.get() {
        Some(Some(roots)) => inside(roots, p),
        _ => Ok(()),
    }
}

fn inside(roots: &[PathBuf], p: &std::path::Path) -> Result<(), String> {
    if roots.is_empty() {
        return Err("Aucun des dossiers autorisés n'existe. Pour en choisir, Claude > Paramètres > Extensions > SKEMZ.".into());
    }
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err("Les chemins avec « .. » sont refusés.".into());
    }
    let r = real(p).ok_or_else(|| format!("Chemin invalide : {}", p.display()))?;
    if roots.iter().any(|root| r.starts_with(root)) {
        Ok(())
    } else {
        let list: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
        Err(format!(
            "SKEMZ n'autorise l'agent que dans : {}. Pour changer, Claude > Paramètres > Extensions > SKEMZ.",
            list.join(", ")
        ))
    }
}

pub fn run(roots: Vec<PathBuf>) {
    set_roots(roots);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(&line) {
            let _ = writeln!(out, "{reply}");
            let _ = out.flush();
        }
    }
}

/// Une ligne reçue → la réponse à écrire (aucune pour une notification).
pub fn handle_line(line: &str) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(error(Value::Null, -32700, &format!("JSON illisible : {e}")).to_string()),
    };
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let id = id?; // notification : pas de réponse
    let reply = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            let version = PROTOCOLS.iter().find(|v| **v == asked).copied().unwrap_or(PROTOCOLS[0]);
            ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "skemz", "title": "SKEMZ", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": INSTRUCTIONS,
                }),
            )
        }
        "ping" => ok(id, json!({})),
        "tools/list" => ok(id, json!({"tools": tools()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let result = match call(name, &args) {
                Ok(text) => json!({"content": [{"type": "text", "text": text}], "isError": false}),
                Err(text) => json!({"content": [{"type": "text", "text": text}], "isError": true}),
            };
            ok(id, result)
        }
        _ => error(id, -32601, &format!("Méthode inconnue : {method}")),
    };
    Some(reply.to_string())
}

fn ok(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

// ---------------------------------------------------------------- Outils

fn tools() -> Value {
    let fichier = json!({"type": "string", "description": "Chemin absolu du fichier .board (~ accepté pour le dossier personnel)."});
    let id = json!({"type": "integer", "description": "Identifiant d'un bloc, renvoyé par un autre outil ou par schema_lire."});
    let placement = json!({
        "a_cote_de": {"type": "integer", "description": "Poser à côté de ce bloc (place libre trouvée automatiquement)."},
        "cote": {"type": "string", "enum": ["droite", "gauche", "haut", "bas"], "description": "Côté, avec a_cote_de (défaut : droite)."},
        "x": {"type": "number", "description": "Position absolue (coin haut gauche), seulement si nécessaire."},
        "y": {"type": "number"}
    });
    let couleur = json!({"type": "string", "enum": ["jaune", "orange", "rose", "violet", "bleu", "vert", "gris", "noir"]});
    let epaisseur = json!({"type": "integer", "minimum": 0, "maximum": 6, "description": "Épaisseur du trait : cran 1 (le plus fin) à 6 ; 0 = comme le schéma (voir reglages_schema)."});
    let port = json!({"description": "Connecteur : un n° (sortie de 'de', entrée de 'vers' ; à défaut l'autre côté) ou un texte « NET 2 », « OUT 3 », « IN 1 » (NET = port réseau, en haut de l'objet).", "anyOf": [{"type": "integer", "minimum": 1}, {"type": "string"}]});
    let pointes = json!({"type": "string", "enum": ["fin", "deux", "aucune"]});
    let with = |base: Value, extra: &Value| {
        let mut b = base;
        if let (Some(o), Some(e)) = (b.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        b
    };
    json!([
        {
            "name": "schema_creer",
            "title": "Créer un schéma",
            "description": "Crée un fichier .board vide. Refuse d'écraser un fichier existant sauf avec ecraser=true.",
            "inputSchema": {"type": "object", "properties": {"fichier": fichier, "ecraser": {"type": "boolean"}}, "required": ["fichier"]}
        },
        {
            "name": "schema_lire",
            "title": "Lire un schéma",
            "description": "Décrit un schéma : blocs (identifiant, sorte, texte, position, taille, couleur, fiche ; lignes et sens des points d'éclatement et des renvois), flèches (de, vers, étiquette, fiche), contenu des tableaux, alertes réseau, et trajets : chaque fil suivi à travers les points d'éclatement et les renvois, de l'appareil d'où il part à celui où il arrive (« MP1 · paires 9-12 · 4 fils : Patch OUT 9-12 → Ampli IN 1-4 »).",
            "inputSchema": {"type": "object", "properties": {"fichier": fichier}, "required": ["fichier"]},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "bibliotheque_lister",
            "title": "Objets de la bibliothèque",
            "description": "Liste les objets de la bibliothèque SKEMZ (symboles d'appareils : caméras, mélangeur, matrice, projecteurs…), par dossier (« Son › Micros » pour un sous-dossier). Un objet qui a une fiche type (rangée dans son image : fabricant, modèle, connecteurs, cartes réseau) la montre entre parenthèses ; objet_ajouter la donne à l'objet posé. categorie = ne lister qu'un dossier, sous-dossiers compris (« Son », « Son/Micros »).",
            "inputSchema": {"type": "object", "properties": {"categorie": {"type": "string", "description": "Dossier de la bibliothèque, ex. « Son » ou « Son/Micros » (« › » accepté)."}}},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "objet_ajouter",
            "title": "Poser un objet de la bibliothèque",
            "description": "Pose le symbole d'un appareil de la bibliothèque (nom exact ou partiel, voir bibliotheque_lister). Le symbole reçoit une fiche : modèle = nom de l'objet, nom par défaut « Modèle N » affiché dessous. legende remplace ce nom (ex. « Cam cour »). Renvoie l'identifiant du symbole.",
            "inputSchema": {"type": "object", "properties": with(json!({"fichier": fichier, "objet": {"type": "string"}, "legende": {"type": "string"}}), &placement), "required": ["fichier", "objet"]}
        },
        {
            "name": "bloc_ajouter",
            "title": "Ajouter un bloc",
            "description": "Ajoute un post-it, un rectangle, une ellipse ou un texte. fond=true pour une zone de fond (« Régie », « Plateau ») sur laquelle on pose des objets : on ne peut pas y accrocher de lien et les liens la traversent ; la poser avant les objets ou l'envoyer à l'arrière-plan. Aussi : eclatement (point où les paires d'un multi partent en branches vers plusieurs machines ; lignes = nombre de paires) et renvoi (étiquette de renvoi : texte = son nom ; le câble s'arrête à l'étiquette de sortie et reprend, sans trait entre les deux, à l'étiquette d'entrée du même nom, entree=true). Sans lignes, ils prennent le nombre de câbles du premier lien qui y arrive. Le plus simple reste de couper un lien existant (modifier : diviser, renvoi). Renvoie son identifiant.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "fichier": fichier,
                "sorte": {"type": "string", "enum": ["postit", "rectangle", "ellipse", "texte", "eclatement", "renvoi"]},
                "texte": {"type": "string"},
                "fond": {"type": "boolean"},
                "entree": {"type": "boolean", "description": "renvoi : étiquette d'entrée (le câble reprend ici) ; sinon de sortie (il s'arrête ici)."},
                "lignes": {"type": "integer", "minimum": 1, "maximum": 999, "description": "eclatement, renvoi : nombre de paires (lignes)."},
                "couleur": couleur,
                "largeur": {"type": "number"},
                "hauteur": {"type": "number"}
            }), &placement), "required": ["fichier", "sorte"]}
        },
        {
            "name": "tableau_ajouter",
            "title": "Ajouter un tableau",
            "description": "Ajoute un tableau. lignes = liste de lignes, chacune liste de cases (texte). Une case qui commence par = est une formule : =B2*C2, =SOMME(C2:C8), MOYENNE, MIN, MAX, NB ; colonnes en lettres, lignes à partir de 1, en-tête compris.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "fichier": fichier,
                "lignes": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}},
                "en_tete": {"type": "boolean", "description": "Première ligne en titres (défaut : oui)."},
                "couleur": couleur
            }), &placement), "required": ["fichier", "lignes"]}
        },
        {
            "name": "relier",
            "title": "Relier deux blocs",
            "description": "Trace un lien d'un bloc vers un autre ; le tracé évite les autres blocs. etiquette = texte sur le lien (type de signal, câble…). pointes : fin (flèche, par défaut : le signal va de 'de' vers 'vers'), deux (dans les deux sens), aucune (lien sans sens : réseau Ethernet, alimentation, intercom…). pointilles = trait en pointillés (sans fil, secours). Si un objet a des connecteurs (fiche : entrees, sorties, ports réseau), le lien s'accroche à la première sortie libre de 'de' et à la première entrée libre de 'vers', ou aux connecteurs donnés ; entre un appareil et un switch (un objet qui n'a que des ports réseau), il va de port réseau à port réseau, sans pointe. 'de' ou 'vers' peut être un point d'éclatement ou une étiquette de renvoi (voir modifier : diviser, renvoi) : le lien est alors une branche du même câble (même famille, même couleur) ; il prend les paires données par port_depart / port_arrivee (« 9-12 », retirées des autres branches, leur nombre fait la quantité), sinon les paires libres. Un câble arrive sur l'étiquette de sortie d'un renvoi et repart de son étiquette d'entrée. Renvoie l'identifiant du lien.",
            "inputSchema": {"type": "object", "properties": {"fichier": fichier, "de": id, "vers": id, "etiquette": {"type": "string"}, "pointes": pointes, "pointilles": {"type": "boolean"}, "epaisseur": epaisseur, "quantite": {"type": "integer", "minimum": 1, "description": "Nombre de câbles que représente ce lien (ex. 10 pour un multipaire) : un seul trait barré et numéroté."}, "port_depart": port, "port_arrivee": port}, "required": ["fichier", "de", "vers"]}
        },
        {
            "name": "modifier",
            "title": "Modifier un bloc ou une flèche",
"description": "Change le texte, la couleur, la position, la taille, l'opacité (0 à 100), l'ordre des calques ou fond (zone de fond : pas de lien accroché, les liens la traversent) d'un bloc ; remplacer_par = nom d'un objet de la bibliothèque (ou « rectangle ») : change l'apparence de l'objet en gardant ses liens, sa fiche et ses connecteurs ; pour un lien : etiquette, pointes, pointilles, epaisseur, inverser (échange départ et arrivée), port_depart / port_arrivee (n° du connecteur de sortie / d'entrée, à partir de 1 ; sur un point d'éclatement ou un renvoi : les paires, « 9-12 »), numeroter (lien de plusieurs câbles : numéro de chaque fil aux deux bouts, en peigne ; pour tout le câble), position_etiquette (0 = au départ, 1 = à l'arrivée, 0.5 = au milieu). Couper un lien : diviser = arrivee (pieuvre : un point d'éclatement près de l'arrivée ; relier ensuite ce point à d'autres machines avec port_depart = leurs paires, ex. « 9-12 ») ou depart (plusieurs câbles se rassemblent en un multi : relier d'autres sources au point avec port_arrivee = leurs paires) ; renvoi = nom (vide : le repère du lien) : le lien s'arrête sur une étiquette de sortie et reprend plus loin sur une étiquette d'entrée du même nom, sans trait entre les deux (pour alléger un schéma chargé ; placer ensuite les étiquettes avec x / y). Point d'éclatement ou étiquette de renvoi : lignes (nombre de paires), texte (nom du renvoi : ses autres étiquettes suivent), sens (sortie / entree, seulement sans lien), recoudre = true (retire le point ou le renvoi et recoud le lien, s'il n'en coupe qu'un).",
            "inputSchema": {"type": "object", "properties": {
                "fichier": fichier,
                "id": id,
                "texte": {"type": "string"},
                "remplacer_par": {"type": "string", "description": "objet de la bibliothèque, ou « rectangle »"},
                "etiquette": {"type": "string"},
                "pointes": pointes,
                "pointilles": {"type": "boolean"},
                "epaisseur": epaisseur,
                "inverser": {"type": "boolean"},
                "numeroter": {"type": "boolean"},
                "position_etiquette": {"type": "number", "minimum": 0, "maximum": 1},
                "diviser": {"type": "string", "enum": ["arrivee", "depart"]},
                "renvoi": {"type": "string", "description": "nom du renvoi (vide : le repère du lien)"},
                "lignes": {"type": "integer", "minimum": 1, "maximum": 999},
                "sens": {"type": "string", "enum": ["sortie", "entree"]},
                "recoudre": {"type": "boolean"},
                "fond": {"type": "boolean"},
                "port_depart": port,
                "port_arrivee": port,
                "couleur": couleur,
                "x": {"type": "number"}, "y": {"type": "number"},
                "largeur": {"type": "number"}, "hauteur": {"type": "number"},
                "opacite_fond": {"type": "number", "minimum": 0, "maximum": 100},
                "opacite_contour": {"type": "number", "minimum": 0, "maximum": 100},
                "opacite_texte": {"type": "number", "minimum": 0, "maximum": 100},
                "ordre": {"type": "string", "enum": ["premier_plan", "avancer", "reculer", "arriere_plan"]}
            }, "required": ["fichier", "id"]}
        },
        {
            "name": "fiche_modifier",
            "title": "Remplir la fiche d'un objet ou d'une flèche",
            "description": "Fiche d'un objet : nom, fabricant, modele, emplacement, entrees / sorties (nombre de connecteurs numérotés, dessinés à gauche / à droite ; l'objet s'agrandit s'il le faut), ports_reseau (prises réseau dessinées en haut ; vide = une par carte réseau), serie, prix (CHF HT), notes. Réseau : un appareil a une ou plusieurs cartes réseau (Dante primaire et secondaire, contrôle…). cartes = liste qui REMPLACE toutes les cartes, chacune {nom, reseau (nom du réseau : une IP n'est en double qu'à l'intérieur d'un même réseau), ip, masque (255.255.255.0 ou /24), passerelle, dns (adresses séparées par des virgules), vlan, mac, ports (n° TCP/UDP : « 53000/udp, 80/tcp »), afficher: [clés montrées sur le schéma]} ; cartes = [] retire toutes les cartes. Raccourci pour une seule carte : ip, masque, passerelle, dns, vlan, mac dans champs / afficher / masquer s'appliquent à la carte 1. Fiche d'une flèche : famille (une des familles de câbles du schéma, voir reglages_schema : Vidéo, Son primaire, Son secondaire, Réseau, DMX, Alimentation… ; donne la couleur du lien), quantite (nombre de câbles), port_depart, port_arrivee (texte libre, sinon le connecteur où le lien est accroché ; sur un objet à connecteurs, une liste de numéros « 1-4, 7, 9-13 » branche les câbles sur ces connecteurs-là, autant que de câbles, dessinés en éventail ; sur un point d'éclatement ou un renvoi, les paires « 9-12 », retirées des autres branches, et leur nombre fait la quantité), cable, longueur, repere, notes. La famille s'applique à tout le câble (branches d'une pieuvre, morceaux d'un renvoi). Un point d'éclatement ou un renvoi n'a pas de fiche. champs = {cle: valeur} (valeur vide = effacer). afficher / masquer = clés à montrer ou non sur le schéma. Les valeurs mal formées (IP, masque, MAC, prix) sont refusées. Renvoie la fiche et les alertes réseau (IP en double, passerelle hors réseau).",
            "inputSchema": {"type": "object", "properties": {
                "fichier": fichier,
                "id": id,
                "champs": {"type": "object", "additionalProperties": {"type": "string"}},
                "afficher": {"type": "array", "items": {"type": "string"}},
                "masquer": {"type": "array", "items": {"type": "string"}},
                "compter": {"type": "boolean", "description": "Objet compté dans la liste du matériel (false : instrument d'un musicien, matériel prêté…)."},
                "cartes": {"type": "array", "items": {"type": "object", "properties": {
                    "nom": {"type": "string"}, "reseau": {"type": "string"}, "ip": {"type": "string"}, "masque": {"type": "string"},
                    "passerelle": {"type": "string"}, "dns": {"type": "string"}, "vlan": {"type": "string"}, "mac": {"type": "string"},
                    "ports": {"type": "string", "description": "Ports TCP/UDP : « 53000/udp, 80/tcp » (OSC, web…)"},
                    "afficher": {"type": "array", "items": {"type": "string"}}
                }}}
            }, "required": ["fichier", "id"]}
        },
        {
            "name": "reglages_schema",
            "title": "Régler l'épaisseur des liens et la taille du texte",
            "description": "Réglages du schéma, enregistrés dans le fichier (il s'affiche et s'imprime pareil chez tout le monde). epaisseur = cran 1 (le plus fin, défaut) à 6 des liens qui n'ont pas le leur ; etiquettes = taille des étiquettes de lien ; champs = taille et gras de chaque champ affiché sous les objets : clés de la fiche (nom, fabricant, modele, emplacement, serie, prix, notes) ou carte.<clé> pour les cartes réseau (carte.nom, carte.reseau, carte.ip, carte.masque, carte.passerelle, carte.dns, carte.vlan, carte.mac, carte.ports). Tailles : petit, normal, grand, tres_grand. familles = liste qui REMPLACE les familles de câbles, chacune {nom, couleur (#rrvvbb), cables (câbles proposés)}. Sans argument : renvoie les réglages actuels.",
            "inputSchema": {"type": "object", "properties": {
                "fichier": fichier,
                "epaisseur": {"type": "integer", "minimum": 1, "maximum": 6},
                "etiquettes": {"type": "string", "enum": ["petit", "normal", "grand", "tres_grand"]},
                "champs": {"type": "object", "additionalProperties": {"type": "object", "properties": {
                    "taille": {"type": "string", "enum": ["petit", "normal", "grand", "tres_grand"]},
                    "gras": {"type": "boolean"}
                }}},
                "familles": {"type": "array", "items": {"type": "object", "properties": {
                    "nom": {"type": "string"}, "couleur": {"type": "string"}, "cables": {"type": "array", "items": {"type": "string"}}
                }, "required": ["nom"]}},
                "usine": {"type": "boolean", "description": "true : revenir aux réglages d'usine avant d'appliquer le reste"}
            }, "required": ["fichier"]}
        },
        {
            "name": "supprimer",
            "title": "Supprimer",
            "description": "Supprime des blocs (et leurs flèches) ou des flèches. Pour retirer un point d'éclatement ou un renvoi en gardant le lien : modifier avec recoudre = true.",
            "inputSchema": {"type": "object", "properties": {"fichier": fichier, "ids": {"type": "array", "items": {"type": "integer"}}}, "required": ["fichier", "ids"]},
            "annotations": {"destructiveHint": true}
        },
        {
            "name": "disposer",
            "title": "Ranger le schéma",
            "description": "Range les blocs reliés en colonnes (sens du signal de gauche à droite) ou en lignes (de haut en bas), sans chevauchement. Les légendes suivent leur symbole. À appeler après avoir posé et relié les blocs.",
            "inputSchema": {"type": "object", "properties": {"fichier": fichier, "sens": {"type": "string", "enum": ["horizontal", "vertical"]}}, "required": ["fichier"]}
        },
        {
            "name": "exporter_pdf",
            "title": "Exporter en PDF",
            "description": "Exporte le schéma en PDF vectoriel. Pages en plus, d'après les fiches : materiel (liste du matériel avec quantités et prix), connexions (liste de câblage), adresses_ip (plan d'adressage). csv=true écrit aussi ces tableaux en CSV à côté du PDF ; excel=true dans un classeur .xlsx (prix et totaux en formules, pour la compta).",
            "inputSchema": {"type": "object", "properties": {
                "fichier": fichier,
                "sortie": {"type": "string", "description": "Chemin absolu du PDF à écrire (.pdf)."},
                "papier": {"type": "string", "enum": ["ajuste", "A4", "A3"]},
                "orientation": {"type": "string", "enum": ["auto", "portrait", "paysage"]},
                "materiel": {"type": "boolean"},
                "connexions": {"type": "boolean"},
                "adresses_ip": {"type": "boolean"},
                "csv": {"type": "boolean"},
                "excel": {"type": "boolean", "description": "Écrit aussi un classeur Excel (.xlsx) à côté du PDF : un onglet par tableau, prix et totaux en formules."}
            }, "required": ["fichier", "sortie"]}
        }
    ])
}

fn call(name: &str, a: &Value) -> Result<String, String> {
    match name {
        "schema_creer" => schema_creer(a),
        "schema_lire" => schema_lire(a),
        "bibliotheque_lister" => bibliotheque_lister(a),
        "objet_ajouter" => edit(a, |b| objet_ajouter(b, a)),
        "bloc_ajouter" => edit(a, |b| bloc_ajouter(b, a)),
        "tableau_ajouter" => edit(a, |b| tableau_ajouter(b, a)),
        "relier" => edit(a, |b| relier(b, a)),
        "reglages_schema" => edit(a, |b| reglages_schema(b, a)),
        "modifier" => edit(a, |b| modifier(b, a)),
        "supprimer" => edit(a, |b| supprimer(b, a)),
        "fiche_modifier" => edit(a, |b| fiche_modifier(b, a)),
        "disposer" => edit(a, |b| disposer(b, a)),
        "exporter_pdf" => exporter_pdf(a),
        _ => Err(format!("Outil inconnu : {name}")),
    }
}

// ---------------------------------------------------------------- Arguments

fn s<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}

fn f(a: &Value, k: &str) -> Option<f32> {
    a.get(k).and_then(Value::as_f64).map(|v| v as f32).filter(|v| v.is_finite())
}

fn id_arg(a: &Value, k: &str) -> Result<Id, String> {
    a.get(k).and_then(Value::as_u64).ok_or_else(|| format!("« {k} » : identifiant (nombre entier) attendu"))
}

/// Chemin donné par l'agent : absolu (ou ~), avec l'extension attendue.
fn path_arg(a: &Value, k: &str, ext: &str) -> Result<PathBuf, String> {
    let raw = s(a, k).ok_or_else(|| format!("« {k} » manquant"))?;
    let p = match raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        Some(rest) => files::home().join(rest),
        None => PathBuf::from(raw),
    };
    if !p.is_absolute() {
        return Err(format!("« {k} » doit être un chemin absolu ({raw})"));
    }
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        return Err(format!("« {k} » doit finir par .{ext} ({raw})"));
    }
    allowed(&p)?;
    Ok(p)
}

fn color_arg(a: &Value) -> Result<Option<[u8; 4]>, String> {
    let Some(name) = s(a, "couleur") else { return Ok(None) };
    crate::app::PALETTE
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, c)| Some(*c))
        .ok_or_else(|| format!("Couleur inconnue : {name}"))
}

fn color_name(c: [u8; 4]) -> String {
    crate::app::PALETTE.iter().find(|(_, p)| *p == c).map(|(n, _)| n.to_lowercase()).unwrap_or_else(|| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Sticky => "postit",
        Kind::Rect => "rectangle",
        Kind::Ellipse => "ellipse",
        Kind::Text => "texte",
        Kind::Image => "image",
        Kind::Table => "tableau",
        Kind::Eclatement => "eclatement",
        Kind::Renvoi => "renvoi",
    }
}

// ---------------------------------------------------------------- Fichier

/// Charge le schéma, applique `f`, enregistre si tout s'est bien passé.
fn edit(a: &Value, f: impl FnOnce(&mut Board) -> Result<String, String>) -> Result<String, String> {
    let path = path_arg(a, "fichier", "board")?;
    let mut b = files::load(&path)?;
    let msg = f(&mut b)?;
    files::write_atomic(&path, &b.to_json()).map_err(|e| format!("Enregistrement impossible : {e}"))?;
    Ok(msg)
}

fn schema_creer(a: &Value) -> Result<String, String> {
    let path = path_arg(a, "fichier", "board")?;
    if path.exists() && a.get("ecraser").and_then(Value::as_bool) != Some(true) {
        return Err(format!("{} existe déjà (ecraser=true pour le remplacer)", path.display()));
    }
    // Avec les réglages que l'utilisateur a choisis pour ses nouveaux schémas.
    let b = Board { reglages: crate::reglages::load_mine(), ..Board::default() };
    files::write_atomic(&path, &b.to_json()).map_err(|e| format!("Création impossible : {e}"))?;
    Ok(format!("Schéma créé : {}", path.display()))
}

fn schema_lire(a: &Value) -> Result<String, String> {
    let path = path_arg(a, "fichier", "board")?;
    let b = files::load(&path)?;
    let blocs: Vec<Value> = b
        .nodes
        .iter()
        .map(|n| {
            let mut v = json!({
                "id": n.id,
                "sorte": kind_name(n.kind),
                "x": n.rect.min.x.round(), "y": n.rect.min.y.round(),
                "largeur": n.rect.width().round(), "hauteur": n.rect.height().round(),
            });
            if !n.text.is_empty() {
                v["texte"] = json!(n.text);
            }
            if n.kind != Kind::Image {
                v["couleur"] = json!(color_name(n.color));
            }
            if let Some(t) = &n.table {
                v["lignes"] = json!(t.cells);
                v["valeurs"] = json!(t.evaluate().iter().map(|r| r.iter().map(|c| c.text.clone()).collect::<Vec<_>>()).collect::<Vec<_>>());
            }
            if let Some(fi) = &n.fiche {
                v["fiche"] = fiche_json(fi);
                v["nom"] = json!(fi.name());
            }
            if n.fond {
                v["fond"] = json!(true);
            }
            if !n.opacity.is_opaque() {
                v["opacite"] = json!({"fond": (n.opacity.fill * 100.0).round(), "contour": (n.opacity.stroke * 100.0).round(), "texte": (n.opacity.text * 100.0).round()});
            }
            if n.kind.is_passage() {
                v["lignes"] = json!(n.lignes);
                if n.kind == Kind::Renvoi {
                    v["sens"] = json!(if n.entree { "entree" } else { "sortie" });
                    if let Some((h, true)) = b.renvoi_hint(n.id) {
                        v["alerte"] = json!(h);
                    }
                }
            }
            v
        })
        .collect();
    let fleches: Vec<Value> = b
        .edges
        .iter()
        .map(|e| {
            let mut v = json!({"id": e.id, "de": e.from.node_id(), "vers": e.to.node_id()});
            for (key, start) in [("port_depart", true), ("port_arrivee", false)] {
                let p = fiche::port_text_on(&b, e, start);
                if !p.is_empty() {
                    v[key] = json!(p);
                }
            }
            if e.quantity() > 1 {
                v["quantite"] = json!(e.quantity());
            }
            if !e.label.is_empty() {
                v["etiquette"] = json!(e.label);
            }
            if let Some(fi) = &e.fiche {
                v["fiche"] = fiche_json(fi);
            }
            match e.heads {
                Heads::End => {}
                Heads::Both => v["pointes"] = json!("deux"),
                Heads::None => v["pointes"] = json!("aucune"),
            }
            if e.dashed {
                v["pointilles"] = json!(true);
            }
            if e.numeroter {
                v["numeroter"] = json!(true);
            }
            if let Some(t) = e.label_t {
                v["position_etiquette"] = json!((t * 100.0).round() / 100.0);
            }
            if let Some(w) = e.epaisseur {
                v["epaisseur"] = json!(w + 1);
            }
            v
        })
        .collect();
    let mut out = json!({"fichier": path.display().to_string(), "blocs": blocs, "fleches": fleches, "ordre_des_calques": "les derniers blocs de la liste sont devant"});
    if !b.reglages.is_default() {
        out["reglages"] = reglages_json(&b.reglages);
    }
    let alerts: Vec<String> = fiche::network_remarks(&b).into_iter().filter_map(|(id, r)| Some(format!("{} (id {id}) : {}", fiche::node_name(b.node(id)?), r.join(" ; ")))).collect();
    if !alerts.is_empty() {
        out["alertes_reseau"] = json!(alerts);
    }
    let paths = trajets(&b);
    if !paths.is_empty() {
        out["trajets"] = json!(paths);
    }
    Ok(serde_json::to_string_pretty(&out).unwrap_or_default())
}

/// Fils suivis à travers les points d'éclatement et les renvois, comme le
/// tableau des connexions (vide s'il n'y en a pas).
fn trajets(b: &Board) -> Vec<String> {
    let rep = fiche::connections(b);
    let col = |name: &str| rep.headers.iter().position(|h| *h == name);
    let (Some(de), Some(pa), Some(qt)) = (col("De"), col("Paires"), col("Qté")) else { return Vec::new() };
    rep.rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let get = |k: usize| r.get(k).map(|v| v.trim()).unwrap_or("");
            let both = |a: &str, p: &str| if p.is_empty() { a.to_string() } else { format!("{a} {p}") };
            let mut t = String::new();
            if !get(0).is_empty() {
                t.push_str(&format!("{} · ", get(0)));
            }
            if !get(pa).is_empty() {
                t.push_str(&format!("paires {} · ", get(pa)));
            }
            let n = get(qt);
            t.push_str(&format!("{n} {} : {} → {}", if n == "1" { "fil" } else { "fils" }, both(get(de), get(de + 1)), both(get(de + 2), get(de + 3))));
            if rep.flagged.contains(&i) {
                t.push_str(" (à vérifier)");
            }
            t
        })
        .collect()
}

fn library_items() -> (PathBuf, Vec<library::Item>) {
    let app_dir = files::app_dir();
    let dir = library::current_dir(&app_dir);
    // Comme l'app : les symboles de départ arrivent dans le dossier par défaut.
    if !library::is_custom(&app_dir) {
        let _ = library::seed(&app_dir, &dir);
    }
    let items = library::scan(&dir);
    (dir, items)
}

fn bibliotheque_lister(a: &Value) -> Result<String, String> {
    let (dir, mut items) = library_items();
    if items.is_empty() {
        return Ok(format!("Bibliothèque vide ({})", dir.display()));
    }
    if let Some(asked) = s(a, "categorie").map(str::trim).filter(|c| !c.is_empty()) {
        // « Son › Micros » comme « Son/Micros », sans tenir compte des majuscules.
        let want = asked.split(['/', '›']).map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/").to_lowercase();
        let cats = library::categories(&items);
        let Some(found) = cats.iter().map(|c| c.0.clone()).find(|c| c.to_lowercase() == want) else {
            let names: Vec<String> = cats.iter().map(|c| library::category_label(&c.0)).collect();
            return Err(format!("Pas de dossier « {asked} » dans la bibliothèque. Dossiers : {}", names.join(", ")));
        };
        items.retain(|it| library::in_category(&it.category, &found));
    }
    let mut by_cat: Vec<(String, Vec<String>)> = Vec::new();
    for it in items {
        let cat = library::category_label(&it.category);
        // Un symbole qui a une fiche type : son résumé entre parenthèses.
        let name = match crate::fiche_type::read(&it.path) {
            Some(m) => format!("{} ({})", it.name, crate::fiche_type::summary(&m)),
            None => it.name,
        };
        match by_cat.iter_mut().find(|(c, _)| *c == cat) {
            Some((_, v)) => v.push(name),
            None => by_cat.push((cat, vec![name])),
        }
    }
    let lines: Vec<String> = by_cat.iter().map(|(c, v)| format!("{c} : {}", v.join(", "))).collect();
    Ok(lines.join("\n"))
}

// ---------------------------------------------------------------- Placement

fn side_arg(a: &Value) -> Result<Side, String> {
    Ok(match s(a, "cote").unwrap_or("droite") {
        "droite" => Side::Right,
        "gauche" => Side::Left,
        "haut" => Side::Top,
        "bas" => Side::Bottom,
        o => return Err(format!("Côté inconnu : {o}")),
    })
}

/// Rectangle d'un nouveau bloc de taille `size` selon les arguments de placement.
fn place(b: &Board, a: &Value, size: Vec2) -> Result<Rect, String> {
    if a.get("a_cote_de").is_some() {
        let id = id_arg(a, "a_cote_de")?;
        return b.next_slot(id, side_arg(a)?, GAP, size).ok_or_else(|| format!("Bloc {id} introuvable"));
    }
    if let (Some(x), Some(y)) = (f(a, "x"), f(a, "y")) {
        return Ok(Rect::from_min_size(pos2(x, y), size));
    }
    // Sans indication : à droite de tout ce qui existe.
    let bbox = b.nodes.iter().fold(Rect::NOTHING, |r, n| r.union(n.rect));
    Ok(if bbox.is_finite() { Rect::from_min_size(pos2(bbox.max.x + GAP, bbox.min.y), size) } else { Rect::from_min_size(Pos2::ZERO, size) })
}

/// Objet de la bibliothèque désigné par son nom (exact, sinon partiel unique).
fn library_item(want: &str) -> Result<library::Item, String> {
    let want = want.trim().to_lowercase();
    let (_, items) = library_items();
    let exact: Vec<&library::Item> = items.iter().filter(|i| i.name.to_lowercase() == want).collect();
    let partial: Vec<&library::Item> = items.iter().filter(|i| i.name.to_lowercase().contains(&want)).collect();
    let item = match (exact.as_slice(), partial.as_slice()) {
        ([one, ..], _) => *one,
        ([], [one]) => *one,
        ([], []) => return Err(format!("Aucun objet « {want} » dans la bibliothèque (voir bibliotheque_lister)")),
        ([], many) => {
            return Err(format!("Plusieurs objets correspondent à « {want} » : {}", many.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ")));
        }
    };
    Ok(item.clone())
}

fn objet_ajouter(b: &mut Board, a: &Value) -> Result<String, String> {
    let item = library_item(s(a, "objet").ok_or("« objet » manquant")?)?;
    let im = images::import_file(&item.path)?;
    let size = images::initial_size(im.size, LIB_MAX);
    let rect = place(b, a, size)?;
    let key = b.add_asset(&im.bytes, im.mime);
    let id = b.add_image(key, rect);
    let model = crate::fiche_type::read(&item.path);
    let mut fi = fiche::for_library_object(b, &item.name, &item.category, model.as_ref());
    if let Some(text) = s(a, "legende") {
        fi.set("nom", text);
    }
    let name = fi.name();
    let n = b.node_mut(id).expect("vient d'être créée");
    n.fiche = Some(fi);
    n.fit_ports();
    let with = model.map(|m| format!(" ; fiche type : {}", crate::fiche_type::summary(&m))).unwrap_or_default();
    Ok(format!("Objet « {} » posé : id {id}, nom « {name} »{with}", item.name))
}

fn bloc_ajouter(b: &mut Board, a: &Value) -> Result<String, String> {
    let kind = match s(a, "sorte").unwrap_or("rectangle") {
        "postit" => Kind::Sticky,
        "rectangle" => Kind::Rect,
        "ellipse" => Kind::Ellipse,
        "texte" => Kind::Text,
        "eclatement" | "éclatement" => return passage_ajouter(b, Kind::Eclatement, a),
        "renvoi" => return passage_ajouter(b, Kind::Renvoi, a),
        o => return Err(format!("Sorte inconnue : {o}")),
    };
    let d = kind.default_size();
    let size = vec2(f(a, "largeur").unwrap_or(d.x).max(20.0), f(a, "hauteur").unwrap_or(d.y).max(20.0));
    let rect = place(b, a, size)?;
    let color = color_arg(a)?.unwrap_or(if kind == Kind::Text { crate::app::DEFAULT_TEXT_COLOR } else { crate::app::PALETTE[0].1 });
    let id = b.add_node(kind, rect, color);
    let n = b.node_mut(id).expect("vient d'être créée");
    n.text = s(a, "texte").unwrap_or("").to_string();
    n.fond = kind != Kind::Text && a.get("fond").and_then(Value::as_bool).unwrap_or(false);
    if n.fond {
        b.reorder(&[id], Order::Back);
    }
    Ok(format!("Bloc {} ajouté : id {id}", kind_name(kind)))
}

/// Nombre de lignes demandé (1 à 999).
fn lignes_arg(a: &Value) -> Result<Option<u16>, String> {
    match a.get("lignes") {
        None => Ok(None),
        Some(v) => v.as_u64().filter(|n| (1..=999).contains(n)).map(|n| Some(n as u16)).ok_or_else(|| "lignes : de 1 à 999".to_string()),
    }
}

/// Point d'éclatement ou étiquette de renvoi posés seuls.
fn passage_ajouter(b: &mut Board, kind: Kind, a: &Value) -> Result<String, String> {
    for k in ["largeur", "hauteur", "fond"] {
        if a.get(k).is_some() {
            return Err(format!("{k} : pas pour un point d'éclatement ou une étiquette de renvoi (sa taille suit son nom)"));
        }
    }
    let lignes = lignes_arg(a)?;
    if kind == Kind::Eclatement {
        if s(a, "texte").is_some_and(|t| !t.trim().is_empty()) {
            return Err("Un point d'éclatement n'a pas de texte (le nom du câble est sur ses liens : repere)".into());
        }
        let color = color_arg(a)?.unwrap_or(crate::app::DEFAULT_TEXT_COLOR);
        let rect = place(b, a, vec2(crate::board::ECLATEMENT_SIZE, crate::board::ECLATEMENT_SIZE))?;
        let id = b.add_node(kind, rect, color);
        b.node_mut(id).expect("vient d'être créé").lignes = lignes.unwrap_or(0);
        return Ok(format!("Point d'éclatement ajouté : id {id}"));
    }
    let name = s(a, "texte").map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| b.free_renvoi_name(""));
    let entree = a.get("entree").and_then(Value::as_bool).unwrap_or(false);
    // Une étiquette de plus pour un renvoi qui existe : sa couleur et ses lignes.
    let same = b.renvoi_tags(&name).first().map(|t| (t.color, t.lignes));
    let color = color_arg(a)?.or(same.map(|s| s.0)).unwrap_or(crate::app::DEFAULT_TEXT_COLOR);
    let rect = place(b, a, crate::passage::renvoi_size(&name))?;
    let id = b.add_node(kind, rect, color);
    let n = b.node_mut(id).expect("vient d'être créée");
    n.text = name.clone();
    n.entree = entree;
    n.style.bold = true;
    n.lignes = same.map_or(0, |s| s.1);
    if let Some(l) = lignes {
        let used = b.lines_in_use(id);
        if l < used {
            return Err(format!("lignes : des liens du renvoi « {name} » sont branchés jusqu'à la ligne {used}"));
        }
        b.set_lignes(id, l);
    }
    let mut msg = format!("Étiquette {} du renvoi « {name} » ajoutée : id {id}", if entree { "d'entrée" } else { "de sortie" });
    if b.renvoi_partners(id).is_empty() {
        msg.push_str(&format!(" ; il lui faut une étiquette {} du même nom", if entree { "de sortie" } else { "d'entrée" }));
    }
    Ok(msg)
}

fn tableau_ajouter(b: &mut Board, a: &Value) -> Result<String, String> {
    let rows = a.get("lignes").and_then(Value::as_array).ok_or("« lignes » : liste de lignes attendue")?;
    let grid: Vec<Vec<String>> = rows
        .iter()
        .map(|r| r.as_array().map(|c| c.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect()).unwrap_or_default())
        .collect();
    if grid.is_empty() || grid.iter().all(|r| r.is_empty()) {
        return Err("Tableau vide".into());
    }
    let mut t = Table::from_grid(grid.clone(), 120.0, ROW_H);
    // Largeur d'après ce qui s'affiche (le résultat d'une formule, pas la formule).
    let shown = t.evaluate();
    for c in 0..t.n_cols() {
        let chars = shown.iter().filter_map(|r| r.get(c)).map(|v| v.text.lines().map(|l| l.chars().count()).max().unwrap_or(0)).max().unwrap_or(0);
        t.cols[c] = (chars as f32 * 8.2 + 2.0 * table::PAD_X + 8.0).clamp(64.0, 280.0);
    }
    t.header = a.get("en_tete").and_then(Value::as_bool).unwrap_or(true);
    let rect = place(b, a, t.size())?;
    let id = b.add_table(rect.min, t, color_arg(a)?.unwrap_or(crate::app::PALETTE[0].1));
    Ok(format!("Tableau ajouté : id {id} ({} ligne(s))", grid.len()))
}

/// Épaisseur demandée : absente → None ; 0 → Some(None) (comme le
/// schéma) ; 1 à 6 → Some(Some(cran)).
fn width_arg(a: &Value) -> Result<Option<Option<u8>>, String> {
    match a.get("epaisseur") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_u64() {
            Some(0) => Ok(Some(None)),
            Some(n @ 1..=6) => Ok(Some(Some(n as u8 - 1))),
            _ => Err("epaisseur : 1 (le plus fin) à 6, ou 0 pour suivre le schéma".into()),
        },
    }
}

const TAILLES: [&str; 4] = ["petit", "normal", "grand", "tres_grand"];

fn taille_arg(v: &Value, what: &str) -> Result<u8, String> {
    let t = v.as_str().unwrap_or_default().trim().to_lowercase().replace(['é', 'è'], "e").replace([' ', '-'], "_");
    match t.as_str() {
        "petit" | "petite" => Ok(0),
        "normal" | "normale" => Ok(1),
        "grand" | "grande" => Ok(2),
        "tres_grand" | "tres_grande" => Ok(3),
        _ => Err(format!("{what} : petit, normal, grand ou tres_grand")),
    }
}

fn reglages_json(r: &crate::reglages::Reglages) -> Value {
    let champs: serde_json::Map<String, Value> =
        r.champs.iter().map(|(k, s)| (k.clone(), json!({"taille": TAILLES[(s.taille as usize).min(3)], "gras": s.gras}))).collect();
    let familles: Vec<Value> = r
        .familles
        .iter()
        .map(|f| json!({"nom": f.nom, "couleur": format!("#{:02x}{:02x}{:02x}", f.couleur[0], f.couleur[1], f.couleur[2]), "cables": f.cables}))
        .collect();
    json!({"epaisseur": r.epaisseur + 1, "etiquettes": TAILLES[(r.etiquettes as usize).min(3)], "champs": champs, "familles": familles})
}

fn reglages_schema(b: &mut Board, a: &Value) -> Result<String, String> {
    let mut r = if a.get("usine").and_then(Value::as_bool) == Some(true) { crate::reglages::Reglages::default() } else { b.reglages.clone() };
    if let Some(v) = a.get("epaisseur") {
        match v.as_u64() {
            Some(n @ 1..=6) => r.epaisseur = n as u8 - 1,
            _ => return Err("epaisseur : 1 (le plus fin) à 6".into()),
        }
    }
    if let Some(v) = a.get("etiquettes") {
        r.etiquettes = taille_arg(v, "etiquettes")?;
    }
    if let Some(champs) = a.get("champs").and_then(Value::as_object) {
        let known = |k: &str| match k.strip_prefix("carte.") {
            Some(c) => fiche::CARD_FIELDS.iter().any(|d| d.key == c),
            None => fiche::NODE_FIELDS.iter().any(|d| d.key == k && d.sort != fiche::Sort::Count),
        };
        for (k, v) in champs {
            if !known(k) {
                return Err(format!("champ inconnu : {k} (clés de la fiche, ou carte.ip, carte.vlan…)"));
            }
            let mut st = r.style(k);
            if let Some(t) = v.get("taille") {
                st.taille = taille_arg(t, k)?;
            }
            if let Some(g) = v.get("gras").and_then(Value::as_bool) {
                st.gras = g;
            }
            r.set_style(k, st);
        }
    }
    if let Some(list) = a.get("familles") {
        let list = list.as_array().ok_or("familles : liste attendue")?;
        let mut fams = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let nom = item.get("nom").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| format!("famille {} : nom manquant", i + 1))?;
            let hexa = item.get("couleur").and_then(Value::as_str).unwrap_or("#6e737d").trim().trim_start_matches('#');
            let px = |k: usize| hexa.get(k..k + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
            let couleur = match (hexa.len(), px(0), px(2), px(4)) {
                (6, Some(r), Some(g), Some(bl)) => [r, g, bl, 255],
                _ => return Err(format!("famille « {nom} » : couleur attendue au format #rrvvbb")),
            };
            let cables = item.get("cables").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_str).map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()).unwrap_or_default();
            fams.push(crate::reglages::Famille { nom: nom.to_string(), couleur, cables });
        }
        r.familles = fams;
    }
    b.reglages = r;
    Ok(format!("Réglages du schéma : {}", reglages_json(&b.reglages)))
}

fn relier(b: &mut Board, a: &Value) -> Result<String, String> {
    let (from, to) = (id_arg(a, "de")?, id_arg(a, "vers")?);
    for id in [from, to] {
        match b.node(id) {
            None => return Err(format!("Bloc {id} introuvable")),
            Some(n) if n.fond => return Err(format!("Le bloc {id} est un fond : on n'y accroche pas de lien")),
            _ => {}
        }
    }
    if from == to {
        return Err("Une flèche relie deux blocs différents".into());
    }
    if let Some(msg) = b.passage_direction_error(End::Node(from), End::Node(to)) {
        return Err(msg);
    }
    let asked = heads_arg(a)?;
    // Branche d'un point d'éclatement ou d'un renvoi : même câble que celui
    // qui y arrive (allure, famille, couleur).
    let parent = [from, to].into_iter().find(|id| b.is_passage(*id)).and_then(|p| b.cable_parent(p)).and_then(|p| b.edge(p)).cloned();
    let heads = asked.or(parent.as_ref().map(|p| p.heads)).unwrap_or_default();
    let family = parent.as_ref().and_then(|p| p.fiche.as_ref()).map(|f| f.get("famille").to_string()).filter(|f| b.reglages.famille(f).is_some());
    let color = parent.as_ref().map_or(crate::app::DEFAULT_TEXT_COLOR, |p| p.color);
    let width = width_arg(a)?;
    let id = b.add_edge(End::Node(from), End::Node(to), color, EdgeStyle::Elbow);
    let e = b.edge_mut(id).expect("vient d'être créé");
    if let Some(l) = s(a, "etiquette") {
        e.label = l.to_string();
    }
    e.heads = heads;
    e.dashed = a.get("pointilles").and_then(Value::as_bool).unwrap_or(parent.as_ref().is_some_and(|p| p.dashed));
    e.epaisseur = match width {
        Some(w) => w,
        None => parent.as_ref().and_then(|p| p.epaisseur),
    };
    if let Some(fam) = family {
        e.fiche.get_or_insert_with(Fiche::default).set("famille", &fam);
    }
    if let Some(q) = a.get("quantite").and_then(Value::as_u64).filter(|q| *q > 1) {
        e.fiche.get_or_insert_with(Fiche::default).set("quantite", &q.min(999).to_string());
    }
    b.auto_ports(id);
    set_ports(b, id, a)?;
    // Lien de réseau sans pointe demandée : un simple trait.
    let heads = if asked.is_none() && b.is_network_link(id) { Heads::None } else { heads };
    if let Some(e) = b.edge_mut(id) {
        e.heads = heads;
    }
    let sign = match heads {
        Heads::End => "→",
        Heads::Both => "↔",
        Heads::None => "—",
    };
    Ok(format!("Lien {from} {sign} {to} : id {id}{}", passage_ends(b, id)))
}

/// « ; départ : paires 9-12 » pour les bouts d'un lien posés sur un point
/// d'éclatement ou un renvoi (« paires à choisir » : à donner avec port_depart).
fn passage_ends(b: &Board, id: Id) -> String {
    let Some(e) = b.edge(id) else { return String::new() };
    let mut out = String::new();
    for (to, what) in [(false, "départ"), (true, "arrivée")] {
        if b.passage_at(e, to).is_some() {
            out.push_str(&format!(" ; {what} : {}", b.end_label(e, to).unwrap_or_default()));
            if e.ports_at(to).is_empty() {
                out.push_str(&format!(" (plus de paire libre : les donner avec {} = « 9-12 », elles sont retirées des autres branches)", if to { "port_arrivee" } else { "port_depart" }));
            }
        }
    }
    out
}

/// Accroche les bouts d'un lien aux connecteurs demandés (n° à partir de 1).
fn set_ports(b: &mut Board, edge: Id, a: &Value) -> Result<(), String> {
    for (key, start) in [("port_depart", true), ("port_arrivee", false)] {
        let Some(v) = a.get(key) else { continue };
        let e = b.edge(edge).expect("vérifié");
        // Sur un point d'éclatement ou un renvoi : des paires, comme dans la
        // fiche du lien (retirées des autres branches).
        if b.passage_at(e, !start).is_some() {
            let q = e.quantity() as u64;
            let text = match (v.as_u64(), v.as_str()) {
                (Some(0), _) => return Err(format!("{key} : paires à partir de 1")),
                (Some(n), _) if q > 1 => format!("{n}-{}", n + q - 1),
                (Some(n), _) => n.to_string(),
                (None, Some(t)) => t.trim().to_string(),
                _ => return Err(format!("{key} : n° de paire ou liste « 9-12 »")),
            };
            if crate::board::parse_port_list(crate::board::strip_line_word(&text))?.is_none() {
                return Err(format!("{key} : sur un point d'éclatement ou un renvoi, des n° de paires : « 9-12 », « 1-4, 7 »"));
            }
            if let Some(e) = b.edge_mut(edge) {
                e.fiche.get_or_insert_with(Fiche::default).set(key, &text);
            }
            b.apply_port_lists(edge)?;
            continue;
        }
        let end = if start { e.from } else { e.to };
        let node = end.node_id().ok_or_else(|| format!("{key} : ce bout n'est pas sur un objet"))?;
        let p = b.port_counts(node);
        // Un nombre (côté choisi d'office) ou « NET 2 », « OUT 3 », « IN 1 ».
        let (side, n) = if let Some(n) = v.as_u64() {
            let side = if start {
                if p.outs > 0 { PortSide::Out } else if p.ins > 0 { PortSide::In } else { PortSide::Net }
            } else if p.ins > 0 {
                PortSide::In
            } else if p.outs > 0 {
                PortSide::Out
            } else {
                PortSide::Net
            };
            (side, n)
        } else if let Some(t) = v.as_str() {
            let t = t.trim().to_uppercase();
            let (word, num) = t.split_once(char::is_whitespace).ok_or_else(|| format!("{key} : « NET 2 », « OUT 3 », « IN 1 » ou un nombre"))?;
            let side = match word {
                "NET" | "RESEAU" | "RÉSEAU" => PortSide::Net,
                "OUT" | "SORTIE" => PortSide::Out,
                "IN" | "ENTREE" | "ENTRÉE" => PortSide::In,
                _ => return Err(format!("{key} : côté inconnu « {word} » (NET, OUT ou IN)")),
            };
            (side, num.trim().parse::<u64>().map_err(|_| format!("{key} : numéro attendu après {word}"))?)
        } else {
            return Err(format!("{key} : nombre ou texte attendu"));
        };
        let count = p.count(side);
        if count == 0 {
            return Err(format!("{key} : l'objet {node} n'a pas de connecteurs {} (fiche : entrees / sorties / ports_reseau ou cartes)", side.name()));
        }
        if n == 0 || n > count as u64 {
            return Err(format!("{key} : {} 1 à {count}", side.name()));
        }
        let new = End::port(node, side, n as u16 - 1, 1);
        if let Some(e) = b.edge_mut(edge) {
            if start { e.from = new } else { e.to = new }
        }
    }
    b.sync_bus(edge);
    Ok(())
}

fn heads_arg(a: &Value) -> Result<Option<Heads>, String> {
    Ok(match s(a, "pointes") {
        None => None,
        Some("fin") => Some(Heads::End),
        Some("deux") => Some(Heads::Both),
        Some("aucune") => Some(Heads::None),
        Some(o) => return Err(format!("pointes : fin, deux ou aucune (pas « {o} »)")),
    })
}

fn modifier(b: &mut Board, a: &Value) -> Result<String, String> {
    let id = id_arg(a, "id")?;
    if b.node(id).is_none() {
        let heads = heads_arg(a)?;
        let e = b.edge_mut(id).ok_or_else(|| format!("Aucun bloc ni flèche {id}"))?;
        if let Some(l) = s(a, "etiquette").or(s(a, "texte")) {
            e.label = l.to_string();
        }
        if let Some(h) = heads {
            e.heads = h;
        }
        if let Some(d) = a.get("pointilles").and_then(Value::as_bool) {
            e.dashed = d;
        }
        if let Some(t) = a.get("position_etiquette").and_then(Value::as_f64) {
            if !(0.0..=1.0).contains(&t) {
                return Err("position_etiquette va de 0 (départ) à 1 (arrivée)".into());
            }
            e.label_t = if (t - 0.5).abs() < 1e-3 { None } else { Some(t as f32) };
        }
        if let Some(w) = width_arg(a)? {
            e.epaisseur = w;
        }
        // Tout le câble : tronc et branches, morceaux d'un renvoi.
        if let Some(d) = a.get("numeroter").and_then(Value::as_bool) {
            for c in b.cable_edges(id) {
                if let Some(e) = b.edge_mut(c) {
                    e.numeroter = d;
                }
            }
        }
        let on_passage = b.edge(id).is_some_and(|e| b.passage_at(e, false).is_some() || b.passage_at(e, true).is_some());
        if a.get("inverser").and_then(Value::as_bool) == Some(true) {
            if on_passage {
                return Err("Un lien branché sur un point d'éclatement ou un renvoi garde son sens".into());
            }
            if !b.reverse_edge(id) {
                return Err("Un embranchement ne peut pas être inversé".into());
            }
        }
        set_ports(b, id, a)?;
        let mut msg = format!("Lien {id} modifié{}", passage_ends(b, id));
        if a.get("diviser").is_some() && a.get("renvoi").is_some() {
            return Err("diviser ou renvoi, pas les deux à la fois".into());
        }
        if let Some(w) = a.get("diviser") {
            let at_start = match w.as_str() {
                Some("arrivee" | "arrivée") => false,
                Some("depart" | "départ") => true,
                _ => return Err("diviser : arrivee ou depart".into()),
            };
            if b.edge(id).is_some_and(|e| e.quantity() < 2) {
                return Err("diviser : seulement un lien de plusieurs câbles (quantite > 1)".into());
            }
            let (dot, piece) = b.split_edge(id, at_start).ok_or("Un embranchement ne peut pas être coupé")?;
            msg = if at_start {
                format!("Point d'éclatement id {dot} posé près du départ : le lien {piece} y amène toutes les paires, le lien {id} en part. Relier d'autres sources au point avec port_arrivee = leurs paires (ex. « 9-12 ») : elles sont retirées du lien {piece}.")
            } else {
                format!("Point d'éclatement id {dot} posé près de l'arrivée : la branche {piece} porte toutes les paires. Relier le point à d'autres machines avec port_depart = leurs paires (ex. « 9-12 ») : elles sont retirées de la branche {piece}.")
            };
        }
        if let Some(name) = a.get("renvoi") {
            let name = name.as_str().ok_or("renvoi : nom attendu")?.trim().to_string();
            let wanted = if name.is_empty() { b.edge(id).and_then(|e| e.fiche.as_ref()).map(|f| f.get("repere").to_string()).unwrap_or_default() } else { name };
            let (sortie, entree, piece) = b.renvoi_edge(id, &wanted).ok_or("Un embranchement ne peut pas être coupé")?;
            let got = b.node(sortie).map(|n| n.text.clone()).unwrap_or_default();
            msg = format!("Renvoi « {got} » : étiquette de sortie id {sortie}, d'entrée id {entree} ; le câble reprend par le lien {piece}. Placer les étiquettes avec x / y.");
            if !wanted.trim().is_empty() && name_differs(&wanted, &got) {
                msg.push_str(&format!(" (« {} » était déjà pris)", wanted.trim()));
            }
        }
        return Ok(msg);
    }
    // Point d'éclatement, étiquette de renvoi : leurs propres réglages ; leur
    // taille ne se règle pas (une étiquette suit la longueur de son nom).
    let passage = b.is_passage(id);
    let old_name = b.node(id).map(|n| n.text.clone()).unwrap_or_default();
    let mut notes: Vec<String> = Vec::new();
    if passage {
        for k in ["largeur", "hauteur", "fond"] {
            if a.get(k).is_some() {
                return Err(format!("{k} : pas pour un point d'éclatement ou une étiquette de renvoi (sa taille suit son nom)"));
            }
        }
        if a.get("recoudre").and_then(Value::as_bool) == Some(true) {
            let e = b.rejoin(id)?;
            return Ok(format!("Lien recousu : id {e}"));
        }
        let renvoi = b.node(id).is_some_and(|n| n.kind == Kind::Renvoi);
        if let Some(v) = a.get("sens") {
            let entree = match v.as_str() {
                Some("entree" | "entrée") => true,
                Some("sortie") => false,
                _ => return Err("sens : sortie ou entree".into()),
            };
            if !renvoi {
                return Err("sens : seulement pour une étiquette de renvoi".into());
            }
            if b.node(id).is_some_and(|n| n.entree != entree) {
                if b.edges.iter().any(|e| e.from.node_id() == Some(id) || e.to.node_id() == Some(id)) {
                    return Err("sens : retirer d'abord les liens de cette étiquette".into());
                }
                if let Some(n) = b.node_mut(id) {
                    n.entree = entree;
                }
            }
        }
        if let Some(l) = lignes_arg(a)? {
            let used = b.lines_in_use(id);
            if l < used {
                return Err(format!("lignes : des liens sont branchés jusqu'à la paire {used} (les retirer d'abord)"));
            }
            b.set_lignes(id, l);
        }
        if !renvoi && s(a, "texte").is_some_and(|t| !t.trim().is_empty()) {
            return Err("Un point d'éclatement n'a pas de texte (le nom du câble est sur ses liens : repere)".into());
        }
    } else {
        for k in ["lignes", "sens", "recoudre"] {
            if a.get(k).is_some() {
                return Err(format!("{k} : seulement pour un point d'éclatement ou une étiquette de renvoi"));
            }
        }
    }
    let color = color_arg(a)?;
    if let Some(what) = s(a, "remplacer_par") {
        let n = b.node(id).expect("vérifié");
        if n.fond || !matches!(n.kind, Kind::Image | Kind::Rect | Kind::Ellipse | Kind::Sticky) {
            return Err("Seuls un objet ou une forme (pas une zone de fond, un texte ou un tableau) peuvent être remplacés".into());
        }
        if what.trim().eq_ignore_ascii_case("rectangle") {
            if n.kind == Kind::Image {
                b.replace_with_shape(id, crate::app::PALETTE[0].1);
            }
        } else {
            let item = library_item(what)?;
            let im = images::import_file(&item.path)?;
            let key = b.add_asset(&im.bytes, im.mime);
            b.replace_with_image(id, key, im.size);
            let empty = b.node(id).and_then(|n| n.fiche.as_ref()).is_none_or(|f| f.get("modele").is_empty() && f.get("nom").is_empty());
            if empty {
                let model = crate::fiche_type::read(&item.path);
                let fi = fiche::for_library_object(b, &item.name, &item.category, model.as_ref());
                let n = b.node_mut(id).expect("vérifié");
                n.fiche = Some(fi);
                n.fit_ports();
            }
        }
    }
    let n = b.node_mut(id).expect("vérifié");
    if let Some(t) = s(a, "texte") {
        if n.kind.has_text() {
            n.text = t.to_string();
        } else {
            return Err(format!("Le bloc {id} ({}) n'a pas de texte", kind_name(n.kind)));
        }
    }
    if let Some(c) = color {
        n.color = c;
    }
    if let Some(v) = a.get("fond").and_then(Value::as_bool) {
        n.fond = v && n.kind != Kind::Text;
    }
    let (x, y) = (f(a, "x").unwrap_or(n.rect.min.x), f(a, "y").unwrap_or(n.rect.min.y));
    let (w, h) = if passage { (n.rect.width(), n.rect.height()) } else { (f(a, "largeur").unwrap_or(n.rect.width()).max(20.0), f(a, "hauteur").unwrap_or(n.rect.height()).max(20.0)) };
    // Objet à connecteurs : jamais plus petit qu'il ne faut pour les loger ;
    // une image qui change de proportions passe dans un boîtier, sans déformation.
    let (w, h) = if n.has_ports() { (w.max(n.min_size_for_ports().x), h.max(n.min_size_for_ports().y)) } else { (w, h) };
    if n.has_ports() && ((w / h.max(1.0)) - (n.rect.width() / n.rect.height().max(1.0))).abs() > 0.01 {
        n.keep_image_shape();
    }
    n.rect = Rect::from_min_size(pos2(x, y), vec2(w, h));
    if let Some(t) = &mut n.table {
        // Un tableau prend la largeur demandée en élargissant ses colonnes.
        let k = w / t.size().x.max(1.0);
        for c in &mut t.cols {
            *c = (*c * k).max(table::MIN_COL);
        }
        n.rect = Rect::from_min_size(n.rect.min, t.size());
    }
    for (key, part) in [("opacite_fond", Part::Fill), ("opacite_contour", Part::Stroke), ("opacite_texte", Part::Text)] {
        if let Some(v) = f(a, key) {
            n.opacity.set(part, v / 100.0);
        }
    }
    if let Some(o) = s(a, "ordre") {
        let order = match o {
            "premier_plan" => Order::Front,
            "avancer" => Order::Forward,
            "reculer" => Order::Backward,
            "arriere_plan" => Order::Back,
            _ => return Err(format!("Ordre inconnu : {o}")),
        };
        b.reorder(&[id], order);
    }
    // Renvoi renommé : ses autres étiquettes suivent (voir Board::rename_tag).
    if b.node(id).is_some_and(|n| n.kind == Kind::Renvoi)
        && let Some(t) = s(a, "texte")
    {
        if t.trim().is_empty() {
            return Err("texte : un renvoi a un nom".into());
        }
        if let Some(m) = b.rename_tag(id, &old_name, t) {
            notes.push(m);
        }
    }
    let mut msg = format!("Bloc {id} modifié");
    for n in notes {
        msg.push_str(&format!(" ; {n}"));
    }
    Ok(msg)
}

/// Deux noms de renvoi différents (sans compter majuscules et espaces).
fn name_differs(a: &str, b: &str) -> bool {
    crate::passage::name_key(a) != crate::passage::name_key(b)
}

fn fiche_json(f: &Fiche) -> Value {
    let mut v = json!({"champs": f.champs, "afficher": f.afficher});
    if !f.cartes.is_empty() {
        v["cartes"] = json!(f.cartes.iter().map(|c| json!({"champs": c.champs, "afficher": c.afficher})).collect::<Vec<_>>());
    }
    if f.hors_liste {
        v["compter"] = json!(false);
    }
    v
}

fn fiche_modifier(b: &mut Board, a: &Value) -> Result<String, String> {
    let id = id_arg(a, "id")?;
    let is_node = b.node(id).is_some();
    if !is_node && b.edge(id).is_none() {
        return Err(format!("Aucun bloc ni flèche {id}"));
    }
    if b.is_passage(id) {
        return Err("Un point d'éclatement ou un renvoi n'a pas de fiche : celle du câble est sur ses liens".into());
    }
    let defs = if is_node { fiche::NODE_FIELDS } else { fiche::EDGE_FIELDS };
    let mut f = if is_node { b.node(id).and_then(|n| n.fiche.clone()) } else { b.edge(id).and_then(|e| e.fiche.clone()) }.unwrap_or_default();
    let before_base = f.base();
    // Clé réseau dans les champs de l'appareil : raccourci pour la carte 1.
    let card_key = |k: &str| is_node && k != "nom" && fiche::CARD_FIELDS.iter().any(|d| d.key == k);
    let known = |k: &str| {
        defs.iter().chain(if is_node { fiche::CARD_FIELDS } else { &[] }).find(|d| d.key == k).ok_or_else(|| {
            format!("Champ inconnu : {k} (possibles : {})", defs.iter().map(|d| d.key).collect::<Vec<_>>().join(", "))
        })
    };
    let to_text = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    if let Some(list) = a.get("cartes") {
        if !is_node {
            return Err("Une flèche n'a pas de carte réseau".into());
        }
        let list = list.as_array().ok_or("cartes : liste attendue")?;
        let mut cards = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let obj = item.as_object().ok_or("cartes : chaque carte est un objet")?;
            let mut c = fiche::Carte::default();
            for (k, v) in obj {
                if k == "afficher" {
                    for s in v.as_array().into_iter().flatten().filter_map(Value::as_str) {
                        if !fiche::CARD_FIELDS.iter().any(|d| d.key == s) {
                            return Err(format!("carte {} : champ à afficher inconnu : {s}", i + 1));
                        }
                        c.show(s, true);
                    }
                    continue;
                }
                let d = fiche::CARD_FIELDS.iter().find(|d| d.key == k).ok_or_else(|| {
                    format!("carte {} : champ inconnu : {k} (possibles : {}, afficher)", i + 1, fiche::CARD_FIELDS.iter().map(|d| d.key).collect::<Vec<_>>().join(", "))
                })?;
                let v = to_text(v);
                if let Some(err) = fiche::check(d.sort, &v) {
                    return Err(format!("carte {} : {} : {err}", i + 1, d.label));
                }
                c.set(k, &v);
            }
            cards.push(c);
        }
        f.cartes = cards;
    }
    if let Some(champs) = a.get("champs").and_then(Value::as_object) {
        for (k, v) in champs {
            let d = known(k)?;
            let v = to_text(v);
            if let Some(err) = fiche::check(d.sort, &v) {
                return Err(format!("{} : {err}", d.label));
            }
            if card_key(k) {
                if f.cartes.is_empty() {
                    f.cartes.push(fiche::Carte::default());
                }
                f.cartes[0].set(k, &v);
            } else {
                f.set(k, &v);
            }
        }
    }
    for (key, on) in [("afficher", true), ("masquer", false)] {
        for k in a.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            known(k)?;
            if card_key(k) {
                if let Some(c) = f.cartes.first_mut() {
                    c.show(k, on);
                }
            } else {
                f.show(k, on);
            }
        }
    }
    f.drop_empty_cards();
    if let Some(c) = a.get("compter").and_then(Value::as_bool) {
        f.hors_liste = !c;
    }
    let mut msg = format!("Fiche {id} enregistrée");
    if is_node {
        if f.numero == 0 || f.base().to_lowercase() != before_base.to_lowercase() {
            f.numero = fiche::next_number(b, &f.base(), Some(id));
        }
        let warn = fiche::remarks_for(b, id, &f);
        msg = format!("Fiche de « {} » (id {id}) enregistrée", f.name());
        if !warn.is_empty() {
            msg.push_str(&format!(" ; attention : {}", warn.join(" ; ")));
        }
        let n = b.node_mut(id).expect("vérifié");
        n.fiche = Some(f);
        n.fit_ports();
        let attached: Vec<Id> = b.edges.iter().filter(|e| e.from.node_id() == Some(id) || e.to.node_id() == Some(id)).map(|e| e.id).collect();
        for e in attached {
            b.sync_bus(e);
            b.reseat_ports(e);
        }
    } else {
        // Famille de câbles : une de celles du schéma ; elle donne sa couleur.
        let fam = f.get("famille").to_string();
        let color = if fam.is_empty() {
            None
        } else {
            let known = b.reglages.famille(&fam).ok_or_else(|| {
                format!("Famille inconnue : {fam} (familles du schéma : {})", b.reglages.familles.iter().map(|f| f.nom.as_str()).collect::<Vec<_>>().join(", "))
            })?;
            f.set("famille", &known.nom.clone());
            Some(known.couleur)
        };
        let changed = b.edge(id).and_then(|e| e.fiche.as_ref()).map(|o| o.get("famille").to_string()).unwrap_or_default() != f.get("famille");
        let fam = f.get("famille").to_string();
        if let Some(e) = b.edge_mut(id) {
            e.fiche = (f != Fiche::default()).then_some(f);
            if changed && let Some(c) = color {
                e.color = c;
            }
        }
        // Tout le câble prend la famille : branches d'une pieuvre, morceaux
        // d'un renvoi, et les points et étiquettes sa couleur.
        if changed {
            let cable = b.cable_edges(id);
            for c in cable.iter().copied().filter(|c| *c != id) {
                if let Some(e) = b.edge_mut(c) {
                    e.fiche.get_or_insert_with(Fiche::default).set("famille", &fam);
                    if let Some(col) = color {
                        e.color = col;
                    }
                    if e.fiche.as_ref().is_some_and(|x| *x == Fiche::default()) {
                        e.fiche = None;
                    }
                }
            }
            if let Some(col) = color {
                let spots: Vec<Id> = cable.iter().filter_map(|c| b.edge(*c)).flat_map(|e| [e.from, e.to]).filter_map(|x| x.node_id()).filter(|n| b.is_passage(*n)).collect();
                for n in spots {
                    if let Some(n) = b.node_mut(n) {
                        n.color = col;
                    }
                }
            }
        }
        b.sync_bus(id);
        // « 1-4, 7, 9-13 » dans port_depart / port_arrivee : connecteurs
        // choisis un par un (multipaire en éventail).
        b.apply_port_lists(id)?;
        b.sync_bus(id);
    }
    Ok(msg)
}

fn supprimer(b: &mut Board, a: &Value) -> Result<String, String> {
    let ids: Vec<Id> = a.get("ids").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
    if ids.is_empty() {
        return Err("« ids » : liste d'identifiants attendue".into());
    }
    let nodes: Vec<Id> = ids.iter().copied().filter(|id| b.node(*id).is_some()).collect();
    let edges: Vec<Id> = ids.iter().copied().filter(|id| b.edges.iter().any(|e| e.id == *id)).collect();
    let missing: Vec<String> = ids.iter().filter(|id| !nodes.contains(id) && !edges.contains(id)).map(|id| id.to_string()).collect();
    b.delete_nodes(&nodes);
    for e in &edges {
        b.delete_edge(*e);
    }
    b.gc_assets();
    let mut msg = format!("{} bloc(s) et {} flèche(s) supprimé(s)", nodes.len(), edges.len());
    if !missing.is_empty() {
        msg.push_str(&format!(" ; introuvables : {}", missing.join(", ")));
    }
    Ok(msg)
}

fn exporter_pdf(a: &Value) -> Result<String, String> {
    let path = path_arg(a, "fichier", "board")?;
    let out = path_arg(a, "sortie", "pdf")?;
    let b = files::load(&path)?;
    let paper = match s(a, "papier").unwrap_or("ajuste") {
        "A4" | "a4" => export::Paper::A4,
        "A3" | "a3" => export::Paper::A3,
        _ => export::Paper::Fit,
    };
    let orientation = match s(a, "orientation").unwrap_or("auto") {
        "portrait" => export::Orientation::Portrait,
        "paysage" => export::Orientation::Landscape,
        _ => export::Orientation::Auto,
    };
    let flag = |k: &str| a.get(k).and_then(Value::as_bool).unwrap_or(false);
    let opts = export::Options {
        paper,
        orientation,
        bom: flag("materiel"),
        connections: flag("connexions"),
        ip_plan: flag("adresses_ip"),
        csv: flag("csv"),
        excel: flag("excel"),
        ..Default::default()
    };
    let doc = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let pdf = export::with_layout(|l| export::to_pdf(&b, &[], opts, &doc, l))?;
    files::write_bytes_atomic(&out, &pdf).map_err(|e| format!("Écriture du PDF impossible : {e}"))?;
    let mut msg = format!("PDF écrit : {} ({} Ko)", out.display(), pdf.len() / 1024);
    if opts.csv && opts.any_report() {
        for (p, text) in export::csv_files(&out, &export::reports(&b, &[], opts)) {
            files::write_bytes_atomic(&p, text.as_bytes()).map_err(|e| format!("Écriture de {} impossible : {e}", p.display()))?;
            msg.push_str(&format!("\nCSV écrit : {}", p.display()));
        }
    }
    if opts.excel && opts.any_report() {
        let p = out.with_extension("xlsx");
        let bytes = export::xlsx_bytes(&export::reports(&b, &[], opts))?;
        files::write_bytes_atomic(&p, &bytes).map_err(|e| format!("Écriture de {} impossible : {e}", p.display()))?;
        msg.push_str(&format!("\nExcel écrit : {}", p.display()));
    }
    Ok(msg)
}

// ---------------------------------------------------------------- Disposition

/// Range les blocs : colonnes (ou lignes) selon le sens des flèches.
fn disposer(b: &mut Board, a: &Value) -> Result<String, String> {
    let vertical = s(a, "sens") == Some("vertical");
    if b.nodes.is_empty() {
        return Ok("Schéma vide".into());
    }
    // Légendes : un texte posé juste sous une image la suit.
    let mut legend_of: HashMap<Id, Id> = HashMap::new();
    for t in b.nodes.iter().filter(|n| n.kind == Kind::Text) {
        let owner = b.nodes.iter().filter(|n| n.kind == Kind::Image).find(|img| {
            let dy = t.rect.min.y - img.rect.max.y;
            (-4.0..=40.0).contains(&dy) && (t.rect.center().x - img.rect.center().x).abs() < img.rect.width().max(t.rect.width()) / 2.0
        });
        if let Some(img) = owner {
            legend_of.insert(t.id, img.id);
        }
    }
    let ids: Vec<Id> = b.nodes.iter().map(|n| n.id).filter(|id| !legend_of.contains_key(id)).collect();
    let set: HashSet<Id> = ids.iter().copied().collect();
    let links: Vec<(Id, Id)> = b
        .edges
        .iter()
        .filter_map(|e| Some((e.from.node_id()?, e.to.node_id()?)))
        .map(|(x, y)| (*legend_of.get(&x).unwrap_or(&x), *legend_of.get(&y).unwrap_or(&y)))
        .filter(|(x, y)| x != y && set.contains(x) && set.contains(y))
        .collect();
    let connected: HashSet<Id> = links.iter().flat_map(|(x, y)| [*x, *y]).collect();

    // Rang = plus long chemin depuis une source ; les flèches qui reviennent
    // en arrière (boucles) sont ignorées.
    let mut rank: HashMap<Id, usize> = ids.iter().filter(|i| connected.contains(i)).map(|i| (*i, 0)).collect();
    for _ in 0..ids.len() {
        let mut moved = false;
        for (x, y) in &links {
            let r = rank[x] + 1;
            if r > rank[y] && r < ids.len() {
                rank.insert(*y, r);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let layers_n = rank.values().max().map_or(0, |m| m + 1);
    let mut layers: Vec<Vec<Id>> = vec![Vec::new(); layers_n];
    for id in &ids {
        if let Some(r) = rank.get(id) {
            layers[*r].push(*id);
        }
    }
    // Ordre dans chaque couche : moyenne de la place des prédécesseurs
    // (limite les croisements).
    for l in 1..layers.len() {
        let prev: HashMap<Id, usize> = layers[l - 1].iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let key = |id: &Id| {
            let p: Vec<f32> = links.iter().filter(|(_, y)| y == id).filter_map(|(x, _)| prev.get(x)).map(|i| *i as f32).collect();
            if p.is_empty() { f32::MAX } else { p.iter().sum::<f32>() / p.len() as f32 }
        };
        layers[l].sort_by(|x, y| key(x).total_cmp(&key(y)));
    }

    // Taille d'un bloc avec sa légende.
    let footprint = |b: &Board, id: Id| -> Vec2 {
        let mut r = b.node(id).map(|n| n.rect).unwrap_or(Rect::NOTHING);
        // Lignes de la fiche affichées dessous.
        if let Some(n) = b.node(id) {
            r.max.y += fiche::lines_height(n, &b.reglages);
        }
        for (t, owner) in &legend_of {
            if *owner == id
                && let Some(n) = b.node(*t)
            {
                r = r.union(n.rect);
            }
        }
        r.size()
    };
    let origin = b.nodes.iter().fold(Rect::NOTHING, |r, n| r.union(n.rect)).min;
    // Assez de place entre colonnes pour lire le texte des flèches.
    let longest = b.edges.iter().map(|e| fiche::edge_text(e).chars().count()).max().unwrap_or(0) as f32;
    let gap_main = if vertical { 120.0 } else { (longest * 8.0 + 60.0).clamp(120.0, 360.0) };
    let gap_cross = 60.0;
    let mut targets: HashMap<Id, Pos2> = HashMap::new();
    // Taille de chaque couche sur l'axe transverse, pour les centrer.
    let cross = |v: Vec2| if vertical { v.x } else { v.y };
    let main = |v: Vec2| if vertical { v.y } else { v.x };
    let spans: Vec<f32> = layers.iter().map(|l| l.iter().map(|id| cross(footprint(b, *id))).sum::<f32>() + gap_cross * l.len().saturating_sub(1) as f32).collect();
    let tallest = spans.iter().copied().fold(0.0, f32::max);
    let mut along = 0.0;
    for (l, layer) in layers.iter().enumerate() {
        let depth = layer.iter().map(|id| main(footprint(b, *id))).fold(0.0, f32::max);
        let mut across = (tallest - spans[l]) / 2.0;
        for id in layer {
            let fp = footprint(b, *id);
            // Centré dans la couche sur l'axe principal.
            let offset_main = along + (depth - main(fp)) / 2.0;
            let p = if vertical { pos2(origin.x + across, origin.y + offset_main) } else { pos2(origin.x + offset_main, origin.y + across) };
            targets.insert(*id, p);
            across += cross(fp) + gap_cross;
        }
        along += depth + gap_main;
    }
    // Blocs isolés : une rangée après le reste.
    let lonely: Vec<Id> = ids.iter().copied().filter(|i| !connected.contains(i)).collect();
    let mut across = 0.0;
    let base = if layers.is_empty() { 0.0 } else { along + gap_main / 2.0 };
    for id in &lonely {
        let fp = footprint(b, *id);
        let p = if vertical { pos2(origin.x + base, origin.y + across) } else { pos2(origin.x + across, origin.y + base) };
        targets.insert(*id, p);
        across += cross(fp) + gap_cross;
    }
    // On déplace : la légende suit son symbole, centrée dessous.
    for (id, p) in &targets {
        let Some(n) = b.node(*id) else { continue };
        let fp = footprint(b, *id);
        let (rect, w) = (n.rect, fp.x);
        let new_min = pos2(p.x + (w - rect.width()) / 2.0, p.y);
        let delta = new_min - rect.min;
        if let Some(n) = b.node_mut(*id) {
            n.rect = n.rect.translate(delta);
        }
        let legends: Vec<Id> = legend_of.iter().filter(|(_, o)| *o == id).map(|(t, _)| *t).collect();
        for t in legends {
            if let Some(n) = b.node_mut(t) {
                n.rect = n.rect.translate(delta);
            }
        }
    }
    // Les coudes faits à la main n'ont plus de sens après le rangement.
    for e in &mut b.edges {
        e.points.clear();
    }
    Ok(format!("{} bloc(s) rangé(s) en {} {}", targets.len(), layers_n.max(1), if vertical { "ligne(s)" } else { "colonne(s)" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("skemz-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn rpc(id: u64, method: &str, params: Value) -> Value {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        serde_json::from_str(&handle_line(&line).expect("réponse")).unwrap()
    }

    fn tool(name: &str, args: Value) -> (bool, String) {
        let r = rpc(9, "tools/call", json!({"name": name, "arguments": args}));
        let res = &r["result"];
        (res["isError"].as_bool().unwrap(), res["content"][0]["text"].as_str().unwrap().to_string())
    }

    fn id_in(text: &str) -> Id {
        text.split("id ").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()).and_then(|s| s.parse().ok()).expect(text)
    }

    /// Rectangle nommé avec des connecteurs (fiche : nom, entrees, sorties).
    fn device(fs: &str, name: &str, x: f32, y: f32, champs: Value) -> Id {
        let id = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": name, "x": x, "y": y})).1);
        let mut champs = champs;
        champs["nom"] = json!(name);
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": id, "champs": champs}));
        assert!(!err, "{t}");
        id
    }

    #[test]
    fn resizing_an_object_with_ports() {
        let d = tmp("taille");
        let f = d.join("taille.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let console = device(fs, "Console", 0., 0., json!({"entrees": "12"}));
        let h0 = files::load(&f).unwrap().node(console).unwrap().rect.height();
        assert!(h0 >= 12.0 * crate::board::PORT_PITCH, "agrandie pour ses 12 entrées");
        // Plus large : la hauteur ne bouge pas.
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": console, "largeur": 400}));
        assert!(!err, "{t}");
        let r = files::load(&f).unwrap().node(console).unwrap().rect;
        assert_eq!((r.width(), r.height()), (400.0, h0));
        // Trop bas pour ses connecteurs : ramené au minimum.
        tool("modifier", json!({"fichier": fs, "id": console, "hauteur": 40}));
        let r = files::load(&f).unwrap().node(console).unwrap().rect;
        assert_eq!(r.height(), 12.0 * crate::board::PORT_PITCH + 8.0);
    }

    #[test]
    fn pieuvre_and_renvoi() {
        let d = tmp("pieuvre");
        let f = d.join("pieuvre.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let patch = device(fs, "Patch", 0., 0., json!({"sorties": "12"}));
        let console = device(fs, "Console", 900., 0., json!({"entrees": "12"}));
        let ampli = device(fs, "Ampli", 900., 500., json!({"entrees": "4"}));
        let (err, t) = tool("relier", json!({"fichier": fs, "de": patch, "vers": console, "quantite": 12, "etiquette": "Analogique"}));
        assert!(!err, "{t}");
        let mp = id_in(&t);
        tool("fiche_modifier", json!({"fichier": fs, "id": mp, "champs": {"repere": "MP1", "famille": "Son primaire"}}));
        assert!(tool("modifier", json!({"fichier": fs, "id": mp, "diviser": "milieu"})).0);
        // Pieuvre : le point, puis une branche vers l'ampli sur les paires 9-12.
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": mp, "diviser": "arrivee"}));
        assert!(!err, "{t}");
        let dot = id_in(&t);
        let (err, t) = tool("relier", json!({"fichier": fs, "de": dot, "vers": ampli, "port_depart": "paires 9-12"}));
        assert!(!err, "{t}");
        assert!(t.contains("départ : paires 9-12"), "{t}");
        let br = id_in(&t);
        let b = files::load(&f).unwrap();
        let e = b.edge(br).unwrap();
        assert_eq!((e.quantity(), e.to), (4, End::port(ampli, PortSide::In, 0, 4)));
        assert_eq!(e.fiche.as_ref().unwrap().get("famille"), "Son primaire", "la branche est le même câble");
        assert_eq!(e.color, b.edge(mp).unwrap().color);
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("MP1 · paires 9-12 · 4 fils : Patch OUT 9-12 → Ampli IN 1-4"), "{t}");
        assert!(t.contains("MP1 · paires 1-8 · 8 fils : Patch OUT 1-8 → Console IN 1-8"), "{t}");
        assert!(t.contains("\"sorte\": \"eclatement\"") && t.contains("\"lignes\": 12"), "{t}");
        // Famille changée sur une branche : tout le câble, point compris.
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": br, "champs": {"famille": "Vidéo"}}));
        assert!(!err, "{t}");
        let b = files::load(&f).unwrap();
        let col = b.edge(br).unwrap().color;
        assert!(b.edges.iter().all(|e| e.color == col && e.fiche.as_ref().unwrap().get("famille") == "Vidéo"));
        assert_eq!(b.node(dot).unwrap().color, col);
        // N° des fils : tout le câble.
        tool("modifier", json!({"fichier": fs, "id": br, "numeroter": true}));
        assert!(files::load(&f).unwrap().edges.iter().all(|e| e.numeroter));
        // Refusés : inverser une branche, une fiche ou une taille sur le
        // point, moins de lignes que de paires branchées, un lien de plus
        // sur des paires qui n'existent pas.
        assert!(tool("modifier", json!({"fichier": fs, "id": br, "inverser": true})).0);
        assert!(tool("fiche_modifier", json!({"fichier": fs, "id": dot, "champs": {"nom": "x"}})).0);
        assert!(tool("modifier", json!({"fichier": fs, "id": dot, "largeur": 40})).0);
        assert!(tool("modifier", json!({"fichier": fs, "id": dot, "lignes": 8})).0);
        assert!(tool("relier", json!({"fichier": fs, "de": dot, "vers": ampli, "port_depart": "13-14"})).0);
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": dot, "lignes": 16, "x": 700}));
        assert!(!err, "{t}");
        let b = files::load(&f).unwrap();
        let n = b.node(dot).unwrap();
        assert_eq!((n.lignes, n.rect.min.x, n.rect.width()), (16, 700.0, crate::board::ECLATEMENT_SIZE), "déplacé, pas agrandi");
        // Renvoi sur le tronc : son nom vient du repère du lien.
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": mp, "renvoi": ""}));
        assert!(!err, "{t}");
        assert!(t.contains("Renvoi « MP1 »"), "{t}");
        let sortie = id_in(&t);
        let entree = files::load(&f).unwrap().renvoi_partners(sortie)[0];
        // Un lien qui part de l'étiquette de sortie n'a pas de sens.
        let (err, t) = tool("relier", json!({"fichier": fs, "de": sortie, "vers": ampli}));
        assert!(err && t.contains("sortie de renvoi"), "{t}");
        // Renommer une étiquette : l'autre suit.
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": entree, "texte": "MP7"}));
        assert!(!err && t.contains("2 étiquettes"), "{t}");
        let b = files::load(&f).unwrap();
        assert_eq!(b.node(sortie).unwrap().text, "MP7");
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("Patch OUT 9-12 → Ampli IN 1-4") && !t.contains("à vérifier"), "{t}");
        assert!(tool("modifier", json!({"fichier": fs, "id": sortie, "sens": "entree"})).0, "elle a un lien");
        // Recoudre : le renvoi part, le lien revient d'un seul tenant.
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": sortie, "recoudre": true}));
        assert!(!err, "{t}");
        assert_eq!(id_in(&t), mp);
        // Le point a deux branches : on ne le recoud pas.
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": dot, "recoudre": true}));
        assert!(err && t.contains("2 branches"), "{t}");
    }

    #[test]
    fn pieuvre_au_depart_and_loose_renvoi() {
        let d = tmp("depart");
        let f = d.join("depart.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let src1 = device(fs, "Src1", 0., 0., json!({"sorties": "12"}));
        let src2 = device(fs, "Src2", 0., 500., json!({"sorties": "4"}));
        let console = device(fs, "Console", 900., 0., json!({"entrees": "12"}));
        let mp = id_in(&tool("relier", json!({"fichier": fs, "de": src1, "vers": console, "quantite": 12})).1);
        tool("fiche_modifier", json!({"fichier": fs, "id": mp, "champs": {"repere": "MP2"}}));
        let (err, t) = tool("modifier", json!({"fichier": fs, "id": mp, "diviser": "depart"}));
        assert!(!err, "{t}");
        let dot = id_in(&t);
        let (err, t) = tool("relier", json!({"fichier": fs, "de": src2, "vers": dot, "port_arrivee": "9-12"}));
        assert!(!err, "{t}");
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("MP2 · paires 1-8 · 8 fils : Src1 OUT 1-8 → Console IN 1-8"), "{t}");
        assert!(t.contains("MP2 · paires 9-12 · 4 fils : Src2 OUT 1-4 → Console IN 9-12"), "{t}");
        // Un renvoi posé à la main : il prend le nombre de câbles du premier lien.
        let stage = device(fs, "Stagebox", 0., 900., json!({"sorties": "8"}));
        let retour = device(fs, "Retour", 900., 900., json!({"entrees": "8"}));
        let s = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "renvoi", "texte": "R9", "x": 300, "y": 900})).1);
        let (err, t) = tool("bloc_ajouter", json!({"fichier": fs, "sorte": "renvoi", "texte": "r9 ", "entree": true, "x": 600, "y": 900}));
        assert!(!err && !t.contains("il lui faut"), "{t}");
        let n = id_in(&t);
        assert!(tool("relier", json!({"fichier": fs, "de": stage, "vers": n})).0, "on n'arrive pas sur une entrée");
        let (err, t) = tool("relier", json!({"fichier": fs, "de": stage, "vers": s, "quantite": 8}));
        assert!(!err && t.contains("arrivée : lignes 1-8"), "{t}");
        let (err, t) = tool("relier", json!({"fichier": fs, "de": n, "vers": retour}));
        assert!(!err && t.contains("départ : lignes 1-8"), "{t}");
        let b = files::load(&f).unwrap();
        assert_eq!((b.node(s).unwrap().lignes, b.node(n).unwrap().lignes), (8, 8));
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("paires 1-8 · 8 fils : Stagebox OUT 1-8 → Retour IN 1-8"), "{t}");
        // Une étiquette d'entrée seule : signalée.
        let lone = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "renvoi", "texte": "X1", "entree": true})).1);
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("\"alerte\": \"sans sortie\""), "{t}");
        assert!(tool("modifier", json!({"fichier": fs, "id": lone, "lignes": 0})).0);
        assert!(!tool("modifier", json!({"fichier": fs, "id": lone, "sens": "sortie"})).0, "sans lien, on peut changer de sens");
    }

    #[test]
    fn handshake_and_list() {
        let r = rpc(1, "initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}));
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], "skemz");
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        let r = rpc(2, "tools/list", json!({}));
        let names: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"relier") && names.contains(&"disposer") && names.contains(&"exporter_pdf"));
        for t in r["result"]["tools"].as_array().unwrap() {
            assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        }
        let r = rpc(3, "inconnu", json!({}));
        assert_eq!(r["error"]["code"], -32601);
        let r: Value = serde_json::from_str(&handle_line("pas du json").unwrap()).unwrap();
        assert_eq!(r["error"]["code"], -32700);
    }

    #[test]
    fn build_a_schematic() {
        let d = tmp("schema");
        let f = d.join("plan.board");
        let fs = f.to_str().unwrap();
        assert!(!tool("schema_creer", json!({"fichier": fs})).0);
        assert!(tool("schema_creer", json!({"fichier": fs})).0, "pas d'écrasement par défaut");
        let (_, t) = tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Caméra 1"}));
        let cam = id_in(&t);
        let (_, t) = tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Mélangeur", "couleur": "bleu"}));
        let mix = id_in(&t);
        let (_, t) = tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Projecteur", "a_cote_de": cam, "cote": "bas"}));
        let proj = id_in(&t);
        let (err, t) = tool("relier", json!({"fichier": fs, "de": cam, "vers": mix, "etiquette": "SDI"}));
        assert!(!err, "{t}");
        assert!(!tool("relier", json!({"fichier": fs, "de": mix, "vers": proj, "etiquette": "HDMI"})).0);
        assert!(tool("relier", json!({"fichier": fs, "de": mix, "vers": 999})).0);
        let (err, t) = tool("tableau_ajouter", json!({"fichier": fs, "lignes": [["Appareil", "Prix"], ["Caméra", "1200"], ["Total", "=SOMME(B2:B2)"]]}));
        assert!(!err, "{t}");
        let (err, t) = tool("disposer", json!({"fichier": fs}));
        assert!(!err, "{t}");
        let b = files::load(&f).unwrap();
        let x = |id: Id| b.node(id).unwrap().rect.min.x;
        // Le signal va de gauche à droite.
        assert!(x(cam) < x(mix) && x(mix) < x(proj), "{} {} {}", x(cam), x(mix), x(proj));
        // Rien ne se chevauche.
        for (i, a) in b.nodes.iter().enumerate() {
            for c in &b.nodes[i + 1..] {
                assert!(!a.rect.shrink(1.0).intersects(c.rect), "{} chevauche {}", a.id, c.id);
            }
        }
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("Mélangeur") && t.contains("HDMI") && t.contains("\"bleu\"") && t.contains("1200"));
        let (err, _) = tool("modifier", json!({"fichier": fs, "id": cam, "opacite_fond": 40, "ordre": "arriere_plan"}));
        assert!(!err);
        let b = files::load(&f).unwrap();
        assert_eq!(b.nodes[0].id, cam);
        assert!((b.node(cam).unwrap().opacity.fill - 0.4).abs() < 1e-6);
        let (err, t) = tool("supprimer", json!({"fichier": fs, "ids": [proj, 12345]}));
        assert!(!err && t.contains("12345"), "{t}");
        let (err, t) = tool("exporter_pdf", json!({"fichier": fs, "sortie": d.join("plan.pdf").to_str().unwrap()}));
        assert!(!err, "{t}");
        assert!(std::fs::read(d.join("plan.pdf")).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn refuses_bad_paths() {
        assert!(tool("schema_lire", json!({"fichier": "relatif.board"})).0);
        assert!(tool("schema_creer", json!({"fichier": "/tmp/x.txt"})).0);
        let d = tmp("ext");
        let f = d.join("a.board");
        tool("schema_creer", json!({"fichier": f.to_str().unwrap()}));
        let (err, t) = tool("exporter_pdf", json!({"fichier": f.to_str().unwrap(), "sortie": d.join("a.board").to_str().unwrap()}));
        assert!(err && t.contains(".pdf"), "on n'écrit un PDF que dans un .pdf");
    }

    #[test]
    fn legend_follows_its_symbol() {
        let mut b = Board::default();
        let key = b.add_asset(&images::tests::png_bytes(10, 10), "image/png");
        let img = b.add_image(key, Rect::from_min_size(pos2(500., 500.), vec2(100., 100.)));
        let lbl = b.add_node(Kind::Text, Rect::from_min_size(pos2(470., 608.), vec2(160., 30.)), [0, 0, 0, 255]);
        let other = b.add_node(Kind::Rect, Rect::from_min_size(pos2(0., 0.), vec2(100., 60.)), [0, 0, 0, 255]);
        b.add_edge(End::Node(other), End::Node(img), [0, 0, 0, 255], EdgeStyle::Elbow);
        disposer(&mut b, &json!({})).unwrap();
        let (i, l) = (b.node(img).unwrap().rect, b.node(lbl).unwrap().rect);
        assert!((l.center().x - i.center().x).abs() < 1.0 && (l.min.y - i.max.y - 8.0).abs() < 1.0, "{i:?} {l:?}");
    }

    #[test]
    fn cable_families() {
        let d = tmp("familles");
        let f = d.join("f.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let a = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Cam"})).1);
        let m = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Mélangeur", "x": 500})).1);
        let e = id_in(&tool("relier", json!({"fichier": fs, "de": a, "vers": m, "etiquette": "SDI"})).1);
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": e, "champs": {"famille": "Pyro"}}));
        assert!(err && t.contains("Son primaire"), "{t}");
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": e, "champs": {"famille": "vidéo", "cable": "SDI 12G"}}));
        assert!(!err, "{t}");
        let board: Board = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let edge = board.edge(e).unwrap();
        assert_eq!(edge.color, [34, 150, 70, 255], "la famille donne sa couleur");
        assert_eq!(edge.fiche.as_ref().unwrap().get("famille"), "Vidéo", "nom écrit comme dans les réglages");
        // Familles maison.
        let (err, t) = tool("reglages_schema", json!({"fichier": fs, "familles": [{"nom": "Intercom", "couleur": "#aa00aa", "cables": ["XLR 4"]}]}));
        assert!(!err && t.contains("Intercom") && !t.contains("DMX"), "{t}");
        assert!(tool("reglages_schema", json!({"fichier": fs, "familles": [{"nom": "X", "couleur": "rouge"}]})).0);
        tool("reglages_schema", json!({"fichier": fs, "usine": true}));
        // Légende et colonne Famille à l'export.
        let out = d.join("f.pdf");
        let (err, t) = tool("exporter_pdf", json!({"fichier": fs, "sortie": out.to_str().unwrap(), "connexions": true, "csv": true}));
        assert!(!err, "{t}");
        let csv = std::fs::read_to_string(d.join("f-connexions.csv")).unwrap();
        assert!(csv.contains("Famille") && csv.contains(";Vidéo;SDI 12G"), "{csv}");
        let board: Board = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let svg = crate::export::with_layout(|l| crate::export::to_svg(&board, &[], crate::export::Options::default(), l)).unwrap();
        assert!(svg.contains("Câbles") && svg.contains(">Vidéo<"), "légende");
    }

    #[test]
    fn fiches_and_report_pages() {
        let d = tmp("fiches");
        let f = d.join("reseau.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let cam = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Cam"})).1);
        let sw = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Switch"})).1);
        // Relié avant d'avoir une IP : le lien reste où il est (un câble SDI
        // ne passe pas tout seul sur le réseau)…
        let sdi = id_in(&tool("relier", json!({"fichier": fs, "de": cam, "vers": sw, "etiquette": "SDI"})).1);
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": cam, "champs": {"modele": "AW-UE150", "ip": "10.0.0.300"}}));
        assert!(err && t.contains("IPv4"), "{t}");
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": cam, "champs": {"modele": "AW-UE150", "fabricant": "Panasonic", "ip": "10.0.0.5", "masque": "/24", "prix": "8900"}, "afficher": ["nom", "ip"]}));
        assert!(!err && t.contains("AW-UE150 1"), "{t}");
        let (_, t) = tool("fiche_modifier", json!({"fichier": fs, "id": sw, "champs": {"ip": "10.0.0.5"}}));
        assert!(t.contains("IP en double"), "{t}");
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(!t.contains("NET 1"), "le lien SDI n'est pas passé sur le réseau : {t}");
        tool("supprimer", json!({"fichier": fs, "ids": [sdi]}));
        // …un lien tiré entre deux appareils en réseau, si.
        let e = id_in(&tool("relier", json!({"fichier": fs, "de": cam, "vers": sw, "etiquette": "NDI"})).1);
        assert!(tool("fiche_modifier", json!({"fichier": fs, "id": e, "champs": {"ip": "1.1.1.1"}})).0, "pas d'IP sur une flèche");
        let (err, _) = tool("fiche_modifier", json!({"fichier": fs, "id": e, "champs": {"cable": "Cat6A", "longueur": "30 m", "repere": "R-01"}, "afficher": ["cable"]}));
        assert!(!err);
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("alertes_reseau") && t.contains("Cat6A"), "{t}");
        let out = d.join("reseau.pdf");
        let (err, t) = tool("exporter_pdf", json!({"fichier": fs, "sortie": out.to_str().unwrap(), "materiel": true, "connexions": true, "adresses_ip": true, "csv": true, "excel": true}));
        assert!(!err && t.contains("Excel écrit"), "{t}");
        // Le classeur pour la compta : une feuille par tableau, totaux en formules.
        {
            use calamine::{Reader, open_workbook_auto};
            let mut wb = open_workbook_auto(d.join("reseau.xlsx")).unwrap();
            let names = wb.sheet_names();
            assert_eq!(names.len(), 3, "{names:?}");
            let bom = names[0].clone();
            let f = wb.worksheet_formula(&bom).unwrap();
            let formulas: Vec<String> = f.rows().flatten().filter(|c| !c.is_empty()).cloned().collect();
            assert!(formulas.iter().any(|c| c.starts_with("A") && c.contains("*F")), "{formulas:?}");
            assert!(formulas.iter().any(|c| c.starts_with("SUM(")), "{formulas:?}");
            let v = wb.worksheet_range(&bom).unwrap();
            let cells: Vec<String> = v.rows().flatten().map(|c| c.to_string()).collect();
            assert!(cells.iter().any(|c| c == "8900"), "{cells:?}");
        }
        let pdf = std::fs::read(&out).unwrap();
        let raw = String::from_utf8_lossy(&pdf);
        assert!(raw.contains("/Count 4"), "schéma + 3 pages");
        let csv = std::fs::read_to_string(d.join("reseau-connexions.csv")).unwrap();
        // Une caméra et un switch qui n'ont que du réseau : de port réseau à port réseau.
        assert!(csv.contains("R-01;1;AW-UE150 1;NET 1;Switch;NET 1;NDI;Cat6A;30 m"), "{csv}");
        assert!(std::fs::read_to_string(d.join("reseau-adresses-ip.csv")).unwrap().contains("IP en double"));
        // Le nom affiché sous l'objet part dans le PDF ; l'étiquette de la flèche aussi.
        let b = files::load(&f).unwrap();
        let svg = export::with_layout(|l| export::to_svg(&b, &[], export::Options::default(), l)).unwrap();
        assert!(svg.contains(">AW-UE150 1</text>") && svg.contains(">IP 10.0.0.5</text>"), "{svg}");
        assert!(svg.contains("NDI · Cat6A"), "{svg}");
    }

    #[test]
    fn agent_stays_in_allowed_folders() {
        let d = tmp("racines");
        let ok = d.join("autorise");
        std::fs::create_dir_all(&ok).unwrap();
        let roots = vec![ok.canonicalize().unwrap()];
        assert!(inside(&roots, &ok.join("plan.board")).is_ok());
        assert!(inside(&roots, &ok.join("sous/dossier/neuf.board")).is_ok(), "dossier pas encore créé");
        assert!(inside(&roots, &d.join("ailleurs.board")).unwrap_err().contains("Extensions"));
        assert!(inside(&roots, &ok.join("../ailleurs.board")).is_err(), "pas de sortie par ..");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&d, ok.join("lien")).unwrap();
            assert!(inside(&roots, &ok.join("lien/ailleurs.board")).is_err(), "pas de sortie par un lien");
        }
        assert!(inside(&[], &d.join("x.board")).is_err(), "dossiers réglés mais introuvables : rien");
    }

    #[test]
    fn links_without_direction() {
        let d = tmp("liens");
        let f = d.join("reseau.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let a = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Switch"})).1);
        let c = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Console"})).1);
        let (err, t) = tool("relier", json!({"fichier": fs, "de": a, "vers": c, "etiquette": "Dante", "pointes": "aucune"}));
        assert!(!err && t.contains("—"), "{t}");
        let e = id_in(&t);
        assert!(tool("relier", json!({"fichier": fs, "de": a, "vers": c, "pointes": "gauche"})).0);
        let (err, _) = tool("modifier", json!({"fichier": fs, "id": e, "pointilles": true}));
        assert!(!err);
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("\"pointes\": \"aucune\"") || t.contains("\"pointes\":\"aucune\""), "{t}");
        let b = files::load(&f).unwrap();
        let svg = export::with_layout(|l| export::to_svg(&b, &[], export::Options::default(), l)).unwrap();
        assert!(svg.contains("stroke-dasharray"), "pointillés dans le PDF");
        assert_eq!(svg.matches("<path d=\"M").count(), 1, "un trait, aucune pointe : {svg}");
    }

    #[test]
    fn ports_buses_and_backgrounds() {
        let d = tmp("ports");
        let f = d.join("patch.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let zone = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Régie", "fond": true, "largeur": 900, "hauteur": 500})).1);
        let mat = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Matrice", "x": 40, "y": 40})).1);
        let patch = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Patch", "x": 500, "y": 40})).1);
        assert!(tool("relier", json!({"fichier": fs, "de": zone, "vers": mat})).0, "pas de lien sur un fond");
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": mat, "champs": {"entrees": "20", "sorties": "20"}}));
        assert!(!err, "{t}");
        tool("fiche_modifier", json!({"fichier": fs, "id": patch, "champs": {"entrees": "24"}}));
        let b = files::load(&f).unwrap();
        assert!(b.node(mat).unwrap().rect.height() >= 20.0 * crate::board::PORT_PITCH, "agrandie pour ses 20 connecteurs");
        // 10 câbles, de la sortie 5 à l'entrée 11.
        let (err, t) = tool("relier", json!({"fichier": fs, "de": mat, "vers": patch, "quantite": 10, "port_depart": 5, "port_arrivee": 11, "etiquette": "SDI"}));
        assert!(!err, "{t}");
        let e = id_in(&t);
        // Un lien simple de plus va sur les premiers connecteurs libres.
        let e2 = id_in(&tool("relier", json!({"fichier": fs, "de": mat, "vers": patch})).1);
        let b = files::load(&f).unwrap();
        assert_eq!(b.edge(e).unwrap().from, End::port(mat, PortSide::Out, 4, 10));
        assert_eq!(b.edge(e).unwrap().to, End::port(patch, PortSide::In, 10, 10));
        assert_eq!(b.edge(e2).unwrap().from, End::port(mat, PortSide::Out, 0, 1));
        let r = fiche::connections(&b);
        let row = r.rows.iter().find(|r| r[6] == "SDI").unwrap();
        assert_eq!((row[1].as_str(), row[3].as_str(), row[5].as_str()), ("10", "OUT 5-14", "IN 11-20"));
        assert!(r.flagged.is_empty());
        // Un lien sur un connecteur déjà pris : signalé.
        tool("relier", json!({"fichier": fs, "de": mat, "vers": patch, "port_depart": 7}));
        let b = files::load(&f).unwrap();
        assert_eq!(fiche::connections(&b).flagged.len(), 2);
        assert!(tool("relier", json!({"fichier": fs, "de": mat, "vers": patch, "port_arrivee": 30})).0, "il n'y a que 24 entrées");
        let svg = export::with_layout(|l| export::to_svg(&b, &[], export::Options::default(), l)).unwrap();
        assert!(svg.contains(">10</text>"), "nombre de câbles dans le PDF");
        assert!(svg.matches("<circle").count() >= 64, "connecteurs dans le PDF");
    }

    #[test]
    fn network_cards() {
        let d = tmp("cartes");
        let f = d.join("reseau.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs}));
        let con = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Console", "x": 40, "y": 200})).1);
        let sw = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "Switch", "x": 400, "y": 40})).1);
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": con, "cartes": [
            {"nom": "Dante primaire", "reseau": "Dante A", "ip": "10.104.0.10", "masque": "/16", "afficher": ["ip"]},
            {"nom": "Dante secondaire", "reseau": "Dante B", "ip": "10.105.0.10", "dns": "10.105.0.1"}
        ]}));
        assert!(!err, "{t}");
        assert!(tool("fiche_modifier", json!({"fichier": fs, "id": con, "cartes": [{"ip": "999.1.1.1"}]})).0, "IP mal formée refusée");
        assert!(tool("fiche_modifier", json!({"fichier": fs, "id": con, "cartes": [{"vitesse": "1G"}]})).0, "champ inconnu refusé");
        // Raccourci d'une seule carte, et 24 prises réseau.
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": sw, "champs": {"ip": "10.104.0.10", "ports_reseau": "8"}}));
        assert!(!err && !t.contains("double"), "le switch n'a pas de réseau nommé : pas le même réseau que Dante A ({t})");
        let (err, t) = tool("fiche_modifier", json!({"fichier": fs, "id": sw, "cartes": [{"reseau": "dante a", "ip": "10.104.0.10"}]}));
        assert!(!err && t.contains("IP en double"), "{t}");
        let (err, t) = tool("relier", json!({"fichier": fs, "de": con, "vers": sw, "port_depart": "NET 2", "port_arrivee": "net 5"}));
        assert!(!err, "{t}");
        assert!(t.contains("—"), "lien de réseau sans pointe : {t}");
        assert!(tool("relier", json!({"fichier": fs, "de": con, "vers": sw, "port_arrivee": "NET 9"})).0, "8 prises seulement");
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("NET 2 · Dante secondaire") && t.contains("Dante primaire"), "{t}");
        let b = files::load(&f).unwrap();
        assert_eq!(b.node(con).unwrap().fiche.as_ref().unwrap().cartes.len(), 2);
        assert_eq!(b.node(sw).unwrap().port_counts().net, 8);
        let plan = fiche::ip_plan(&b);
        assert_eq!(plan.rows.len(), 3);
        assert_eq!(plan.headers[0], "Réseau");
        let svg = export::with_layout(|l| export::to_svg(&b, &[], export::Options::default(), l)).unwrap();
        assert!(svg.contains(">Dante primaire :</text>") && svg.contains(">IP 10.104.0.10</text>"), "{svg}");
    }

    #[test]
    fn widths_and_text_sizes() {
        let d = tmp("reglages");
        let f = d.join("r.board");
        let fs = f.to_str().unwrap();
        tool("schema_creer", json!({"fichier": fs, "ecraser": true}));
        let a = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "A", "x": 0, "y": 0})).1);
        let c = id_in(&tool("bloc_ajouter", json!({"fichier": fs, "sorte": "rectangle", "texte": "B", "x": 400, "y": 0})).1);
        let e = id_in(&tool("relier", json!({"fichier": fs, "de": a, "vers": c, "epaisseur": 6, "etiquette": "SDI"})).1);
        assert!(tool("relier", json!({"fichier": fs, "de": a, "vers": c, "epaisseur": 9})).0, "6 crans");
        tool("fiche_modifier", json!({"fichier": fs, "id": a, "champs": {"nom": "Caméra", "ip": "10.0.0.1"}, "afficher": ["nom", "ip"]}));
        let (err, t) = tool("reglages_schema", json!({"fichier": fs, "epaisseur": 3, "etiquettes": "grande",
            "champs": {"nom": {"taille": "tres_grand"}, "carte.ip": {"taille": "petit", "gras": true}}}));
        assert!(!err, "{t}");
        assert!(tool("reglages_schema", json!({"fichier": fs, "champs": {"vitesse": {"taille": "grand"}}})).0, "champ inconnu");
        assert!(tool("reglages_schema", json!({"fichier": fs, "etiquettes": "énorme"})).0);
        let b = files::load(&f).unwrap();
        assert_eq!(b.edge(e).unwrap().epaisseur, Some(5));
        assert_eq!(b.reglages.width(None), 4.0);
        assert_eq!(b.reglages.font("nom"), (19.0, true));
        assert_eq!(b.reglages.font("carte.ip"), (10.0, true));
        let (_, t) = tool("schema_lire", json!({"fichier": fs}));
        assert!(t.contains("\"reglages\"") && t.contains("\"epaisseur\": 6"), "{t}");
        // Dans le PDF : trait du lien réglé à 9, étiquette en grand, nom en très grand.
        let svg = export::with_layout(|l| export::to_svg(&b, &[], export::Options::default(), l)).unwrap();
        assert!(svg.contains("stroke-width=\"9.00\""), "{svg}");
        assert!(svg.contains("font-size=\"19.00\" font-weight=\"700\""), "nom en très grand et gras");
        // Lien remis « comme le schéma ».
        tool("modifier", json!({"fichier": fs, "id": e, "epaisseur": 0}));
        assert_eq!(files::load(&f).unwrap().edge(e).unwrap().epaisseur, None);
        // Retour aux réglages d'usine : plus rien d'écrit dans le fichier.
        tool("reglages_schema", json!({"fichier": fs, "usine": true}));
        assert!(!std::fs::read_to_string(&f).unwrap().contains("reglages"));
    }
}
