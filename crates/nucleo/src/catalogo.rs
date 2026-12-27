//! Las fichas del catálogo y cómo se convierten en carpetas concretas.
use crate::proteger::{self, llana, Proteccion};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[cfg(windows)]
const CATALOGO: &str = include_str!("../../../catalogo/windows.toml");
#[cfg(not(windows))]
const CATALOGO: &str = include_str!("../../../catalogo/mac.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Grupo {
    Segura,
    Decide,
    /// Se pierden datos. Pide una confirmación más si es definitivo.
    Riesgo,
    /// No está en el catálogo.
    Desconocida,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Versiones {
    Antiguas,
    Actual,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ficha {
    pub id: String,
    pub nombre: String,
    pub grupo: Grupo,
    pub explicacion: String,
    pub etiqueta: String,
    /// Apps que tienen que estar cerradas para limpiarla.
    #[serde(default, skip_serializing)]
    pub cerrar: Vec<String>,
    /// Vaciar la carpeta en vez de quitarla entera.
    #[serde(default, skip_serializing)]
    pub contenido: bool,
    /// Con `contenido`: solo lo que lleva estos días sin cambiar.
    #[serde(default, skip_serializing)]
    pub dias: u64,
    /// Rutas desde la carpeta de usuario. El último tramo admite `*`; en Windows, también los de en medio a partir del tercero.
    #[serde(skip_serializing)]
    pub rutas: Vec<String>,
    /// Si está, de cada programa solo cuenta la versión actual o las antiguas.
    #[serde(skip_serializing)]
    pub versiones: Option<Versiones>,
}

#[derive(Deserialize)]
struct Archivo {
    cache: Vec<Ficha>,
}

/// El catálogo del sistema en el que está la app.
pub fn del_equipo() -> Vec<Ficha> {
    leer(CATALOGO).expect("el catálogo incluido en la app es válido")
}

/// El nombre de antes de `del_equipo`, para las pruebas y los ejemplos.
pub fn mac() -> Vec<Ficha> {
    del_equipo()
}

pub fn leer(texto: &str) -> Result<Vec<Ficha>, String> {
    let a: Archivo = toml::from_str(texto).map_err(|e| e.to_string())?;
    let mut vistos = std::collections::HashSet::new();
    for f in &a.cache {
        if !vistos.insert(&f.id) {
            return Err(format!("id repetido: {}", f.id));
        }
        for r in &f.rutas {
            let normal = Path::new(r).components().all(|c| matches!(c, Component::Normal(_)));
            let (padre, _) = r.rsplit_once('/').unwrap_or(("", r));
            // Los navegadores guardan la caché dentro de cada perfil: "…/User Data/Profile */Cache".
            let comodin = padre.split('/').position(|t| t.contains('*')).is_some_and(|i| !cfg!(windows) || i < 2);
            if r.is_empty() || !normal || comodin || r == "*" {
                return Err(format!("ruta no permitida en {}: {r}", f.id));
            }
        }
    }
    Ok(a.cache)
}

impl Ficha {
    /// Lo que se borraría ahora mismo: carpetas del catálogo sin nada protegido.
    pub fn objetivos(&self, usuario: &Path, protegidas: &[Proteccion]) -> Vec<PathBuf> {
        let mut v = self.carpetas(usuario);
        if self.contenido {
            v = v
                .iter()
                .filter_map(|c| fs::read_dir(c).ok())
                .flat_map(|l| l.flatten())
                .filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink()))
                .map(|e| e.path())
                .filter(|p| !reciente(p, self.dias))
                .collect();
            v.sort();
        }
        v.retain(|p| proteger::de_ruta(p, usuario, protegidas).is_none());
        v
    }

    /// Si `ruta` saldría ahora mismo en `objetivos`.
    pub(crate) fn incluye(&self, ruta: &Path, usuario: &Path, protegidas: &[Proteccion]) -> bool {
        // En la carpeta de temporales de Windows hay miles de elementos: listarla por cada uno tardaría minutos.
        if cfg!(windows) && self.contenido {
            return ruta.file_name().is_some()
                && fs::symlink_metadata(ruta).is_ok_and(|m| !m.is_symlink())
                && !reciente(ruta, self.dias)
                && ruta.parent().is_some_and(|p| self.carpetas(usuario).iter().any(|c| c == p))
                && proteger::de_ruta(ruta, usuario, protegidas).is_none();
        }
        self.objetivos(usuario, protegidas).iter().any(|o| o == ruta)
    }

    /// Carpetas que existen ahora. Descarta enlaces simbólicos en cualquier tramo.
    pub fn carpetas(&self, usuario: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.rutas.iter().flat_map(|r| expandir(usuario, r)).collect();
        v.sort();
        v.dedup_by_key(|p| llana(p));
        match self.versiones {
            None => v,
            Some(q) => {
                let todas = v.clone();
                v.retain(|p| match partes(p) {
                    None => false,
                    Some((prog, ver)) => {
                        let hay_mayor = todas.iter().filter_map(|o| partes(o)).any(|(p2, v2)| p2 == prog && v2 > ver);
                        hay_mayor == (q == Versiones::Antiguas)
                    }
                });
                v
            }
        }
    }
}

/// En Windows no hay una carpeta solo para cachés: en `AppData/Local` también hay datos, así que no se propone nada.
#[cfg(windows)]
pub fn desconocidas(_: &Path, _: &[Ficha]) -> Vec<Ficha> {
    vec![]
}

/// Fichas para las carpetas de `Library/Caches` que no están en el catálogo.
#[cfg(not(windows))]
pub fn desconocidas(usuario: &Path, fichas: &[Ficha]) -> Vec<Ficha> {
    let conocidas: Vec<PathBuf> = fichas.iter().flat_map(|f| f.rutas.iter()).flat_map(|r| expandir(usuario, r)).collect();
    expandir(usuario, "Library/Caches/*")
        .into_iter()
        .filter(|p| !conocidas.iter().any(|c| c.starts_with(p) || p.starts_with(c)))
        .filter_map(|p| p.file_name()?.to_str().map(str::to_string))
        .filter(|n| !n.contains('*') && n != crate::desinstalar::ID)
        .map(|n| Ficha {
            id: format!("?{n}"),
            grupo: Grupo::Desconocida,
            explicacion: "CleanBOX no sabe qué guarda. Mejor a la Papelera, por si algo falla.".into(),
            etiqueta: "Riesgo desconocido".into(),
            rutas: vec![format!("Library/Caches/{n}")],
            cerrar: vec![n.clone()],
            nombre: n,
            contenido: false,
            dias: 0,
            versiones: None,
        })
        .collect()
}

fn expandir(usuario: &Path, ruta: &str) -> Vec<PathBuf> {
    let mut v = vec![usuario.to_path_buf()];
    for tramo in ruta.split('/').filter(|t| !t.is_empty()) {
        let hijas = |base: &PathBuf| -> Vec<PathBuf> {
            if !tramo.contains('*') {
                return vec![base.join(tramo)];
            }
            let Ok(lista) = fs::read_dir(base) else { return vec![] };
            lista.flatten().filter(|e| e.file_name().to_str().is_some_and(|n| encaja(tramo, n))).map(|e| e.path()).collect()
        };
        v = v.iter().flat_map(hijas).filter(|p| es_carpeta_real(p)).collect();
    }
    v
}

/// Si algo de dentro ha cambiado hace menos de `dias`: puede que un programa lo esté usando. Ante la duda, sí.
fn reciente(ruta: &Path, dias: u64) -> bool {
    if dias == 0 {
        return false;
    }
    let Ok(m) = fs::symlink_metadata(ruta) else { return true };
    if m.is_dir() {
        let Ok(l) = fs::read_dir(ruta) else { return true };
        let mut vacia = true;
        for e in l {
            vacia = false;
            if e.map_or(true, |e| reciente(&e.path(), dias)) {
                return true;
            }
        }
        if !vacia {
            return false;
        }
    }
    let pasado = m.modified().ok().and_then(|t| t.elapsed().ok());
    pasado.is_none_or(|t| t.as_secs() < dias * 86_400)
}

fn es_carpeta_real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

fn encaja(patron: &str, nombre: &str) -> bool {
    if cfg!(windows) { encaja_exacto(&patron.to_lowercase(), &nombre.to_lowercase()) } else { encaja_exacto(patron, nombre) }
}

fn encaja_exacto(patron: &str, nombre: &str) -> bool {
    let t: Vec<&str> = patron.split('*').collect();
    let (primero, ultimo) = (t[0], t[t.len() - 1]);
    if nombre.len() < primero.len() + ultimo.len() || !nombre.starts_with(primero) || !nombre.ends_with(ultimo) {
        return false;
    }
    let mut resto = &nombre[primero.len()..nombre.len() - ultimo.len()];
    for medio in &t[1..t.len() - 1] {
        match resto.find(medio) {
            Some(i) => resto = &resto[i + medio.len()..],
            None => return false,
        }
    }
    true
}

/// "IntelliJIdea2026.2" -> ("IntelliJIdea", [2026, 2])
fn partes(p: &Path) -> Option<(String, Vec<u32>)> {
    let p = llana(p);
    let n = p.file_name()?.to_str()?;
    let i = n.find(|c: char| c.is_ascii_digit())?;
    let ver: Option<Vec<u32>> = n[i..].split('.').map(|x| x.parse().ok()).collect();
    Some((n[..i].to_string(), ver?))
}
