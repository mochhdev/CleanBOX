//! Las fichas del catálogo y cómo se convierten en carpetas concretas.
use crate::proteger::{self, Proteccion};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

const MAC: &str = include_str!("../../../catalogo/mac.toml");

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
    /// Rutas desde la carpeta de usuario. El último tramo admite `*`.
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

pub fn mac() -> Vec<Ficha> {
    leer(MAC).expect("el catálogo incluido en la app es válido")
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
            if r.is_empty() || !normal || padre.contains('*') || r == "*" {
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
                .collect();
            v.sort();
        }
        v.retain(|p| proteger::de_ruta(p, usuario, protegidas).is_none());
        v
    }

    /// Carpetas que existen ahora. Descarta enlaces simbólicos en cualquier tramo.
    pub fn carpetas(&self, usuario: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.rutas.iter().flat_map(|r| expandir(usuario, r)).collect();
        v.sort();
        v.dedup();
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

/// Fichas para las carpetas de `Library/Caches` que no están en el catálogo.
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
            versiones: None,
        })
        .collect()
}

fn expandir(usuario: &Path, ruta: &str) -> Vec<PathBuf> {
    let (padre, ultimo) = ruta.rsplit_once('/').unwrap_or(("", ruta));
    let mut base = usuario.to_path_buf();
    for tramo in padre.split('/').filter(|t| !t.is_empty()) {
        base.push(tramo);
        if !es_carpeta_real(&base) {
            return vec![];
        }
    }
    if !ultimo.contains('*') {
        let p = base.join(ultimo);
        return if es_carpeta_real(&p) { vec![p] } else { vec![] };
    }
    let Ok(lista) = fs::read_dir(&base) else { return vec![] };
    lista
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| encaja(ultimo, n)))
        .map(|e| e.path())
        .filter(|p| es_carpeta_real(p))
        .collect()
}

fn es_carpeta_real(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

fn encaja(patron: &str, nombre: &str) -> bool {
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
    let n = p.file_name()?.to_str()?;
    let i = n.find(|c: char| c.is_ascii_digit())?;
    let ver: Option<Vec<u32>> = n[i..].split('.').map(|x| x.parse().ok()).collect();
    Some((n[..i].to_string(), ver?))
}
