//! El único sitio que borra. Solo acepta lo que se analizó y vuelve a comprobarlo todo.
use crate::catalogo::Ficha;
use crate::datos::Preferencias;
use crate::medir::medir;
use crate::proteger::{self, Proteccion};
use serde::{Deserialize, Serialize};
use std::fs;
use crate::meta::Meta;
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
        let (dev, ino) = crate::meta::identidad(ruta).ok()?;
        Some(Huella { ruta: ruta.to_path_buf(), dev, ino, version: None })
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
    // Sin programas que cerrar no hace falta mirar cuáles hay abiertos.
    if f.cerrar.is_empty() {
        return None;
    }
    (s.abierta)(&f.cerrar).map(|a| {
        if cfg!(windows) {
            format!("{} está abierto ({a}). Ciérralo para limpiarla.", f.nombre)
        } else {
            format!("{a} está abierto. Ciérralo para limpiarla.")
        }
    })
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
    if !f.incluye(&h.ruta, s.usuario, &ps) || !h.sigue_igual() {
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
        Modo::Definitivo => borrar(ruta).map(|()| None).map_err(|e| match e.raw_os_error() {
            // Acceso denegado, en uso, bloqueado o carpeta que no queda vacía.
            Some(5 | 32 | 33 | 145) if cfg!(windows) => "Una parte está en uso o Windows no deja quitarla. Cierra tus programas y prueba otra vez.".into(),
            _ => format!("No se pudo borrar todo: {e}"),
        }),
    }
}

/// remove_dir_all no sigue enlaces simbólicos.
#[cfg(not(windows))]
fn borrar(ruta: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(ruta)?.is_dir() { fs::remove_dir_all(ruta) } else { fs::remove_file(ruta) }
}

/// Como remove_dir_all, pero sigue con el resto si algo está en uso, y quita también lo de solo lectura.
/// De los enlaces y uniones quita el enlace, nunca lo que hay al otro lado. Devuelve el primer fallo.
#[cfg(windows)]
#[allow(clippy::permissions_set_readonly_false)]
fn borrar(ruta: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::{FileTypeExt, OpenOptionsExt};
    let m = fs::symlink_metadata(ruta)?;
    if m.is_dir() {
        // Abierta sin dejar que otros la muevan (FILE_SHARE_READ | WRITE): nadie puede poner una unión en su sitio
        // mientras se vacía. BACKUP_SEMANTICS permite abrir carpetas y OPEN_REPARSE_POINT no sigue enlaces.
        let fija = fs::OpenOptions::new().read(true).share_mode(0x3).custom_flags(0x0200_0000 | 0x0020_0000).open(ruta)?;
        if !fija.metadata()?.is_dir() {
            return Err(std::io::Error::other("ha cambiado mientras se borraba"));
        }
        let mut fallo = None;
        for e in fs::read_dir(ruta)?.collect::<Vec<_>>() {
            if let Err(e) = e.and_then(|e| borrar(&e.path())) {
                fallo.get_or_insert(e);
            }
        }
        if let Some(e) = fallo {
            return Err(e);
        }
    }
    let quita = || if m.is_dir() || m.file_type().is_symlink_dir() { fs::remove_dir(ruta) } else { fs::remove_file(ruta) };
    quita().or_else(|e| {
        let mut p = m.permissions();
        if !p.readonly() || m.is_symlink() {
            return Err(e);
        }
        p.set_readonly(false);
        fs::set_permissions(ruta, p)?;
        quita().inspect_err(|_| {
            let _ = fs::set_permissions(ruta, m.permissions());
        })
    })
}
