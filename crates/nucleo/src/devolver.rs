//! Deshacer: devuelve a su sitio lo que CleanBOX mandó a la Papelera.
use crate::limpiar::{sin_enlaces, Ida};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Fallo {
    /// Ya no está en la Papelera: no se puede volver a intentar.
    Perdido,
    Ahora(String),
}

/// `bases` son las carpetas a las que se puede devolver algo.
pub fn devolver(usuario: &Path, bases: &[PathBuf], ida: &Ida) -> Result<(), Fallo> {
    let no = |m: &str| Err(Fallo::Ahora(m.into()));
    // El historial es un archivo: lo que diga se comprueba como si fuera de otro.
    let Some(base) = bases.iter().find(|b| ida.de.starts_with(b) && ida.de != **b) else { return no("Su sitio original no es válido.") };
    if !crate::papelera::dentro(usuario, &ida.a) || ida.de.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return no("Su sitio original no es válido.");
    }
    match crate::meta::identidad(&ida.a) {
        Ok((_, ino)) if ino != ida.ino => return Err(Fallo::Perdido),
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Err(Fallo::Perdido),
        Err(_) => return no(SIN_ACCESO),
    }
    if fs::symlink_metadata(&ida.de).is_ok() {
        return no("Ya hay otro en su sitio. Este se queda en la Papelera.");
    }
    let Some(padre) = ida.de.parent() else { return no("Su sitio original no es válido.") };
    // Se comprueba antes de crear nada: un enlace podría llevar fuera.
    let existe = padre.ancestors().find(|p| p.exists()).unwrap_or(base);
    if !existe.starts_with(base) || !sin_enlaces(base, existe) {
        return no("La carpeta donde estaba ha cambiado.");
    }
    fs::create_dir_all(padre).map_err(|e| Fallo::Ahora(format!("No se puede crear la carpeta donde estaba: {e}")))?;
    // Su ficha en la Papelera de reciclaje: sin ella, Windows enseñaría algo que ya no está.
    #[cfg(windows)]
    let ficha = crate::papelera::pareja(&ida.a);
    mover(&ida.a, &ida.de).map_err(|e| {
        Fallo::Ahora(match e.kind() {
            ErrorKind::PermissionDenied => SIN_ACCESO.into(),
            ErrorKind::AlreadyExists => "Ya hay otro en su sitio. Este se queda en la Papelera.".into(),
            _ => format!("No se puede devolver: {e}"),
        })
    })?;
    #[cfg(windows)]
    if let Some(f) = ficha {
        let _ = fs::remove_file(f);
    }
    Ok(())
}

#[cfg(windows)]
const SIN_ACCESO: &str = "Windows no deja sacarlo de la Papelera de reciclaje. Ábrela en el Explorador y pulsa Restaurar.";
#[cfg(not(windows))]
const SIN_ACCESO: &str = "macOS no deja sacarlo de la Papelera. Da «Acceso total al disco» a CleanBOX, o usa «Sacar de la Papelera» en Finder.";

/// Mueve sin pisar nunca lo que haya en el destino.
#[cfg(target_os = "macos")]
fn mover(a: &Path, de: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(std::io::Error::other);
    let (a, de) = (c(a)?, c(de)?);
    // SAFETY: las dos rutas acaban en cero.
    if unsafe { libc::renamex_np(a.as_ptr(), de.as_ptr(), libc::RENAME_EXCL) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
#[cfg(windows)]
fn mover(a: &Path, de: &Path) -> std::io::Result<()> {
    let ancha = |p: &Path| crate::sistema::ancho(p).ok_or_else(|| std::io::Error::other("el nombre no es válido"));
    let (a, de) = (ancha(a)?, ancha(de)?);
    // SAFETY: las dos rutas acaban en cero. Sin opciones: ni pisa lo que haya ni copia entre discos.
    if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(), de.as_ptr(), 0) } != 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
#[cfg(not(any(target_os = "macos", windows)))]
fn mover(a: &Path, de: &Path) -> std::io::Result<()> {
    fs::rename(a, de)
}
