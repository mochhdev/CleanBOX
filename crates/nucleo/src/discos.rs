//! Los demás discos del equipo. En Mac no se miran: CleanBOX solo trabaja en el del usuario.
use std::path::{Path, PathBuf};

/// Cómo se llaman en la app los archivos que no están en las carpetas del usuario.
pub const OTROS: &str = "Otros discos";

/// Dónde buscar, además de las carpetas del usuario. El del sistema no: fuera del usuario solo hay programas.
#[cfg(not(windows))]
pub fn otros(_: &Path) -> Vec<PathBuf> {
    vec![]
}

#[cfg(windows)]
pub fn otros(usuario: &Path) -> Vec<PathBuf> {
    if de_prueba() {
        return std::env::var_os("CLEANBOX_DISCO").map(PathBuf::from).into_iter().collect();
    }
    let real = |r: &Path| crate::proteger::llana(&crate::meta::canonica(r).unwrap_or_else(|_| r.to_path_buf()));
    if !std::env::var_os("USERPROFILE").is_some_and(|u| real(Path::new(&u)) == real(usuario)) {
        return vec![];
    }
    let letra = |r: &Path| r.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    let sistema = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_lowercase();
    todos().into_iter().filter(|d| letra(d) != letra(usuario) && letra(d).as_ref() != Some(&sistema)).collect()
}

/// Los discos fijos, que son los que tienen Papelera. Los USB pequeños y los de red no cuentan.
#[cfg(windows)]
pub fn todos() -> Vec<PathBuf> {
    crate::papelera::discos()
}

/// Con un usuario inventado no se mira nada del equipo de verdad.
#[cfg(windows)]
fn de_prueba() -> bool {
    std::env::var_os("CLEANBOX_CASA").is_some()
}

/// Carpetas de otro disco que son de programas o juegos: quitarles un archivo los rompería.
#[cfg(windows)]
pub(crate) fn de_programas(dir: &Path) -> bool {
    const NOMBRES: &[&str] = &[
        "Windows", "Windows.old", "Program Files", "Program Files (x86)", "Archivos de programa", "Archivos de programa (x86)", "ProgramData", "AppData",
        "WindowsApps", "WpSystem", "WUDownloadCache", "MSOCache", "Recovery", "$Recycle.Bin", "System Volume Information", "SteamLibrary", "steamapps", "Steam",
        "Epic Games", "XboxGames", "Riot Games", "GOG Games", "Origin Games", "EA Games", "Ubisoft", "Battle.net",
    ];
    let nombre = dir.file_name().unwrap_or_default().to_string_lossy();
    if NOMBRES.iter().any(|n| n.eq_ignore_ascii_case(&nombre)) {
        return true;
    }
    // Un programa instalado lleva su .exe junto a sus .dll. Unos instaladores descargados, no.
    let (mut exe, mut dll) = (false, false);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        exe |= n.ends_with(".exe");
        dll |= n.ends_with(".dll");
        if exe && dll {
            return true;
        }
    }
    false
}

/// Lo que no se recorre al mirar un disco entero: programas y las carpetas del usuario, que ya se miran aparte.
pub(crate) struct Aparte(#[cfg_attr(not(windows), allow(dead_code))] Option<Vec<PathBuf>>);

impl Aparte {
    /// `base` es la carpeta por la que se empieza; `mias`, las del usuario.
    pub(crate) fn de(usuario: &Path, base: &Path, mias: &[(PathBuf, &'static str)]) -> Self {
        let disco = otros(usuario).iter().any(|d| d == base);
        Aparte(disco.then(|| mias.iter().filter(|(m, _)| m != base).map(|(m, _)| crate::proteger::llana(m)).collect()))
    }

    #[cfg(windows)]
    pub(crate) fn salta(&self, dir: &Path) -> bool {
        self.0.as_ref().is_some_and(|mias| mias.contains(&crate::proteger::llana(dir)) || de_programas(dir))
    }

    #[cfg(not(windows))]
    pub(crate) fn salta(&self, _: &Path) -> bool {
        false
    }
}
