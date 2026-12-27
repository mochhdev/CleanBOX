//! Lo que solo sabe hacer Windows: su Papelera de reciclaje, sus carpetas conocidas y los datos de un programa.
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetLengthSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetFileVersionInfoSizeW, GetFileVersionInfoW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, VerQueryValueW};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};
use windows_sys::Win32::System::Threading::OpenProcessToken;
use windows_sys::Win32::UI::Shell::*;

/// Una ruta como la pide Windows: UTF-16 acabado en cero. `None` si lleva un cero dentro, que la cortaría.
pub(crate) fn ancho(ruta: &Path) -> Option<Vec<u16>> {
    let mut v: Vec<u16> = ruta.as_os_str().encode_wide().collect();
    if v.contains(&0) {
        return None;
    }
    v.push(0);
    Some(v)
}

fn texto_ancho(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}

/// Lo que hay hasta el primer cero.
fn hasta_cero(v: &[u16]) -> &[u16] {
    &v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())]
}

/// Los tramos de una ruta, listos para comparar: en minúsculas y sin el prefijo `\\?\`.
fn tramos(ruta: &Path) -> Vec<String> {
    let t = ruta.to_string_lossy();
    let t = match t.strip_prefix(r"\\?\UNC\") {
        Some(r) => format!(r"\\{r}"),
        None => t.strip_prefix(r"\\?\").unwrap_or(&t).to_string(),
    };
    Path::new(&t).components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
}

pub(crate) fn misma(a: &Path, b: &Path) -> bool {
    tramos(a) == tramos(b)
}

/// Si es un disco entero, como `C:\` o `/`.
pub(crate) fn es_raiz(ruta: &Path) -> bool {
    !ruta.components().any(|c| matches!(c, Component::Normal(_)))
}

/// Si `ruta` es `base` o está dentro. Un disco entero o una ruta vacía no valen como `base`.
pub(crate) fn dentro_de(ruta: &Path, base: &Path) -> bool {
    let r = tramos(ruta);
    !es_raiz(base) && !r.iter().any(|t| t == "..") && r.starts_with(&tramos(base))
}

/// Un permiso de Windows sobre algo, que se devuelve al soltarlo.
pub(crate) struct Asa(pub HANDLE);

impl Drop for Asa {
    fn drop(&mut self) {
        // SAFETY: solo se crea con un permiso válido y se cierra una vez.
        unsafe { CloseHandle(self.0) };
    }
}

/// El identificador (SID) del usuario de un proceso, como `S-1-5-21-…`.
pub(crate) fn sid_de(proceso: HANDLE) -> Option<String> {
    let mut t = null_mut();
    // SAFETY: `t` recibe el permiso si devuelve algo distinto de 0.
    if unsafe { OpenProcessToken(proceso, TOKEN_QUERY, &mut t) } == 0 {
        return None;
    }
    let t = Asa(t);
    // De 8 en 8 bytes para que la estructura quede alineada. Un SID ocupa 68 como mucho.
    let mut b = [0u64; 32];
    let mut n = 0;
    // SAFETY: se pasa el tamaño real de `b`. El SID que se lee después está dentro de `b`.
    unsafe {
        if GetTokenInformation(t.0, TokenUser, b.as_mut_ptr().cast(), std::mem::size_of_val(&b) as u32, &mut n) == 0 {
            return None;
        }
        let sid = (*b.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        texto_sid(std::slice::from_raw_parts(sid.cast::<u8>(), GetLengthSid(sid) as usize))
    }
}

fn texto_sid(b: &[u8]) -> Option<String> {
    let (cabeza, resto) = b.split_at_checked(8)?;
    let autoridad = cabeza[2..].iter().fold(0u64, |a, &x| (a << 8) | u64::from(x));
    let n = usize::from(cabeza[1]);
    if resto.len() < n * 4 {
        return None;
    }
    let partes: String = resto.chunks_exact(4).take(n).map(|c| format!("-{}", u32::from_le_bytes([c[0], c[1], c[2], c[3]]))).collect();
    Some(format!("S-{}-{autoridad}{partes}", cabeza[0]))
}

// ---------- Papelera de reciclaje

/// Con 260 caracteres o más, Windows no la manda a la Papelera: propone borrarla del todo.
const LARGO_MAX: usize = 259;
/// Lo que mide como mucho `C:\$Recycle.Bin\<SID>\$R123456`, que sustituye al principio de la ruta.
const LARGO_PAPELERA: usize = 80;
pub(crate) const DISCO_FIJO: u32 = 3;

/// Mueve `ruta` a la Papelera de reciclaje. La ruta que devuelve va vacía: Windows no dice dónde queda.
///
/// Windows borra del todo, sin fallar, lo que no puede ir a la Papelera. Por eso se comprueba antes
/// y, si hay duda, no se toca nada. Si aun así Windows fuese a borrarlo, lo pregunta él en una ventana.
pub fn a_papelera(ruta: &Path) -> Result<PathBuf, String> {
    let real = sitio_real(ruta)?;
    let (disco, raiz) = disco_de(&real)?;
    let c = revisar(&real)?;
    let largo = real.as_os_str().encode_wide().count();
    if largo + c.largo > LARGO_MAX || LARGO_PAPELERA + c.largo > LARGO_MAX {
        return Err("Tiene nombres demasiado largos para la Papelera de reciclaje. No se ha borrado nada.".into());
    }
    let (usado, cabe) = capacidad(&disco, &raiz)?;
    if c.bytes >= cabe {
        return Err("No cabe en la Papelera de reciclaje. No se ha borrado nada.".into());
    }
    // Para hacer sitio, Windows borraría sin avisar lo más antiguo.
    if usado.saturating_add(c.bytes) >= cabe {
        return Err("La Papelera de reciclaje está casi llena y no cabe. Vacíala antes. No se ha borrado nada.".into());
    }

    let mut de = ancho(&real).ok_or("El nombre tiene caracteres que no se pueden leer.")?;
    // Es una lista de rutas: acaba con un segundo cero.
    de.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: de.as_ptr(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16,
        ..Default::default()
    };
    // SAFETY: `de` acaba en dos ceros y sigue vivo; el resto de punteros son nulos, que es válido.
    let r = unsafe { SHFileOperationW(&mut op) };
    if fs::symlink_metadata(&real).is_err() {
        return Ok(PathBuf::new());
    }
    Err(match r {
        _ if op.fAnyOperationsAborted != 0 => "Windows lo ha cancelado.".into(),
        0x20 | 0x21 => "Lo está usando otro programa. Ciérralo y prueba otra vez.".into(),
        5 | 0x78 => "Windows no te da permiso para quitarlo.".into(),
        n => format!("Windows no ha podido llevarlo a la Papelera de reciclaje (error {n})."),
    })
}

/// La ruta de verdad, sin enlaces, unidades simuladas ni nombres cortos. Lo último no se sigue si es un enlace.
fn sitio_real(ruta: &Path) -> Result<PathBuf, String> {
    let (Some(padre), Some(nombre)) = (ruta.parent(), ruta.file_name()) else { return Err("No es un archivo ni una carpeta.".into()) };
    let real = crate::meta::canonica(padre).map_err(|e| e.to_string())?.join(nombre);
    fs::symlink_metadata(&real).map_err(|e| e.to_string())?;
    // Windows se come el punto o el espacio del final, y entonces sería otro archivo.
    if real.iter().any(|t| t.to_string_lossy().ends_with(['.', ' '])) {
        return Err("El nombre acaba en punto o espacio y Windows lo confundiría con otro. No se ha borrado nada.".into());
    }
    Ok(real)
}

/// El disco, como `C:\`, si es uno interno o fijo. Los demás no tienen Papelera fiable.
fn disco_de(real: &Path) -> Result<(PathBuf, Vec<u16>), String> {
    let no = || String::from("Ese disco no tiene Papelera de reciclaje. No se ha borrado nada.");
    let Some(Component::Prefix(p)) = real.components().next() else { return Err(no()) };
    let Prefix::Disk(letra) = p.kind() else { return Err(no()) };
    let disco = PathBuf::from(format!("{}:\\", letra as char));
    let raiz = ancho(&disco).ok_or_else(no)?;
    let r = ancho(real).ok_or_else(no)?;
    let mut v = vec![0u16; r.len() + 4];
    // SAFETY: los textos acaban en cero y se pasa el tamaño real de `v`.
    let fijo = unsafe { GetVolumePathNameW(r.as_ptr(), v.as_mut_ptr(), v.len() as u32) != 0 && GetDriveTypeW(raiz.as_ptr()) == DISCO_FIJO };
    // Si no coincide, es otro disco montado dentro de una carpeta.
    if !fijo || !misma(Path::new(&OsString::from_wide(hasta_cero(&v))), &disco) {
        return Err(no());
    }
    Ok((disco, raiz))
}

#[derive(Default)]
struct Contenido {
    bytes: u64,
    /// El tramo más largo desde la ruta que se borra, con su barra.
    largo: usize,
}

/// Mide lo que se va a mover. Falla si algo no se puede leer: no se sabría si cabe.
fn revisar(ruta: &Path) -> Result<Contenido, String> {
    let m = fs::symlink_metadata(ruta).map_err(|e| e.to_string())?;
    if m.is_file() && crate::meta::en_la_nube(&m) {
        return Err("Está solo en la nube y no iría a la Papelera de reciclaje. No se ha borrado nada.".into());
    }
    let mut c = Contenido { bytes: if m.is_file() { m.len() } else { 0 }, largo: 0 };
    // Un enlace o una unión no cuenta como carpeta: se mueve sin entrar.
    if m.is_dir() {
        for e in fs::read_dir(ruta).map_err(|e| format!("No se puede leer del todo: {e}"))? {
            let e = e.map_err(|e| format!("No se puede leer del todo: {e}"))?;
            let d = revisar(&e.path())?;
            c.bytes += d.bytes;
            c.largo = c.largo.max(1 + e.file_name().encode_wide().count() + d.largo);
        }
    }
    Ok(c)
}

/// Lo que ocupa ahora la Papelera de ese disco y lo que admite.
fn capacidad(disco: &Path, raiz: &[u16]) -> Result<(u64, u64), String> {
    const POLITICAS: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    let politica = |valor| [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().find_map(|k| numero(k, POLITICAS, valor));
    let mut v = [0u16; 64];
    // SAFETY: `raiz` acaba en cero y en `v` caben los 50 caracteres que hacen falta.
    let ok = unsafe { GetVolumeNameForVolumeMountPointW(raiz.as_ptr(), v.as_mut_ptr(), v.len() as u32) } != 0;
    let volumen = String::from_utf16_lossy(hasta_cero(&v));
    let id = volumen.strip_prefix(r"\\?\Volume").map(|t| t.trim_end_matches('\\')).filter(|_| ok);
    let ajuste = |valor| numero(HKEY_CURRENT_USER, &format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{}", id?), valor);
    if politica("NoRecycleFiles") == Some(1) || ajuste("NukeOnDelete") == Some(1) {
        return Err("La Papelera de reciclaje está desactivada en ese disco. No se ha borrado nada.".into());
    }
    let total = crate::espacio::espacio(disco).map_err(|e| e.to_string())?.total;
    let cabe = match (politica("RecycleBinSize"), ajuste("MaxCapacity")) {
        (Some(p), _) => total / 100 * u64::from(p.min(100)),
        (None, Some(mb)) => u64::from(mb) << 20,
        // Sin estrenar. Windows le da al menos el 5 % del disco.
        (None, None) => total / 20,
    };
    let (usado, _) = en_papelera(raiz).ok_or("No se puede consultar la Papelera de reciclaje. No se ha borrado nada.")?;
    Ok((usado, cabe))
}

/// Bytes y número de cosas en la Papelera de un disco, dado como `C:\` acabado en cero.
pub(crate) fn en_papelera(raiz: &[u16]) -> Option<(u64, u64)> {
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: `raiz` acaba en cero y la estructura lleva su tamaño, como pide la función.
    let r = unsafe { SHQueryRecycleBinW(raiz.as_ptr(), &mut q) };
    (r >= 0).then_some((q.i64Size.max(0) as u64, q.i64NumItems.max(0) as u64))
}

fn numero(clave: HKEY, ruta: &str, valor: &str) -> Option<u32> {
    let (ruta, valor) = (texto_ancho(ruta), texto_ancho(valor));
    let (mut v, mut n) = (0u32, 4u32);
    // SAFETY: los textos acaban en cero y `n` es el tamaño de `v`.
    let r = unsafe { RegGetValueW(clave, ruta.as_ptr(), valor.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut v as *mut u32).cast(), &mut n) };
    (r == 0).then_some(v)
}

// ---------- Carpetas y datos

/// Si está en OneDrive: al borrarlo se va también de los demás dispositivos.
pub fn en_icloud(ruta: &Path) -> bool {
    ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(std::env::var_os).any(|b| dentro_de(ruta, Path::new(&b)))
}

/// Dónde está de verdad una carpeta del usuario: OneDrive puede haberla movido.
/// `id`: "Desktop", "Documents", "Downloads", "Videos", "Music" o "Pictures".
pub fn carpeta_conocida(id: &str) -> Option<PathBuf> {
    let g = match id {
        "Desktop" => &FOLDERID_Desktop,
        "Documents" => &FOLDERID_Documents,
        "Downloads" => &FOLDERID_Downloads,
        "Videos" => &FOLDERID_Videos,
        "Music" => &FOLDERID_Music,
        "Pictures" => &FOLDERID_Pictures,
        _ => return None,
    };
    // Con un usuario falso no se miran las de verdad.
    if let Some(c) = std::env::var_os("CLEANBOX_CASA") {
        return Some(PathBuf::from(c).join(id));
    }
    conocida(g)
}

/// La carpeta del usuario de verdad.
pub(crate) fn perfil() -> Option<PathBuf> {
    conocida(&FOLDERID_Profile)
}

fn conocida(g: &GUID) -> Option<PathBuf> {
    let mut p = null_mut();
    // SAFETY: si devuelve 0, `p` es un texto acabado en cero. Hay que liberarlo siempre, y nulo también vale.
    unsafe {
        let r = SHGetKnownFolderPath(g, 0, null_mut(), &mut p);
        let v = (r == 0 && !p.is_null()).then(|| {
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(p, n)))
        });
        CoTaskMemFree(p.cast_const().cast());
        v
    }
}

/// Los programas de Windows no tienen un identificador como los del Mac.
pub fn id_de_app(_: &Path) -> Option<String> {
    None
}

/// Windows no guarda en ningún sitio fiable cuándo se abrió un programa.
pub fn ultimo_uso(_: &Path) -> Option<i64> {
    None
}

/// El nombre que enseñaría Windows: el que declara un programa sobre sí mismo o el del archivo.
pub fn nombre_visible(ruta: &Path) -> String {
    let exe = ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if let Some(d) = exe.then(|| descripcion(ruta)).flatten() {
        return d;
    }
    let n = if exe { ruta.file_stem() } else { ruta.file_name() };
    n.unwrap_or(ruta.as_os_str()).to_string_lossy().into_owned()
}

/// La descripción que lleva dentro el archivo de un programa, como «Google Chrome».
pub(crate) fn descripcion(ruta: &Path) -> Option<String> {
    let r = ancho(ruta)?;
    // SAFETY: `r` acaba en cero y el segundo puntero es opcional.
    let n = unsafe { GetFileVersionInfoSizeW(r.as_ptr(), null_mut()) };
    if n == 0 {
        return None;
    }
    // De 4 en 4 bytes para que quede alineado.
    let mut b = vec![0u32; (n as usize).div_ceil(4)];
    // SAFETY: `b` tiene al menos `n` bytes.
    if unsafe { GetFileVersionInfoW(r.as_ptr(), 0, n, b.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    // Pares de idioma y juego de caracteres. Si no los declara, se prueba con inglés.
    let idiomas = dato(&b, r"\VarFileInfo\Translation", 2).unwrap_or(&[]);
    let mut pares = idiomas.chunks_exact(2).chain([&[0x0409, 0x04b0][..], &[0x0409, 0x04e4][..]]);
    pares.find_map(|i| {
        let t = dato(&b, &format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", i[0], i[1]), 1)?;
        let t = String::from_utf16_lossy(hasta_cero(t)).trim().to_string();
        (!t.is_empty()).then_some(t)
    })
}

/// Un dato del bloque de versión. Windows da el tamaño de los textos en letras y el del resto en bytes:
/// `por_letra` es 1 o 2.
fn dato<'a>(b: &'a [u32], nombre: &str, por_letra: u32) -> Option<&'a [u16]> {
    let nombre = texto_ancho(nombre);
    let (mut p, mut n) = (null_mut(), 0u32);
    // SAFETY: `b` viene de GetFileVersionInfoW y `nombre` acaba en cero.
    let ok = unsafe { VerQueryValueW(b.as_ptr().cast(), nombre.as_ptr(), &mut p, &mut n) } != 0;
    let (inicio, letras) = (p as usize, (n / por_letra) as usize);
    let zona = b.as_ptr_range();
    // Un archivo mal hecho podría decir un tamaño que se sale del bloque.
    if !ok || p.is_null() || inicio % 2 != 0 || inicio < zona.start as usize || inicio + letras * 2 > zona.end as usize {
        return None;
    }
    // SAFETY: se acaba de comprobar que está alineado y cabe entero dentro de `b`.
    Some(unsafe { std::slice::from_raw_parts(p as *const u16, letras) })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_rutas_sin_mayusculas() {
        let d = |r: &str, b: &str| dentro_de(Path::new(r), Path::new(b));
        assert!(d(r"C:\Users\Ana\OneDrive\a.txt", r"c:\users\ana\onedrive"));
        assert!(d(r"\\?\C:\Users\Ana\a.txt", r"C:\Users\Ana\"));
        assert!(!d(r"C:\Users\Anabel\a.txt", r"C:\Users\Ana"));
        assert!(!d(r"C:\Users\Ana\..\Otro", r"C:\Users\Ana"));
        assert!(!d(r"C:\a", "") && !d(r"C:\a", r"C:\"));
        assert!(es_raiz(Path::new("/")) && es_raiz(Path::new(r"D:\")) && !es_raiz(Path::new(r"D:\a")));
    }

    #[test]
    fn escribe_el_sid() {
        let mut b = vec![1, 2, 0, 0, 0, 0, 0, 5];
        b.extend(21u32.to_le_bytes());
        b.extend(1001u32.to_le_bytes());
        assert_eq!(texto_sid(&b).unwrap(), "S-1-5-21-1001");
        assert!(texto_sid(&b[..12]).is_none() && texto_sid(&[]).is_none());
    }

    #[test]
    fn conoce_las_carpetas_y_los_programas() {
        assert!(carpeta_conocida("Documents").is_some() && carpeta_conocida("otra").is_none());
        assert_eq!(nombre_visible(Path::new(r"C:\no-existe\Mi programa.exe")), "Mi programa");
        assert_eq!(nombre_visible(Path::new(r"C:\no-existe\notas.txt")), "notas.txt");
    }

    #[test]
    fn mide_lo_que_ira_a_la_papelera() {
        let d = std::env::temp_dir().join(format!("cleanbox-sistema-{}", std::process::id()));
        fs::create_dir_all(d.join("ab")).unwrap();
        fs::write(d.join("ab").join("cde"), [1; 10]).unwrap();
        let c = revisar(&d).unwrap();
        assert_eq!((c.bytes, c.largo), (10, 7));
        fs::remove_dir_all(&d).unwrap();
        assert!(a_papelera(&d).is_err() && a_papelera(Path::new(r"C:\")).is_err());
    }
}
