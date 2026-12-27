use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Espacio {
    pub total: u64,
    /// Espacio libre real, sin contar lo que macOS podría recuperar.
    pub libre: u64,
    /// Lo que dice macOS, que suma lo que puede recuperar.
    pub segun_sistema: Option<u64>,
}

pub fn espacio(ruta: &Path) -> io::Result<Espacio> {
    let r = CString::new(ruta.as_os_str().as_bytes())?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `r` acaba en cero y `s` es memoria válida que statvfs rellena si devuelve 0.
    let s = unsafe {
        if libc::statvfs(r.as_ptr(), s.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        s.assume_init()
    };
    let bloque = s.f_frsize as u64;
    #[cfg(target_os = "macos")]
    let segun_sistema = crate::sistema::disponible(ruta);
    #[cfg(not(target_os = "macos"))]
    let segun_sistema = None;
    Ok(Espacio { total: s.f_blocks as u64 * bloque, libre: s.f_bavail as u64 * bloque, segun_sistema })
}
