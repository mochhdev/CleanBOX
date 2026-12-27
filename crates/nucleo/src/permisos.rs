//! Permisos de macOS: saber cómo están sin que salte ningún aviso, pedirlos y olvidarlos.
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Permitido,
    Denegado,
    SinPedir,
    /// Esta versión de macOS no deja consultarlo.
    Desconocido,
}

pub struct Permiso {
    pub id: &'static str,
    pub nombre: &'static str,
    servicio: &'static str,
    /// Carpeta que hay que abrir para que macOS pregunte.
    carpeta: &'static str,
}

/// La carpeta de cachés de Música cuenta para macOS como tu biblioteca multimedia.
pub const MUSICA: &str = "com.apple.Music";
const TOTAL: &str = "SystemPolicyAllFiles";

pub const PERMISOS: [Permiso; 4] = [
    Permiso { id: "escritorio", nombre: "Escritorio", servicio: "SystemPolicyDesktopFolder", carpeta: "Desktop" },
    Permiso { id: "documentos", nombre: "Documentos", servicio: "SystemPolicyDocumentsFolder", carpeta: "Documents" },
    Permiso { id: "descargas", nombre: "Descargas", servicio: "SystemPolicyDownloadsFolder", carpeta: "Downloads" },
    Permiso { id: "musica", nombre: "Música", servicio: "MediaLibrary", carpeta: "Library/Caches/com.apple.Music" },
];

impl Permiso {
    pub fn estado(&self) -> Estado {
        consultar(self.servicio)
    }

    /// Abre la carpeta: si macOS no lo había preguntado, pregunta ahora y espera la respuesta.
    pub fn pedir(&self, usuario: &Path) {
        if let Ok(mut l) = std::fs::read_dir(usuario.join(self.carpeta)) {
            l.next();
        }
    }
}

pub fn acceso_total() -> Estado {
    consultar(TOTAL)
}

/// Pregunta al sistema sin mostrar avisos. La función no es pública: si falta, se dice que no se sabe.
#[cfg(target_os = "macos")]
fn consultar(servicio: &str) -> Estado {
    use objc2_foundation::NSString;
    use std::ffi::c_void;
    use std::sync::OnceLock;
    type Consulta = unsafe extern "C" fn(*const NSString, *const c_void) -> i32;
    static F: OnceLock<Option<Consulta>> = OnceLock::new();
    let f = F.get_or_init(|| {
        // SAFETY: rutas y nombres terminan en cero, y se comprueba que la función existe.
        unsafe {
            let b = libc::dlopen(c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(), libc::RTLD_LAZY);
            if b.is_null() {
                return None;
            }
            let p = libc::dlsym(b, c"TCCAccessPreflight".as_ptr());
            (!p.is_null()).then(|| std::mem::transmute::<*mut c_void, Consulta>(p))
        }
    });
    let Some(f) = f else { return Estado::Desconocido };
    let s = NSString::from_str(&format!("kTCCService{servicio}"));
    // SAFETY: NSString equivale a CFString y sigue viva durante la llamada.
    match unsafe { f(&*s, std::ptr::null()) } {
        0 => Estado::Permitido,
        1 => Estado::Denegado,
        2 => Estado::SinPedir,
        _ => Estado::Desconocido,
    }
}

#[cfg(not(target_os = "macos"))]
fn consultar(_: &str) -> Estado {
    Estado::Desconocido
}

/// Tras actualizar, macOS guarda el acceso total de la versión anterior: sale activado y no vale, y
/// apagarlo y encenderlo no lo arregla. Se quita esa entrada y se deja la nueva lista para activarla.
pub fn renovar_total(usuario: &Path) {
    if acceso_total() == Estado::Permitido {
        return;
    }
    let _ = std::process::Command::new("/usr/bin/tccutil").args(["reset", TOTAL, crate::desinstalar::ID]).output();
    // Al intentar leer algo que lo necesita, macOS añade la app a su lista.
    let _ = std::fs::read_dir(usuario.join(".Trash"));
}

/// Quita los permisos de carpetas de CleanBOX. El acceso total no: macOS obliga a reabrir la app
/// para activarlo, y olvidarlo al cerrar haría imposible usarlo.
pub fn olvidar() {
    // AppleEvents es el permiso para pedirle a Finder que vacíe la Papelera.
    for servicio in PERMISOS.iter().map(|p| p.servicio).chain(["AppleEvents"]) {
        let _ = std::process::Command::new("/usr/bin/tccutil")
            .args(["reset", servicio, crate::desinstalar::ID])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}
