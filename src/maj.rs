//! Mises à jour : le SEUL usage du réseau dans SKEMZ, et il est facultatif.
//!
//! Une fois par jour au plus, SKEMZ demande à GitHub quelle est la dernière
//! version publiée. Rien n'est envoyé (ni schéma, ni fiche, ni base GDM) ;
//! sans réseau, rien ne se passe et rien ne s'affiche. L'interrupteur
//! « Vérifier les mises à jour » (menu Fichier) coupe tout.
//!
//! Un paquet n'est installé que si sa signature minisign correspond à la
//! clé publique ci-dessous : un compte GitHub piraté ne suffit pas à
//! pousser un programme chez tout le monde, il faudrait aussi la clé
//! privée, qui ne quitte pas l'ordinateur de celui qui publie.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Dépôt GitHub (public) où sont publiées les versions.
pub const DEPOT: &str = "deliphop/skemz";

/// Clé publique minisign de celui qui signe les versions (2e ligne du
/// fichier minisign.pub). Vide : SKEMZ signale les versions mais ne les
/// installe pas lui-même (bouton « Télécharger »).
pub const CLE_PUBLIQUE: &str = "U0yXI/ScMa72eNiicG9PguwBNMeCV8uL/clfPQEOp1syiQfIxzmtIVpV";

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Une version publiée.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// Page de la version sur GitHub (nouveautés, téléchargement à la main).
    pub page: String,
    /// Paquet pour cette plateforme et sa signature.
    pub asset: Option<String>,
    pub signature: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking { manual: bool },
    UpToDate,
    Available(Release),
    Downloading(Release),
    Installed(Release),
    Failed(Option<Release>, String),
}

pub type Shared = Arc<Mutex<State>>;

// ------------------------------------------------------------ Préférences

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default = "yes")]
    pub active: bool,
    /// Dernière vérification (secondes depuis 1970).
    #[serde(default)]
    pub derniere: u64,
}

fn yes() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { active: true, derniere: 0 }
    }
}

fn prefs_path() -> PathBuf {
    crate::files::app_dir().join("mises-a-jour.json")
}

pub fn load_prefs() -> Prefs {
    std::fs::read_to_string(prefs_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_prefs(p: &Prefs) {
    if let Ok(json) = serde_json::to_string_pretty(p) {
        let _ = std::fs::create_dir_all(crate::files::app_dir());
        let _ = crate::files::write_atomic(&prefs_path(), &json);
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Faut-il vérifier maintenant (au plus une fois par jour) ?
pub fn due(p: &Prefs) -> bool {
    p.active && now().saturating_sub(p.derniere) >= 24 * 3600
}

// ---------------------------------------------------------------- Versions

/// « v0.18.0 » ou « 0.18 » → (0, 18, 0).
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.trim().trim_start_matches(['v', 'V']).split('.').map(|x| x.split(|c: char| !c.is_ascii_digit()).next().unwrap_or("").parse::<u32>());
    let a = it.next()?.ok()?;
    let b = it.next().unwrap_or(Ok(0)).ok()?;
    let c = it.next().unwrap_or(Ok(0)).ok()?;
    Some((a, b, c))
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    matches!((parse_version(remote), parse_version(local)), (Some(r), Some(l)) if r > l)
}

/// Fin du nom du paquet de cette plateforme.
fn asset_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        "-Mac.zip"
    } else if cfg!(target_os = "windows") {
        "-Windows-portable.zip"
    } else {
        "-x86_64.AppImage"
    }
}

/// Lit la réponse de l'API GitHub (`releases/latest`).
pub fn parse_release(json: &str) -> Result<Release, String> {
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
    }
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
        html_url: String,
        #[serde(default)]
        assets: Vec<Asset>,
    }
    let l: Latest = serde_json::from_str(json).map_err(|e| format!("Réponse de GitHub illisible : {e}"))?;
    let asset = l.assets.iter().find(|a| a.name.ends_with(asset_suffix()));
    // minisign 2 (Homebrew) nomme ses signatures « .minisig2 » : les deux comptent.
    let signature = asset.and_then(|a| {
        let sig = |ext: &str| l.assets.iter().find(|s| s.name == format!("{}.{ext}", a.name));
        sig("minisig").or_else(|| sig("minisig2"))
    });
    Ok(Release {
        version: l.tag_name.trim_start_matches(['v', 'V']).to_string(),
        page: l.html_url,
        asset: asset.map(|a| a.browser_download_url.clone()),
        signature: signature.map(|s| s.browser_download_url.clone()),
    })
}

// ------------------------------------------------------------------- Réseau

fn agent() -> ureq::Agent {
    // Chiffrement : ring (pas de bibliothèque C à part).
    #[allow(deprecated)] // ring : pas d'échange post-quantique, sans importance ici.
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .user_agent(format!("SKEMZ/{VERSION}"))
        .build()
        .new_agent()
}

fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut r = agent.get(url).header("Accept", "application/vnd.github+json").call().map_err(|e| format!("{e}"))?;
    r.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| format!("{e}"))
}

/// Demande à GitHub la dernière version. Lancé dans un fil à part.
pub fn check(state: Shared, manual: bool, repaint: impl Fn() + Send + 'static) {
    *state.lock().expect("verrou") = State::Checking { manual };
    std::thread::spawn(move || {
        // SKEMZ_MAJ_URL : serveur d'essai (la signature reste exigée).
        let url = std::env::var("SKEMZ_MAJ_URL").unwrap_or_else(|_| format!("https://api.github.com/repos/{DEPOT}/releases/latest"));
        let result = get(&agent(), &url, 1 << 20).and_then(|b| parse_release(&String::from_utf8_lossy(&b)));
        let mut p = load_prefs();
        p.derniere = now();
        save_prefs(&p);
        *state.lock().expect("verrou") = match result {
            Ok(r) if is_newer(&r.version, VERSION) => State::Available(r),
            Ok(_) => State::UpToDate,
            // Hors ligne, pare-feu… : en silence, sauf si on a demandé.
            Err(e) if manual => State::Failed(None, format!("GitHub injoignable ({e})")),
            Err(_) => State::Idle,
        };
        repaint();
    });
}

/// Ce programme peut-il se remplacer lui-même ? (Pas en développement.)
pub fn target() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(target_os = "macos") {
        let bundle = exe.ancestors().nth(3)?.to_path_buf();
        bundle.extension().is_some_and(|e| e == "app").then_some(bundle)
    } else if cfg!(target_os = "windows") {
        Some(exe)
    } else {
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    }
}

pub fn can_install(r: &Release) -> bool {
    !CLE_PUBLIQUE.is_empty() && r.asset.is_some() && r.signature.is_some() && target().is_some()
}

/// Vérifie que `data` est bien signé par la clé de SKEMZ.
pub fn verify(key: &str, data: &[u8], signature: &str) -> Result<(), String> {
    let pk = minisign_verify::PublicKey::from_base64(key.trim()).map_err(|e| format!("Clé publique invalide : {e}"))?;
    let sig = minisign_verify::Signature::decode(signature).map_err(|e| format!("Signature illisible : {e}"))?;
    pk.verify(data, &sig, false).map_err(|_| "Signature invalide : ce paquet n'a pas été publié par l'auteur de SKEMZ. Rien n'a été installé.".to_string())
}

/// Télécharge, vérifie et installe. Lancé dans un fil à part.
pub fn install(state: Shared, r: Release, repaint: impl Fn() + Send + 'static) {
    *state.lock().expect("verrou") = State::Downloading(r.clone());
    std::thread::spawn(move || {
        let result = (|| {
            let agent = agent();
            let (url, sig_url) = (r.asset.clone().ok_or("Pas de paquet pour ce système")?, r.signature.clone().ok_or("Paquet non signé : pas installé")?);
            let sig = get(&agent, &sig_url, 64 << 10).map_err(|e| format!("Téléchargement de la signature : {e}"))?;
            let data = get(&agent, &url, 500 << 20).map_err(|e| format!("Téléchargement : {e}"))?;
            verify(CLE_PUBLIQUE, &data, &String::from_utf8_lossy(&sig))?;
            let target = target().ok_or("Ce SKEMZ ne peut pas se remplacer lui-même")?;
            replace(&target, &data)
        })();
        *state.lock().expect("verrou") = match result {
            Ok(()) => State::Installed(r),
            Err(e) => State::Failed(Some(r), e),
        };
        repaint();
    });
}

/// Remplace le programme installé par le paquet vérifié.
fn replace(target: &Path, data: &[u8]) -> Result<(), String> {
    let denied = |e: std::io::Error| format!("Pas le droit d'écrire dans {} ({e}) : installe la nouvelle version à la main", target.parent().map(|p| p.display().to_string()).unwrap_or_default());
    if cfg!(target_os = "macos") {
        replace_bundle(target, data).map_err(denied)
    } else if cfg!(target_os = "windows") {
        let exe = unzip_one(data, "SKEMZ.exe")?;
        let new = target.with_extension("nouveau.exe");
        let old = target.with_extension("ancien.exe");
        std::fs::write(&new, exe).map_err(denied)?;
        let _ = std::fs::remove_file(&old);
        // Windows laisse renommer un programme en cours d'exécution.
        std::fs::rename(target, &old).map_err(denied)?;
        std::fs::rename(&new, target).map_err(denied)
    } else {
        let new = target.with_extension("nouveau");
        std::fs::write(&new, data).map_err(denied)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(denied)?;
        }
        std::fs::rename(&new, target).map_err(denied)
    }
}

fn unzip_one(data: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("Paquet illisible : {e}"))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("Paquet illisible : {e}"))?;
        if f.name().ok().is_some_and(|n| n.rsplit('/').next() == Some(name)) {
            let mut out = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut out).map_err(|e| format!("Paquet illisible : {e}"))?;
            return Ok(out);
        }
    }
    Err(format!("{name} absent du paquet"))
}

/// macOS : décompresse SKEMZ.app à côté de l'ancien, puis échange les deux.
fn replace_bundle(bundle: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = bundle.parent().ok_or_else(|| std::io::Error::other("dossier introuvable"))?;
    let stage = parent.join(format!(".SKEMZ-maj-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(std::io::Error::other)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(std::io::Error::other)?;
        // Seulement SKEMZ.app/… ; un chemin qui sort du dossier est refusé.
        let Some(rel) = f.enclosed_name() else { continue };
        if !rel.starts_with("SKEMZ.app") {
            continue;
        }
        let out = stage.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut w = std::fs::File::create(&out)?;
        std::io::copy(&mut f, &mut w)?;
        #[cfg(unix)]
        if let Some(mode) = f.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o777))?;
        }
    }
    let new = stage.join("SKEMZ.app");
    if !new.join("Contents").is_dir() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(std::io::Error::other("paquet sans SKEMZ.app"));
    }
    let old = parent.join(format!(".SKEMZ-ancien-{}.app", std::process::id()));
    std::fs::rename(bundle, &old)?;
    if let Err(e) = std::fs::rename(&new, bundle) {
        let _ = std::fs::rename(&old, bundle); // on remet l'ancien
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&stage);
    Ok(())
}

/// Relance la nouvelle version (l'appelant ferme ensuite la fenêtre).
pub fn relaunch() -> Result<(), String> {
    let target = target().ok_or("Introuvable")?;
    let r = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg("-n").arg(&target).spawn()
    } else {
        std::process::Command::new(&target).spawn()
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Au démarrage : efface l'ancien programme laissé par une mise à jour
/// (Windows ne permet pas de l'effacer pendant qu'il tourne).
pub fn cleanup() {
    if cfg!(target_os = "windows")
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::fs::remove_file(exe.with_extension("ancien.exe"));
    }
}

/// Ouvre une page dans le navigateur.
pub fn open_page(url: &str) {
    let _ = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("explorer").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.18.0", "0.17.0"));
        assert!(is_newer("0.17.1", "0.17.0"));
        assert!(is_newer("1.0", "0.17.3"));
        assert!(!is_newer("v0.17.0", "0.17.0"));
        assert!(!is_newer("0.16.9", "0.17.0"));
        assert!(!is_newer("pas une version", "0.17.0"));
    }

    #[test]
    fn github_answer() {
        let json = format!(
            r#"{{"tag_name":"v0.18.0","html_url":"https://github.com/{DEPOT}/releases/tag/v0.18.0","assets":[
            {{"name":"SKEMZ-0.18.0{s}","browser_download_url":"https://x/a"}},
            {{"name":"SKEMZ-0.18.0{s}.minisig","browser_download_url":"https://x/a.minisig"}},
            {{"name":"SKEMZ-0.18.0.mcpb","browser_download_url":"https://x/m"}}]}}"#,
            s = asset_suffix()
        );
        let r = parse_release(&json).unwrap();
        assert_eq!(r.version, "0.18.0");
        assert_eq!(r.asset.as_deref(), Some("https://x/a"));
        assert_eq!(r.signature.as_deref(), Some("https://x/a.minisig"));
        // Signature de minisign 2, nommée « .minisig2 ».
        let json2 = json.replace(".minisig\"", ".minisig2\"");
        assert!(json2.contains(".minisig2"));
        assert_eq!(parse_release(&json2).unwrap().signature.as_deref(), Some("https://x/a.minisig2"));
        assert!(parse_release("<html>").is_err());
    }

    /// Signature produite avec minisign (vecteur d'essai de minisign-verify).
    #[test]
    fn only_signed_packages() {
        let key = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        let sig = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";
        assert!(verify(key, b"test", sig).is_ok());
        assert!(verify(key, b"test modifie", sig).is_err(), "contenu changé : refusé");
        let other = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO4";
        assert!(verify(other, b"test", sig).is_err(), "autre clé : refusé");
    }

    fn zip_of(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data, mode) in entries {
            let o = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            z.start_file(*name, o).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    /// L'échange du paquet macOS, essayé ici sur de faux dossiers.
    #[test]
    fn mac_bundle_swap() {
        let dir = std::env::temp_dir().join(format!("skemz-maj-mac-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("SKEMZ.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/skemz"), "ancien").unwrap();
        std::fs::write(app.join("Contents/vieux-fichier"), "x").unwrap();
        let data = zip_of(&[
            ("SKEMZ.app/Contents/MacOS/skemz", b"nouveau", 0o755),
            ("SKEMZ.app/Contents/Info.plist", b"<plist/>", 0o644),
            ("LISEZ-MOI.txt", b"ignore", 0o644),
            ("../evade.txt", b"non", 0o644),
        ]);
        replace_bundle(&app, &data).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("Contents/MacOS/skemz")).unwrap(), "nouveau");
        assert!(!app.join("Contents/vieux-fichier").exists(), "l'ancien paquet est remplacé en entier");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(app.join("Contents/MacOS/skemz")).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "le programme reste exécutable");
        }
        assert!(!dir.join("LISEZ-MOI.txt").exists() && !std::env::temp_dir().join("evade.txt").exists());
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, vec![std::ffi::OsString::from("SKEMZ.app")], "rien ne traîne : {left:?}");
        // Paquet sans SKEMZ.app : l'ancien reste en place.
        assert!(replace_bundle(&app, &zip_of(&[("autre/x", b"y", 0o644)])).is_err());
        assert_eq!(std::fs::read_to_string(app.join("Contents/MacOS/skemz")).unwrap(), "nouveau");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn windows_exe_in_zip() {
        let data = zip_of(&[("SKEMZ/LISEZ-MOI.txt", b"lire", 0o644), ("SKEMZ/SKEMZ.exe", b"MZ...", 0o755)]);
        assert_eq!(unzip_one(&data, "SKEMZ.exe").unwrap(), b"MZ...");
        assert!(unzip_one(&data, "autre.exe").is_err());
        assert!(unzip_one(b"pas un zip", "SKEMZ.exe").is_err());
    }

    /// Minisign 2 (SLH-DSA, post-quantique) : le format de la clé de l'auteur.
    #[test]
    fn minisign2_signatures() {
        assert!(minisign_verify::PublicKey::from_base64(CLE_PUBLIQUE).is_ok(), "clé de l'auteur lisible");
        let key = "U0wBI0VniavN7yAhIiMkJSYnKCkqKywtLi+ZDOYph5KxKIRqjko6aJVM";
        let sig = include_str!("../tests-donnees/slh-dsa-sha2-128s.minisig");
        assert!(verify(key, b"test", sig).is_ok());
        assert!(verify(key, b"Test", sig).is_err());
        assert!(verify(CLE_PUBLIQUE, b"test", sig).is_err(), "signée par une autre clé : refusée");
    }
}
