//! Quitar CleanBOX del equipo sin dejar rastro.
use std::path::{Path, PathBuf};

pub const ID: &str = "app.cleanbox.escritorio";

/// Todo lo que se guarda por culpa de CleanBOX. Rutas fijas, sin comodines.
/// La de `Local` incluye lo del navegador interno (`EBWebView`).
pub fn rastros(usuario: &Path, _temporales: &[PathBuf]) -> Vec<PathBuf> {
    let d = usuario.join("AppData");
    vec![d.join("Roaming").join(ID), d.join("Local").join(ID)]
}

/// En Windows no quedan restos en las carpetas temporales.
pub fn temporales() -> Vec<PathBuf> {
    vec![]
}

/// El desinstalador que hay junto a este ejecutable, solo si es el que Windows tiene apuntado para CleanBOX.
pub fn desinstalador(ejecutable: &Path) -> Option<PathBuf> {
    let u = ejecutable.parent()?.join("uninstall.exe");
    let igual = |p: &Path| crate::meta::canonica(p).ok().map(|p| p.to_string_lossy().to_lowercase());
    let este = igual(&u)?;
    (u.is_file() && crate::apps::mi_desinstalador().iter().any(|p| igual(p).as_ref() == Some(&este))).then_some(u)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_rastros_son_solo_suyos() {
        let casa = Path::new("casa");
        let v = rastros(casa, &temporales());
        assert_eq!(v.len(), 2);
        assert!(v.iter().all(|p| p.starts_with(casa.join("AppData")) && p.ends_with(ID)));
    }

    #[test]
    fn otro_programa_no_es_cleanbox() {
        assert_eq!(desinstalador(Path::new(r"C:\Windows\explorer.exe")), None);
    }
}
