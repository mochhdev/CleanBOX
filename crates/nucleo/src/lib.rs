//! Núcleo de CleanBOX: medir, proteger, borrar y recordar. Sin pantallas.
//!
//! Lo que depende del sistema tiene dos versiones con las mismas funciones: la de Mac en esta
//! carpeta y la de Windows en `win/`.
#[cfg_attr(windows, path = "win/apps.rs")]
pub mod apps;
pub mod archivos;
pub mod catalogo;
#[cfg(not(windows))]
pub mod copias;
pub mod datos;
#[cfg_attr(windows, path = "win/desinstalar.rs")]
pub mod desinstalar;
pub mod devolver;
pub mod discos;
pub mod duplicados;
#[cfg_attr(windows, path = "win/espacio.rs")]
pub mod espacio;
#[cfg_attr(windows, path = "win/huerfanos.rs")]
pub mod huerfanos;
pub mod limpiar;
pub mod mapa;
pub mod medir;
pub mod meta;
#[cfg_attr(windows, path = "win/papelera.rs")]
pub mod papelera;
#[cfg_attr(windows, path = "win/permisos.rs")]
pub mod permisos;
#[cfg_attr(windows, path = "win/procesos.rs")]
pub mod procesos;
pub mod proteger;
pub mod proyectos;
#[cfg(any(target_os = "macos", windows))]
#[cfg_attr(target_os = "macos", path = "mac.rs")]
#[cfg_attr(windows, path = "win/sistema.rs")]
pub mod sistema;
#[cfg(windows)]
#[path = "win/uso.rs"]
pub mod uso;
#[cfg_attr(windows, path = "win/virus.rs")]
pub mod virus;
