//! Qué programas están abiertos y cuánta memoria usan. Cerrar es siempre pedirlo, nunca forzarlo.
use std::os::raw::c_void;
use std::path::{Path, PathBuf};

pub fn abiertos() -> Vec<PathBuf> {
    con_pid().into_iter().map(|(_, r)| r).collect()
}

fn con_pid() -> Vec<(i32, PathBuf)> {
    // SAFETY: con puntero nulo solo devuelve cuántos hay.
    let n = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) }.max(0) as usize + 64;
    let mut ids = vec![0i32; n];
    // SAFETY: se pasa el tamaño real en bytes de `ids`.
    let n = unsafe { libc::proc_listallpids(ids.as_mut_ptr().cast::<c_void>(), (n * 4) as i32) }.max(0) as usize;
    ids.iter().take(n).filter_map(|&p| Some((p, ruta_de(p)?))).collect()
}

fn ruta_de(pid: i32) -> Option<PathBuf> {
    let mut b = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: `b` tiene el tamaño que se indica.
    let l = unsafe { libc::proc_pidpath(pid, b.as_mut_ptr().cast::<c_void>(), b.len() as u32) };
    (l > 0).then(|| PathBuf::from(String::from_utf8_lossy(&b[..l as usize]).into_owned()))
}

/// La primera app de `apps` que está abierta, incluidas sus variantes ("IntelliJ IDEA CE").
pub fn abierta(apps: &[String], procesos: &[PathBuf]) -> Option<String> {
    apps.iter().find(|a| procesos.iter().any(|p| es_de(a, p)) || por_id(a, procesos)).cloned()
}

/// Para carpetas que se llaman como el identificador de la app, como `com.spotify.client`.
fn por_id(id: &str, procesos: &[PathBuf]) -> bool {
    #[cfg(target_os = "macos")]
    if id.contains('.') {
        let mut apps: Vec<&Path> =
            procesos.iter().filter_map(|p| p.ancestors().filter(|a| a.extension().is_some_and(|e| e == "app")).last()).collect();
        apps.sort();
        apps.dedup();
        return apps.iter().filter_map(|a| crate::sistema::id_de_app(a)).any(|i| i.eq_ignore_ascii_case(id));
    }
    let _ = (id, procesos);
    false
}

fn es_de(app: &str, p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(app))
        || p.iter().any(|t| t.to_str().is_some_and(|t| t.ends_with(".app") && t.starts_with(app)))
}

/// Un programa abierto, con la memoria de todos sus procesos.
#[derive(Debug, Clone)]
pub struct Programa {
    pub nombre: String,
    /// La app, o el archivo del programa si no tiene ventana.
    pub ruta: PathBuf,
    pub es_app: bool,
    pub memoria: u64,
    pids: Vec<i32>,
}

/// Desde cuánta memoria se enseña un programa sin ventana.
const SIN_VENTANA_MIN: u64 = 50_000_000;
/// De macOS: cerrarlo no sirve o estropea la sesión.
const DEL_SISTEMA: &[&str] = &["/System/Library", "/System/Volumes", "/System/Cryptexes", "/System/iOSSupport", "/usr", "/bin", "/sbin", "/Library/Apple"];

fn del_sistema(p: &Path) -> bool {
    DEL_SISTEMA.iter().any(|s| p.starts_with(s))
}

/// El programa por el que macOS ha abierto este proceso. La función no es pública: si falta, no se agrupa.
#[cfg(target_os = "macos")]
fn responsable(pid: i32) -> Option<PathBuf> {
    static F: std::sync::OnceLock<Option<unsafe extern "C" fn(i32) -> i32>> = std::sync::OnceLock::new();
    let f = (*F.get_or_init(|| {
        // SAFETY: el nombre termina en cero y se comprueba que la función existe.
        unsafe {
            let p = libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid".as_ptr());
            (!p.is_null()).then(|| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32) -> i32>(p))
        }
    }))?;
    // SAFETY: solo recibe un número de proceso.
    let r = unsafe { f(pid) };
    if r > 0 && r != pid { ruta_de(r) } else { None }
}

#[cfg(not(target_os = "macos"))]
fn responsable(_: i32) -> Option<PathBuf> {
    None
}

/// Widgets y extensiones: macOS los abre por su cuenta aunque la app esté cerrada.
fn es_widget(p: &Path) -> bool {
    p.iter().any(|t| Path::new(t).extension().is_some_and(|e| e == "appex"))
}

/// Si está abierta de verdad, sin contar sus widgets.
pub fn app_abierta(app: &Path) -> bool {
    abiertos().iter().any(|p| p.starts_with(app) && !es_widget(p))
}

/// Los programas del usuario que están abiertos, de más a menos memoria.
/// Solo los de dentro de `raiz`: con un usuario falso no se ven los de verdad.
pub fn programas(raiz: &Path) -> Vec<Programa> {
    let mut v: Vec<Programa> = Vec::new();
    for (pid, ruta) in con_pid() {
        // Lo que macOS abre para una app, como su navegador interno, cuenta como de esa app.
        let ruta = if del_sistema(&ruta) { responsable(pid).filter(|r| !del_sistema(r)).unwrap_or(ruta) } else { ruta };
        if !ruta.starts_with(raiz) || del_sistema(&ruta) {
            continue;
        }
        if es_widget(&ruta) {
            continue;
        }
        let Some(memoria) = memoria(pid) else { continue };
        let app = ruta.ancestors().filter(|a| a.extension().is_some_and(|e| e == "app")).last();
        let (es_app, clave) = (app.is_some(), app.unwrap_or(&ruta).to_path_buf());
        match v.iter_mut().find(|p| p.ruta == clave) {
            Some(p) => {
                p.memoria += memoria;
                p.pids.push(pid);
            }
            None => v.push(Programa {
                nombre: crate::apps::nombre(&clave),
                ruta: clave,
                es_app,
                memoria,
                pids: vec![pid],
            }),
        }
    }
    v.retain(|p| p.es_app || p.memoria >= SIN_VENTANA_MIN);
    v.sort_by(|a, b| b.memoria.cmp(&a.memoria));
    v
}

/// Pide al programa que se cierre, como desde su menú, y espera un poco. Nunca lo fuerza.
/// Devuelve si se ha cerrado del todo.
pub fn cerrar(p: &Programa) -> bool {
    let vivos = || -> Vec<i32> { p.pids.iter().copied().filter(|&i| ruta_de(i).is_some_and(|r| r.starts_with(&p.ruta))).collect() };
    let mut pedido = false;
    #[cfg(target_os = "macos")]
    if p.es_app {
        pedido = vivos().into_iter().filter(|&i| crate::sistema::pedir_cierre(i, &p.ruta)).count() > 0;
    }
    if !pedido {
        for i in vivos() {
            // SAFETY: SIGTERM pide el cierre; se acaba de comprobar que ese número sigue siendo suyo.
            unsafe { libc::kill(i, libc::SIGTERM) };
        }
    }
    for _ in 0..50 {
        if vivos().is_empty() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

/// Dice a macOS que deje de mantener abierto lo que indica esta ficha del usuario.
pub fn no_abrir_solo(ficha: &Path) {
    // SAFETY: consulta sin parámetros.
    let sesion = format!("gui/{}", unsafe { libc::geteuid() });
    let _ = std::process::Command::new("/bin/launchctl").args(["bootout", &sesion]).arg(ficha).output();
}

/// Para un virus: cierra a la fuerza todo lo que se ejecute desde `ruta`. Devuelve si ya no queda nada.
pub fn detener(ruta: &Path) -> bool {
    let vivos = || -> Vec<i32> { con_pid().into_iter().filter(|(p, r)| *p != std::process::id() as i32 && r.starts_with(ruta)).map(|(p, _)| p).collect() };
    for aviso in [libc::SIGTERM, libc::SIGKILL] {
        for i in vivos() {
            // SAFETY: se acaba de comprobar que ese proceso sale de `ruta`.
            unsafe { libc::kill(i, aviso) };
        }
        for _ in 0..20 {
            if vivos().is_empty() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    false
}

/// Un programa que trabaja dentro de `dir`, como un servidor de pruebas. Las terminales no cuentan.
pub fn trabajando_en(dir: &Path) -> Option<String> {
    const TERMINALES: &[&str] = &["zsh", "bash", "sh", "fish", "login", "tmux"];
    con_pid().into_iter().filter(|(p, _)| *p != std::process::id() as i32).find_map(|(pid, r)| {
        let nombre = r.file_name()?.to_string_lossy().into_owned();
        (!TERMINALES.contains(&nombre.as_str()) && (r.starts_with(dir) || trabaja_en(pid)?.starts_with(dir))).then_some(nombre)
    })
}

#[cfg(target_os = "macos")]
fn trabaja_en(pid: i32) -> Option<PathBuf> {
    let mut v = std::mem::MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
    let n = std::mem::size_of::<libc::proc_vnodepathinfo>() as i32;
    // SAFETY: se pasa el tamaño real de `v`, y solo se lee si se ha rellenado entero.
    let v = unsafe {
        if libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, v.as_mut_ptr().cast(), n) != n {
            return None;
        }
        v.assume_init()
    };
    // SAFETY: es un texto acabado en cero dentro de una zona que estaba a cero.
    let c = unsafe { std::ffi::CStr::from_ptr(v.pvi_cdir.vip_path.as_ptr().cast()) };
    Some(PathBuf::from(c.to_string_lossy().into_owned()))
}

#[cfg(not(target_os = "macos"))]
fn trabaja_en(_: i32) -> Option<PathBuf> {
    None
}

/// La memoria del equipo entero, con las mismas cuentas que Monitor de Actividad.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Memoria {
    pub total: u64,
    pub usada: u64,
    /// Archivos abiertos hace poco. macOS la suelta en cuanto hace falta.
    pub archivos: u64,
    /// 1: normal, 2: justa, 4: crítica. 0 si no se sabe.
    pub presion: u32,
    /// Segundos desde que se encendió.
    pub encendido: u64,
}

#[cfg(target_os = "macos")]
fn sistema<T: Copy>(nombre: &std::ffi::CStr) -> Option<T> {
    let mut v = std::mem::MaybeUninit::<T>::zeroed();
    let mut n = std::mem::size_of::<T>();
    // SAFETY: se pasa el tamaño real de `v`, y solo se lee si se ha rellenado entero.
    unsafe {
        let ok = libc::sysctlbyname(nombre.as_ptr(), v.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) == 0;
        (ok && n == std::mem::size_of::<T>()).then(|| v.assume_init())
    }
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
pub fn memoria_equipo() -> Option<Memoria> {
    let mut v = std::mem::MaybeUninit::<libc::vm_statistics64>::zeroed();
    let mut n = (std::mem::size_of::<libc::vm_statistics64>() / 4) as libc::mach_msg_type_number_t;
    // SAFETY: `n` es el tamaño de `v` en enteros de 32 bits, como pide la función.
    let v = unsafe {
        if libc::host_statistics64(libc::mach_host_self(), libc::HOST_VM_INFO64, v.as_mut_ptr().cast(), &mut n) != 0 {
            return None;
        }
        v.assume_init()
    };
    // SAFETY: consulta sin punteros.
    let pagina = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
    let (propias, soltables) = (v.internal_page_count as u64, v.purgeable_count as u64);
    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Some(Memoria {
        total: memoria_total(),
        usada: (propias.saturating_sub(soltables) + v.wire_count as u64 + v.compressor_page_count as u64) * pagina,
        archivos: (v.external_page_count as u64 + soltables) * pagina,
        presion: sistema::<u32>(c"kern.memorystatus_vm_pressure_level").unwrap_or(0),
        encendido: sistema::<libc::timeval>(c"kern.boottime").map_or(0, |t| ahora.saturating_sub(t.tv_sec.max(0) as u64)),
    })
}

#[cfg(not(target_os = "macos"))]
pub fn memoria_equipo() -> Option<Memoria> {
    None
}

/// Memoria total del equipo.
pub fn memoria_total() -> u64 {
    // SAFETY: consultas sin punteros.
    let (p, t) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
    p.max(0) as u64 * t.max(0) as u64
}

/// La misma cifra que enseña Monitor de Actividad. `None` si es de otro usuario.
fn memoria(pid: i32) -> Option<u64> {
    let mut r = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: `r` tiene el tipo que corresponde a RUSAGE_INFO_V4.
    let ok = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, r.as_mut_ptr().cast()) } == 0;
    // SAFETY: se rellena si devuelve 0, y ya estaba a cero.
    ok.then(|| unsafe { r.assume_init() }.ri_phys_footprint)
}
