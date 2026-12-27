//! Archivos idénticos. Se comparan enteros, byte a byte: ni el nombre ni la fecha deciden.
use crate::archivos::{carpetas, en_la_nube, oculto, BIBLIOTECAS, PAQUETES};
use crate::discos::Aparte;
use crate::limpiar::Huella;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use crate::meta::Meta;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const TROZO: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct Copia {
    pub huella: Huella,
    pub modificado: i64,
    /// Comparte sitio en el disco con otra: macOS no lo guardó dos veces y borrarla no libera nada.
    pub comparte: bool,
}

/// Copias del mismo archivo. La primera es la que se propone conservar.
#[derive(Debug, Clone)]
pub struct Grupo {
    pub bytes: u64,
    pub copias: Vec<Copia>,
}

impl Grupo {
    /// Lo que se liberaría dejando una sola.
    pub fn sobra(&self) -> u64 {
        let juntas = self.copias.iter().filter(|c| c.comparte).count() as u64;
        let sitios = self.copias.len() as u64 - juntas.saturating_sub(1);
        self.bytes * sitios.saturating_sub(1)
    }
}

#[derive(Debug, Default)]
pub struct Busqueda {
    pub grupos: Vec<Grupo>,
    pub sin_permiso: Vec<&'static str>,
}

struct Visto {
    ruta: PathBuf,
    modificado: i64,
    bytes: u64,
}

pub fn buscar(usuario: &Path, minimo: u64) -> Busqueda {
    let (vistos, sin_permiso) = (Mutex::new(HashMap::<u64, Vec<Visto>>::new()), Mutex::new(Vec::new()));
    // Un archivo con dos nombres no es una copia.
    let inodos = Mutex::new(HashSet::new());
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
        recorrer(base, m.dev(), minimo, &Aparte::de(usuario, base, &todas), &inodos, &vistos);
    });
    let candidatos: Vec<Vec<Visto>> = vistos.into_inner().unwrap().into_values().filter(|v| v.len() > 1).collect();
    let mut grupos: Vec<Grupo> = candidatos.into_par_iter().map(sin_repetir).flat_map_iter(separar).collect();
    grupos.sort_by(|a, b| b.sobra().cmp(&a.sobra()).then_with(|| a.copias[0].huella.ruta.cmp(&b.copias[0].huella.ruta)));
    let mut sin_permiso = sin_permiso.into_inner().unwrap();
    sin_permiso.sort_unstable();
    Busqueda { grupos, sin_permiso }
}

fn recorrer(dir: &Path, volumen: u64, minimo: u64, aparte: &Aparte, inodos: &Mutex<HashSet<u64>>, vistos: &Mutex<HashMap<u64, Vec<Visto>>>) {
    let Ok(lista) = fs::read_dir(dir) else { return };
    let mut dentro = Vec::new();
    for e in lista.flatten() {
        let nombre = e.file_name().to_string_lossy().into_owned();
        let Ok(m) = e.metadata() else { continue };
        if oculto(&nombre, &m) || m.dev() != volumen || en_la_nube(&m) {
            continue;
        }
        let ruta = e.path();
        if m.is_dir() {
            let ext = ruta.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            // Lo de dentro de una app, una biblioteca o las dependencias de un proyecto se repite a propósito.
            if !crate::proyectos::es_generada(&nombre) && !PAQUETES.contains(&ext.as_str()) && !BIBLIOTECAS.contains(&ext.as_str()) && !aparte.salta(&ruta) {
                dentro.push(ruta);
            }
        } else if m.is_file() && m.len() >= minimo && (cfg!(windows) || inodos.lock().unwrap().insert(m.ino())) {
            vistos.lock().unwrap().entry(m.len()).or_default().push(Visto { ruta, modificado: m.mtime(), bytes: m.blocks() * 512 });
        }
    }
    dentro.par_iter().for_each(|d| recorrer(d, volumen, minimo, aparte, inodos, vistos));
}

/// Windows no da el número del archivo al listar la carpeta: se pide solo para los que pueden estar repetidos.
#[cfg(windows)]
fn sin_repetir(mut v: Vec<Visto>) -> Vec<Visto> {
    let mut vistos = HashSet::new();
    v.retain(|x| crate::meta::identidad(&x.ruta).is_ok_and(|i| vistos.insert(i)));
    v
}
#[cfg(not(windows))]
fn sin_repetir(v: Vec<Visto>) -> Vec<Visto> {
    v
}

/// De archivos con el mismo tamaño, saca los que son idénticos.
fn separar(mismos: Vec<Visto>) -> Vec<Grupo> {
    let mut por_puntas: HashMap<u64, Vec<Visto>> = HashMap::new();
    for v in mismos {
        // Primero el principio y el final: casi todo lo distinto se descarta sin leerlo entero.
        if let Ok(h) = puntas(&v.ruta) {
            por_puntas.entry(h).or_default().push(v);
        }
    }
    let mut grupos = Vec::new();
    for parecidos in por_puntas.into_values().filter(|v| v.len() > 1) {
        let mut iguales_a: Vec<Vec<Visto>> = Vec::new();
        for v in parecidos {
            match iguales_a.iter_mut().find(|g| iguales(&g[0].ruta, &v.ruta).unwrap_or(false)) {
                Some(g) => g.push(v),
                None => iguales_a.push(vec![v]),
            }
        }
        grupos.extend(iguales_a.into_iter().filter(|g| g.len() > 1).filter_map(agrupar));
    }
    grupos
}

fn agrupar(mut g: Vec<Visto>) -> Option<Grupo> {
    g.sort_by_key(|v| (parece_copia(&v.ruta), v.modificado, v.ruta.as_os_str().len(), v.ruta.clone()));
    let sitios: Vec<Option<i64>> = g.iter().map(|v| sitio(&v.ruta)).collect();
    let copias: Vec<Copia> = g
        .iter()
        .enumerate()
        .filter_map(|(n, v)| {
            let comparte = sitios[n].is_some() && sitios.iter().filter(|s| **s == sitios[n]).count() > 1;
            Some(Copia { huella: Huella::exacta(&v.ruta)?, modificado: v.modificado, comparte })
        })
        .collect();
    (copias.len() > 1).then(|| Grupo { bytes: g[0].bytes, copias })
}

/// "foto copia.jpg", "foto (1).jpg" o algo en Descargas suele ser lo que sobra.
fn parece_copia(r: &Path) -> bool {
    let n = r.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let numerada = n.ends_with(')') && n.rsplit_once(" (").is_some_and(|(_, x)| x[..x.len() - 1].chars().all(|c| c.is_ascii_digit()));
    numerada || n.contains(" copia") || n.contains(" copy") || r.iter().any(|t| t == "Downloads")
}

/// OneDrive puede haber dejado el archivo solo en la nube después de verlo.
fn abrir(r: &Path) -> std::io::Result<File> {
    #[cfg(windows)]
    if en_la_nube(&fs::symlink_metadata(r)?) {
        return Err(std::io::Error::other("está en la nube"));
    }
    File::open(r)
}

fn puntas(r: &Path) -> std::io::Result<u64> {
    let mut f = abrir(r)?;
    let largo = f.metadata()?.len();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut b = Vec::with_capacity(TROZO);
    f.by_ref().take(TROZO as u64).read_to_end(&mut b)?;
    b.hash(&mut h);
    b.clear();
    f.seek(SeekFrom::Start(largo.saturating_sub(TROZO as u64)))?;
    f.take(TROZO as u64).read_to_end(&mut b)?;
    b.hash(&mut h);
    Ok(h.finish())
}

/// Compara los dos archivos enteros.
pub fn iguales(a: &Path, b: &Path) -> std::io::Result<bool> {
    let (mut fa, mut fb) = (abrir(a)?, abrir(b)?);
    if fa.metadata()?.len() != fb.metadata()?.len() {
        return Ok(false);
    }
    let (mut xa, mut xb) = (Vec::with_capacity(TROZO * 4), Vec::with_capacity(TROZO * 4));
    loop {
        xa.clear();
        xb.clear();
        fa.by_ref().take(TROZO as u64 * 4).read_to_end(&mut xa)?;
        fb.by_ref().take(TROZO as u64 * 4).read_to_end(&mut xb)?;
        if xa != xb {
            return Ok(false);
        }
        if xa.is_empty() {
            return Ok(true);
        }
    }
}

/// Dónde empieza en el disco. Dos archivos en el mismo sitio son copias que macOS no ha duplicado.
#[cfg(target_os = "macos")]
fn sitio(r: &Path) -> Option<i64> {
    use std::os::fd::AsRawFd;
    let f = File::open(r).ok()?;
    let mut l: libc::log2phys = unsafe { std::mem::zeroed() };
    l.l2p_contigbytes = 4096;
    l.l2p_devoffset = 0;
    // SAFETY: `l` es la estructura que pide F_LOG2PHYS_EXT y `f` sigue abierto.
    let ok = unsafe { libc::fcntl(f.as_raw_fd(), libc::F_LOG2PHYS_EXT, &mut l) } != -1;
    let d = l.l2p_devoffset;
    (ok && d > 0).then_some(d)
}
#[cfg(not(target_os = "macos"))]
fn sitio(_: &Path) -> Option<i64> {
    None
}
