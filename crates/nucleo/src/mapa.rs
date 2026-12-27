//! Qué ocupa el disco, carpeta a carpeta. Solo mira: aquí no se borra nada.
use crate::archivos::{banderas, BIBLIOTECAS, PAQUETES, SIN_DESCARGAR};
use crate::datos::Foto;
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// Lo más pequeño se suma a su carpeta sin nombre propio.
const MINIMO: u64 = 20_000_000;

#[derive(Debug, Clone, Default)]
pub struct Nodo {
    pub nombre: String,
    pub ruta: PathBuf,
    pub bytes: u64,
    /// De mayor a menor. Vacío si es un archivo, un paquete o no tiene nada grande.
    pub hijos: Vec<Nodo>,
    /// No se ha podido mirar, o mirar haría saltar un aviso de macOS.
    pub sin_medir: bool,
}

pub struct Mirada<'a> {
    /// Carpetas en las que no se entra.
    pub saltar: &'a [PathBuf],
    /// Bytes vistos hasta ahora, para enseñar cómo va.
    pub vistos: &'a AtomicU64,
}

pub fn mirar(ruta: &Path, m: &Mirada) -> Option<Nodo> {
    let meta = fs::symlink_metadata(ruta).ok()?;
    let duros = Mutex::new(HashSet::new());
    Some(carpeta(ruta, meta.dev(), m, &duros))
}

fn carpeta(ruta: &Path, volumen: u64, m: &Mirada, duros: &Mutex<HashSet<u64>>) -> Nodo {
    let mut yo = Nodo { nombre: ruta.file_name().unwrap_or_default().to_string_lossy().into_owned(), ruta: ruta.to_path_buf(), ..Default::default() };
    if m.saltar.iter().any(|s| s == ruta) {
        yo.sin_medir = true;
        return yo;
    }
    let Ok(lista) = fs::read_dir(ruta) else {
        yo.sin_medir = true;
        return yo;
    };
    let mut dentro = Vec::new();
    for e in lista.flatten() {
        let Ok(x) = e.metadata() else { continue };
        // Entrar en algo que está en la nube lo descargaría.
        if x.dev() != volumen || banderas(&x) & SIN_DESCARGAR != 0 {
            continue;
        }
        if x.is_dir() {
            dentro.push(e.path());
            continue;
        }
        if x.nlink() > 1 && !duros.lock().unwrap().insert(x.ino()) {
            continue;
        }
        let b = x.blocks() * 512;
        yo.bytes += b;
        if b >= MINIMO {
            yo.hijos.push(Nodo { nombre: e.file_name().to_string_lossy().into_owned(), ruta: e.path(), bytes: b, ..Default::default() });
        }
    }
    m.vistos.fetch_add(yo.bytes, Relaxed);
    let hijas: Vec<Nodo> = dentro.par_iter().map(|d| carpeta(d, volumen, m, duros)).collect();
    yo.bytes += hijas.iter().map(|h| h.bytes).sum::<u64>();
    yo.hijos.extend(hijas.into_iter().filter(|h| h.bytes >= MINIMO || (h.sin_medir && m.saltar.contains(&h.ruta))));
    yo.hijos.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.nombre.cmp(&b.nombre)));
    let ext = ruta.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    if PAQUETES.contains(&ext.as_str()) || BIBLIOTECAS.contains(&ext.as_str()) {
        yo.hijos.clear();
    }
    yo
}

/// Lo que ocupa cada carpeta, para compararlo otro día.
pub fn foto(raices: &[Nodo], momento: i64) -> Foto {
    fn apunta(n: &Nodo, f: &mut Foto) {
        if n.sin_medir {
            f.sin_medir.push(n.ruta.clone());
        } else {
            f.bytes.insert(n.ruta.clone(), n.bytes);
        }
        n.hijos.iter().for_each(|h| apunta(h, f));
    }
    let mut f = Foto { momento, ..Default::default() };
    raices.iter().filter(|n| !n.ruta.as_os_str().is_empty()).for_each(|n| apunta(n, &mut f));
    f
}

/// Lo que ha crecido al menos `minimo` desde `antes`, señalando la carpeta más concreta que lo explica.
pub fn crecido<'a>(raices: &'a [Nodo], antes: &Foto, minimo: u64) -> Vec<(&'a Nodo, u64)> {
    // Lo que antes no se podía mirar no cuenta como nuevo.
    fn nuevo(n: &Nodo, antes: &Foto) -> u64 {
        if antes.sin_medir.contains(&n.ruta) { n.bytes } else { n.hijos.iter().map(|h| nuevo(h, antes)).sum() }
    }
    fn mira<'a>(n: &'a Nodo, antes: &Foto, minimo: u64, sale: &mut Vec<(&'a Nodo, u64)>) {
        let mas = n.bytes.saturating_sub(nuevo(n, antes)).saturating_sub(antes.bytes.get(&n.ruta).copied().unwrap_or(0));
        if mas < minimo {
            // Puede crecer una parte y menguar otra: se sigue mirando dentro.
            n.hijos.iter().filter(|h| h.bytes >= minimo).for_each(|h| mira(h, antes, minimo, sale));
            return;
        }
        let mut dentro = Vec::new();
        n.hijos.iter().filter(|h| h.bytes >= minimo).for_each(|h| mira(h, antes, minimo, &mut dentro));
        if dentro.iter().map(|d| d.1).sum::<u64>() * 10 >= mas * 6 {
            sale.extend(dentro);
        } else {
            sale.push((n, mas));
        }
    }
    let mut v = Vec::new();
    raices.iter().filter(|n| !n.ruta.as_os_str().is_empty()).for_each(|n| mira(n, antes, minimo, &mut v));
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v
}

/// Carpetas del usuario que macOS protege con un aviso propio. Sin acceso total no se entra.
pub const DELICADAS: &[&str] = &[
    "Library/Containers", "Library/Group Containers", "Library/Mobile Documents", "Library/Calendars", "Library/Reminders",
    "Library/Application Support/AddressBook", "Library/Application Support/MobileSync", "Library/Mail", "Library/Messages", "Library/Safari", "Pictures", ".Trash",
];
/// Lo mismo, con el permiso de la biblioteca multimedia.
pub const MULTIMEDIA: &[&str] = &["Music", "Movies/TV", "Library/Caches/com.apple.Music"];
/// Discos en la nube: ni con acceso total, porque leerlos puede descargarlos.
pub const NUBE: &str = "Library/CloudStorage";

/// (carpeta del usuario, qué es, sección de CleanBOX que la limpia)
const CONOCIDAS: &[(&str, &str, &str)] = &[
    ("Library", "Datos de tus apps. No borres nada de aquí a mano.", ""),
    ("Library/Android", "Herramientas de Android Studio. Se quitan desde el propio Android Studio, en SDK Manager.", ""),
    (".android", "Móviles simulados de Android Studio. Se quitan en Device Manager.", ""),
    ("Library/Developer/CoreSimulator", "iPhone simulados de Xcode. Se quitan desde Xcode, en Devices and Simulators.", ""),
    ("Library/Developer", "Datos de Xcode y sus simuladores.", ""),
    ("Library/Caches", "Copias para ir más rápido. Una parte se puede limpiar.", "caches"),
    (".cache", "Cachés de programas de Terminal.", "caches"),
    (".npm", "Paquetes de npm ya descargados.", "caches"),
    (".nuget", "Paquetes de .NET ya descargados.", "caches"),
    (".gradle", "Descargas y cachés de Gradle.", "caches"),
    (".m2", "Paquetes de Maven ya descargados.", "caches"),
    ("Library/Application Support", "Lo que guarda cada app. Suele tener datos tuyos.", ""),
    ("Library/Application Support/Claude", "Datos de la app Claude, incluidas tus sesiones.", ""),
    ("Library/Application Support/Code", "Datos de Visual Studio Code.", ""),
    ("Library/Application Support/MobileSync", "Copias de tu iPhone. Se borran desde Finder, con el iPhone conectado.", ""),
    ("Library/Application Support/dotnetup", "Versiones de .NET instaladas.", ""),
    ("Library/Containers", "Datos de apps, cada una en su carpeta.", ""),
    (".vscode", "Extensiones de Visual Studio Code. Se quitan desde ahí.", ""),
    (".rustup", "Herramientas de Rust.", ""),
    (".cargo", "Paquetes de Rust.", ""),
    (".Trash", "Tu Papelera.", "papelera"),
    ("Downloads", "", "archivos"),
    ("Desktop", "", "archivos"),
    ("Documents", "", "archivos"),
    ("Movies", "", "archivos"),
];

pub fn conocida(usuario: &Path, ruta: &Path) -> (&'static str, &'static str) {
    if ruta.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == "node_modules") && crate::proyectos::permitida(usuario, ruta) {
        return ("Dependencias de un proyecto. Se pueden recuperar.", "proyectos");
    }
    ruta.strip_prefix(usuario).ok().and_then(|r| CONOCIDAS.iter().find(|c| Path::new(c.0) == r)).map_or(("", ""), |c| (c.1, c.2))
}
