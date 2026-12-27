use std::io;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Espacio {
    pub total: u64,
    /// Espacio libre que puede usar este usuario.
    pub libre: u64,
    /// Solo lo da macOS: Windows no distingue lo que podría recuperar.
    pub segun_sistema: Option<u64>,
}

/// `ruta` tiene que ser una carpeta.
pub fn espacio(ruta: &Path) -> io::Result<Espacio> {
    let r = crate::sistema::ancho(ruta).ok_or(io::ErrorKind::InvalidInput)?;
    let (mut libre, mut total) = (0, 0);
    // SAFETY: `r` acaba en cero y los dos números siguen vivos durante la llamada.
    if unsafe { GetDiskFreeSpaceExW(r.as_ptr(), &mut libre, &mut total, std::ptr::null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Espacio { total, libre, segun_sistema: None })
}
