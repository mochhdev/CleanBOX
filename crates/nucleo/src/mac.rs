//! Lo que solo sabe hacer macOS: su Papelera, los datos de una app y el espacio recuperable.
use objc2::AnyThread;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::{NSBundle, NSDate, NSFileManager, NSMetadataItem, NSNumber, NSString, NSURLVolumeAvailableCapacityForImportantUsageKey, NSURL};
use std::path::{Path, PathBuf};

fn url(ruta: &Path) -> Option<objc2::rc::Retained<NSURL>> {
    Some(NSURL::fileURLWithPath(&NSString::from_str(ruta.to_str()?)))
}

/// Mueve `ruta` a la Papelera y devuelve dónde ha quedado.
pub fn a_papelera(ruta: &Path) -> Result<PathBuf, String> {
    let url = url(ruta).ok_or("El nombre tiene caracteres que no se pueden leer.")?;
    let mut destino = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut destino))
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(destino.and_then(|d| d.path()).map(|p| PathBuf::from(p.to_string())).unwrap_or_default())
}

/// Identificador de una app, como `com.google.Chrome`.
pub fn id_de_app(app: &Path) -> Option<String> {
    NSBundle::bundleWithURL(&*url(app)?)?.bundleIdentifier().map(|s| s.to_string())
}

/// Lo que macOS dice que hay disponible, sumando lo que puede recuperar.
pub fn disponible(ruta: &Path) -> Option<u64> {
    let mut v = None;
    // SAFETY: la clave es una constante del sistema y su valor es un NSNumber.
    unsafe { url(ruta)?.getResourceValue_forKey_error(&mut v, NSURLVolumeAvailableCapacityForImportantUsageKey) }.ok()?;
    v?.downcast::<NSNumber>().ok().map(|n| n.unsignedLongLongValue())
}

/// Si está en iCloud: al borrarlo se va también de los demás dispositivos.
pub fn en_icloud(ruta: &Path) -> bool {
    url(ruta).is_some_and(|u| NSFileManager::defaultManager().isUbiquitousItemAtURL(&u))
}

/// Pide el cierre normal de la app `app` si ese proceso es el principal. La app puede preguntar por lo no guardado.
pub fn pedir_cierre(pid: i32, app: &Path) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some_and(|r| {
        let suya = r.bundleURL().and_then(|u| u.path()).is_some_and(|p| Path::new(&p.to_string()) == app);
        suya && r.terminate()
    })
}

pub fn nombre_visible(ruta: &Path) -> String {
    NSFileManager::defaultManager().displayNameAtPath(&NSString::from_str(&ruta.to_string_lossy())).to_string()
}

/// Un dato de texto de los que declara la app sobre sí misma.
pub fn info(app: &Path, clave: &str) -> Option<String> {
    let v = NSBundle::bundleWithURL(&*url(app)?)?.objectForInfoDictionaryKey(&NSString::from_str(clave))?;
    v.downcast::<NSString>().ok().map(|s| s.to_string())
}

/// De un archivo: cuándo se abrió por última vez y cuándo llegó a su carpeta, si macOS lo ha apuntado.
pub fn uso_de_archivo(ruta: &Path) -> (Option<i64>, Option<i64>) {
    let Some(m) = url(ruta).and_then(|u| NSMetadataItem::initWithURL(NSMetadataItem::alloc(), &u)) else { return (None, None) };
    let fecha = |clave: &str| m.valueForAttribute(&NSString::from_str(clave))?.downcast::<NSDate>().ok().map(|d| d.timeIntervalSince1970() as i64);
    (fecha("kMDItemLastUsedDate"), fecha("kMDItemDateAdded"))
}

/// Cuándo se abrió por última vez, si macOS lo ha apuntado.
pub fn ultimo_uso(app: &Path) -> Option<i64> {
    let m = NSMetadataItem::initWithURL(NSMetadataItem::alloc(), &*url(app)?)?;
    let v = m.valueForAttribute(&NSString::from_str("kMDItemLastUsedDate"))?;
    v.downcast::<NSDate>().ok().map(|d| d.timeIntervalSince1970() as i64)
}
