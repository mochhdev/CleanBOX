//! Lo que el usuario ha pedido no tocar. No hay nada protegido de fábrica.
use crate::catalogo::Ficha;
use std::fs;
use crate::meta::{canonica, Meta};
use std::path::{Path, PathBuf};

/// Una carpeta o app protegida. Cubre su ruta y todo lo que lleve su nombre:
/// proteger `Documentos/Codex` cubre también `.cache/codex-runtimes`.
#[derive(Debug, Clone)]
pub struct Proteccion {
    pub ruta: PathBuf,
    pub nombre: String,
    /// Identificador, si es una app.
    id: Option<String>,
}

impl Proteccion {
    pub fn de(ruta: &Path) -> Self {
        let real = canonica(ruta).unwrap_or_else(|_| ruta.to_path_buf());
        let es_app = ruta.extension().is_some_and(|e| if cfg!(windows) { e.eq_ignore_ascii_case("exe") } else { e == "app" });
        let nombre = if es_app { ruta.file_stem() } else { ruta.file_name() };
        Proteccion {
            nombre: nombre.unwrap_or_default().to_string_lossy().into_owned(),
            id: if es_app { id(ruta) } else { None },
            ruta: real,
        }
    }

    fn cubre_nombre(&self, trozo: &str) -> bool {
        contiene(trozo, &self.nombre) || self.id.as_deref().is_some_and(|i| contiene(trozo, i))
    }

    fn cubre_ruta(&self, ruta: &Path, usuario: &Path) -> bool {
        let real = llana(&canonica(ruta).unwrap_or_else(|_| ruta.to_path_buf()));
        let (mia, ruta, usuario) = (llana(&self.ruta), llana(ruta), llana(usuario));
        real.starts_with(&mia)
            || mia.starts_with(&real)
            || ruta.strip_prefix(&usuario).unwrap_or(&ruta).iter().any(|t| self.cubre_nombre(&t.to_string_lossy()))
    }

    fn cubre_ficha(&self, f: &Ficha) -> bool {
        f.nombre.eq_ignore_ascii_case(&self.nombre) || f.cerrar.iter().any(|a| sin_exe(a).eq_ignore_ascii_case(&self.nombre))
    }
}

#[cfg(target_os = "macos")]
fn id(app: &Path) -> Option<String> {
    crate::sistema::id_de_app(app)
}
/// En Windows los programas no tienen identificador: vale el nombre del ejecutable.
#[cfg(windows)]
fn id(app: &Path) -> Option<String> {
    app.file_stem().map(|n| n.to_string_lossy().into_owned())
}
#[cfg(not(any(target_os = "macos", windows)))]
fn id(_: &Path) -> Option<String> {
    None
}

/// La ruta lista para comparar: en Windows las mayúsculas dan igual.
pub(crate) fn llana(r: &Path) -> PathBuf {
    if cfg!(windows) { PathBuf::from(r.to_string_lossy().to_lowercase()) } else { r.to_path_buf() }
}

/// Lo mismo para un nombre suelto.
pub(crate) fn mismo_nombre(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

/// "chrome.exe" -> "chrome", solo en Windows.
fn sin_exe(n: &str) -> &str {
    match n.rsplit_once('.') {
        Some((antes, fin)) if cfg!(windows) && fin.eq_ignore_ascii_case("exe") => antes,
        _ => n,
    }
}

/// `nombre` dentro de `texto` como palabra completa, sin distinguir mayúsculas.
/// Los nombres de menos de 3 letras no cuentan: coincidirían con cualquier cosa.
fn contiene(texto: &str, nombre: &str) -> bool {
    let (t, n) = (texto.to_lowercase(), nombre.to_lowercase());
    if n.chars().count() < 3 {
        return false;
    }
    t.match_indices(&n).any(|(i, _)| {
        !t[..i].chars().next_back().is_some_and(char::is_alphanumeric)
            && !t[i + n.len()..].chars().next().is_some_and(char::is_alphanumeric)
    })
}

/// Qué protección cubre esta ruta, si la hay.
pub fn de_ruta<'a>(ruta: &Path, usuario: &Path, ps: &'a [Proteccion]) -> Option<&'a Proteccion> {
    ps.iter().find(|p| p.cubre_ruta(ruta, usuario))
}

/// Qué protección cubre la caché entera, por el nombre de su app.
pub fn de_ficha<'a>(f: &Ficha, ps: &'a [Proteccion]) -> Option<&'a Proteccion> {
    ps.iter().find(|p| p.cubre_ficha(f))
}

/// Mira dentro justo antes de borrar: ni apps protegidas ni discos montados.
pub fn revisar(ruta: &Path, ps: &[Proteccion]) -> Result<(), String> {
    let m = fs::symlink_metadata(ruta).map_err(|e| e.to_string())?;
    if m.is_dir() { dentro(ruta, m.dev(), ps) } else { Ok(()) }
}

fn dentro(ruta: &Path, volumen: u64, ps: &[Proteccion]) -> Result<(), String> {
    for e in fs::read_dir(ruta).map_err(|e| format!("No se puede leer del todo: {e}"))? {
        let e = e.map_err(|e| e.to_string())?;
        let nombre = e.file_name().to_string_lossy().into_owned();
        if let Some(p) = ps.iter().find(|p| p.id.is_some() && p.cubre_nombre(&nombre)) {
            return Err(format!("Contiene algo de {}, que tienes protegido.", p.nombre));
        }
        if e.file_type().map_err(|e| e.to_string())?.is_dir() {
            if e.metadata().map_err(|e| e.to_string())?.dev() != volumen {
                return Err("Contiene otro disco montado.".into());
            }
            dentro(&e.path(), volumen, ps)?;
        }
    }
    Ok(())
}
