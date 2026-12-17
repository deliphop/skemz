//! Réglages d'un schéma : épaisseur des liens, taille des étiquettes,
//! taille et graisse de chaque champ affiché sous les objets, familles de
//! câbles (couleur et câbles types).
//!
//! Enregistrés dans le fichier : un schéma s'affiche et s'imprime pareil
//! chez tout le monde. Des crans fixes plutôt que des valeurs libres, pour
//! que les schémas de l'équipe restent cohérents entre eux.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Épaisseurs de lien (unités du tableau), du plus fin au plus épais.
pub const EPAISSEURS: [f32; 6] = [2.0, 3.0, 4.0, 5.5, 7.0, 9.0];
/// Tailles des étiquettes de lien : petite, normale, grande, très grande.
pub const TAILLES_ETIQUETTE: [f32; 4] = [12.0, 15.0, 19.0, 24.0];
/// Tailles du texte sous les objets : petit, normal, grand, très grand.
pub const TAILLES_CHAMP: [f32; 4] = [10.0, 12.0, 15.0, 19.0];
/// Noms des quatre tailles de texte.
pub const NOMS_TAILLE: [&str; 4] = ["Petit", "Normal", "Grand", "Très grand"];
pub const NOMS_TAILLE_F: [&str; 4] = ["Petite", "Normale", "Grande", "Très grande"];

const NORMAL: u8 = 1;

/// Style d'un champ affiché sous les objets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StyleChamp {
    /// Cran dans `TAILLES_CHAMP`.
    pub taille: u8,
    pub gras: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Reglages {
    /// Cran d'épaisseur des liens qui n'ont pas le leur (`EPAISSEURS`).
    #[serde(default)]
    pub epaisseur: u8,
    /// Cran de taille des étiquettes de lien (`TAILLES_ETIQUETTE`).
    #[serde(default = "normal")]
    pub etiquettes: u8,
    /// Style par champ : clé de la fiche (« nom », « modele »…), ou
    /// « carte.<clé> » pour un champ d'une carte réseau. Absent : réglage
    /// par défaut (normal ; le nom de l'appareil en gras).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub champs: BTreeMap<String, StyleChamp>,
    /// Familles de câbles (vidéo, son…) : la couleur des liens et les
    /// câbles proposés dans leur fiche. Absentes du fichier tant qu'elles
    /// sont celles d'usine.
    #[serde(default = "familles_usine", skip_serializing_if = "is_usine")]
    pub familles: Vec<Famille>,
}

/// Une famille de câbles.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Famille {
    pub nom: String,
    /// RGBA
    pub couleur: [u8; 4],
    /// Câbles proposés dans la fiche d'un lien de cette famille.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cables: Vec<String>,
}

fn fam(nom: &str, rgb: [u8; 3], cables: &[&str]) -> Famille {
    Famille { nom: nom.into(), couleur: [rgb[0], rgb[1], rgb[2], 255], cables: cables.iter().map(|c| c.to_string()).collect() }
}

/// Familles de départ. Les couleurs de la Comédie : vidéo en vert, son
/// primaire en jaune (foncé, pour rester lisible sur fond blanc et à
/// l'impression), son secondaire en bleu ; les autres ne se confondent
/// pas avec elles.
pub fn familles_usine() -> Vec<Famille> {
    let son = ["XLR", "Multipaire", "Dante (Cat6)", "AES/EBU", "Jack", "Speakon", "MADI (fibre)"];
    vec![
        fam("Vidéo", [34, 150, 70], &["SDI 3G", "SDI 12G", "HDMI", "DisplayPort", "HDBaseT (Cat6)", "NDI (Cat6)", "Fibre"]),
        fam("Son primaire", [214, 158, 0], &son),
        fam("Son secondaire", [37, 99, 210], &son),
        fam("Réseau", [124, 77, 200], &["Cat6", "Cat6A", "Fibre monomode", "Fibre multimode"]),
        fam("DMX", [232, 112, 20], &["DMX 5 broches", "DMX 3 broches", "Art-Net / sACN (Cat6)"]),
        fam("Alimentation", [205, 45, 40], &["PowerCON", "PowerCON True1", "Schuko", "P17 16 A", "P17 32 A"]),
        fam("Autre", [110, 115, 125], &[]),
    ]
}

fn is_usine(f: &[Famille]) -> bool {
    f == familles_usine().as_slice()
}

fn normal() -> u8 {
    NORMAL
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { epaisseur: 0, etiquettes: NORMAL, champs: BTreeMap::new(), familles: familles_usine() }
    }
}

impl Reglages {
    pub fn is_default(&self) -> bool {
        self.epaisseur == 0 && self.etiquettes == NORMAL && self.champs.iter().all(|(k, s)| *s == default_style(k)) && is_usine(&self.familles)
    }

    /// Style d'un champ (réglé ou par défaut).
    pub fn style(&self, key: &str) -> StyleChamp {
        self.champs.get(key).copied().unwrap_or_else(|| default_style(key))
    }

    /// Taille et graisse d'un champ.
    pub fn font(&self, key: &str) -> (f32, bool) {
        let s = self.style(key);
        (TAILLES_CHAMP[(s.taille as usize).min(3)], s.gras)
    }

    /// Règle un champ ; revenir au réglage par défaut l'efface.
    pub fn set_style(&mut self, key: &str, s: StyleChamp) {
        if s == default_style(key) {
            self.champs.remove(key);
        } else {
            self.champs.insert(key.to_string(), s);
        }
    }

    /// Épaisseur d'un lien : son cran à lui, sinon celui du schéma.
    pub fn width(&self, own: Option<u8>) -> f32 {
        EPAISSEURS[(own.unwrap_or(self.epaisseur) as usize).min(EPAISSEURS.len() - 1)]
    }

    pub fn label_size(&self) -> f32 {
        TAILLES_ETIQUETTE[(self.etiquettes as usize).min(3)]
    }

    /// Taille des pointes pour une épaisseur : elles grossissent avec le trait.
    pub fn head_for(width: f32) -> f32 {
        12.0 + (width - 2.0) * 2.2
    }

    /// Famille d'après son nom (sans tenir compte des majuscules).
    pub fn famille(&self, nom: &str) -> Option<&Famille> {
        let nom = nom.trim();
        (!nom.is_empty()).then(|| self.familles.iter().find(|f| f.nom.eq_ignore_ascii_case(nom) || f.nom.to_lowercase() == nom.to_lowercase())).flatten()
    }

    /// Garde les crans dans leurs bornes (fichier modifié à la main).
    pub fn clamp(&mut self) {
        self.epaisseur = self.epaisseur.min(EPAISSEURS.len() as u8 - 1);
        self.etiquettes = self.etiquettes.min(3);
        for s in self.champs.values_mut() {
            s.taille = s.taille.min(3);
        }
    }
}

/// Réglage d'usine : tout en normal, le nom de l'appareil en gras (comme
/// avant la 0.16).
pub fn default_style(key: &str) -> StyleChamp {
    StyleChamp { taille: NORMAL, gras: key == "nom" }
}

// ---------------------------------------------------------------- Mes réglages

/// Réglages de départ des nouveaux schémas de cet utilisateur.
fn mine_path() -> std::path::PathBuf {
    crate::files::app_dir().join("reglages-nouveaux-schemas.json")
}

pub fn load_mine() -> Reglages {
    std::fs::read_to_string(mine_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Reglages>(&s).ok())
        .map(|mut r| {
            r.clamp();
            r
        })
        .unwrap_or_default()
}

pub fn save_mine(r: &Reglages) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(r).map_err(std::io::Error::other)?;
    crate::files::write_atomic(&mine_path(), &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_old_look() {
        let r = Reglages::default();
        assert!(r.is_default());
        assert_eq!(r.width(None), 2.0);
        assert_eq!(r.label_size(), 15.0);
        assert_eq!(r.font("nom"), (12.0, true));
        assert_eq!(r.font("carte.ip"), (12.0, false));
        let mut r = r;
        r.set_style("carte.ip", StyleChamp { taille: 0, gras: false });
        r.set_style("nom", StyleChamp { taille: 1, gras: true }); // = défaut : rien d'écrit
        assert_eq!(r.champs.len(), 1);
        assert!(!r.is_default());
        r.epaisseur = 3;
        assert_eq!(r.width(None), 5.5);
        assert_eq!(r.width(Some(5)), 9.0, "le cran du lien l'emporte");
        // Un fichier bricolé ne fait pas planter.
        let mut bad: Reglages = serde_json::from_str(r#"{"epaisseur":40,"etiquettes":9,"champs":{"nom":{"taille":7,"gras":true}}}"#).unwrap();
        bad.clamp();
        assert_eq!((bad.width(None), bad.label_size(), bad.font("nom").0), (9.0, 24.0, 19.0));
    }

    #[test]
    fn cable_families() {
        let r = Reglages::default();
        assert_eq!(r.famille("vidéo").map(|f| f.couleur), Some([34, 150, 70, 255]));
        assert!(r.famille("Son primaire").unwrap().cables.contains(&"Dante (Cat6)".to_string()));
        assert!(r.famille("").is_none() && r.famille("Pyro").is_none());
        // Familles d'usine : rien dans le fichier ; un schéma d'avant la 0.18
        // les reçoit.
        let json = serde_json::to_string(&r).unwrap();
        assert!(!json.contains("familles"), "{json}");
        let old: Reglages = serde_json::from_str(r#"{"epaisseur":2}"#).unwrap();
        assert_eq!(old.familles, familles_usine());
        let mut r = r;
        r.familles[0].couleur = [0, 0, 0, 255];
        assert!(!r.is_default());
        assert!(serde_json::to_string(&r).unwrap().contains("familles"));
    }
}
