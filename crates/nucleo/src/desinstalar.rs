//! Quitar CleanBOX del equipo sin dejar rastro.
use std::path::{Path, PathBuf};

pub const ID: &str = "app.cleanbox.escritorio";

/// Todo lo que CleanBOX o macOS guardan por culpa de CleanBOX. Rutas fijas, sin comodines.
pub fn rastros(usuario: &Path, temporales: &[PathBuf]) -> Vec<PathBuf> {
    let l = usuario.join("Library");
    let mut v = vec![
        l.join("Application Support").join(ID),
        l.join("Caches").join(ID),
        l.join("WebKit").join(ID),
        l.join("HTTPStorages").join(ID),
        l.join("HTTPStorages").join(format!("{ID}.binarycookies")),
        l.join("Logs").join(ID),
        l.join("Preferences").join(format!("{ID}.plist")),
        l.join("Saved Application State").join(format!("{ID}.savedState")),
    ];
    // macOS crea estas al abrir la ventana, una por cada proceso del navegador interno.
    for t in temporales {
        v.push(t.join(ID));
        v.extend(["GPU", "Networking", "WebContent"].map(|p| t.join(format!("com.apple.WebKit.{p}+{ID}"))));
    }
    v
}

/// Las carpetas temporales que macOS da a cada usuario.
#[cfg(target_os = "macos")]
pub fn temporales() -> Vec<PathBuf> {
    [libc::_CS_DARWIN_USER_CACHE_DIR, libc::_CS_DARWIN_USER_TEMP_DIR]
        .into_iter()
        .filter_map(|c| {
            let mut b = vec![0u8; libc::PATH_MAX as usize];
            // SAFETY: se pasa el tamaño real de `b`; devuelve la longitud con el cero final.
            let n = unsafe { libc::confstr(c, b.as_mut_ptr().cast(), b.len()) };
            (n > 1 && n <= b.len()).then(|| PathBuf::from(String::from_utf8_lossy(&b[..n - 1]).into_owned()))
        })
        .collect()
}

/// La app a la que pertenece este ejecutable, solo si de verdad es CleanBOX.
#[cfg(target_os = "macos")]
pub fn app_de(ejecutable: &Path) -> Option<PathBuf> {
    let app = ejecutable.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"))?;
    (crate::sistema::id_de_app(app)? == ID).then(|| app.to_path_buf())
}
