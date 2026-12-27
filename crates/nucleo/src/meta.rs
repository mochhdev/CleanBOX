//! Los datos de un archivo, con los mismos nombres en todos los sistemas.
#[cfg(windows)]
use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
pub use std::os::unix::fs::MetadataExt as Meta;

/// Lo que no da Windows sin abrir el archivo se queda en un valor neutro; para reconocer un archivo, `identidad`.
#[cfg(windows)]
pub trait Meta {
    /// Siempre 0: no se cruza a otro disco porque los enlaces y uniones no se siguen.
    fn dev(&self) -> u64;
    /// Siempre 1: los enlaces duros cuentan cada vez.
    fn nlink(&self) -> u64;
    fn ino(&self) -> u64;
    /// Bloques de 512 bytes que ocupa. 0 si solo está en la nube.
    fn blocks(&self) -> u64;
    fn mtime(&self) -> i64;
    fn mtime_nsec(&self) -> i64;
}

#[cfg(windows)]
impl Meta for Metadata {
    fn dev(&self) -> u64 {
        0
    }
    fn nlink(&self) -> u64 {
        1
    }
    fn ino(&self) -> u64 {
        0
    }
    fn blocks(&self) -> u64 {
        if en_la_nube(self) || self.is_dir() { 0 } else { self.len().div_ceil(512) }
    }
    fn mtime(&self) -> i64 {
        desde_1970(self).0
    }
    fn mtime_nsec(&self) -> i64 {
        desde_1970(self).1
    }
}

/// OneDrive y similares: el archivo se ve, pero no ocupa hasta que se abre.
#[cfg(windows)]
pub fn en_la_nube(m: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // FILE_ATTRIBUTE_OFFLINE, RECALL_ON_OPEN y RECALL_ON_DATA_ACCESS.
    m.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}

/// Segundos y nanosegundos. Windows cuenta en pasos de 100 ns desde 1601.
#[cfg(windows)]
fn desde_1970(m: &Metadata) -> (i64, i64) {
    use std::os::windows::fs::MetadataExt;
    let t = m.last_write_time() as i64 - 116_444_736_000_000_000;
    (t.div_euclid(10_000_000), t.rem_euclid(10_000_000) * 100)
}

/// Disco y número del archivo: dicen si es el mismo aunque otro ocupe su sitio. No sigue enlaces.
#[cfg(unix)]
pub fn identidad(ruta: &Path) -> io::Result<(u64, u64)> {
    let m = std::fs::symlink_metadata(ruta)?;
    Ok((m.dev(), m.ino()))
}

#[cfg(windows)]
pub fn identidad(ruta: &Path) -> io::Result<(u64, u64)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT};
    // Sin pedir lectura: solo se miran sus datos, también si otro programa lo tiene abierto.
    let f = std::fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(ruta)?;
    let mut i = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
    // SAFETY: el archivo sigue abierto y la estructura, a cero, es válida.
    let i = unsafe {
        if GetFileInformationByHandle(f.as_raw_handle() as _, i.as_mut_ptr()) == 0 {
            return Err(io::Error::last_os_error());
        }
        i.assume_init()
    };
    Ok((u64::from(i.dwVolumeSerialNumber), (u64::from(i.nFileIndexHigh) << 32) | u64::from(i.nFileIndexLow)))
}

/// La ruta real, sin enlaces. En Windows se quita el prefijo `\\?\`, que rompe las comparaciones.
pub fn canonica(ruta: &Path) -> io::Result<PathBuf> {
    let c = std::fs::canonicalize(ruta)?;
    #[cfg(windows)]
    if let Some(t) = c.to_str().and_then(|t| t.strip_prefix(r"\\?\")).filter(|t| !t.starts_with("UNC")) {
        return Ok(PathBuf::from(t));
    }
    Ok(c)
}
