//! Cuándo se usó algo por última vez, según lo que apunta el propio Windows. Si no lo apunta, no se inventa.
use crate::apps::{Clave, Sitio};
use crate::huerfanos::llano;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

fn segundos(filetime: u64) -> Option<i64> {
    (filetime > 116_444_736_000_000_000).then(|| ((filetime - 116_444_736_000_000_000) / 10_000_000) as i64)
}

fn rot13(t: &str) -> String {
    let gira = |c: char, a: u8| char::from((c as u8 - a + 13) % 26 + a);
    t.chars().map(|c| if c.is_ascii_lowercase() { gira(c, b'a') } else if c.is_ascii_uppercase() { gira(c, b'A') } else { c }).collect()
}

/// Lo que el Explorador apunta al abrir un programa: qué se abrió y cuándo.
pub struct Usos(Vec<(String, i64)>);

const APUNTES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist";

impl Usos {
    pub fn leer() -> Usos {
        let mut v = Vec::new();
        let grupos = Clave::abrir(Sitio::Usuario, APUNTES).map(|k| k.subclaves()).unwrap_or_default();
        for g in grupos {
            let Ok(k) = Clave::abrir(Sitio::Usuario, &format!(r"{APUNTES}\{g}\Count")) else { continue };
            v.extend(k.binarios().into_iter().filter_map(|(n, d)| Some((desplegar(&rot13(&n)), fecha_de(&d)?))));
        }
        Usos(v)
    }

    /// `familia` es la de las apps de Microsoft Store.
    pub fn de(&self, nombre: &str, carpeta: Option<&Path>, familia: Option<&str>) -> Option<i64> {
        let carpeta = carpeta.map(|c| format!("{}\\", c.to_string_lossy().trim_end_matches('\\').to_lowercase()));
        let familia = familia.map(|f| format!("{}!", f.to_lowercase()));
        let nombre = llano(nombre);
        let suyo = |que: &str| {
            if carpeta.as_ref().is_some_and(|c| que.starts_with(c.as_str())) || familia.as_ref().is_some_and(|f| que.starts_with(f.as_str())) {
                return true;
            }
            // Un acceso directo con su nombre, o el nombre con el que se identifica, como "Chrome".
            let corto = que.rsplit('\\').next().unwrap_or(que);
            let corto = corto.strip_suffix(".lnk").or_else(|| (!que.contains('\\')).then_some(corto));
            !nombre.is_empty() && corto.is_some_and(|c| llano(c) == nombre)
        };
        self.0.iter().filter(|(q, _)| suyo(q)).map(|(_, t)| *t).max()
    }
}

/// Desde Windows 7 son 72 bytes, con la fecha en el 60.
fn fecha_de(d: &[u8]) -> Option<i64> {
    if d.len() < 68 {
        return None;
    }
    segundos(u64::from_le_bytes(d[60..68].try_into().ok()?))
}

/// Windows cambia el principio de algunas rutas por el código de su carpeta. En minúsculas, para comparar.
fn desplegar(t: &str) -> String {
    const CODIGOS: [(&str, &str, &str); 4] = [
        ("{6d809377-6af0-444b-8957-a3773f02200e}", "ProgramW6432", ""),
        ("{7c5a40ef-a0fb-4bfc-874a-c0f2e0b9fa8e}", "ProgramFiles(x86)", ""),
        ("{1ac14e77-02e7-4e5d-b744-2eb1ae5198b7}", "SystemRoot", r"\system32"),
        ("{f38bf404-1d43-42f2-9305-67de0b28fc23}", "SystemRoot", ""),
    ];
    let t = t.to_lowercase();
    CODIGOS.iter().find_map(|(c, var, mas)| Some(format!("{}{mas}{}", std::env::var(var).ok()?.to_lowercase(), t.strip_prefix(c)?))).unwrap_or(t)
}

/// Los archivos que se han abierto: Windows deja un acceso directo de cada uno en Recientes y lo pone al día.
pub struct Recientes(HashMap<(String, u32), i64>);

impl Recientes {
    pub fn leer(usuario: &Path) -> Recientes {
        let d: PathBuf = usuario.join(r"AppData\Roaming\Microsoft\Windows\Recent");
        let mut v = HashMap::new();
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let (Some(n), Ok(m)) = (n.strip_suffix(".lnk"), e.metadata()) else { continue };
            // Un acceso directo ocupa poco: lo demás no lo es.
            if m.len() > 1_000_000 {
                continue;
            }
            let Some(tamano) = fs::read(e.path()).ok().and_then(|b| tamano_de(&b)) else { continue };
            let t = crate::meta::Meta::mtime(&m);
            v.entry((n.to_string(), tamano)).and_modify(|x: &mut i64| *x = (*x).max(t)).or_insert(t);
        }
        Recientes(v)
    }

    /// Tienen que coincidir el nombre y el tamaño, para no confundirlo con otro que se llame igual.
    pub fn de(&self, ruta: &Path, tamano: u64) -> Option<i64> {
        self.0.get(&(ruta.file_name()?.to_string_lossy().to_lowercase(), tamano as u32)).copied()
    }
}

/// El tamaño del archivo al que lleva un acceso directo, que va en el byte 52 de su cabecera.
fn tamano_de(b: &[u8]) -> Option<u32> {
    if b.get(..4)? != [0x4c, 0, 0, 0] {
        return None;
    }
    Some(u32::from_le_bytes(b.get(52..56)?.try_into().ok()?))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn entiende_los_apuntes() {
        assert_eq!(rot13("Puebzr"), "Chrome");
        let mut d = vec![0u8; 72];
        assert_eq!(fecha_de(&d), None);
        d[60..68].copy_from_slice(&(116_444_736_000_000_000u64 + 50 * 10_000_000).to_le_bytes());
        assert_eq!((fecha_de(&d), fecha_de(&d[..20])), (Some(50), None));
        let u = Usos(vec![(r"c:\a\uno\uno.exe".into(), 5), (r"{x}\mi programa.lnk".into(), 7), ("tienda.app_abc!app".into(), 9), (r"c:\a\unodos\x.exe".into(), 99)]);
        assert_eq!(u.de("Otro", Some(Path::new(r"C:\A\Uno")), None), Some(5));
        assert_eq!(u.de("Mi Programa", None, None), Some(7));
        assert_eq!(u.de("X", None, Some("Tienda.App_abc")), Some(9));
        assert_eq!(u.de("Nada", None, None), None);
    }

    #[test]
    fn reconoce_un_archivo_reciente() {
        let casa = std::env::temp_dir().join(format!("cleanbox-reciente-{}", std::process::id()));
        let d = casa.join(r"AppData\Roaming\Microsoft\Windows\Recent");
        fs::create_dir_all(&d).unwrap();
        let mut b = vec![0u8; 76];
        b[0] = 0x4c;
        b[52..56].copy_from_slice(&1234u32.to_le_bytes());
        fs::write(d.join("Peli.mp4.lnk"), b).unwrap();
        let r = Recientes::leer(&casa);
        assert!(r.de(Path::new(r"D:\peli.mp4"), 1234).is_some());
        assert!(r.de(Path::new(r"D:\peli.mp4"), 99).is_none() && r.de(Path::new(r"D:\otra.mp4"), 1234).is_none());
        fs::remove_dir_all(&casa).unwrap();
    }
}
