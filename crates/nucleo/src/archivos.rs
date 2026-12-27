//! Archivos grandes del usuario. Solo busca; borrar es cosa de `limpiar`.
use crate::limpiar::Huella;
use crate::medir::medir;
use rayon::prelude::*;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;

/// (carpeta, cómo la llama el sistema en español)
pub const CARPETAS: [(&str, &str); 5] =
    [("Downloads", "Descargas"), ("Desktop", "Escritorio"), ("Documents", "Documentos"), ("Movies", "Películas"), ("Music", "Música")];

/// Carpetas que macOS enseña como un solo archivo. Por dentro no se tocan: se romperían.
pub(crate) const BIBLIOTECAS: &[&str] = &["photoslibrary", "musiclibrary", "tvlibrary", "imovielibrary", "fcpbundle", "aplibrary", "theater"];
pub(crate) const PAQUETES: &[&str] = &["app", "logicx", "band", "bundle", "sparsebundle", "pvm", "utm", "vmwarevm", "rtfd", "pages", "key", "numbers", "xcarchive"];

pub(crate) const SIN_DESCARGAR: u32 = 0x4000_0000; // SF_DATALESS: está en la nube y leerla la descargaría.

#[derive(Debug, Clone)]
pub struct Archivo {
    pub huella: Huella,
    pub bytes: u64,
    /// Segundos desde 1970.
    pub modificado: i64,
    pub carpeta: &'static str,
    /// Una biblioteca entera de fotos, música o vídeo.
    pub biblioteca: bool,
}

#[derive(Debug, Default)]
pub struct Busqueda {
    /// De mayor a menor.
    pub archivos: Vec<Archivo>,
    /// Carpetas principales que macOS no deja leer.
    pub sin_permiso: Vec<&'static str>,
}

pub fn buscar(usuario: &Path, minimo: u64) -> Busqueda {
    let vistos = Mutex::new(Vec::new());
    let sin_permiso = Mutex::new(Vec::new());
    CARPETAS.par_iter().for_each(|&(dir, nombre)| {
        let base = usuario.join(dir);
        let Ok(m) = fs::symlink_metadata(&base) else { return };
        if !m.is_dir() {
            return;
        }
        if fs::read_dir(&base).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied) {
            sin_permiso.lock().unwrap().push(nombre);
            return;
        }
        recorrer(&base, m.dev(), minimo, nombre, &vistos);
    });
    let mut archivos = vistos.into_inner().unwrap();
    archivos.sort_by(|a: &Archivo, b| b.bytes.cmp(&a.bytes).then_with(|| a.huella.ruta.cmp(&b.huella.ruta)));
    let mut sin_permiso = sin_permiso.into_inner().unwrap();
    sin_permiso.sort_unstable();
    Busqueda { archivos, sin_permiso }
}

fn recorrer(dir: &Path, volumen: u64, minimo: u64, carpeta: &'static str, vistos: &Mutex<Vec<Archivo>>) {
    let Ok(lista) = fs::read_dir(dir) else { return };
    let mut dentro = Vec::new();
    for e in lista.flatten() {
        // Lo oculto suele ser de programas, como los repositorios de Git.
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(m) = e.metadata() else { continue };
        if m.dev() != volumen || banderas(&m) & SIN_DESCARGAR != 0 {
            continue;
        }
        let ruta = e.path();
        let ext = ruta.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        let biblioteca = BIBLIOTECAS.contains(&ext.as_str());
        let bytes = if m.is_file() {
            m.blocks() * 512
        } else if m.is_dir() && (biblioteca || PAQUETES.contains(&ext.as_str())) {
            medir(&ruta).bytes
        } else {
            if m.is_dir() {
                dentro.push(ruta);
            }
            continue;
        };
        if bytes >= minimo {
            if let Some(huella) = Huella::exacta(&ruta) {
                vistos.lock().unwrap().push(Archivo { huella, bytes, modificado: m.mtime(), carpeta, biblioteca });
            }
        }
    }
    dentro.par_iter().for_each(|d| recorrer(d, volumen, minimo, carpeta, vistos));
}

#[cfg(target_os = "macos")]
pub(crate) fn banderas(m: &fs::Metadata) -> u32 {
    std::os::macos::fs::MetadataExt::st_flags(m)
}
#[cfg(not(target_os = "macos"))]
pub(crate) fn banderas(_: &fs::Metadata) -> u32 {
    0
}

/// Si esta ruta está dentro de las carpetas que se miran, sin pasar por enlaces.
pub fn permitida(usuario: &Path, ruta: &Path) -> bool {
    CARPETAS.iter().any(|(d, _)| {
        let base = usuario.join(d);
        ruta != base && crate::limpiar::sin_enlaces(&base, ruta)
    })
}

