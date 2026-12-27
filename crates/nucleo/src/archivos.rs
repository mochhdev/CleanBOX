//! Archivos grandes del usuario. Solo busca; borrar es cosa de `limpiar`.
use crate::discos::Aparte;
use crate::limpiar::Huella;
use crate::medir::medir;
use rayon::prelude::*;
use std::fs;
use std::io::ErrorKind;
use crate::meta::Meta;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// (carpeta, cómo la llama el sistema en español)
#[cfg(windows)]
pub const CARPETAS: [(&str, &str); 5] =
    [("Downloads", "Descargas"), ("Desktop", "Escritorio"), ("Documents", "Documentos"), ("Videos", "Vídeos"), ("Music", "Música")];
#[cfg(not(windows))]
pub const CARPETAS: [(&str, &str); 5] =
    [("Downloads", "Descargas"), ("Desktop", "Escritorio"), ("Documents", "Documentos"), ("Movies", "Películas"), ("Music", "Música")];

/// Carpetas que macOS enseña como un solo archivo. Por dentro no se tocan: se romperían.
pub(crate) const BIBLIOTECAS: &[&str] = &["photoslibrary", "musiclibrary", "tvlibrary", "imovielibrary", "fcpbundle", "aplibrary", "theater"];
#[cfg(windows)]
pub(crate) const PAQUETES: &[&str] = &[]; // En Windows todas se abren como carpetas.
#[cfg(not(windows))]
pub(crate) const PAQUETES: &[&str] = &["app", "logicx", "band", "bundle", "sparsebundle", "pvm", "utm", "vmwarevm", "rtfd", "pages", "key", "numbers", "xcarchive"];

#[cfg(not(windows))]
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
    let todas = carpetas(usuario);
    todas.par_iter().for_each(|(base, nombre)| {
        let Ok(m) = fs::symlink_metadata(base) else { return };
        if !m.is_dir() {
            return;
        }
        if fs::read_dir(base).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied) {
            sin_permiso.lock().unwrap().push(*nombre);
            return;
        }
        recorrer(base, m.dev(), minimo, *nombre, &Aparte::de(usuario, base, &todas), &vistos);
    });
    let mut archivos = vistos.into_inner().unwrap();
    archivos.sort_by(|a: &Archivo, b| b.bytes.cmp(&a.bytes).then_with(|| a.huella.ruta.cmp(&b.huella.ruta)));
    let mut sin_permiso = sin_permiso.into_inner().unwrap();
    sin_permiso.sort_unstable();
    Busqueda { archivos, sin_permiso }
}

fn recorrer(dir: &Path, volumen: u64, minimo: u64, carpeta: &'static str, aparte: &Aparte, vistos: &Mutex<Vec<Archivo>>) {
    let Ok(lista) = fs::read_dir(dir) else { return };
    let mut dentro = Vec::new();
    for e in lista.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if oculto(&e.file_name().to_string_lossy(), &m) || m.dev() != volumen || en_la_nube(&m) {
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
            if m.is_dir() && !aparte.salta(&ruta) {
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
    dentro.par_iter().for_each(|d| recorrer(d, volumen, minimo, carpeta, aparte, vistos));
}

#[cfg(target_os = "macos")]
pub(crate) fn banderas(m: &fs::Metadata) -> u32 {
    std::os::macos::fs::MetadataExt::st_flags(m)
}
#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn banderas(_: &fs::Metadata) -> u32 {
    0
}

/// Está en la nube: abrirlo lo descargaría.
pub(crate) fn en_la_nube(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    return crate::meta::en_la_nube(m);
    #[cfg(not(windows))]
    return banderas(m) & SIN_DESCARGAR != 0;
}

/// Lo oculto suele ser de programas, como los repositorios de Git.
pub(crate) fn oculto(nombre: &str, m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(m) & 0x2 != 0 {
        return true; // FILE_ATTRIBUTE_HIDDEN
    }
    let _ = m;
    nombre.starts_with('.')
}

/// Dónde está cada carpeta y cómo se llama.
#[cfg(not(windows))]
pub(crate) fn carpetas(usuario: &Path) -> Vec<(PathBuf, &'static str)> {
    CARPETAS.iter().map(|&(d, n)| (usuario.join(d), n)).collect()
}

/// Dónde está cada carpeta y cómo se llama. OneDrive o el usuario pueden haberlas movido.
#[cfg(windows)]
pub(crate) fn carpetas(usuario: &Path) -> Vec<(PathBuf, &'static str)> {
    use std::path::{Component, Prefix};
    let llana = |r: &Path| crate::proteger::llana(&crate::meta::canonica(r).unwrap_or_else(|_| r.to_path_buf()));
    let casa = llana(usuario);
    // Con un usuario de pruebas no se mira nada del de verdad.
    let real = std::env::var_os("CLEANBOX_CASA").is_none() && std::env::var_os("USERPROFILE").is_some_and(|u| llana(Path::new(&u)) == casa);
    // Ni la raíz de un disco, ni una carpeta de red (no tiene Papelera), ni una que contenga al usuario entero.
    let vale = |r: &PathBuf| {
        let disco = matches!(r.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)));
        disco && r.parent().is_some() && !casa.starts_with(llana(r))
    };
    let todas: Vec<(PathBuf, &'static str)> = CARPETAS
        .iter()
        .map(|&(d, n)| {
            let movida = if real { crate::sistema::carpeta_conocida(d).filter(vale) } else { None };
            (movida.unwrap_or_else(|| usuario.join(d)), n)
        })
        .collect();
    // Si una está dentro de otra, sus archivos saldrían dos veces.
    let llanas: Vec<PathBuf> = todas.iter().map(|(r, _)| llana(r)).collect();
    let repetida = |i: usize| llanas.iter().enumerate().any(|(j, o)| j != i && llanas[i].starts_with(o) && (llanas[i] != *o || j < i));
    let mut v: Vec<(PathBuf, &'static str)> = todas.into_iter().enumerate().filter(|(i, _)| !repetida(*i)).map(|(_, c)| c).collect();
    v.extend(crate::discos::otros(usuario).into_iter().map(|d| (d, crate::discos::OTROS)));
    v
}

/// Si para llegar a `ruta` desde el disco `base` se pasa por la carpeta de un programa.
pub(crate) fn en_programa(base: &Path, ruta: &Path) -> bool {
    #[cfg(windows)]
    return ruta.ancestors().skip(1).take_while(|a| *a != base).any(crate::discos::de_programas);
    #[cfg(not(windows))]
    return { let _ = (base, ruta); false };
}

/// Si esta ruta está dentro de las carpetas que se miran, sin pasar por enlaces.
pub fn permitida(usuario: &Path, ruta: &Path) -> bool {
    carpetas(usuario).iter().any(|(base, de)| ruta != base && crate::limpiar::sin_enlaces(base, ruta) && !(*de == crate::discos::OTROS && en_programa(base, ruta)))
}

