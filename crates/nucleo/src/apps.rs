//! Apps instaladas y lo que dejan al quitarlas. Solo mira; borrar es cosa de `limpiar`.
use crate::limpiar::Huella;
use serde::Deserialize;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const AVISOS: &str = include_str!("../../../catalogo/apps_mac.toml");

#[derive(Debug, Clone)]
pub struct App {
    pub huella: Huella,
    pub nombre: String,
    pub id: Option<String>,
    /// Es de otro usuario: macOS pide contraseña y hay que quitarla desde Finder.
    pub con_finder: bool,
    pub avisos: Vec<String>,
    /// Para qué sirve, si está en el catálogo.
    pub para: Option<String>,
}

/// Lo que se enseña al desplegar una app.
#[derive(Debug, Clone, Default)]
pub struct Detalle {
    /// Tipo de app, según lo que declara ella misma.
    pub tipo: Option<&'static str>,
    pub fabricante: Option<String>,
    pub version: Option<String>,
    /// Segundos desde 1970. macOS no siempre lo sabe.
    pub ultimo_uso: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Resto {
    pub huella: Huella,
    /// Puede contener datos del usuario, no solo archivos que se crean de nuevo.
    pub datos: bool,
}

#[derive(Deserialize)]
struct Aviso {
    id: String,
    aviso: String,
}
#[derive(Deserialize)]
struct Avisos {
    para: std::collections::BTreeMap<String, String>,
    app: Vec<Aviso>,
    cerrar: Vec<AlCerrar>,
}
#[derive(Deserialize)]
struct AlCerrar {
    ids: Vec<String>,
    #[serde(default)]
    programas: Vec<String>,
    texto: String,
}

fn avisos() -> Avisos {
    toml::from_str::<Avisos>(AVISOS).expect("los avisos incluidos en la app son válidos")
}

/// Apps de cada carpeta y de sus subcarpetas directas, por orden alfabético.
/// `sistema` es la raíz donde se buscan las piezas que instalan aparte.
pub fn listar(raices: &[PathBuf], sistema: &Path) -> Vec<App> {
    let mut rutas = Vec::new();
    for r in raices {
        for p in carpetas(r) {
            if es_app(&p) {
                rutas.push(p);
            } else {
                rutas.extend(carpetas(&p).into_iter().filter(|p| es_app(p)));
            }
        }
    }
    let avisos = avisos();
    let piezas = piezas(sistema);
    let mut v: Vec<App> = rutas.iter().filter_map(|r| app(r, &avisos, &piezas)).collect();
    v.sort_by_key(|a| a.nombre.to_lowercase());
    v
}

fn es(mio: &str, id: &str) -> bool {
    if mio.ends_with('.') { id.starts_with(mio) } else { id.eq_ignore_ascii_case(mio) }
}

fn app(ruta: &Path, avisos: &Avisos, piezas: &[String]) -> Option<App> {
    let id = id(ruta);
    if id.as_deref() == Some(crate::desinstalar::ID) {
        return None;
    }
    let mut mios = Vec::new();
    if let Some(i) = &id {
        mios.extend(avisos.app.iter().filter(|a| es(&a.id, i)).map(|a| a.aviso.clone()));
        // El fabricante son los dos primeros trozos: "com.adobe" en "com.adobe.Acrobat.Pro".
        let fabricante: String = i.splitn(3, '.').take(2).map(|t| format!("{t}.")).collect();
        if ruta.join("Contents/Library/SystemExtensions").is_dir() {
            mios.push("Instala una extensión en el sistema. Si trae desinstalador, úsalo mejor.".into());
        } else if !i.starts_with("com.apple.") && i.matches('.').count() >= 2 && piezas.iter().any(|p| p.starts_with(&fabricante)) {
            mios.push("Su fabricante ha instalado piezas en el sistema, quizá de otra de sus apps. CleanBOX no las quita.".into());
        }
    }
    let para = id.as_ref().and_then(|i| avisos.para.iter().find(|(k, _)| es(k, i))).map(|(_, v)| v.clone());
    Some(App {
        para,
        nombre: nombre(ruta),
        con_finder: !escribible(ruta) || !ruta.parent().is_some_and(escribible),
        huella: Huella::de(ruta)?,
        id,
        avisos: mios,
    })
}

/// Qué pasa al cerrar un programa. Si no se conoce, se dice.
pub fn al_cerrar(ruta: &Path, es_app: bool, avisos: &[(Vec<String>, Vec<String>, String)]) -> String {
    let id = if es_app { id(ruta) } else { None };
    let archivo = ruta.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    // "python3.15" cuenta como "python".
    let suyo = |p: &String| archivo.strip_prefix(p.as_str()).is_some_and(|r| r.chars().all(|c| c.is_ascii_digit() || c == '.'));
    avisos
        .iter()
        .find(|(ids, programas, _)| id.as_deref().is_some_and(|i| ids.iter().any(|m| es(m, i))) || (!es_app && programas.iter().any(suyo)))
        .map(|(_, _, t)| t.clone())
        .unwrap_or_else(|| {
            if es_app { "No la conozco. Si falta algo por guardar, debería preguntarte." } else { "No sé para qué sirve. Se para sin preguntar y otra app puede necesitarlo." }.into()
        })
}

pub fn avisos_al_cerrar() -> Vec<(Vec<String>, Vec<String>, String)> {
    avisos().cerrar.into_iter().map(|c| (c.ids, c.programas, c.texto)).collect()
}

/// Como la llama el sistema en su idioma: "Ajustes del Sistema".
pub fn nombre(ruta: &Path) -> String {
    #[cfg(target_os = "macos")]
    let n = crate::sistema::nombre_visible(ruta);
    #[cfg(not(target_os = "macos"))]
    let n = ruta.file_name().unwrap_or_default().to_string_lossy().into_owned();
    n.strip_suffix(".app").map(String::from).unwrap_or(n)
}

fn carpetas(p: &Path) -> Vec<PathBuf> {
    let Ok(l) = fs::read_dir(p) else { return vec![] };
    l.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()
}

fn es_app(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "app")
}

#[cfg(target_os = "macos")]
pub fn detalle(ruta: &Path) -> Detalle {
    let dentro = carpetas(&ruta.join("Wrapper")).into_iter().find(|p| es_app(p));
    let info = dentro.as_deref().unwrap_or(ruta);
    let dato = |k: &str| crate::sistema::info(info, k).filter(|v| !v.trim().is_empty());
    Detalle {
        tipo: dato("LSApplicationCategoryType").and_then(|c| tipo(&c)),
        fabricante: dato("NSHumanReadableCopyright").and_then(|c| fabricante(&c)),
        version: dato("CFBundleShortVersionString"),
        ultimo_uso: crate::sistema::ultimo_uso(ruta),
    }
}

fn tipo(c: &str) -> Option<&'static str> {
    let c = c.strip_prefix("public.app-category.")?;
    Some(match c {
        "business" => "Trabajo",
        "developer-tools" => "Programación",
        "education" => "Educación",
        "entertainment" => "Entretenimiento",
        "finance" => "Dinero",
        "graphics-design" => "Diseño",
        "healthcare-fitness" | "medical" => "Salud",
        "lifestyle" => "Estilo de vida",
        "music" => "Música",
        "news" => "Noticias",
        "photography" => "Fotos",
        "productivity" => "Productividad",
        "reference" => "Consulta y estudio",
        "social-networking" => "Mensajes y redes",
        "sports" => "Deportes",
        "travel" => "Viajes",
        "utilities" => "Utilidades",
        "video" => "Vídeo",
        "weather" => "El tiempo",
        _ if c.ends_with("games") => "Juegos",
        _ => return None,
    })
}

/// Deja solo el nombre: "Copyright © 2026 Docker Inc. All rights reserved." pasa a "Docker Inc".
pub fn fabricante(texto: &str) -> Option<String> {
    let t = texto.lines().next()?;
    let fin = t.to_lowercase().find("all rights").filter(|&i| t.is_char_boundary(i)).unwrap_or(t.len());
    let sobra = |p: &&str| {
        let l = p.to_lowercase();
        !matches!(l.as_str(), "copyright" | "(c)" | "by" | "the") && p.chars().any(char::is_alphabetic)
    };
    let n = t[..fin].replace('©', " ").split_whitespace().filter(sobra).collect::<Vec<_>>().join(" ");
    let n = n.trim_matches(|c: char| c.is_whitespace() || ".,-–".contains(c)).to_string();
    (!n.is_empty()).then_some(n)
}

/// Las apps de iPhone instaladas en el Mac guardan sus datos en `Wrapper`.
fn id(ruta: &Path) -> Option<String> {
    #[cfg(target_os = "macos")]
    return crate::sistema::id_de_app(ruta)
        .or_else(|| carpetas(&ruta.join("Wrapper")).iter().filter(|p| es_app(p)).find_map(|p| crate::sistema::id_de_app(p)));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = ruta;
        None
    }
}

/// Lo que los fabricantes instalan para todo el equipo.
fn piezas(sistema: &Path) -> Vec<String> {
    ["Library/LaunchDaemons", "Library/PrivilegedHelperTools"]
        .iter()
        .filter_map(|d| fs::read_dir(sistema.join(d)).ok())
        .flat_map(|l| l.flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Si el dueño y los permisos dejan cambiarlo sin contraseña.
/// No sirve preguntar a macOS con `access`: también dice que no por su "Gestión de apps", que se activa en Ajustes.
pub fn escribible(p: &Path) -> bool {
    let Ok(m) = fs::metadata(p) else { return false };
    // SAFETY: consulta sin parámetros.
    if m.uid() == unsafe { libc::geteuid() } {
        return m.mode() & 0o200 != 0;
    }
    (m.mode() & 0o020 != 0 && grupos().contains(&m.gid())) || m.mode() & 0o002 != 0
}

fn grupos() -> Vec<u32> {
    // SAFETY: con cero solo devuelve cuántos hay.
    let n = unsafe { libc::getgroups(0, std::ptr::null_mut()) }.max(0);
    let mut g = vec![0; n as usize];
    // SAFETY: se pasa el tamaño real de `g`.
    let n = unsafe { libc::getgroups(n, g.as_mut_ptr()) }.max(0);
    g.truncate(n as usize);
    g
}

/// Si se puede borrar entera. Se mira antes: una app a medio borrar no sirve ni se puede recuperar.
pub fn borrable(p: &Path) -> bool {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => {
            escribible(p) && fs::read_dir(p).is_ok_and(|l| l.into_iter().all(|e| e.is_ok_and(|e| !e.file_type().is_ok_and(|t| t.is_dir()) || borrable(&e.path()))))
        }
        Ok(_) => true,
        Err(_) => false,
    }
}

/// Restos por el identificador exacto de la app, nunca por un nombre parecido.
pub fn restos(usuario: &Path, id: &str) -> Vec<Resto> {
    // El identificador sale de un archivo de la app: no puede servir para salir de la carpeta.
    if id.len() < 3 || !id.contains('.') || id.starts_with('.') || !id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) {
        return vec![];
    }
    let l = usuario.join("Library");
    let mut v = vec![
        (l.join("Caches").join(id), false),
        (l.join("Caches").join(format!("{id}.ShipIt")), false),
        (l.join("Logs").join(id), false),
        (l.join("Saved Application State").join(format!("{id}.savedState")), false),
        (l.join("HTTPStorages").join(id), false),
        (l.join("HTTPStorages").join(format!("{id}.binarycookies")), false),
        (l.join("LaunchAgents").join(format!("{id}.plist")), false),
        (l.join("Application Scripts").join(id), false),
        (l.join("Preferences").join(format!("{id}.plist")), true),
        (l.join("WebKit").join(id), true),
        (l.join("Application Support").join(id), true),
        (l.join("Containers").join(id), true),
        (l.join("Group Containers").join(format!("group.{id}")), true),
    ];
    // Los grupos pueden llevar delante el código del fabricante, de diez caracteres.
    for g in carpetas(&l.join("Group Containers")) {
        let n = g.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if n.split_once('.').is_some_and(|(e, r)| e.len() == 10 && e.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && r == id) {
            v.push((g, true));
        }
    }
    v.into_iter()
        .filter(|(p, _)| crate::limpiar::sin_enlaces(&l, p))
        .filter_map(|(p, datos)| Some(Resto { huella: Huella::de(&p)?, datos }))
        .collect()
}
