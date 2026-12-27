//! Windows no pide permiso para leer las carpetas del usuario: aquí todo está permitido y nada tiene efecto.
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Permitido,
    Denegado,
    SinPedir,
    Desconocido,
}

pub struct Permiso {
    pub id: &'static str,
    pub nombre: &'static str,
}

/// Solo es especial en Mac: en Windows ninguna caché se llama así.
pub const MUSICA: &str = "com.apple.Music";

pub const PERMISOS: [Permiso; 4] = [
    Permiso { id: "escritorio", nombre: "Escritorio" },
    Permiso { id: "documentos", nombre: "Documentos" },
    Permiso { id: "descargas", nombre: "Descargas" },
    Permiso { id: "musica", nombre: "Música" },
];

impl Permiso {
    pub fn estado(&self) -> Estado {
        Estado::Permitido
    }

    pub fn pedir(&self, _usuario: &Path) {}
}

pub fn acceso_total() -> Estado {
    Estado::Permitido
}

pub fn renovar_total(_usuario: &Path) {}

pub fn olvidar() {}
