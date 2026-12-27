//! Qué programas están abiertos y cuánta memoria usan. Cerrar es siempre pedirlo, nunca forzarlo.
use crate::sistema::{self, dentro_de, es_raiz, misma, sid_de, Asa};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetPerformanceInfo, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::SystemInformation::{GetSystemWindowsDirectoryW, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    GWL_EXSTYLE, GW_OWNER, WM_CLOSE, WS_EX_TOOLWINDOW,
};

/// Los de un administrador o de otro usuario no dejan ver su ruta: de esos va solo el nombre del archivo,
/// que basta para saber que un programa está abierto.
pub fn abiertos() -> Vec<PathBuf> {
    lista().into_iter().map(|p| abrir(p.pid).and_then(|a| ruta_de(&a)).unwrap_or(p.archivo)).collect()
}

struct Proceso {
    pid: u32,
    padre: u32,
    archivo: PathBuf,
}

fn lista() -> Vec<Proceso> {
    let mut v = Vec::new();
    // SAFETY: pide una foto de los procesos; se comprueba antes de usarla.
    let foto = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if foto == INVALID_HANDLE_VALUE {
        return v;
    }
    let foto = Asa(foto);
    let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: la foto sigue abierta y `e` lleva su tamaño, como pide la función.
    let mut hay = unsafe { Process32FirstW(foto.0, &mut e) } != 0;
    while hay {
        let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
        v.push(Proceso { pid: e.th32ProcessID, padre: e.th32ParentProcessID, archivo: OsString::from_wide(&e.szExeFile[..n]).into() });
        // SAFETY: igual que arriba.
        hay = unsafe { Process32NextW(foto.0, &mut e) } != 0;
    }
    v
}

/// Permiso para consultar un proceso, si Windows lo da y no ha terminado.
fn abrir(pid: u32) -> Option<Asa> {
    const SIGUE: u32 = 259;
    // SAFETY: solo pide consultar; si no puede, devuelve nulo.
    let a = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    let a = (!a.is_null()).then_some(Asa(a))?;
    let mut fin = 0;
    // SAFETY: el permiso es válido y `fin` sigue vivo.
    (unsafe { GetExitCodeProcess(a.0, &mut fin) } != 0 && fin == SIGUE).then_some(a)
}

fn ruta_de(a: &Asa) -> Option<PathBuf> {
    let mut b = vec![0u16; 32_768];
    let mut n = b.len() as u32;
    // SAFETY: `n` es el tamaño de `b`; al volver, cuántas letras se han escrito.
    let ok = unsafe { QueryFullProcessImageNameW(a.0, PROCESS_NAME_WIN32, b.as_mut_ptr(), &mut n) } != 0;
    ok.then(|| OsString::from_wide(&b[..n as usize]).into())
}

fn del_sistema(p: &Path) -> bool {
    static WINDOWS: OnceLock<PathBuf> = OnceLock::new();
    let w = WINDOWS.get_or_init(|| {
        let mut b = [0u16; 260];
        // SAFETY: se pasa el tamaño real de `b`.
        let n = unsafe { GetSystemWindowsDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
        if n == 0 || n >= b.len() { r"C:\Windows".into() } else { OsString::from_wide(&b[..n]).into() }
    });
    dentro_de(p, w)
}

// ---------- Si un programa está abierto

/// El primer programa de `apps` que está abierto. Vale el nombre del archivo ("chrome.exe", "chrome")
/// o el que enseña Windows ("Google Chrome").
pub fn abierta(apps: &[String], procesos: &[PathBuf]) -> Option<String> {
    apps.iter().find(|a| procesos.iter().any(|p| se_llama(a, p, &descripcion))).cloned()
}

fn se_llama(app: &str, p: &Path, descripcion: &dyn Fn(&Path) -> Option<String>) -> bool {
    let sin_exe = |t: &str| {
        let t = t.trim().to_lowercase();
        t.strip_suffix(".exe").map(String::from).unwrap_or(t)
    };
    let a = sin_exe(app);
    if a.is_empty() {
        return false;
    }
    p.file_name().is_some_and(|n| sin_exe(&n.to_string_lossy()) == a)
        || !app.to_lowercase().ends_with(".exe") && descripcion(p).is_some_and(|d| d.to_lowercase() == a)
}

/// Se recuerda: se pregunta por los mismos programas en cada caché.
fn descripcion(p: &Path) -> Option<String> {
    static VISTAS: Mutex<Option<HashMap<PathBuf, Option<String>>>> = Mutex::new(None);
    if !p.is_absolute() || del_sistema(p) {
        return None;
    }
    let mut v = VISTAS.lock().unwrap_or_else(|e| e.into_inner());
    v.get_or_insert_default().entry(p.to_path_buf()).or_insert_with(|| sistema::descripcion(p)).clone()
}

/// Si se está ejecutando `app`, o algo de dentro si es una carpeta.
pub fn app_abierta(app: &Path) -> bool {
    let real = real(app);
    abiertos().iter().any(|p| dentro_de(p, app) || dentro_de(p, &real))
}

/// Sin enlaces ni nombres cortos.
fn real(p: &Path) -> PathBuf {
    crate::meta::canonica(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Un programa que se ejecuta desde dentro de `dir`.
///
/// Windows no deja saber en qué carpeta trabaja otro programa: un servidor de pruebas abierto con un
/// Node instalado fuera no se detecta.
pub fn trabajando_en(dir: &Path) -> Option<String> {
    let real = real(dir);
    lista().into_iter().filter(|p| p.pid != std::process::id()).find_map(|p| {
        let r = ruta_de(&abrir(p.pid)?)?;
        (dentro_de(&r, dir) || dentro_de(&r, &real)).then(|| p.archivo.to_string_lossy().into_owned())
    })
}

// ---------- Programas

/// Un programa abierto, con la memoria de todos sus procesos.
#[derive(Debug, Clone)]
pub struct Programa {
    pub nombre: String,
    /// El archivo del programa principal.
    pub ruta: PathBuf,
    /// Tiene una ventana a la vista o minimizada.
    pub es_app: bool,
    pub memoria: u64,
    /// Con su ruta, porque Windows reutiliza los números.
    pids: Vec<(u32, PathBuf)>,
}

/// Desde cuánta memoria se enseña un programa sin ventana.
const SIN_VENTANA_MIN: u64 = 50_000_000;
/// El navegador interno que Windows presta a otros programas: cuenta como de quien lo abre.
const NAVEGADOR_INTERNO: &str = "msedgewebview2.exe";

fn navegador_interno(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NAVEGADOR_INTERNO))
}

/// El proceso por el que está abierto `pid`: se sube mientras el que lo abrió sea del mismo programa,
/// es decir, mientras el hijo esté en la carpeta del padre.
fn principal(mut pid: u32, todos: &HashMap<u32, (u32, PathBuf)>) -> u32 {
    // Con tope: los números se reutilizan y podrían formar un círculo.
    for _ in 0..32 {
        let Some((padre, ruta)) = todos.get(&pid) else { break };
        let Some((_, del_padre)) = todos.get(padre).filter(|_| *padre != pid) else { break };
        if !navegador_interno(ruta) && !del_padre.parent().is_some_and(|d| dentro_de(ruta, d)) {
            break;
        }
        pid = *padre;
    }
    pid
}

/// Los procesos de cada programa, con la ruta del principal.
fn agrupar(todos: &HashMap<u32, (u32, PathBuf)>) -> Vec<(PathBuf, Vec<u32>)> {
    let mut v: Vec<(PathBuf, Vec<u32>)> = Vec::new();
    for &pid in todos.keys() {
        let Some((_, clave)) = todos.get(&principal(pid, todos)) else { continue };
        // Lo ha abierto Windows para él mismo.
        if navegador_interno(clave) {
            continue;
        }
        match v.iter_mut().find(|(r, _)| misma(r, clave)) {
            Some((_, p)) => p.push(pid),
            None => v.push((clave.clone(), vec![pid])),
        }
    }
    v
}

/// Los programas del usuario que están abiertos, de más a menos memoria. No salen los de Windows,
/// los de otros usuarios ni los abiertos como administrador, que no se dejan consultar ni cerrar.
/// Solo los de dentro de `raiz`: con un usuario falso no se ven los de verdad. Un disco entero vale por todo.
pub fn programas(raiz: &Path) -> Vec<Programa> {
    let todo = es_raiz(raiz);
    let raiz = real(raiz);
    // SAFETY: devuelve un permiso fijo sobre uno mismo, que no hay que cerrar.
    let Some(yo) = sid_de(unsafe { GetCurrentProcess() }) else { return vec![] };
    let mut memorias = HashMap::new();
    let mut mios = HashMap::new();
    for p in lista() {
        let Some(a) = abrir(p.pid) else { continue };
        let Some(ruta) = ruta_de(&a) else { continue };
        if del_sistema(&ruta) || !(todo || dentro_de(&real(&ruta), &raiz)) || sid_de(a.0).as_ref() != Some(&yo) {
            continue;
        }
        let Some(m) = memoria(&a) else { continue };
        memorias.insert(p.pid, m);
        mios.insert(p.pid, (p.padre, ruta));
    }
    let ventanas = ventanas();
    let mut v: Vec<Programa> = agrupar(&mios)
        .into_iter()
        .map(|(ruta, pids)| Programa {
            es_app: ventanas.iter().any(|(p, _)| pids.contains(p)),
            memoria: pids.iter().filter_map(|p| memorias.get(p)).sum(),
            pids: pids.into_iter().filter_map(|p| Some((p, mios.get(&p)?.1.clone()))).collect(),
            nombre: String::new(),
            ruta,
        })
        .filter(|p| p.es_app || p.memoria >= SIN_VENTANA_MIN)
        .collect();
    for p in &mut v {
        p.nombre = sistema::nombre_visible(&p.ruta);
    }
    v.sort_by_key(|p| std::cmp::Reverse(p.memoria));
    v
}

unsafe extern "system" fn apuntar(h: HWND, lista: LPARAM) -> i32 {
    // SAFETY: `lista` es el Vec que pasa `ventanas`, vivo mientras dura la llamada.
    unsafe { (*(lista as *mut Vec<HWND>)).push(h) };
    1
}

fn dueno(h: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: si la ventana ya no existe, `pid` se queda en 0.
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid
}

/// Las ventanas principales, también las minimizadas, y de qué proceso es cada una.
/// Las que no se ven no cuentan: cerrar una auxiliar puede dejar el programa a medias.
fn ventanas() -> Vec<(u32, HWND)> {
    let mut todas: Vec<HWND> = Vec::new();
    // SAFETY: `apuntar` solo usa `todas`, que sigue viva hasta que vuelve.
    unsafe { EnumWindows(Some(apuntar), &mut todas as *mut Vec<HWND> as LPARAM) };
    let mut v = Vec::new();
    for h in todas {
        // SAFETY: consultas que fallan sin más si la ventana ya no existe.
        let principal = unsafe {
            IsWindowVisible(h) != 0 && GetWindow(h, GW_OWNER).is_null() && GetWindowTextLengthW(h) > 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
        };
        if !principal {
            continue;
        }
        let pid = dueno(h);
        v.push((pid, h));
        // Las apps de Microsoft Store van dentro de un marco que es de Windows.
        let mut b = [0u16; 64];
        // SAFETY: se pasa el tamaño real de `b`.
        let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), b.len() as i32) }.max(0) as usize;
        if String::from_utf16_lossy(&b[..n]) == "ApplicationFrameWindow" {
            let mut hijas: Vec<HWND> = Vec::new();
            // SAFETY: igual que con EnumWindows.
            unsafe { EnumChildWindows(h, Some(apuntar), &mut hijas as *mut Vec<HWND> as LPARAM) };
            v.extend(hijas.into_iter().map(dueno).filter(|&p| p != pid && p != 0).map(|p| (p, h)));
        }
    }
    v
}

/// Pide al programa que se cierre, como con la X de sus ventanas, y espera un poco. Nunca lo fuerza.
/// Devuelve si se ha cerrado del todo. Si no tiene ventana no hay a quién pedírselo.
pub fn cerrar(p: &Programa) -> bool {
    let vivos = || -> Vec<u32> { p.pids.iter().filter(|(i, r)| abrir(*i).and_then(|a| ruta_de(&a)).is_some_and(|x| misma(&x, r))).map(|(i, _)| *i).collect() };
    let suyos = vivos();
    let mut suyas: Vec<HWND> = ventanas().into_iter().filter(|(i, _)| suyos.contains(i)).map(|(_, h)| h).collect();
    suyas.sort();
    suyas.dedup();
    // SAFETY: deja un aviso en la cola de la ventana; si ya no existe, falla sin más.
    let pedidas = suyas.into_iter().filter(|&h| unsafe { PostMessageW(h, WM_CLOSE, 0, 0) } != 0).count();
    if pedidas == 0 {
        return vivos().is_empty();
    }
    for _ in 0..50 {
        if vivos().is_empty() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

// ---------- Memoria

/// La memoria del equipo entero, con las mismas cuentas que el Administrador de tareas.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Memoria {
    pub total: u64,
    pub usada: u64,
    /// Archivos abiertos hace poco. Windows la suelta en cuanto hace falta.
    pub archivos: u64,
    /// 1: normal, 2: justa, 4: crítica. 0 si no se sabe.
    pub presion: u32,
    /// Segundos desde que se encendió.
    pub encendido: u64,
}

fn estado() -> Option<MEMORYSTATUSEX> {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: la estructura lleva su tamaño, como pide la función.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m)
}

pub fn memoria_equipo() -> Option<Memoria> {
    let m = estado()?;
    let mut r = PERFORMANCE_INFORMATION::default();
    // SAFETY: se pasa el tamaño real de `r`.
    let ok = unsafe { K32GetPerformanceInfo(&mut r, std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32) } != 0;
    Some(Memoria {
        total: m.ullTotalPhys,
        usada: m.ullTotalPhys.saturating_sub(m.ullAvailPhys),
        // Incluye algo que ya cuenta como usado: nunca más de lo que queda.
        archivos: if ok { (r.SystemCache as u64 * r.PageSize as u64).min(m.ullAvailPhys) } else { 0 },
        presion: presion(m.dwMemoryLoad),
        // SAFETY: consulta sin parámetros.
        encendido: unsafe { GetTickCount64() } / 1000,
    })
}

/// Windows no da una presión como la del Mac: se saca del porcentaje de memoria en uso.
fn presion(uso: u32) -> u32 {
    match uso {
        0..=84 => 1,
        85..=94 => 2,
        _ => 4,
    }
}

/// Memoria total del equipo.
pub fn memoria_total() -> u64 {
    estado().map_or(0, |m| m.ullTotalPhys)
}

/// La memoria que es solo suya y está en uso, que es la que enseña el Administrador de tareas.
/// Los Windows antiguos no la dan: entonces, lo reservado por él sin pasar de lo que tiene cargado.
fn memoria(a: &Asa) -> Option<u64> {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    let n = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    // SAFETY: se pasa el tamaño real de `m`; Windows sabe por él qué versión es.
    if unsafe { K32GetProcessMemoryInfo(a.0, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(), n) } != 0 && m.PrivateWorkingSetSize > 0 {
        return Some(m.PrivateWorkingSetSize as u64);
    }
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let n = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: igual que arriba.
    let ok = unsafe { K32GetProcessMemoryInfo(a.0, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), n) } != 0;
    ok.then(|| m.PrivateUsage.min(m.WorkingSetSize) as u64)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_un_programa_por_su_nombre() {
        let chrome = Path::new(r"C:\Program Files\Google\Chrome\Application\chrome.exe");
        let d = |p: &Path| p.is_absolute().then(|| "Google Chrome".to_string());
        for n in ["chrome.exe", "Chrome", "CHROME.EXE", "google chrome"] {
            assert!(se_llama(n, chrome, &d), "{n}");
        }
        for n in ["chrom", "Google", "", ".exe", "Google Chrome Beta"] {
            assert!(!se_llama(n, chrome, &d), "{n}");
        }
        // Abierto como administrador: solo se sabe el nombre del archivo.
        assert!(se_llama("chrome", Path::new("chrome.exe"), &d));
    }

    #[test]
    fn agrupa_por_programa() {
        let p = |padre, r: &str| (padre, PathBuf::from(r));
        let web = r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1\msedgewebview2.exe";
        let todos = HashMap::from([
            (10, p(1, r"C:\Chrome\chrome.exe")),
            (11, p(10, r"C:\Chrome\chrome.exe")),
            // Lo ha abierto uno que ya no está.
            (12, p(99, r"c:\chrome\CHROME.EXE")),
            (20, p(1, r"C:\Steam\steam.exe")),
            (21, p(20, r"C:\Steam\bin\web.exe")),
            (22, p(20, r"D:\Juegos\juego.exe")),
            (23, p(20, web)),
            (24, p(23, web)),
            // De Windows, y dos en círculo.
            (30, p(4, web)),
            (40, p(41, r"C:\Otro\a.exe")),
            (41, p(40, r"C:\Otro\a.exe")),
        ]);
        let mut v = agrupar(&todos);
        v.iter_mut().for_each(|(_, p)| p.sort());
        v.sort_by_key(|(_, p)| p[0]);
        let pids: Vec<Vec<u32>> = v.into_iter().map(|(_, p)| p).collect();
        assert_eq!(pids, [vec![10, 11, 12], vec![20, 21, 23, 24], vec![22], vec![40, 41]]);
    }

    #[test]
    fn se_ve_a_si_mismo() {
        let yo = std::env::current_exe().unwrap();
        assert!(app_abierta(&yo) && !app_abierta(&yo.with_file_name("no-existe.exe")));
        let m = memoria_equipo().unwrap();
        assert!(m.total > 0 && m.usada <= m.total && m.archivos <= m.total && m.total == memoria_total());
        assert_eq!([50, 90, 99].map(presion), [1, 2, 4]);
    }
}
