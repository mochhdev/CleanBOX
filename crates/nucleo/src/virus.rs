//! Busca virus conocidos con las reglas que Apple ya deja en el Mac, y programas raros que se abren solos.
//! Solo mira; borrar es cosa de `limpiar`.
use crate::archivos::{banderas, SIN_DESCARGAR};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Dónde las guarda macOS. La primera es la que usan las versiones recientes.
pub const REGLAS: [&str; 2] = ["/var/protected/xprotect/XProtect.bundle/Contents/Resources", "/Library/Apple/System/Library/CoreServices/XProtect.bundle/Contents/Resources"];
/// Con menos, algo ha fallado al leerlas: sería peor decir que no hay virus.
pub const REGLAS_MIN: usize = 200;
/// Ninguna regla de Apple mira archivos mayores, así que saltarlos no cambia el resultado.
const GRANDE: u64 = 200_000_000;
/// Las de guiones no pasan de aquí.
const GUION_GRANDE: u64 = 10_000_000;
/// Hasta dónde se baja en Descargas.
const FONDO: usize = 8;

pub struct Reglas {
    programas: yara_x::Rules,
    /// Para guiones de Terminal y de AppleScript.
    guiones: Option<yara_x::Rules>,
    pub cuantas: usize,
    /// Cuándo las actualizó Apple, en segundos desde 1970.
    pub fecha: i64,
}

fn compilar(archivo: &Path) -> Result<yara_x::Rules, String> {
    let s = fs::read(archivo).map_err(|e| e.to_string())?;
    let mut c = yara_x::Compiler::new();
    c.relaxed_re_syntax(true);
    // Una regla que no se entienda no impide usar las demás; por eso se cuentan después.
    let _ = c.add_source(s.as_slice());
    Ok(c.build())
}

pub fn cargar(dirs: &[PathBuf], minimo: usize) -> Result<Reglas, String> {
    let mut fallo = "no están donde macOS las guarda".to_string();
    for d in dirs {
        let f = d.join("XProtect.yara");
        match compilar(&f) {
            Ok(programas) => {
                let guiones = compilar(&d.join("XPScripts.yr")).ok();
                let n = programas.iter().len();
                if n >= minimo {
                    let fecha = fs::metadata(&f).map_or(0, |m| m.mtime());
                    return Ok(Reglas { cuantas: n + guiones.as_ref().map_or(0, |g| g.iter().len()), programas, guiones, fecha });
                }
                fallo = format!("solo se entienden {n}");
            }
            Err(e) => fallo = e,
        }
    }
    Err(format!("No puedo usar las reglas de virus de Apple: {fallo}. Sin ellas no se puede buscar."))
}

/// Las reglas que cumple un contenido, por su nombre.
pub struct Lector<'r> {
    programas: yara_x::Scanner<'r>,
    guiones: Option<yara_x::Scanner<'r>>,
}

impl<'r> Lector<'r> {
    pub fn nuevo(r: &'r Reglas) -> Self {
        Lector { programas: yara_x::Scanner::new(&r.programas), guiones: r.guiones.as_ref().map(yara_x::Scanner::new) }
    }

    pub fn mirar(&mut self, datos: &[u8], guion: bool) -> Result<Vec<String>, String> {
        fn nombres(r: yara_x::ScanResults) -> Vec<String> {
            r.matching_rules()
                .map(|x| {
                    let d = x.metadata().find(|(k, _)| *k == "description");
                    match d {
                        Some((_, yara_x::MetaValue::String(t))) if !t.is_empty() && t.len() < 60 => t.to_string(),
                        _ => x.identifier().to_string(),
                    }
                })
                .collect()
        }
        let mut v = nombres(self.programas.scan(datos).map_err(|e| e.to_string())?);
        if let (true, Some(g)) = (guion && datos.len() as u64 <= GUION_GRANDE, &mut self.guiones) {
            v.extend(nombres(g.scan(datos).map_err(|e| e.to_string())?));
        }
        Ok(v)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Clase {
    Programa,
    Guion,
    Otro,
}

/// Por lo que es, no por cómo se llama: un virus puede llamarse "foto.jpg".
fn clase(ruta: &Path, inicio: &[u8]) -> Clase {
    const MACHO: [[u8; 4]; 6] = [[0xcf, 0xfa, 0xed, 0xfe], [0xce, 0xfa, 0xed, 0xfe], [0xfe, 0xed, 0xfa, 0xcf], [0xfe, 0xed, 0xfa, 0xce], [0xca, 0xfe, 0xba, 0xbe], [0xca, 0xfe, 0xba, 0xbf]];
    const GUIONES: &[&str] = &["sh", "command", "zsh", "bash", "py", "scpt", "applescript", "js", "jxa", "pl", "rb"];
    if inicio.len() >= 4 && MACHO.iter().any(|m| inicio.starts_with(m)) {
        Clase::Programa
    } else if inicio.starts_with(b"#!") || inicio.starts_with(b"FasdUAS") || extension(ruta).is_some_and(|e| GUIONES.contains(&e.as_str())) {
        Clase::Guion
    } else {
        Clase::Otro
    }
}

fn extension(p: &Path) -> Option<String> {
    p.extension().map(|e| e.to_string_lossy().to_lowercase())
}

/// Vídeos y similares: enormes y sin nada que ejecutar.
const MULTIMEDIA: &[&str] = &["mp4", "mov", "mkv", "avi", "mp3", "m4a", "wav", "flac", "jpg", "jpeg", "png", "heic", "gif", "webp"];

pub struct Lugares {
    /// Carpetas con apps dentro.
    pub apps: Vec<PathBuf>,
    /// Carpetas con cosas sueltas, como Descargas.
    pub sueltos: Vec<PathBuf>,
    /// Archivos concretos: lo que se abre solo y lo que está abierto.
    pub archivos: Vec<PathBuf>,
}

/// Algo que coincide con una regla.
#[derive(Debug, Clone, PartialEq)]
pub struct Hallazgo {
    /// Lo que habría que quitar: la app entera, o el archivo.
    pub ruta: PathBuf,
    /// Los archivos que coinciden.
    pub dentro: Vec<PathBuf>,
    pub reglas: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Informe {
    pub hallazgos: Vec<Hallazgo>,
    pub mirados: usize,
    /// No se han podido leer. Se dice, para no dar por limpio lo que no se ha visto.
    pub sin_leer: usize,
}

/// La app entera a la que pertenece un archivo, o él mismo.
pub fn conjunto(ruta: &Path) -> PathBuf {
    ruta.ancestors().filter(|a| extension(a).is_some_and(|e| e == "app")).last().unwrap_or(ruta).to_path_buf()
}

/// Los archivos que merece la pena mirar, y cuántas carpetas no se han podido abrir.
fn juntar(dir: &Path, en_app: bool, fondo: usize) -> (Vec<(PathBuf, bool)>, usize) {
    let Ok(l) = fs::read_dir(dir) else { return (vec![], 1) };
    let (mut v, mut carpetas) = (Vec::new(), Vec::new());
    for e in l.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        let ext = extension(&p).unwrap_or_default();
        if t.is_dir() {
            let app = en_app || ext == "app";
            // Dentro de una app se mira todo; en Descargas, hasta cierto punto.
            if app || fondo > 0 {
                carpetas.push((p, app));
            }
        } else if t.is_file() {
            let Ok(m) = e.metadata() else { continue };
            if m.len() < 8 || m.len() > GRANDE || banderas(&m) & SIN_DESCARGAR != 0 {
                continue;
            }
            // En una app, lo que puede ejecutarse; suelto, casi todo.
            if !en_app || m.mode() & 0o111 != 0 || ["dylib", "so", "node", "scpt", "sh", "py", "command"].contains(&ext.as_str()) {
                v.push((p, en_app));
            }
        }
    }
    let hijas: Vec<_> = carpetas.par_iter().map(|(p, app)| if fs::symlink_metadata(p).is_ok_and(|m| banderas(&m) & SIN_DESCARGAR != 0) { (vec![], 0) } else { juntar(p, *app, fondo.saturating_sub(1)) }).collect();
    let mut sin_leer = 0;
    for (h, n) in hijas {
        v.extend(h);
        sin_leer += n;
    }
    (v, sin_leer)
}

/// Un archivo concreto en un momento concreto. La última fecha la pone el sistema y no se puede elegir.
type Clave = (u64, u64, u64, i64, i64);

/// Lo ya mirado sin encontrar nada, para no repetirlo mientras la app siga abierta. No se guarda en el
/// disco: ahí un virus podría apuntarse como limpio.
#[derive(Default)]
pub struct Limpios {
    reglas: i64,
    vistos: HashSet<Clave>,
}

fn clave(m: &fs::Metadata) -> Clave {
    (m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec())
}

pub fn buscar(l: &Lugares, r: &Reglas, limpios: &mut Limpios, vistos: &AtomicU64) -> Informe {
    if limpios.reglas != r.fecha {
        *limpios = Limpios { reglas: r.fecha, vistos: HashSet::new() };
    }
    // Todos los núcleos y sin límite de memoria: medido, limitarla a 1 GB alargaba la búsqueda de 27 a 72 s.
    let hilos = std::thread::available_parallelism().map_or(4, |n| n.get());
    let grupo = rayon::ThreadPoolBuilder::new().num_threads(hilos).build();
    let mut v: Vec<(PathBuf, bool)> = l.archivos.iter().map(|a| (a.clone(), true)).collect();
    let mut sin_leer = 0;
    let recorre = || -> Vec<_> {
        l.apps.iter().filter(|a| a.is_dir()).map(|a| juntar(a, true, usize::MAX)).chain(l.sueltos.iter().filter(|a| a.is_dir()).map(|s| juntar(s, false, FONDO))).collect()
    };
    for (x, n) in grupo.as_ref().map_or_else(|_| recorre(), |g| g.install(recorre)) {
        v.extend(x);
        sin_leer += n;
    }
    let mut unos = HashSet::new();
    v.retain(|(p, _)| fs::metadata(p).is_ok_and(|m| m.len() <= GRANDE && unos.insert((m.dev(), m.ino()))));
    let ya = &limpios.vistos;
    let mira = || {
        v.par_iter()
            .map_init(|| Lector::nuevo(r), |lector, (p, en_app)| {
                vistos.fetch_add(1, Relaxed);
                let Ok(mut f) = fs::File::open(p) else { return Err(()) };
                let k = clave(&f.metadata().map_err(|_| ())?);
                if ya.contains(&k) {
                    return Ok(Some((p, vec![], k)));
                }
                let mut datos = Vec::new();
                f.by_ref().take(8).read_to_end(&mut datos).map_err(|_| ())?;
                let c = clase(p, &datos);
                if c == Clase::Otro && (*en_app || extension(p).is_some_and(|e| MULTIMEDIA.contains(&e.as_str()))) {
                    return Ok(None);
                }
                let n = k.2;
                datos.reserve_exact(n.min(GRANDE) as usize);
                f.take(GRANDE).read_to_end(&mut datos).map_err(|_| ())?;
                let reglas = lector.mirar(&datos, c == Clase::Guion).map_err(|_| ())?;
                Ok(Some((p, reglas, k)))
            })
            .collect::<Vec<_>>()
    };
    let hechos = grupo.as_ref().map_or_else(|_| mira(), |g| g.install(mira));
    let mut i = Informe { sin_leer, ..Default::default() };
    for h in hechos {
        match h {
            Err(()) => i.sin_leer += 1,
            Ok(None) => {}
            Ok(Some((p, reglas, k))) => {
                i.mirados += 1;
                if reglas.is_empty() {
                    limpios.vistos.insert(k);
                    continue;
                }
                let ruta = conjunto(p);
                let n = i.hallazgos.iter().position(|x| x.ruta == ruta).unwrap_or_else(|| {
                    i.hallazgos.push(Hallazgo { ruta, dentro: vec![], reglas: vec![] });
                    i.hallazgos.len() - 1
                });
                let x = &mut i.hallazgos[n];
                x.dentro.push(p.clone());
                x.reglas.extend(reglas);
                x.reglas.sort();
                x.reglas.dedup();
            }
        }
    }
    i.hallazgos.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    i
}

/// Algo que macOS abre por su cuenta al encender o al entrar.
#[derive(Debug, Clone, PartialEq)]
pub struct Arranque {
    /// El archivo que dice a macOS que lo abra.
    pub ficha: PathBuf,
    pub nombre: String,
    pub orden: Vec<String>,
    /// Lo que se abre de verdad: el programa, y el guion si lo lanza una Terminal.
    pub programas: Vec<PathBuf>,
}

pub fn arranques(carpetas: &[PathBuf]) -> Vec<Arranque> {
    let mut v: Vec<Arranque> = carpetas.iter().filter_map(|c| fs::read_dir(c).ok()).flat_map(|l| l.flatten()).map(|e| e.path()).filter(|p| extension(p).is_some_and(|e| e == "plist")).filter_map(|p| arranque(&p)).collect();
    v.sort_by(|a, b| a.ficha.cmp(&b.ficha));
    v
}

fn arranque(ficha: &Path) -> Option<Arranque> {
    let d = plist::Value::from_file(ficha).ok()?.into_dictionary()?;
    let texto = |k: &str| d.get(k).and_then(|v| v.as_string()).map(String::from);
    let mut orden: Vec<String> = d.get("ProgramArguments").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_string().map(String::from)).collect();
    if let Some(p) = texto("Program") {
        if orden.is_empty() {
            orden.push(p);
        } else {
            orden[0] = p;
        }
    }
    if orden.is_empty() {
        return None;
    }
    // La ruta real: con un atajo por medio no se vería que es el mismo archivo.
    let programas = orden.iter().filter(|a| a.starts_with('/')).filter_map(|a| fs::canonicalize(a).ok()).filter(|p| p.is_file()).collect();
    Some(Arranque { nombre: texto("Label").unwrap_or_else(|| ficha.file_stem().unwrap_or_default().to_string_lossy().into_owned()), ficha: ficha.to_path_buf(), orden, programas })
}

/// De macOS: no hace falta sospechar de ellos.
pub fn del_sistema(p: &Path) -> bool {
    ["/System", "/usr", "/bin", "/sbin", "/Library/Apple"].iter().any(|s| p.starts_with(s)) && !p.starts_with("/usr/local")
}

/// Qué tiene de raro. Ninguna de estas cosas demuestra que sea malo.
pub fn sospechas(a: &Arranque, usuario: &Path, sin_firma: &dyn Fn(&Path) -> bool) -> Vec<String> {
    let mut v = Vec::new();
    for p in a.programas.iter().filter(|p| !del_sistema(p)) {
        if ["/tmp", "/private/tmp", "/var/tmp", "/private/var/tmp", "/Users/Shared"].iter().any(|t| p.starts_with(t)) {
            v.push("Está en una carpeta donde cualquiera puede dejar cosas.".to_string());
        }
        let oculta = p.strip_prefix(usuario).ok().and_then(|r| r.components().next()).is_some_and(|c| c.as_os_str().to_string_lossy().starts_with('.'));
        let mut b = [0; 4];
        let programa = fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && clase(p, &b) == Clase::Programa;
        if programa && sin_firma(p) {
            v.push(if oculta { "No lleva la firma de ningún desarrollador y está en una carpeta oculta.".into() } else { "No lleva la firma de ningún desarrollador.".into() });
        }
    }
    let o = a.orden.join(" ").to_lowercase();
    if (o.contains("curl ") || o.contains("wget ")) && (o.contains('|') || o.contains("$(") || o.contains('`')) || o.contains("base64 -d") || o.contains("base64 --decode") {
        v.push("Descarga o descifra órdenes y las ejecuta.".into());
    }
    v.sort();
    v.dedup();
    v
}

/// Si le falta la firma de un desarrollador, o la que lleva está rota.
pub fn sin_firma(p: &Path) -> bool {
    let c = |a: &[&str]| Command::new("/usr/bin/codesign").args(a).arg(p).output().ok();
    let Some(s) = c(&["-dv"]) else { return false };
    let t = String::from_utf8_lossy(&s.stderr);
    let de_alguien = t.lines().any(|l| l.strip_prefix("TeamIdentifier=").is_some_and(|x| x != "not set"));
    // Las de Apple no dicen de qué equipo son.
    let de_apple = || c(&["--verify", "-R=anchor apple"]).is_some_and(|s| s.status.success());
    (!de_alguien && !de_apple()) || c(&["--verify"]).is_some_and(|s| !s.status.success())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn distingue_por_el_contenido() {
        let p = Path::new;
        assert_eq!(clase(p("foto.jpg"), &[0xcf, 0xfa, 0xed, 0xfe, 0]), Clase::Programa);
        assert_eq!(clase(p("foto.jpg"), b"#!/bin/sh"), Clase::Guion);
        assert_eq!(clase(p("x.scpt"), b"otra"), Clase::Guion);
        assert_eq!(clase(p("foto.jpg"), &[0xff, 0xd8]), Clase::Otro);
        assert_eq!(conjunto(p("/A/B.app/Contents/C.app/x")), p("/A/B.app"));
        assert_eq!(conjunto(p("/A/suelto")), p("/A/suelto"));
    }
}
