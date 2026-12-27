//! Carpetas de proyectos que se vuelven a crear solas: dependencias y resultados de compilar.
//! Solo valen si al lado está el archivo que permite recrearlas.
use crate::archivos::{en_la_nube, PAQUETES};
use crate::discos::{otros, Aparte};
use crate::limpiar::{sin_enlaces, Huella};
use crate::medir::medir;
use crate::proteger::mismo_nombre;
use rayon::prelude::*;
use std::fs;
use std::io::ErrorKind;
use crate::meta::Meta;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct Clase {
    carpeta: &'static str,
    /// Basta con uno. Si empieza por punto, es una extensión.
    marcas: &'static [&'static str],
    explica: &'static str,
}

const NET: &[&str] = &[".csproj", ".fsproj", ".vbproj"];
const PYTHON: &[&str] = &["requirements.txt", "pyproject.toml", "Pipfile"];
const CLASES: &[Clase] = &[
    Clase { carpeta: "node_modules", marcas: &["package.json"], explica: "Se recupera con «npm install», con internet." },
    Clase { carpeta: ".next", marcas: &["package.json"], explica: "Se crea otra vez al compilar." },
    Clase { carpeta: "bin", marcas: NET, explica: "Se crea otra vez al compilar." },
    Clase { carpeta: "obj", marcas: NET, explica: "Se crea otra vez al compilar." },
    Clase { carpeta: "target", marcas: &["pom.xml", "Cargo.toml"], explica: "Se crea otra vez al compilar." },
    Clase { carpeta: "build", marcas: &["build.gradle", "build.gradle.kts"], explica: "Se crea otra vez al compilar." },
    Clase { carpeta: ".venv", marcas: PYTHON, explica: "Hay que crear el entorno de Python e instalar sus paquetes otra vez, con internet." },
    Clase { carpeta: "venv", marcas: PYTHON, explica: "Hay que crear el entorno de Python e instalar sus paquetes otra vez, con internet." },
    Clase { carpeta: "Pods", marcas: &["Podfile"], explica: "Se recupera con «pod install», con internet." },
];
/// No son sitios de proyectos, y mirar en algunos haría saltar avisos de macOS.
#[cfg(windows)]
const FUERA: &[&str] =
    &["AppData", "Videos", "Music", "Pictures", "Public", "Contacts", "Favorites", "Links", "Saved Games", "Searches", "3D Objects"];
#[cfg(not(windows))]
const FUERA: &[&str] = &["Library", "Applications", "Movies", "Music", "Pictures", "Public"];
const BLOQUEOS: &[&str] = &["package-lock.json", "yarn.lock", "pnpm-lock.yaml", "bun.lock", "bun.lockb"];
const DATOS: &[&str] = &["db", "sqlite", "sqlite3", "mdf", "realm"];
const MINIMO: u64 = 5_000_000;
const FONDO: usize = 14;

#[derive(Debug, Clone)]
pub struct Generada {
    pub huella: Huella,
    pub explica: &'static str,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
pub struct Proyecto {
    pub ruta: PathBuf,
    pub carpetas: Vec<Generada>,
    /// Último cambio en lo que no se regenera. Segundos desde 1970.
    pub tocado: i64,
    pub avisos: Vec<String>,
}

impl Proyecto {
    pub fn bytes(&self) -> u64 {
        self.carpetas.iter().map(|c| c.bytes).sum()
    }
}

#[derive(Debug, Default)]
pub struct Busqueda {
    pub proyectos: Vec<Proyecto>,
    pub sin_permiso: Vec<String>,
}

fn clase(ruta: &Path) -> Option<&'static Clase> {
    let (nombre, padre) = (ruta.file_name()?.to_str()?, ruta.parent()?);
    CLASES.iter().filter(|c| mismo_nombre(c.carpeta, nombre)).find(|c| {
        c.marcas.iter().any(|m| match m.strip_prefix('.') {
            Some(ext) => nombres(padre).iter().any(|n| Path::new(n).extension().is_some_and(|e| mismo_nombre(&e.to_string_lossy(), ext))),
            None => padre.join(m).is_file(),
        })
    })
}

/// Si el nombre es de carpeta que se genera, aunque no se sepa cómo recrearla.
pub fn es_generada(nombre: &str) -> bool {
    CLASES.iter().any(|c| mismo_nombre(c.carpeta, nombre))
}

fn fuera(nombre: &str) -> bool {
    FUERA.iter().any(|f| mismo_nombre(f, nombre))
}

fn nombres(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).map(|l| l.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// Se comprueba otra vez justo antes de borrar.
pub fn permitida(usuario: &Path, ruta: &Path) -> bool {
    let Ok(dentro) = ruta.strip_prefix(usuario) else {
        return otros(usuario).iter().any(|d| {
            ruta.strip_prefix(d).is_ok_and(|r| r.iter().count() >= 2) && sin_enlaces(d, ruta) && !crate::archivos::en_programa(d, ruta) && clase(ruta).is_some()
        });
    };
    let primero = dentro.iter().next().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    dentro.iter().count() >= 2
        && !primero.starts_with('.')
        && !fuera(&primero)
        && sin_enlaces(usuario, ruta)
        && clase(ruta).is_some()
}

pub fn buscar(usuario: &Path) -> Busqueda {
    let (vistos, sin_permiso) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let Ok(m) = fs::symlink_metadata(usuario) else { return Busqueda::default() };
    let raices: Vec<String> = nombres(usuario).into_iter().filter(|n| !n.starts_with('.') && !fuera(n)).collect();
    raices.par_iter().for_each(|n| {
        let base = usuario.join(n);
        if !fs::symlink_metadata(&base).is_ok_and(|x| x.is_dir() && x.dev() == m.dev() && !en_la_nube(&x)) {
            return;
        }
        if fs::read_dir(&base).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied) {
            sin_permiso.lock().unwrap().push(n.clone());
            return;
        }
        recorrer(&base, m.dev(), FONDO, &Aparte::de(usuario, &base, &[]), &vistos);
    });
    otros(usuario).par_iter().for_each(|d| {
        if let Ok(m) = fs::symlink_metadata(d) {
            recorrer(d, m.dev(), FONDO, &Aparte::de(usuario, d, &[]), &vistos);
        }
    });
    let mut proyectos: Vec<Proyecto> = vistos.into_inner().unwrap();
    proyectos.sort_by(|a, b| b.bytes().cmp(&a.bytes()).then_with(|| a.ruta.cmp(&b.ruta)));
    let mut sin_permiso = sin_permiso.into_inner().unwrap();
    sin_permiso.sort_unstable();
    Busqueda { proyectos, sin_permiso }
}

fn recorrer(dir: &Path, volumen: u64, quedan: usize, aparte: &Aparte, vistos: &Mutex<Vec<Proyecto>>) {
    let Ok(lista) = fs::read_dir(dir) else { return };
    let (mut dentro, mut generadas) = (Vec::new(), Vec::new());
    for e in lista.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if !m.is_dir() || m.dev() != volumen || en_la_nube(&m) {
            continue;
        }
        let nombre = e.file_name().to_string_lossy().into_owned();
        let ruta = e.path();
        if es_generada(&nombre) {
            if let Some(c) = clase(&ruta) {
                generadas.push((ruta, c));
                continue;
            }
            // "bin" o "build" sin proyecto al lado puede ser una carpeta normal del usuario.
            if mismo_nombre(&nombre, "node_modules") {
                continue;
            }
        }
        let paquete = ruta.extension().is_some_and(|x| PAQUETES.contains(&x.to_string_lossy().to_lowercase().as_str()));
        if !nombre.starts_with('.') && !paquete && !aparte.salta(&ruta) {
            dentro.push(ruta);
        }
    }
    if !generadas.is_empty() {
        let carpetas: Vec<Generada> = generadas
            .par_iter()
            .filter_map(|(r, c)| Some(Generada { huella: Huella::de(r)?, explica: c.explica, bytes: medir(r).bytes }))
            .collect();
        let mut p = Proyecto { ruta: dir.to_path_buf(), carpetas, tocado: tocado(dir), avisos: vec![] };
        if p.bytes() >= MINIMO {
            p.avisos = avisos(&p);
            vistos.lock().unwrap().push(p);
        }
    }
    if quedan > 0 {
        dentro.par_iter().for_each(|d| recorrer(d, volumen, quedan - 1, aparte, vistos));
    }
}

/// Mira el proyecto y un nivel más, sin contar lo que se genera.
fn tocado(dir: &Path) -> i64 {
    let mirar = |d: &Path| -> Vec<(PathBuf, fs::Metadata)> {
        fs::read_dir(d)
            .map(|l| l.flatten().filter(|e| !es_generada(&e.file_name().to_string_lossy()) && e.file_name() != ".DS_Store").filter_map(|e| Some((e.path(), e.metadata().ok()?))).collect())
            .unwrap_or_default()
    };
    let cerca = mirar(dir);
    let fondo = cerca.iter().filter(|(_, m)| m.is_dir()).flat_map(|(p, _)| mirar(p));
    cerca.iter().map(|(_, m)| m.mtime()).chain(fondo.map(|(_, m)| m.mtime())).max().unwrap_or(0)
}

fn avisos(p: &Proyecto) -> Vec<String> {
    let mut v = Vec::new();
    for c in &p.carpetas {
        let nombre = c.huella.ruta.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if mismo_nombre(&nombre, "node_modules") {
            if !BLOQUEOS.iter().any(|b| p.ruta.join(b).exists()) {
                v.push("No guarda las versiones exactas: al instalar de nuevo podrían cambiar.".into());
            }
        } else if let Some(d) = datos(&c.huella.ruta, 6) {
            v.push(format!("En «{nombre}» hay una base de datos ({d}). Si la usa tu programa, la perderías."));
        }
        if en_git(&c.huella.ruta) {
            v.push(format!("«{nombre}» está guardada en Git: aparecerá como un cambio."));
        }
    }
    if let Some(q) = crate::procesos::trabajando_en(&p.ruta) {
        v.push(format!("Lo está usando {q}. Ciérralo antes."));
    }
    v
}

fn datos(dir: &Path, quedan: usize) -> Option<String> {
    let mut dentro = Vec::new();
    for e in fs::read_dir(dir).ok()?.flatten() {
        let r = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            dentro.push(r);
        } else if r.extension().is_some_and(|x| DATOS.contains(&x.to_string_lossy().to_lowercase().as_str())) {
            return Some(e.file_name().to_string_lossy().into_owned());
        }
    }
    if quedan == 0 { None } else { dentro.iter().find_map(|d| datos(d, quedan - 1)) }
}

/// Busca la carpeta en la lista de archivos que lleva Git, sin ejecutar Git.
fn en_git(ruta: &Path) -> bool {
    let Some(raiz) = ruta.ancestors().skip(1).find(|a| a.join(".git").is_dir()) else { return false };
    let (Ok(rel), Ok(indice)) = (ruta.strip_prefix(raiz), fs::read(raiz.join(".git/index"))) else { return false };
    let rel = rel.to_string_lossy();
    // Git guarda las rutas con «/» también en Windows.
    let busca = format!("{}/", if cfg!(windows) { rel.replace('\\', "/") } else { rel.into_owned() }).into_bytes();
    // Justo antes de cada ruta van dos bytes con su longitud; así "a/bin/" no coincide con "b/a/bin/".
    indice.windows(busca.len() + 2).any(|v| v[2..] == busca[..] && !v[1].is_ascii_graphic() | (usize::from(v[1]) >= busca.len() && v[0] & 0xf0 == 0))
}
