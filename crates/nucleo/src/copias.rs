//! Copias locales de Time Machine, con la herramienta del propio macOS.
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use std::path::Path;
use std::process::Command;

pub const TMUTIL: &str = "/usr/bin/tmutil";
pub const MOUNT: &str = "/sbin/mount";
pub const DISKUTIL: &str = "/usr/sbin/diskutil";
const DATOS: &str = "/System/Volumes/Data";

/// `2026-12-26-012023`. Se comprueba siempre: acaba en una orden del sistema.
pub fn es_fecha(t: &str) -> bool {
    t.len() == 17 && t.bytes().enumerate().all(|(i, b)| if [4, 7, 10].contains(&i) { b == b'-' } else { b.is_ascii_digit() })
}

/// De la más antigua a la más reciente.
pub fn listar(tmutil: &Path) -> Result<Vec<String>, String> {
    let s = Command::new(tmutil).args(["listlocalsnapshotdates", "/"]).output().map_err(|e| e.to_string())?;
    if !s.status.success() {
        return Err(format!("macOS no ha dado la lista: {}", String::from_utf8_lossy(&s.stderr).trim()));
    }
    let mut v: Vec<String> = String::from_utf8_lossy(&s.stdout).lines().map(str::trim).filter(|t| es_fecha(t)).map(String::from).collect();
    v.sort();
    Ok(v)
}

/// Copias que macOS tiene montadas, según `mount`: mientras lo estén, no deja borrarlas.
pub fn en_uso(mount: &Path) -> Vec<String> {
    let Ok(s) = Command::new(mount).output() else { return Vec::new() };
    String::from_utf8_lossy(&s.stdout)
        .lines()
        .filter_map(|l| l.strip_prefix("com.apple.TimeMachine.")?.split_once(".local@"))
        .map(|(f, _)| f.to_string())
        .filter(|f| es_fecha(f))
        .collect()
}

/// Borra una copia y comprueba que ya no está, sin fiarse de lo que diga la orden.
pub fn borrar(tmutil: &Path, mount: &Path, fecha: &str) -> Result<(), String> {
    if !es_fecha(fecha) {
        return Err("Esa fecha no es válida.".into());
    }
    if !listar(tmutil)?.iter().any(|f| f == fecha) {
        return Err("macOS ya la había quitado.".into());
    }
    let s = Command::new(tmutil).args(["deletelocalsnapshots", fecha]).output().map_err(|e| e.to_string())?;
    if listar(tmutil)?.iter().any(|f| f == fecha) {
        if en_uso(mount).iter().any(|f| f == fecha) {
            return Err("macOS la tiene en uso. Reinicia el Mac y vuelve a intentarlo.".into());
        }
        let dice = [&s.stderr[..], &s.stdout[..]].concat();
        return Err(format!("macOS no ha dejado borrarla: {}", String::from_utf8_lossy(&dice).trim()));
    }
    Ok(())
}

/// Todas las copias del disco con su número interno, de la más antigua a la más reciente.
/// Incluye las que no son de Time Machine, porque también retienen archivos.
pub fn numeros(diskutil: &Path) -> Vec<(String, u64)> {
    let Ok(s) = Command::new(diskutil).args(["apfs", "listSnapshots", DATOS]).output() else { return Vec::new() };
    let mut v = Vec::new();
    let mut nombre = String::new();
    for l in String::from_utf8_lossy(&s.stdout).lines() {
        let l = l.trim_start_matches(['|', ' ']);
        if let Some(n) = l.strip_prefix("Name:") {
            nombre = n.trim().trim_start_matches("com.apple.TimeMachine.").trim_end_matches(".local").to_string();
        } else if let Some(x) = l.strip_prefix("XID:").and_then(|x| x.trim().parse().ok()) {
            v.push((std::mem::take(&mut nombre), x));
        }
    }
    v.sort_by_key(|c| c.1);
    v
}

/// Lo que se liberaría borrando todas las copias entre dos números, incluidos.
/// Es la misma consulta de solo lectura que hace Utilidad de Discos.
pub fn ocupan(desde: u64, hasta: u64) -> Option<u64> {
    extern "C" {
        fn fsctl(ruta: *const c_char, orden: c_ulong, datos: *mut c_void, opciones: c_uint) -> c_int;
    }
    const TAMANO_DE_COPIAS: c_ulong = 0xC018_4A13;
    let mut d = [desde, hasta, 0u64];
    // SAFETY: la ruta acaba en cero y la orden lee y escribe exactamente estos 24 bytes.
    let r = unsafe { fsctl(c"/System/Volumes/Data".as_ptr(), TAMANO_DE_COPIAS, d.as_mut_ptr().cast(), 0) };
    (r == 0).then_some(d[2])
}

/// Lo que se liberaría borrando solo las `elegidas`. Las que van seguidas comparten archivos
/// que no se sueltan hasta borrar todas, así que se preguntan juntas.
pub fn liberan(todas: &[(String, u64)], elegidas: &[String], mide: &dyn Fn(u64, u64) -> Option<u64>) -> Option<u64> {
    if !elegidas.iter().all(|e| todas.iter().any(|t| &t.0 == e)) {
        return None;
    }
    todas.chunk_by(|a, b| elegidas.contains(&a.0) == elegidas.contains(&b.0)).filter(|g| elegidas.contains(&g[0].0)).map(|g| mide(g[0].1, g[g.len() - 1].1)).sum()
}

/// Lo que se sabe de Time Machine sin pedir permisos.
#[derive(Debug, Default, PartialEq)]
pub struct Estado {
    /// Última copia completa en otro disco, en segundos desde 1970.
    pub ultima: Option<i64>,
    /// Copias de este disco que macOS compara para hacer la próxima en otro disco.
    pub base: Vec<String>,
    /// Si macOS ha dejado leer lo anterior.
    pub leido: bool,
    /// Si hace copias solo. `None` si macOS no lo dice.
    pub automaticas: Option<bool>,
    /// Discos donde guarda copias completas, sin repetir.
    pub discos: Vec<String>,
}

pub fn estado(tmutil: &Path, defaults: &Path) -> Estado {
    let sale = |p: &Path, args: &[&str]| {
        let s = Command::new(p).args(args).output().ok()?;
        s.status.success().then(|| String::from_utf8_lossy(&s.stdout).into_owned())
    };
    let auto = sale(defaults, &["read", "/Library/Preferences/com.apple.TimeMachine", "AutoBackup"]);
    let mut discos: Vec<String> = Vec::new();
    for l in sale(tmutil, &["destinationinfo"]).unwrap_or_default().lines() {
        if let Some((k, v)) = l.split_once(':') {
            let v = v.trim().to_string();
            if k.trim() == "Name" && !discos.contains(&v) {
                discos.push(v);
            }
        }
    }
    let automaticas = auto.and_then(|a| match a.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    });
    let ficha = sale(defaults, &["export", "/Library/Preferences/com.apple.TimeMachine", "-"]).filter(|f| f.contains("<key>"));
    let f = ficha.as_deref().unwrap_or_default();
    let ultima = fechas_de(f, "SnapshotDates", "</array>").into_iter().max();
    let referencias = fechas_de(f, "ReferenceLocalSnapshotDate", "</date>");
    // El nombre va en hora local y puede bailar un segundo.
    let base = listar(tmutil).unwrap_or_default().into_iter().filter(|t| momento(t).is_some_and(|m| referencias.iter().any(|r| (r - m).abs() <= 2))).collect();
    Estado { automaticas, discos, ultima, base, leido: ficha.is_some() }
}

/// Las fechas que hay después de cada `clave`, hasta `fin`.
fn fechas_de(xml: &str, clave: &str, fin: &str) -> Vec<i64> {
    xml.split(&format!("<key>{clave}</key>"))
        .skip(1)
        .filter_map(|t| t.split_once(fin))
        .flat_map(|(t, _)| t.split("<date>").skip(1))
        .filter_map(|d| segundos(d.get(..19)?, false))
        .collect()
}

/// `2026-12-26-012023`, hora de este equipo, en segundos desde 1970.
fn momento(t: &str) -> Option<i64> {
    es_fecha(t).then(|| segundos(&format!("{}T{}:{}:{}", &t[..10], &t[11..13], &t[13..15], &t[15..]), true)).flatten()
}

/// `2026-12-26T01:20:23` en segundos desde 1970.
fn segundos(t: &str, local: bool) -> Option<i64> {
    let n: Vec<i32> = t.split(['-', 'T', ':']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [a, m, d, h, min, s] = n[..] else { return None };
    // SAFETY: `tm` es un conjunto de números y punteros opcionales: a cero es válido.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, tm.tm_isdst) = (a - 1900, m - 1, d, h, min, s, -1);
    // SAFETY: las dos solo leen y ajustan `tm`.
    Some(unsafe { if local { libc::mktime(&mut tm) } else { libc::timegm(&mut tm) } })
}

/// Crea una copia en este disco y devuelve su fecha.
pub fn crear(tmutil: &Path) -> Result<String, String> {
    let antes = listar(tmutil)?;
    let s = Command::new(tmutil).arg("localsnapshot").output().map_err(|e| e.to_string())?;
    let nueva = listar(tmutil)?.into_iter().rev().find(|f| !antes.contains(f));
    nueva.ok_or_else(|| format!("macOS no ha creado la copia: {}", String::from_utf8_lossy(&[&s.stderr[..], &s.stdout[..]].concat()).trim()))
}
