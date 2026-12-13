//! Base de matériel GDM : lecture d'un export (.xlsx ou .csv), gardée sur
//! cet ordinateur, pour remplir les fiches (catalogue de modèles) et poser
//! d'un coup le contenu d'un rack (hashtag).
//!
//! Lu en local, jamais en ligne. On ne garde que ce qui sert aux schémas :
//! ni factures, ni fournisseurs, ni lieux de stockage.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Une unité physique de la base.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    #[serde(default)]
    pub secteur: String,
    #[serde(default)]
    pub categorie: String,
    pub description: String,
    #[serde(default)]
    pub marque: String,
    /// N° de série (colonne « UNIT »).
    #[serde(default)]
    pub serie: String,
    #[serde(default)]
    pub code_barre: String,
    /// Prix d'achat (CHF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix: Option<f64>,
    /// Date d'achat, en jours (numéro de série Excel) : sert à prendre le
    /// prix le plus récent d'un modèle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub achat: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// Un export importé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Base {
    /// Nom du fichier importé.
    pub fichier: String,
    /// « Édité le … » lu dans l'export, s'il y est.
    #[serde(default)]
    pub edite_le: String,
    /// Secteurs présents (Vidéo, Son…).
    #[serde(default)]
    pub secteurs: Vec<String>,
    pub unites: Vec<Unit>,
}

/// Un modèle : les unités de même description, marque et catégorie.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub secteur: String,
    pub categorie: String,
    pub description: String,
    pub marque: String,
    pub count: usize,
    /// Prix d'achat le plus récent connu.
    pub prix: Option<f64>,
}

// ------------------------------------------------------------------ Lecture

/// En-tête comparable : majuscules, sans accents ni espaces superflus.
fn norm(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' => 'E',
            'à' | 'â' | 'À' | 'Â' => 'A',
            'î' | 'ï' => 'I',
            'ô' | 'Ô' => 'O',
            'ù' | 'û' | 'ü' => 'U',
            'ç' | 'Ç' => 'C',
            c => c.to_ascii_uppercase(),
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cellule lue : texte, ou nombre.
#[derive(Clone, Debug, PartialEq)]
enum Cell {
    Empty,
    Text(String),
    Num(f64),
}

impl Cell {
    fn text(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Text(t) => t.trim().to_string(),
            Cell::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
            Cell::Num(n) => format!("{n}"),
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Cell::Num(n) => Some(*n),
            Cell::Text(t) => crate::table::parse_number(t),
            Cell::Empty => None,
        }
    }

    fn is_empty(&self) -> bool {
        self.text().is_empty()
    }
}

fn read_xlsx(path: &Path) -> Result<Vec<Vec<Cell>>, String> {
    use calamine::{Data, Reader, open_workbook_auto};
    let mut wb = open_workbook_auto(path).map_err(|e| format!("Lecture impossible : {e}"))?;
    let name = wb.sheet_names().first().cloned().ok_or("Le classeur est vide")?;
    let range = wb.worksheet_range(&name).map_err(|e| format!("Lecture impossible : {e}"))?;
    Ok(range
        .rows()
        .map(|r| {
            r.iter()
                .map(|c| match c {
                    Data::Empty => Cell::Empty,
                    Data::String(s) => Cell::Text(s.clone()),
                    Data::Float(f) => Cell::Num(*f),
                    Data::Int(i) => Cell::Num(*i as f64),
                    Data::Bool(b) => Cell::Text(if *b { "oui" } else { "non" }.into()),
                    Data::DateTime(d) => Cell::Num(d.as_f64()),
                    Data::DateTimeIso(s) | Data::DurationIso(s) => Cell::Text(s.clone()),
                    Data::Error(_) => Cell::Empty,
                })
                .collect()
        })
        .collect())
}

/// CSV : UTF-8 (BOM accepté) ou Latin-1 (vieux Excel), séparateur `;`,
/// `,` ou tabulation, guillemets à la façon d'Excel.
fn read_csv(path: &Path) -> Result<Vec<Vec<Cell>>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Lecture impossible : {e}"))?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let sep = [';', '\t', ','].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap_or(';');
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    Ok(rows
        .into_iter()
        .map(|r| {
            r.into_iter()
                .map(|t| {
                    let t = t.trim().trim_start_matches('\'').to_string();
                    if t.is_empty() { Cell::Empty } else { Cell::Text(t) }
                })
                .collect()
        })
        .collect())
}

/// Date « jj/mm/aaaa » en numéro de série Excel (pour comparer).
fn date_serial(s: &str) -> Option<f64> {
    let mut it = s.split(['/', '.', '-']).map(|x| x.trim().parse::<i64>().ok());
    let (d, m, y) = (it.next()??, it.next()??, it.next()??);
    let (y, d) = if d > 31 { (d, y) } else { (y, d) }; // aaaa-mm-jj
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y * 372 + m * 31 + d) as f64 - 1900.0 * 372.0)
}

/// Lit un export GDM. L'en-tête est cherché dans les 30 premières lignes
/// (le titre et la date d'édition peuvent précéder).
pub fn read(path: &Path) -> Result<Base, String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let rows = match ext.as_str() {
        "csv" | "txt" => read_csv(path)?,
        _ => read_xlsx(path)?,
    };
    parse(rows, path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

fn parse(rows: Vec<Vec<Cell>>, fichier: String) -> Result<Base, String> {
    let head = rows
        .iter()
        .take(30)
        .position(|r| r.iter().any(|c| norm(&c.text()) == "DESCRIPTION"))
        .ok_or("En-tête introuvable : il faut une colonne « DESCRIPTION » (export GDM)")?;
    let hdr: Vec<String> = rows[head].iter().map(|c| norm(&c.text())).collect();
    let col = |pred: &dyn Fn(&str) -> bool| hdr.iter().position(|h| pred(h));
    let c_desc = col(&|h| h == "DESCRIPTION").expect("trouvé");
    let c_sect = col(&|h| h == "SECTEUR");
    let c_cat = col(&|h| h.starts_with("CATEGORIE"));
    let c_marque = col(&|h| h == "MARQUE" || h == "FABRICANT");
    let c_serie = col(&|h| h == "UNIT" || h.starts_with("N DE SERIE") || h == "SERIE");
    let c_code = col(&|h| h.starts_with("CODE"));
    let c_prix = col(&|h| h.starts_with("PRIX"));
    let c_date = col(&|h| h.starts_with("DATE ACHAT") || h == "DATE D'ACHAT");
    let c_tags = col(&|h| h.starts_with("HASHTAG") || h == "TAGS");
    let data: Vec<&Vec<Cell>> = rows[head + 1..].iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect();
    // Identifiant GDM : colonne « ID », sinon une colonne sans titre faite
    // d'entiers tous différents (la dernière de l'export).
    let c_id = col(&|h| h == "ID" || h == "ID GDM").or_else(|| {
        let width = data.iter().map(|r| r.len()).max().unwrap_or(0);
        (0..width).rev().find(|&i| {
            hdr.get(i).is_none_or(|h| h.is_empty()) && {
                let vals: Vec<f64> = data.iter().filter_map(|r| r.get(i).and_then(Cell::number)).collect();
                vals.len() == data.len() && !vals.is_empty() && vals.iter().all(|v| v.fract() == 0.0) && {
                    let mut s: Vec<i64> = vals.iter().map(|v| *v as i64).collect();
                    s.sort_unstable();
                    s.windows(2).all(|w| w[0] != w[1])
                }
            }
        })
    });
    let edite_le = rows[..head]
        .iter()
        .flatten()
        .find_map(|c| {
            let t = c.text();
            let i = t.to_lowercase().find("édité le")?;
            Some(t[i + "édité le".len()..].trim().to_string())
        })
        .unwrap_or_default();
    let get = |r: &Vec<Cell>, c: Option<usize>| c.and_then(|i| r.get(i)).cloned().unwrap_or(Cell::Empty);
    let mut unites = Vec::new();
    for r in data {
        let description = get(r, Some(c_desc)).text();
        if description.is_empty() {
            continue;
        }
        let marque = get(r, c_marque).text();
        let marque = if marque.trim_matches(|c: char| c == '-' || c.is_whitespace()).is_empty() { String::new() } else { marque };
        let achat = match get(r, c_date) {
            Cell::Num(n) => Some(n),
            c => date_serial(&c.text()),
        };
        unites.push(Unit {
            id: get(r, c_id).number().map(|v| v as i64),
            secteur: get(r, c_sect).text(),
            categorie: get(r, c_cat).text(),
            description,
            marque,
            serie: get(r, c_serie).text(),
            code_barre: get(r, c_code).text(),
            prix: get(r, c_prix).number().filter(|p| *p > 0.0),
            achat,
            tags: get(r, c_tags).text().split_whitespace().filter(|t| t.starts_with('#') && t.len() > 1).map(str::to_string).collect(),
        });
    }
    if unites.is_empty() {
        return Err("Aucune ligne de matériel dans ce fichier".into());
    }
    let mut secteurs: Vec<String> = unites.iter().map(|u| u.secteur.clone()).filter(|s| !s.is_empty()).collect();
    secteurs.sort();
    secteurs.dedup();
    Ok(Base { fichier, edite_le, secteurs, unites })
}

// -------------------------------------------------------------- Rangement

fn store_path() -> PathBuf {
    crate::files::app_dir().join("base-gdm.json")
}

/// Les bases importées sur cet ordinateur.
pub fn load() -> Vec<Base> {
    std::fs::read_to_string(store_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(bases: &[Base]) -> std::io::Result<()> {
    std::fs::create_dir_all(crate::files::app_dir())?;
    let json = serde_json::to_string(bases).map_err(std::io::Error::other)?;
    crate::files::write_atomic(&store_path(), &json)
}

/// Ajoute une base : elle remplace celle qui couvre les mêmes secteurs (un
/// nouvel export de la vidéo remplace l'ancien, le son s'ajoute à côté).
pub fn merge(bases: &mut Vec<Base>, new: Base) {
    bases.retain(|b| b.secteurs != new.secteurs || (b.secteurs.is_empty() && b.fichier != new.fichier));
    bases.push(new);
    bases.sort_by(|a, b| a.secteurs.cmp(&b.secteurs));
}

// ---------------------------------------------------------- Interrogation

/// Les modèles de toutes les bases, triés par secteur, catégorie, description.
pub fn models(bases: &[Base]) -> Vec<Model> {
    // (secteur, catégorie, description, marque) → (nombre, (date d'achat, prix) le plus récent)
    type Key = (String, String, String, String);
    let mut m: BTreeMap<Key, (usize, Option<(f64, f64)>)> = BTreeMap::new();
    for u in bases.iter().flat_map(|b| &b.unites) {
        let key = (u.secteur.clone(), u.categorie.trim().to_string(), u.description.clone(), u.marque.clone());
        let e = m.entry(key).or_insert((0, None));
        e.0 += 1;
        // Le prix de l'achat le plus récent (sans date : en dernier recours).
        if let Some(p) = u.prix {
            let when = u.achat.unwrap_or(f64::MIN);
            if e.1.is_none_or(|(w, _)| when >= w) {
                e.1 = Some((when, p));
            }
        }
    }
    m.into_iter()
        .map(|((secteur, categorie, description, marque), (count, p))| Model { secteur, categorie, description, marque, count, prix: p.map(|x| x.1) })
        .collect()
}

/// Recherche : tous les mots tapés doivent se trouver (sans tenir compte
/// des accents ni de la casse) dans la description, la marque ou la catégorie.
pub fn search<'a>(models: &'a [Model], query: &str) -> Vec<&'a Model> {
    let words: Vec<String> = query.split_whitespace().map(norm).collect();
    models
        .iter()
        .filter(|m| {
            let hay = norm(&format!("{} {} {}", m.description, m.marque, m.categorie));
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// Les hashtags (racks…) et leurs unités.
pub fn racks(bases: &[Base]) -> BTreeMap<String, Vec<&Unit>> {
    let mut m: BTreeMap<String, Vec<&Unit>> = BTreeMap::new();
    for u in bases.iter().flat_map(|b| &b.unites) {
        for t in &u.tags {
            m.entry(t.clone()).or_default().push(u);
        }
    }
    m
}

/// Prix d'achat le plus récent du modèle d'une unité.
pub fn model_price(models: &[Model], u: &Unit) -> Option<f64> {
    models.iter().find(|m| m.description == u.description && m.marque == u.marque && m.categorie == u.categorie.trim()).and_then(|m| m.prix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Cell {
        Cell::Text(s.into())
    }

    fn sample() -> Vec<Vec<Cell>> {
        vec![
            vec![t("Base de données GDM")],
            vec![t("Comédie de Genève · Édité le 13/12/2026")],
            vec![],
            vec![t("SECTEUR"), t("CATÉGORIE"), t("DESCRIPTION"), t("MARQUE"), t("UNIT"), t("CODE-BARRE UNIT"), t("PRIX ACHAT en CHF"), t("DATE ACHAT"), t("FOURNISSEUR"), t("HASHTAG"), Cell::Empty],
            vec![t("Vidéo"), t("Projecteur "), t("Laser - PT-RZ970"), t("PANASONIC"), t("SH1"), t("281"), Cell::Num(17780.0), Cell::Num(43831.0), t("Secret SA"), t(" #RACK_A"), Cell::Num(127635.0)],
            vec![t("Vidéo"), t("Projecteur "), t("Laser - PT-RZ970"), t("PANASONIC"), t("SH2"), Cell::Empty, Cell::Num(15000.0), Cell::Num(40000.0), Cell::Empty, t(" #RACK_A #RACK_B"), Cell::Num(127636.0)],
            vec![t("Vidéo"), t("Câblage Vidéo"), t("SDI 10m"), t(" -"), t("C1"), Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Num(127637.0)],
        ]
    }

    #[test]
    fn reads_a_gdm_export() {
        let b = parse(sample(), "BDD.xlsx".into()).unwrap();
        assert_eq!(b.edite_le, "13/12/2026");
        assert_eq!(b.secteurs, ["Vidéo"]);
        assert_eq!(b.unites.len(), 3);
        let u = &b.unites[0];
        assert_eq!((u.id, u.serie.as_str(), u.code_barre.as_str(), u.prix), (Some(127635), "SH1", "281", Some(17780.0)));
        assert_eq!(b.unites[2].marque, "", "« - » = pas de marque");
        // Rien des fournisseurs n'est gardé.
        assert!(!serde_json::to_string(&b).unwrap().contains("Secret"));
        let m = models(std::slice::from_ref(&b));
        assert_eq!(m.len(), 2);
        let rz = m.iter().find(|x| x.description.contains("RZ970")).unwrap();
        assert_eq!((rz.count, rz.prix, rz.categorie.as_str()), (2, Some(17780.0), "Projecteur"), "prix de l'achat le plus récent");
        assert_eq!(search(&m, "rz970 panasonic").len(), 1);
        assert_eq!(search(&m, "cablage video").len(), 1, "sans accents");
        let r = racks(std::slice::from_ref(&b));
        assert_eq!((r["#RACK_A"].len(), r["#RACK_B"].len()), (2, 1));
    }

    #[test]
    fn csv_and_merging() {
        let dir = std::env::temp_dir().join(format!("skemz-gdm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("son.csv");
        std::fs::write(&p, "\u{feff}SECTEUR;CATÉGORIE;DESCRIPTION;MARQUE;PRIX ACHAT\nSon;Console;\"CL5; FOH\";YAMAHA;1'250.50\n").unwrap();
        let son = read(&p).unwrap();
        assert_eq!(son.unites[0].description, "CL5; FOH");
        assert_eq!(son.unites[0].prix, Some(1250.5));
        let video = parse(sample(), "v.xlsx".into()).unwrap();
        let mut bases = vec![video.clone()];
        merge(&mut bases, son);
        assert_eq!(bases.len(), 2, "le son s'ajoute");
        merge(&mut bases, video);
        assert_eq!(bases.len(), 2, "un nouvel export vidéo remplace l'ancien");
        assert!(parse(vec![vec![t("rien")]], "x".into()).is_err());
    }
}

#[cfg(test)]
mod real_file {
    /// Essai sur un vrai export, s'il est fourni : SKEMZ_GDM=/chemin/export.xlsx
    #[test]
    #[ignore]
    fn real_export() {
        let Ok(p) = std::env::var("SKEMZ_GDM") else { return };
        let t = std::time::Instant::now();
        let b = super::read(std::path::Path::new(&p)).unwrap();
        let m = super::models(std::slice::from_ref(&b));
        let r = super::racks(std::slice::from_ref(&b));
        eprintln!("{} unités, {} modèles, {} racks, édité le {}, lu en {:?}", b.unites.len(), m.len(), r.len(), b.edite_le, t.elapsed());
        for (k, v) in &r {
            eprintln!("  {k} : {}", v.len());
        }
        let ids = b.unites.iter().filter(|u| u.id.is_some()).count();
        eprintln!("id : {ids} ; prix : {} ; json : {} Ko", m.iter().filter(|x| x.prix.is_some()).count(), serde_json::to_string(&b).unwrap().len() / 1024);
        for x in super::search(&m, "pt rz").iter().take(3) {
            eprintln!("  {} | {} | {} | {:?}", x.categorie, x.marque, x.description, x.prix);
        }
    }
}
