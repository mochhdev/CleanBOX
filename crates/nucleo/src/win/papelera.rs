//! La Papelera de reciclaje. En cada disco hay una carpeta por usuario, y cada cosa son dos archivos:
//! `$R…` es la cosa y `$I…` dice cómo se llamaba y dónde estaba.
use crate::limpiar::Huella;
use crate::medir::medir;
use crate::sistema::{self, ancho, misma};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};

#[derive(Debug, Clone)]
pub struct Cosa {
    pub huella: Huella,
    pub nombre: String,
    pub bytes: u64,
}

const RECICLAJE: &str = "$Recycle.Bin";

/// La Papelera de verdad solo es del usuario de verdad: con uno falso se usa su `.Trash`.
fn es_real(usuario: &Path) -> bool {
    let real = |p: &Path| crate::meta::canonica(p).unwrap_or_else(|_| p.to_path_buf());
    std::env::var_os("CLEANBOX_CASA").is_none() && sistema::perfil().is_some_and(|p| misma(&real(&p), &real(usuario)))
}

/// Los discos fijos, que son los que tienen Papelera, como `C:\`.
pub(crate) fn discos() -> Vec<PathBuf> {
    // SAFETY: consulta sin parámetros.
    let hay = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| hay & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
        // SAFETY: el texto acaba en cero.
        .filter(|d| ancho(d).is_some_and(|r| unsafe { GetDriveTypeW(r.as_ptr()) } == sistema::DISCO_FIJO))
        .collect()
}

/// Cada disco con la carpeta de su Papelera para este usuario. Puede no existir si no se ha usado.
fn carpetas() -> Option<Vec<(PathBuf, PathBuf)>> {
    // SAFETY: devuelve un permiso fijo sobre uno mismo, que no hay que cerrar.
    let sid = sistema::sid_de(unsafe { GetCurrentProcess() })?;
    Some(discos().into_iter().map(|d| (d.clone(), d.join(RECICLAJE).join(&sid))).collect())
}

/// Lo que hay dentro, de mayor a menor. `None` si Windows no deja mirar.
pub fn mirar(usuario: &Path) -> Option<Vec<Cosa>> {
    let mut v = Vec::new();
    if es_real(usuario) {
        let (mut leida, mut negada) = (false, false);
        for (_, p) in carpetas()? {
            match fs::read_dir(&p) {
                Ok(l) => {
                    leida = true;
                    v.extend(l.flatten().filter(|e| es_cosa(&e.file_name().to_string_lossy())).filter_map(|e| cosa(&e.path())));
                }
                // Sin estrenar: está vacía.
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => negada = true,
            }
        }
        if negada && !leida {
            return None;
        }
    } else {
        v.extend(fs::read_dir(usuario.join(".Trash")).ok()?.flatten().filter_map(|e| cosa(&e.path())));
    }
    v.sort_by_key(|c| std::cmp::Reverse(c.bytes));
    Some(v)
}

fn cosa(ruta: &Path) -> Option<Cosa> {
    let nombre = pareja(ruta).and_then(|i| fs::read(i).ok()).and_then(|b| nombre_original(&b));
    Some(Cosa {
        huella: Huella::de(ruta)?,
        nombre: nombre.unwrap_or_else(|| ruta.file_name().unwrap_or_default().to_string_lossy().into_owned()),
        bytes: medir(ruta).bytes,
    })
}

/// Dónde ha quedado en la Papelera de ese disco lo que se acaba de tirar desde `ruta`.
pub(crate) fn donde_quedo(disco: &Path, ruta: &Path) -> Option<PathBuf> {
    // SAFETY: devuelve un permiso fijo sobre uno mismo, que no hay que cerrar.
    let p = disco.join(RECICLAJE).join(sistema::sid_de(unsafe { GetCurrentProcess() })?);
    let hace_poco = |m: &fs::Metadata| m.modified().ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t.as_secs() < 300);
    fs::read_dir(p)
        .ok()?
        .flatten()
        // Las fichas son archivos de menos de 100 KB, y solo interesan las recién hechas.
        .filter(|e| e.file_name().to_string_lossy().starts_with("$I") && e.metadata().is_ok_and(|m| m.is_file() && m.len() < 100_000 && hace_poco(&m)))
        .filter_map(|e| {
            let b = fs::read(e.path()).ok()?;
            let cosa = e.path().with_file_name(format!("$R{}", &e.file_name().to_str()?[2..]));
            let cuando = u64::from_le_bytes(b.get(16..24)?.try_into().ok()?);
            (misma(Path::new(&ruta_original(&b)?), ruta) && fs::symlink_metadata(&cosa).is_ok()).then_some((cuando, cosa))
        })
        .max_by_key(|(t, _)| *t)
        .map(|(_, r)| r)
}

/// `$R` y algo más. Con dos puntos sería una parte oculta de otro archivo.
fn es_cosa(nombre: &str) -> bool {
    nombre.len() > 2 && nombre.starts_with("$R") && !nombre.contains(':')
}

/// El nombre que tenía, según su `$I`: versión, tamaño y fecha (8 bytes cada uno) y la ruta original.
/// En la versión 1 la ruta ocupa siempre 260 letras; en la 2 (Windows 10 y 11) lleva delante cuántas son.
fn nombre_original(b: &[u8]) -> Option<String> {
    ruta_original(b)?.rsplit('\\').next().filter(|n| !n.is_empty()).map(String::from)
}

fn ruta_original(b: &[u8]) -> Option<String> {
    let letras = match u64::from_le_bytes(b.get(..8)?.try_into().ok()?) {
        1 => b.get(24..)?,
        2 => {
            let n = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
            b.get(28..n.checked_mul(2)?.checked_add(28)?)?
        }
        _ => return None,
    };
    let v: Vec<u16> = letras.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    Some(String::from_utf16_lossy(&v))
}

/// El `$I` de un `$R` de la Papelera de reciclaje, si sigue ahí. Al eliminar uno hay que quitar los dos.
pub fn pareja(ruta: &Path) -> Option<PathBuf> {
    let nombre = ruta.file_name()?.to_str().filter(|n| es_cosa(n))?;
    if !ruta.parent()?.parent()?.file_name()?.eq_ignore_ascii_case(RECICLAJE) {
        return None;
    }
    let i = ruta.with_file_name(format!("$I{}", &nombre[2..]));
    fs::symlink_metadata(&i).is_ok_and(|m| m.is_file()).then_some(i)
}

/// Si `ruta` está suelta en la Papelera del usuario. Lo de dentro de una carpeta no vale.
pub fn dentro(usuario: &Path, ruta: &Path) -> bool {
    let (Some(padre), Some(nombre)) = (ruta.parent(), ruta.file_name()) else { return false };
    if es_real(usuario) {
        return es_cosa(&nombre.to_string_lossy())
            && carpetas().unwrap_or_default().iter().any(|(d, p)| misma(padre, p) && crate::limpiar::sin_enlaces(d, p));
    }
    let p = usuario.join(".Trash");
    padre == p && crate::limpiar::sin_enlaces(usuario, &p)
}

/// Vacía la Papelera de los mismos discos que enseña `mirar` y devuelve cuántas cosas había.
pub fn vaciar() -> Result<usize, String> {
    if std::env::var_os("CLEANBOX_CASA").is_some() {
        return Err("Con un usuario de prueba no se vacía la Papelera de reciclaje de verdad.".into());
    }
    let mut habia = 0;
    let mut fallo = None;
    for (d, p) in carpetas().ok_or("Windows no deja mirar la Papelera de reciclaje.")? {
        let Some(raiz) = ancho(&d).filter(|_| p.is_dir()) else { continue };
        let cuantas = match sistema::en_papelera(&raiz) {
            // Vaciar una vacía da error.
            Some((_, 0)) => continue,
            Some((_, n)) => n as usize,
            None => {
                fallo = Some(format!("Windows no deja mirar la Papelera de reciclaje de {}", d.display()));
                continue;
            }
        };
        // SAFETY: `raiz` acaba en cero; sin ventana a la que avisar.
        let r = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), raiz.as_ptr(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
        if r < 0 {
            fallo = Some(format!("Windows no ha podido vaciar la Papelera de reciclaje de {} (error {r:#010x}).", d.display()));
        } else {
            habia += cuantas;
        }
    }
    match fallo {
        // Si alguna se ha vaciado, quien llama mide lo que queda y lo cuenta como parcial.
        Some(e) if habia == 0 => Err(e),
        _ => Ok(habia),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ficha(version: u64, ruta: &str) -> Vec<u8> {
        let mut letras: Vec<u16> = ruta.encode_utf16().chain([0]).collect();
        let mut b = [version, 1234, 133_000_000_000_000_000].map(u64::to_le_bytes).concat();
        if version == 1 {
            letras.resize(260, 0);
        } else {
            b.extend((letras.len() as u32).to_le_bytes());
        }
        b.extend(letras.iter().flat_map(|c| c.to_le_bytes()));
        b
    }

    #[test]
    fn lee_las_dos_versiones() {
        for v in [1, 2] {
            assert_eq!(nombre_original(&ficha(v, r"C:\Users\Ana\Año nuevo.txt")).unwrap(), "Año nuevo.txt");
        }
        let b = ficha(2, r"C:\a.txt");
        assert!(nombre_original(&b[..b.len() - 4]).is_none() && nombre_original(&ficha(3, r"C:\a.txt")).is_none() && nombre_original(&[]).is_none());
    }

    #[test]
    fn encuentra_la_pareja() {
        let d = std::env::temp_dir().join(format!("cleanbox-pareja-{}", std::process::id()));
        let p = d.join(RECICLAJE).join("S-1-5-21-1");
        fs::create_dir_all(&p).unwrap();
        for n in ["$RABC.txt", "$IABC.txt", "$RSOLO"] {
            fs::write(p.join(n), "x").unwrap();
        }
        assert_eq!(pareja(&p.join("$RABC.txt")), Some(p.join("$IABC.txt")));
        assert!(pareja(&p.join("$RSOLO")).is_none() && pareja(&p.join("$IABC.txt")).is_none());
        // Fuera de la Papelera no hay parejas.
        fs::write(d.join("$IABC.txt"), "x").unwrap();
        assert!(pareja(&d.join("$RABC.txt")).is_none());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn con_un_usuario_falso_usa_su_carpeta() {
        let d = std::env::temp_dir().join(format!("cleanbox-papelera-{}", std::process::id()));
        fs::create_dir_all(d.join(".Trash").join("carpeta")).unwrap();
        fs::write(d.join(".Trash").join("poco"), "x").unwrap();
        fs::write(d.join(".Trash").join("carpeta").join("mucho"), vec![1; 300_000]).unwrap();
        let v = mirar(&d).unwrap();
        assert_eq!(v.iter().map(|c| c.nombre.as_str()).collect::<Vec<_>>(), ["carpeta", "poco"]);
        let t = d.join(".Trash");
        assert!(dentro(&d, &t.join("poco")) && !dentro(&d, &t.join("carpeta").join("mucho")) && !dentro(&d, &d.join("poco")) && !dentro(&d, &t.join("..")));
        fs::remove_dir_all(&d).unwrap();
        assert!(mirar(&d).is_none());
    }
}
