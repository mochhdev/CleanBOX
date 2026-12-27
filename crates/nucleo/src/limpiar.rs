//! El único sitio que borra. Solo acepta lo que se analizó y vuelve a comprobarlo todo.
use crate::catalogo::Ficha;
use crate::datos::Preferencias;
use crate::medir::medir;
use crate::proteger::{self, Proteccion};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    #[default]
    Papelera,
    Definitivo,
}

/// Una carpeta tal como estaba al analizarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Huella {
    pub ruta: PathBuf,
    dev: u64,
    ino: u64,
    /// Tamaño y fecha, si también tiene que ser el mismo contenido.
    version: Option<(u64, i64, i64)>,
}

impl Huella {
    pub fn de(ruta: &Path) -> Option<Self> {
        let m = fs::symlink_metadata(ruta).ok()?;
        Some(Huella { ruta: ruta.to_path_buf(), dev: m.dev(), ino: m.ino(), version: None })
    }

    /// Para archivos del usuario: si cambia algo después de verlo, ya no vale.
    pub fn exacta(ruta: &Path) -> Option<Self> {
        let m = fs::symlink_metadata(ruta).ok()?;
        Some(Huella { version: Some((m.len(), m.mtime(), m.mtime_nsec())), ..Self::de(ruta)? })
    }

    pub fn sigue_igual(&self) -> bool {
        let ahora = if self.version.is_some() { Self::exacta(&self.ruta) } else { Self::de(&self.ruta) };
        ahora.as_ref() == Some(self)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Estado {
    Hecho,
    /// Una parte se quitó y otra no.
    Parcial,
    #[default]
    Omitido,
}

/// Un viaje a la Papelera, para poder deshacerlo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ida {
    pub de: PathBuf,
    pub a: PathBuf,
    pub ino: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Hecho {
    pub nombre: String,
    pub bytes: u64,
    pub estado: Estado,
    pub motivo: Option<String>,
    /// Lo que sigue en la Papelera y se puede devolver.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub idas: Vec<Ida>,
    #[serde(default)]
    pub devuelto: bool,
}

/// Lo que depende del sistema, para poder probar sin tocar la Papelera real.
pub struct Sistema<'a> {
    pub usuario: &'a Path,
    /// Devuelve dónde ha quedado.
    pub papelera: &'a dyn Fn(&Path) -> Result<PathBuf, String>,
    /// Devuelve la app de la lista que está abierta, si hay alguna.
    pub abierta: &'a dyn Fn(&[String]) -> Option<String>,
}

/// Qué protección del usuario cubre esta caché entera, si la hay.
pub fn protegida(f: &Ficha, p: &Preferencias) -> Option<String> {
    if p.excluidas.contains(&f.id) {
        return Some("La tienes protegida.".into());
    }
    proteger::de_ficha(f, &p.protecciones()).map(|x| format!("La protege «{}», de tus ajustes.", x.nombre))
}

/// Por qué no se puede limpiar esta caché ahora, si es el caso.
pub fn impedimento(f: &Ficha, p: &Preferencias, s: &Sistema) -> Option<String> {
    if let Some(m) = protegida(f, p) {
        return Some(m);
    }
    (s.abierta)(&f.cerrar).map(|a| format!("{a} está abierto. Ciérralo para limpiarla."))
}

pub fn limpiar(f: &Ficha, analizado: &[Huella], p: &Preferencias, modo: Modo, s: &Sistema) -> Hecho {
    let (mut bytes, mut quitadas, mut motivo, mut idas) = (0, 0, None, vec![]);
    for h in analizado {
        // Se repite en cada carpeta: la app puede abrirse a mitad.
        if let Some(m) = impedimento(f, p, s) {
            motivo = Some(m);
            break;
        }
        let antes = medir(&h.ruta).bytes;
        let r = comprobar(f, h, p, s).and_then(|()| quitar(h, modo, s));
        // Un borrado que falla a mitad también ha liberado algo: se cuenta lo que falta de verdad.
        let queda = if fs::symlink_metadata(&h.ruta).is_ok() { medir(&h.ruta).bytes } else { 0 };
        bytes += antes.saturating_sub(queda);
        match r {
            Ok(i) => {
                quitadas += 1;
                idas.extend(i);
            }
            Err(e) => motivo = Some(e),
        }
    }
    let estado = match (quitadas, &motivo) {
        (n, None) if n > 0 => Estado::Hecho,
        (0, _) if bytes == 0 => Estado::Omitido,
        _ => Estado::Parcial,
    };
    if estado == Estado::Omitido && motivo.is_none() {
        motivo = Some("No había nada que quitar.".into());
    }
    Hecho { nombre: f.nombre.clone(), bytes, estado, motivo, idas, devuelto: false }
}

fn comprobar(f: &Ficha, h: &Huella, p: &Preferencias, s: &Sistema) -> Result<(), String> {
    let ps = p.protecciones();
    if let Some(x) = proteger::de_ruta(&h.ruta, s.usuario, &ps) {
        return Err(format!("La protege «{}», de tus ajustes.", x.nombre));
    }
    // Volver a sacar la lista detecta rutas ajenas al catálogo y enlaces puestos después.
    if !f.objetivos(s.usuario, &ps).contains(&h.ruta) || !h.sigue_igual() {
        return Err("Ha cambiado desde el análisis. Analiza otra vez.".into());
    }
    proteger::revisar(&h.ruta, &ps)
}

/// Quita un archivo, una app o un resto. `vale` comprueba que está donde debe.
pub fn quitar_uno(nombre: &str, h: &Huella, ps: &[Proteccion], modo: Modo, s: &Sistema, vale: &dyn Fn(&Path) -> bool) -> Hecho {
    let antes = medir(&h.ruta).bytes;
    let r = match proteger::de_ruta(&h.ruta, s.usuario, ps) {
        Some(x) => Err(format!("La protege «{}», de tus ajustes.", x.nombre)),
        None if !vale(&h.ruta) || !h.sigue_igual() => Err("Ha cambiado desde que lo viste. Actualiza la lista.".into()),
        None => proteger::revisar(&h.ruta, ps),
    }
    .and_then(|()| quitar(h, modo, s));
    let queda = if fs::symlink_metadata(&h.ruta).is_ok() { medir(&h.ruta).bytes } else { 0 };
    let bytes = antes.saturating_sub(queda);
    let estado = match &r {
        Ok(_) => Estado::Hecho,
        Err(_) if bytes > 0 => Estado::Parcial,
        Err(_) => Estado::Omitido,
    };
    let (idas, motivo) = match r {
        Ok(i) => (i.into_iter().collect(), None),
        Err(e) => (vec![], Some(e)),
    };
    Hecho { nombre: nombre.into(), bytes, estado, motivo, idas, devuelto: false }
}

/// Si `ruta` está dentro de `base` y ningún tramo es un enlace a otro sitio.
pub fn sin_enlaces(base: &Path, ruta: &Path) -> bool {
    let Ok(resto) = ruta.strip_prefix(base) else { return false };
    let mut p = base.to_path_buf();
    let real = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| !m.is_symlink());
    real(&p)
        && resto.components().all(|c| {
            p.push(c);
            matches!(c, std::path::Component::Normal(_)) && real(&p)
        })
}

fn quitar(h: &Huella, modo: Modo, s: &Sistema) -> Result<Option<Ida>, String> {
    let ruta = &h.ruta;
    match modo {
        Modo::Papelera => (s.papelera)(ruta).map(|a| (!a.as_os_str().is_empty()).then(|| Ida { de: ruta.clone(), a, ino: h.ino })),
        // remove_dir_all no sigue enlaces simbólicos.
        Modo::Definitivo => match fs::symlink_metadata(ruta) {
            Ok(m) if m.is_dir() => fs::remove_dir_all(ruta),
            Ok(_) => fs::remove_file(ruta),
            Err(e) => Err(e),
        }
        .map(|()| None)
        .map_err(|e| format!("No se pudo borrar todo: {e}")),
    }
}
