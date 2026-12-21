//! Fiche type d'un symbole de la bibliothèque : les caractéristiques d'un
//! modèle (fabricant, modèle, connecteurs, cartes réseau), rangées dans le
//! fichier image lui-même, pour qu'elles voyagent avec lui (copie, mail,
//! autre bibliothèque).
//!
//! - PNG : un bloc de texte iTXt (mot-clé `skemz:fiche`), ajouté avant la
//!   fin du fichier ; l'image n'est pas réencodée.
//! - SVG : un bloc `<metadata id="skemz-fiche">` juste après `<svg …>`.
//! - JPEG : pas de place propre ; enregistrer une fiche le convertit en PNG.
//!
//! Seuls les champs qui décrivent le modèle sont gardés : ceux propres à un
//! exemplaire (nom, emplacement, n° de série, IP…) ne vont jamais dans une
//! fiche type, sinon chaque objet posé aurait la même IP.

use crate::fiche::{Carte, Fiche};
use std::path::{Path, PathBuf};

/// Mot-clé du bloc iTXt d'un PNG.
const PNG_KEY: &[u8] = b"skemz:fiche";
/// Début du bloc de métadonnées d'un SVG.
const SVG_OPEN: &str = "<metadata id=\"skemz-fiche\">";

/// Champs d'un appareil qui décrivent le modèle.
pub const MODEL_FIELDS: &[&str] = &["fabricant", "modele", "entrees", "sorties", "ports_reseau"];
/// Champs d'une carte réseau qui décrivent le modèle (pas l'IP, le masque,
/// la passerelle, le DNS, le VLAN ni la MAC, propres à chaque exemplaire).
pub const MODEL_CARD_FIELDS: &[&str] = &["nom", "reseau", "ports"];

/// La part « modèle » d'une fiche ; None si elle n'en a aucune.
pub fn model_of(f: &Fiche) -> Option<Fiche> {
    let mut m = Fiche::default();
    for k in MODEL_FIELDS {
        let v = f.get(k).trim();
        if !v.is_empty() {
            m.set(k, v);
        }
    }
    // Toutes les cartes, même vidées de leur IP : leur nombre fait les prises réseau.
    m.cartes = f
        .cartes
        .iter()
        .map(|c| {
            let mut n = Carte::default();
            for k in MODEL_CARD_FIELDS {
                let v = c.get(k).trim();
                if !v.is_empty() {
                    n.set(k, v);
                }
            }
            n.afficher = c.afficher.clone();
            n
        })
        .collect();
    m.hors_liste = f.hors_liste;
    if m.champs.is_empty() && m.cartes.is_empty() && !m.hors_liste {
        return None;
    }
    m.afficher = f.afficher.clone();
    Some(m)
}

/// Résumé d'une fiche type : « Shure SM58 · 1 sortie ».
pub fn summary(m: &Fiche) -> String {
    let mut parts = Vec::new();
    let id = format!("{} {}", m.get("fabricant").trim(), m.get("modele").trim()).trim().to_string();
    if !id.is_empty() {
        parts.push(id);
    }
    for (k, one, many) in [("entrees", "entrée", "entrées"), ("sorties", "sortie", "sorties"), ("ports_reseau", "prise réseau", "prises réseau")] {
        match m.get(k).trim() {
            "" => {}
            "1" => parts.push(format!("1 {one}")),
            v => parts.push(format!("{v} {many}")),
        }
    }
    let names: Vec<&str> = m.cartes.iter().map(|c| c.get("nom").trim()).filter(|n| !n.is_empty()).collect();
    match (m.cartes.len(), names.is_empty()) {
        (0, _) => {}
        (_, false) => parts.push(format!("cartes : {}", names.join(", "))),
        (1, true) => parts.push("1 carte réseau".into()),
        (n, true) => parts.push(format!("{n} cartes réseau")),
    }
    if m.hors_liste {
        parts.push("hors liste du matériel".into());
    }
    parts.join(" · ")
}

fn is_svg(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

fn is_jpeg(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
}

/// Fiche type d'un fichier image (None : pas de fiche, ou illisible).
pub fn read(path: &Path) -> Option<Fiche> {
    read_bytes(&std::fs::read(path).ok()?, is_svg(path))
}

/// Fiche type rangée dans les octets d'une image.
pub fn read_bytes(bytes: &[u8], svg: bool) -> Option<Fiche> {
    let json = if svg { svg_read(std::str::from_utf8(bytes).ok()?)? } else { png_read(bytes)? };
    let f: Fiche = serde_json::from_str(&json).ok()?;
    // Seulement les champs de modèle, même si le fichier en porte d'autres.
    model_of(&f)
}

/// Range la fiche type `model` dans l'image (None : la retire). Un JPEG
/// devient un PNG du même nom, l'ancien fichier est supprimé. Renvoie le
/// chemin de l'image.
pub fn write(path: &Path, model: Option<&Fiche>) -> Result<PathBuf, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Lecture impossible : {e}"))?;
    let json = match model.and_then(model_of) {
        Some(m) => Some(serde_json::to_string(&m).map_err(|e| e.to_string())?),
        None => None,
    };
    if is_svg(path) {
        let text = std::str::from_utf8(&bytes).map_err(|_| "SVG illisible (pas en UTF-8)".to_string())?;
        write_atomic(path, svg_write(text, json.as_deref())?.as_bytes())?;
        return Ok(path.to_path_buf());
    }
    if !is_jpeg(path) {
        write_atomic(path, &png_write(&bytes, json.as_deref())?)?;
        return Ok(path.to_path_buf());
    }
    let Some(json) = json else { return Ok(path.to_path_buf()) };
    let img = image::load_from_memory(&bytes).map_err(|e| format!("Image illisible : {e}"))?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| format!("Conversion en PNG impossible : {e}"))?;
    let folder = path.parent().ok_or("Dossier introuvable")?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Image".into());
    let dest = crate::library::free_path(folder, &stem, "png");
    write_atomic(&dest, &png_write(&png, Some(&json))?)?;
    std::fs::remove_file(path).map_err(|e| format!("Le PNG est fait, mais le JPEG reste : {e}"))?;
    Ok(dest)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("skemz-tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("Écriture impossible : {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Écriture impossible : {e}"))
}

// ---------------------------------------------------------------- PNG

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Blocs d'un PNG : (type, contenu).
fn png_chunks(bytes: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    let mut rest = bytes.strip_prefix(PNG_SIGNATURE)?;
    let mut out = Vec::new();
    while rest.len() >= 12 {
        let len = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let kind: [u8; 4] = rest[4..8].try_into().ok()?;
        let data = rest.get(8..8 + len)?;
        out.push((kind, data));
        rest = rest.get(12 + len..)?;
        if &kind == b"IEND" {
            return Some(out);
        }
    }
    None
}

/// Le bloc iTXt de SKEMZ : mot-clé, puis (compression 0, méthode 0,
/// langue vide, mot-clé traduit vide), puis le texte en UTF-8.
fn is_ours(kind: &[u8; 4], data: &[u8]) -> bool {
    (kind == b"iTXt" || kind == b"tEXt") && data.strip_prefix(PNG_KEY).is_some_and(|r| r.first() == Some(&0))
}

fn png_read(bytes: &[u8]) -> Option<String> {
    let (_, data) = png_chunks(bytes)?.into_iter().find(|(k, d)| k == b"iTXt" && is_ours(k, d))?;
    let rest = &data[PNG_KEY.len() + 1..];
    // Texte non compressé seulement (c'est ainsi que SKEMZ l'écrit).
    if rest.first() != Some(&0) {
        return None;
    }
    let rest = rest.get(2..)?;
    let lang_end = rest.iter().position(|b| *b == 0)?;
    let rest = &rest[lang_end + 1..];
    let tr_end = rest.iter().position(|b| *b == 0)?;
    String::from_utf8(rest[tr_end + 1..].to_vec()).ok()
}

fn png_write(bytes: &[u8], json: Option<&str>) -> Result<Vec<u8>, String> {
    let chunks = png_chunks(bytes).ok_or("PNG illisible")?;
    let mut out = PNG_SIGNATURE.to_vec();
    for (kind, data) in chunks {
        if is_ours(&kind, data) {
            continue;
        }
        if &kind == b"IEND"
            && let Some(json) = json
        {
            let mut text = PNG_KEY.to_vec();
            text.extend_from_slice(&[0, 0, 0, 0, 0]);
            text.extend_from_slice(json.as_bytes());
            push_chunk(&mut out, b"iTXt", &text);
        }
        push_chunk(&mut out, &kind, data);
    }
    Ok(out)
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut c = Crc::default();
    c.update(kind);
    c.update(data);
    out.extend_from_slice(&c.finish().to_be_bytes());
}

/// CRC-32 des blocs PNG (polynôme 0xEDB88320).
#[derive(Default)]
struct Crc(u32);

impl Crc {
    fn update(&mut self, bytes: &[u8]) {
        let mut c = !self.0;
        for b in bytes {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        self.0 = !c;
    }

    fn finish(self) -> u32 {
        self.0
    }
}

// ---------------------------------------------------------------- SVG

fn svg_read(text: &str) -> Option<String> {
    let start = text.find(SVG_OPEN)? + SVG_OPEN.len();
    let end = start + text[start..].find("</metadata>")?;
    let inner = text[start..end].trim();
    let inner = inner.strip_prefix("<![CDATA[").and_then(|s| s.strip_suffix("]]>")).unwrap_or(inner);
    Some(inner.to_string())
}

fn svg_write(text: &str, json: Option<&str>) -> Result<String, String> {
    // Ancienne fiche retirée.
    let mut text = text.to_string();
    if let Some(a) = text.find(SVG_OPEN)
        && let Some(len) = text[a..].find("</metadata>")
    {
        text.replace_range(a..a + len + "</metadata>".len(), "");
    }
    let Some(json) = json else { return Ok(text) };
    // Juste après la balise <svg …> (après les commentaires et le prologue).
    let svg = text.find("<svg").ok_or("SVG illisible (pas de balise <svg>)")?;
    let close = svg + text[svg..].find('>').ok_or("SVG illisible")?;
    if text[..close].ends_with('/') {
        return Err("SVG vide".into());
    }
    // « ]]> » ne peut apparaître que dans une chaîne JSON : on l'échappe.
    let block = format!("{SVG_OPEN}<![CDATA[{}]]></metadata>", json.replace("]]>", "]]\\u003e"));
    text.insert_str(close + 1, &block);
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console() -> Fiche {
        let mut f = Fiche::default();
        for (k, v) in [("nom", "Console face"), ("fabricant", "Yamaha"), ("modele", "QL5"), ("entrees", "32"), ("sorties", "16"), ("serie", "S/N 123"), ("emplacement", "Régie")] {
            f.set(k, v);
        }
        let mut c = Carte::default();
        c.set("nom", "Dante primaire");
        c.set("ip", "192.168.10.21");
        c.set("reseau", "Dante A");
        f.cartes.push(c);
        f.show("modele", true);
        f.numero = 4;
        f
    }

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("skemz-fiche-type-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn image_bytes(format: image::ImageFormat) -> Vec<u8> {
        let img = image::RgbImage::from_fn(8, 6, |x, y| image::Rgb([x as u8 * 30, y as u8 * 40, 90]));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), format).unwrap();
        out
    }

    #[test]
    fn only_model_fields_are_kept() {
        let m = model_of(&console()).unwrap();
        assert_eq!(m.get("modele"), "QL5");
        assert_eq!((m.get("nom"), m.get("serie"), m.get("emplacement")), ("", "", ""), "propres à l'exemplaire");
        assert_eq!(m.cartes.len(), 1);
        assert_eq!((m.cartes[0].get("nom"), m.cartes[0].get("ip")), ("Dante primaire", ""), "pas d'IP dans une fiche type");
        assert_eq!(m.numero, 0);
        assert_eq!(summary(&m), "Yamaha QL5 · 32 entrées · 16 sorties · cartes : Dante primaire");
        let mut only_name = Fiche::default();
        only_name.set("nom", "Cam cour");
        assert!(model_of(&only_name).is_none());
    }

    #[test]
    fn png_keeps_its_pixels_and_carries_the_fiche() {
        let d = tmp("png");
        let p = d.join("QL5.png");
        let original = image_bytes(image::ImageFormat::Png);
        std::fs::write(&p, &original).unwrap();
        assert!(read(&p).is_none());
        assert_eq!(write(&p, Some(&console())).unwrap(), p);
        // Réécrire ne double pas le bloc.
        write(&p, Some(&console())).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(png_chunks(&bytes).unwrap().iter().filter(|(k, d)| is_ours(k, d)).count(), 1);
        assert_eq!(read(&p).unwrap(), model_of(&console()).unwrap());
        // Mêmes pixels : le PNG se lit toujours, rien n'est réencodé.
        let a = image::load_from_memory(&original).unwrap().to_rgba8();
        let b = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(a, b);
        assert!(crate::images::rasterize_bytes(&bytes, false, 64).is_ok());
        // Retirer la fiche rend le fichier d'origine.
        write(&p, None).unwrap();
        assert!(read(&p).is_none());
        assert_eq!(std::fs::read(&p).unwrap(), original);
    }

    #[test]
    fn svg_carries_the_fiche_in_its_metadata() {
        let d = tmp("svg");
        let p = d.join("Console.svg");
        let svg = "<?xml version=\"1.0\"?>\n<!-- dessin -->\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\" fill=\"#c33\"/></svg>\n";
        std::fs::write(&p, svg).unwrap();
        let mut f = console();
        f.set("modele", "QL5 ]]> spéciale");
        write(&p, Some(&f)).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><metadata id=\"skemz-fiche\"><![CDATA["));
        assert_eq!(read(&p).unwrap().get("modele"), "QL5 ]]> spéciale");
        assert!(crate::images::rasterize_bytes(text.as_bytes(), true, 64).is_ok());
        write(&p, Some(&console())).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap().matches(SVG_OPEN).count(), 1);
        write(&p, None).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), svg);
    }

    #[test]
    fn placed_objects_take_the_model() {
        let b = crate::board::Board::default();
        let m = model_of(&console()).unwrap();
        let f = crate::fiche::for_library_object(&b, "Console", "Son", Some(&m));
        assert_eq!((f.get("fabricant"), f.get("modele"), f.get("entrees"), f.get("serie"), f.numero), ("Yamaha", "QL5", "32", "", 1));
        assert_eq!(f.name(), "QL5 1");
        assert!(f.shows("modele") && !f.shows("nom"), "ce qu'on affichait sur l'objet d'origine");
        let plain = crate::fiche::for_library_object(&b, "Console", "Son", None);
        assert_eq!((plain.get("modele"), plain.shows("nom")), ("Console", true));
        let instrument = crate::fiche::for_library_object(&b, "Basse", "Instruments/Cordes", None);
        assert!(instrument.hors_liste, "sous-dossier d'Instruments");
    }

    #[test]
    fn jpeg_becomes_png_to_keep_a_fiche() {
        let d = tmp("jpeg");
        let p = d.join("Projecteur.jpg");
        std::fs::write(&p, image_bytes(image::ImageFormat::Jpeg)).unwrap();
        // Retirer une fiche d'un JPEG : rien à faire.
        assert_eq!(write(&p, None).unwrap(), p);
        let q = write(&p, Some(&console())).unwrap();
        assert_eq!(q, d.join("Projecteur.png"));
        assert!(!p.exists());
        assert_eq!(read(&q).unwrap().get("modele"), "QL5");
    }
}
