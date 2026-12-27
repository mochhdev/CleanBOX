//! Mide lo que ocupa una carpeta en el disco, como `du`: bloques reales,
//! sin seguir enlaces, sin salir del volumen y contando una vez los enlaces duros.
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs::{self, Metadata};
use crate::meta::Meta;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct Medida {
    pub bytes: u64,
    pub elementos: u64,
    /// Elementos que no se pudieron leer (normalmente, por permisos).
    pub sin_leer: u64,
}

#[derive(Default)]
struct Cuenta {
    bytes: AtomicU64,
    elementos: AtomicU64,
    sin_leer: AtomicU64,
    duros: Mutex<HashSet<u64>>,
}

impl Cuenta {
    fn suma(&self, m: &Metadata) {
        if !m.is_dir() && m.nlink() > 1 && !self.duros.lock().unwrap().insert(m.ino()) {
            return;
        }
        self.bytes.fetch_add(m.blocks() * 512, Relaxed);
        self.elementos.fetch_add(1, Relaxed);
    }
}

pub fn medir(ruta: &Path) -> Medida {
    let c = Cuenta::default();
    match fs::symlink_metadata(ruta) {
        Ok(m) => {
            c.suma(&m);
            if m.is_dir() {
                carpeta(ruta, m.dev(), &c);
            }
        }
        Err(_) => {
            c.sin_leer.fetch_add(1, Relaxed);
        }
    }
    Medida { bytes: c.bytes.into_inner(), elementos: c.elementos.into_inner(), sin_leer: c.sin_leer.into_inner() }
}

fn carpeta(ruta: &Path, volumen: u64, c: &Cuenta) {
    let Ok(lista) = fs::read_dir(ruta) else {
        c.sin_leer.fetch_add(1, Relaxed);
        return;
    };
    let mut dentro = Vec::new();
    for e in lista {
        // DirEntry::metadata no sigue enlaces simbólicos.
        match e.and_then(|e| e.metadata().map(|m| (e, m))) {
            Ok((e, m)) if m.dev() == volumen => {
                c.suma(&m);
                // En Windows, listar una carpeta que está en la nube la descargaría.
                #[cfg(windows)]
                if crate::meta::en_la_nube(&m) {
                    continue;
                }
                if m.is_dir() {
                    dentro.push(e.path());
                }
            }
            Ok(_) => {}
            Err(_) => {
                c.sin_leer.fetch_add(1, Relaxed);
            }
        }
    }
    dentro.par_iter().for_each(|d| carpeta(d, volumen, c));
}
