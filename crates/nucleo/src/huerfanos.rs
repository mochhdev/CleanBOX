//! Lo que dejaron apps que ya no están. Ante la duda, no sale: es mejor callar que señalar algo en uso.
use crate::apps::{restos, Resto};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

pub const MDFIND: &str = "/usr/bin/mdfind";

#[derive(Debug, Clone)]
pub struct Huerfano {
    pub id: String,
    pub nombre: String,
    pub restos: Vec<Resto>,
    /// El último cambio de cualquiera de ellos, en segundos desde 1970.
    pub tocado: i64,
}

/// Piezas que muchas apps llevan dentro: su nombre no dice de qué app son.
const PIEZAS: &[&str] = &["com.segment", "com.facebook", "com.plausiblelabs", "com.crashlytics", "com.google", "com.firebase", "io.sentry", "com.amplitude", "com.appsflyer", "com.qtproject", "com.electron", "com.github", "com.install4j", "com.onevcat", "com.microsoft", "io.fabric", "com.bugsnag", "com.mixpanel", "com.adjust", "com.companyname", "com.example", "org.cups", "org.swift", "org.sparkle-project"];

/// Identificadores y nombres de todas las apps que Spotlight conoce, estén donde estén.
/// Es un error si Spotlight no responde bien: sin la lista entera, todo parecería un resto.
pub fn instaladas(mdfind: &Path) -> Result<Vec<String>, String> {
    let s = Command::new(mdfind).args(["-attr", "kMDItemCFBundleIdentifier", "kMDItemContentTypeTree == 'com.apple.application'"]).output().map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    for l in String::from_utf8_lossy(&s.stdout).lines() {
        let (ruta, id) = l.rsplit_once("kMDItemCFBundleIdentifier = ").unwrap_or((l, "(null)"));
        if id.trim() != "(null)" {
            v.push(id.trim().to_string());
        }
        v.extend(Path::new(ruta.trim()).file_stem().map(|n| n.to_string_lossy().into_owned()));
    }
    if v.iter().filter(|i| i.starts_with("com.apple.")).count() < 20 {
        return Err("Spotlight no da la lista de apps instaladas, y sin ella no se puede saber qué sobra. Puede que esté desactivado o preparando su índice.".into());
    }
    Ok(v)
}

/// Finales de dirección web con los que empieza el identificador de una app.
const DOMINIOS: &[&str] = &["com", "net", "org", "io", "app", "dev", "co", "me", "ai", "tv", "eu", "es", "de", "fr", "uk", "it", "pt", "nl", "be", "ch", "at", "se", "no", "fi", "dk", "pl", "cz", "ru", "cn", "jp", "kr", "in", "au", "ca", "us", "br", "mx", "ar", "is", "to", "gg", "xyz", "info", "software", "tech"];

fn llano(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// "com.fabricante.app" sin las coletillas que añade macOS ni el código del fabricante.
fn id_de(nombre: &str) -> Option<&str> {
    let n = [".plist", ".savedState", ".binarycookies", ".ShipIt"].iter().find_map(|s| nombre.strip_suffix(s)).unwrap_or(nombre);
    let n = match n.split_once('.') {
        Some(("group", r)) => r,
        Some((e, r)) if e.len() == 10 && e.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) => r,
        _ => n,
    };
    // Dominio al revés: com.algo.app. Lo demás no se sabe de quién es.
    let t: Vec<&str> = n.split('.').collect();
    (t.len() >= 3 && DOMINIOS.contains(&t[0]) && t.iter().all(|x| !x.is_empty())).then_some(n)
}

/// Si algo instalado puede ser su dueño: mismo fabricante, o un nombre que se parece.
fn con_duenio(id: &str, instaladas: &[(String, String)]) -> bool {
    let t: Vec<&str> = id.split('.').collect();
    let fabricante = format!("{}.{}.", t[0], t[1]).to_lowercase();
    let trozos: Vec<String> = t[1..].iter().map(|x| llano(x)).filter(|x| x.len() >= 4 && !["helper", "desktop", "macos", "client", "agent", "updater", "launcher"].contains(&x.as_str())).collect();
    instaladas.iter().any(|(i, l)| i.starts_with(&fabricante) || trozos.iter().any(|x| l.contains(x) || (l.len() >= 4 && x.contains(l.as_str()))))
}

pub fn buscar(usuario: &Path, instaladas: &[String]) -> Vec<Huerfano> {
    let instaladas: Vec<(String, String)> = instaladas.iter().map(|i| (i.to_lowercase(), llano(i))).collect();
    let l = usuario.join("Library");
    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    for c in ["Application Support", "Caches", "Containers", "Group Containers", "Logs", "Saved Application State", "HTTPStorages", "WebKit", "Preferences", "LaunchAgents", "Application Scripts"] {
        for e in fs::read_dir(l.join(c)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if let Some(i) = id_de(&n) {
                ids.entry(i.to_lowercase()).or_insert_with(|| i.to_string());
            }
        }
    }
    ids.into_iter()
        .filter(|(m, _)| !m.starts_with("com.apple.") && m != crate::desinstalar::ID && !PIEZAS.iter().any(|p| m.starts_with(&format!("{p}."))) && !con_duenio(m, &instaladas))
        .filter_map(|(_, id)| {
            let restos = restos(usuario, &id);
            let tocado = restos.iter().filter_map(|r| fs::symlink_metadata(&r.huella.ruta).ok()).map(|m| m.mtime()).max()?;
            let nombre = id.rsplit('.').next().unwrap_or(&id).replace(['-', '_'], " ");
            Some(Huerfano { nombre, id, restos, tocado })
        })
        .collect()
}
