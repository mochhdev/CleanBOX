//! Programas instalados en Windows. Para quitarlos se abre su propio desinstalador: aquí no se borra nada.
use serde::Deserialize;
use std::ffi::OsString;
use std::io::Read;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_DATA};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_BINARY, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SHFILEINFOW, SHGFI_DISPLAYNAME};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const AVISOS: &str = include_str!("../../../../catalogo/apps_windows.toml");
const PROGRAMAS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
/// Con la que el instalador apunta CleanBOX en la lista de programas.
const MIA: &str = "CleanBOX";
const SIN_CONSOLA: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct App {
    /// De dónde sale y su nombre allí: `usuario\Discord` o `tienda\SpotifyAB.SpotifyMusic_…`.
    pub id: String,
    pub nombre: String,
    pub fabricante: Option<String>,
    pub version: Option<String>,
    /// No siempre se sabe. Sirve para medir y para saber si está abierta, nunca para borrar.
    pub carpeta: Option<PathBuf>,
    /// Lo que dice el programa que ocupa. Si falta, se puede medir la carpeta.
    pub bytes: Option<u64>,
    /// Segundos desde 1970.
    pub instalada: Option<i64>,
    /// La última vez que se abrió desde el escritorio o el menú Inicio, si Windows lo ha apuntado.
    pub ultimo_uso: Option<i64>,
    pub de_tienda: bool,
    /// Está instalada para todos los usuarios: Windows pedirá permiso de administrador.
    pub pide_admin: bool,
    pub avisos: Vec<String>,
    /// Para qué sirve, si está en el catálogo.
    pub para: Option<String>,
    pub orden: Desinstalador,
}

impl App {
    /// El nombre de una app de Microsoft Store sin su versión, que es el de su carpeta de datos.
    pub fn familia(&self) -> Option<String> {
        let Desinstalador::Tienda(n) = &self.orden else { return None };
        familia(n).map(|(a, b)| format!("{a}_{b}"))
    }
}

/// Cómo se quita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Desinstalador {
    /// El instalador de Windows, con el código del programa entre llaves.
    Msi(String),
    Programa { ruta: PathBuf, argumentos: String },
    /// Nombre completo del paquete.
    Tienda(String),
    /// Su orden no se entiende: hay que quitarlo desde Configuración.
    Desconocido,
}

/// Lo que se enseña al desplegar una app.
#[derive(Debug, Clone, Default)]
pub struct Detalle {
    pub tipo: Option<&'static str>,
    pub fabricante: Option<String>,
    pub version: Option<String>,
    pub ultimo_uso: Option<i64>,
}

#[derive(Deserialize)]
struct Aviso {
    nombre: String,
    aviso: String,
}
#[derive(Deserialize)]
struct AlCerrar {
    programas: Vec<String>,
    texto: String,
}
#[derive(Deserialize)]
struct Avisos {
    para: std::collections::BTreeMap<String, String>,
    app: Vec<Aviso>,
    cerrar: Vec<AlCerrar>,
}

fn avisos() -> Avisos {
    toml::from_str::<Avisos>(AVISOS).expect("los avisos incluidos en la app son válidos")
}

/// Con un usuario falso, para las pruebas, no se ve ni se toca nada de este equipo.
pub(crate) fn de_pruebas() -> bool {
    std::env::var_os("CLEANBOX_CASA").is_some()
}

/// Programas del equipo y de Microsoft Store, por orden alfabético.
pub fn listar() -> Vec<App> {
    if de_pruebas() {
        return vec![];
    }
    let avisos = avisos();
    let mut v: Vec<App> = Vec::new();
    for sitio in [Sitio::Usuario, Sitio::Equipo, Sitio::Equipo32] {
        let Ok(lista) = Clave::abrir(sitio, PROGRAMAS) else { continue };
        for clave in lista.subclaves() {
            let Ok(Some(e)) = leer(sitio, &clave) else { continue };
            if !e.se_ensena(&clave) {
                continue;
            }
            let a = app(sitio, &clave, e, &avisos);
            // Algunos se apuntan dos veces, en la lista del usuario y en la del equipo.
            if !v.iter().any(|b| b.nombre.eq_ignore_ascii_case(&a.nombre) && b.version == a.version) {
                v.push(a);
            }
        }
    }
    v.extend(de_tienda(&avisos));
    let usos = crate::uso::Usos::leer();
    for a in &mut v {
        a.ultimo_uso = usos.de(&a.nombre, a.carpeta.as_deref(), a.familia().as_deref());
    }
    v.sort_by_key(|a| a.nombre.to_lowercase());
    v
}

fn app(sitio: Sitio, clave: &str, e: Entrada, avisos: &Avisos) -> App {
    let orden = orden(&e.quitar, clave, e.msi, &|p| Path::new(p).is_file());
    App {
        id: format!(r"{}\{clave}", sitio.nombre()),
        fabricante: e.fabricante.as_deref().and_then(fabricante),
        version: e.version,
        carpeta: carpeta(e.lugar.as_deref(), &orden),
        bytes: e.kb.filter(|k| *k > 0).map(|k| u64::from(k) * 1024),
        instalada: e.fecha.as_deref().and_then(fecha),
        ultimo_uso: None,
        de_tienda: false,
        pide_admin: sitio != Sitio::Usuario,
        avisos: avisos.de(&e.nombre),
        para: avisos.para(&e.nombre),
        nombre: e.nombre,
        orden,
    }
}

impl Avisos {
    fn de(&self, nombre: &str) -> Vec<String> {
        self.app.iter().filter(|a| es(&a.nombre, nombre)).map(|a| a.aviso.clone()).collect()
    }

    /// Si encajan varios, vale el más concreto.
    fn para(&self, nombre: &str) -> Option<String> {
        self.para.iter().filter(|(k, _)| es(k, nombre)).max_by_key(|(k, _)| k.len()).map(|(_, v)| v.clone())
    }
}

/// El nombre entero, o su comienzo si `mio` acaba en `*`.
fn es(mio: &str, nombre: &str) -> bool {
    let (mio, nombre) = (mio.to_lowercase(), nombre.to_lowercase());
    match mio.strip_suffix('*') {
        Some(m) => nombre.starts_with(m),
        None => nombre == mio,
    }
}

pub fn detalle(a: &App) -> Detalle {
    Detalle { tipo: None, fabricante: a.fabricante.clone(), version: a.version.clone(), ultimo_uso: a.ultimo_uso }
}

/// Qué pasa al cerrar un programa. Si no se conoce, se dice.
pub fn al_cerrar(ruta: &Path, es_app: bool, avisos: &[(Vec<String>, String)]) -> String {
    let archivo = ruta.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let archivo = archivo.strip_suffix(".exe").unwrap_or(&archivo);
    // "python3.15" cuenta como "python" e "idea64" como "idea".
    let suyo = |p: &String| archivo.strip_prefix(p.as_str()).is_some_and(|r| r.chars().all(|c| c.is_ascii_digit() || c == '.'));
    avisos.iter().find(|(programas, _)| programas.iter().any(suyo)).map(|(_, t)| t.clone()).unwrap_or_else(|| {
        if es_app { "No la conozco. Si falta algo por guardar, debería preguntarte." } else { "No sé para qué sirve. Se para sin preguntar y otra app puede necesitarlo." }.into()
    })
}

pub fn avisos_al_cerrar() -> Vec<(Vec<String>, String)> {
    avisos().cerrar.into_iter().map(|c| (c.programas, c.texto)).collect()
}

/// Deja solo el nombre: "Copyright © 2026 Docker Inc. All rights reserved." pasa a "Docker Inc".
pub fn fabricante(texto: &str) -> Option<String> {
    let t = texto.lines().next()?;
    let fin = t.to_lowercase().find("all rights").filter(|&i| t.is_char_boundary(i)).unwrap_or(t.len());
    let sobra = |p: &&str| {
        let l = p.to_lowercase();
        !matches!(l.as_str(), "copyright" | "(c)" | "by" | "the") && p.chars().any(char::is_alphabetic)
    };
    let n = t[..fin].replace('©', " ").split_whitespace().filter(sobra).collect::<Vec<_>>().join(" ");
    let n = n.trim_matches(|c: char| c.is_whitespace() || ".,-–".contains(c)).to_string();
    (!n.is_empty()).then_some(n)
}

/// Un programa, como se describe él mismo ("Google Chrome"). Una carpeta, como la llama Windows ("Escritorio").
pub fn nombre(ruta: &Path) -> String {
    ruta.is_dir().then(|| visible(ruta)).flatten().unwrap_or_else(|| crate::sistema::nombre_visible(ruta))
}

fn visible(ruta: &Path) -> Option<String> {
    let r = ancho(ruta);
    let mut i = SHFILEINFOW::default();
    // SAFETY: `r` termina en cero y se pasa el tamaño real de `i`.
    let bien = unsafe { SHGetFileInfoW(r.as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_DISPLAYNAME) } != 0;
    // Se copia porque en 32 bits la estructura no está alineada.
    let n = i.szDisplayName;
    Some(texto_de(&n)).filter(|n| bien && !n.is_empty())
}

/// Si los permisos dejan cambiarlo sin ser administrador. Se pide abrirlo, sin escribir nada.
pub fn escribible(p: &Path) -> bool {
    std::fs::OpenOptions::new().access_mode(FILE_WRITE_DATA).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(p).is_ok()
}

/// Si se puede borrar entera. Se mira antes para no dejarla a medias.
pub fn borrable(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => {
            escribible(p) && std::fs::read_dir(p).is_ok_and(|l| l.into_iter().all(|e| e.is_ok_and(|e| !e.file_type().is_ok_and(|t| t.is_dir()) || borrable(&e.path()))))
        }
        Ok(_) => true,
        Err(_) => false,
    }
}

// ---------- Quitar

const A_MANO: &str = "Quítalo desde Configuración, en Aplicaciones.";

/// Abre el desinstalador del programa, que enseña su propia ventana. No espera a que termine:
/// después hay que mirar `sigue_instalada`. Las de Microsoft Store se quitan sin preguntar nada más.
pub fn desinstalar(a: &App) -> Result<(), String> {
    if de_pruebas() {
        return Err("En las pruebas no se quita ningún programa.".into());
    }
    if let Desinstalador::Tienda(n) = &a.orden {
        if !paquete_valido(n) {
            return Err(format!("No se reconoce su nombre. {A_MANO}"));
        }
        // El nombre va como argumento aparte, y solo lleva letras, números, puntos y guiones.
        return powershell("& { param([string]$n) $ProgressPreference='SilentlyContinue'; Remove-AppxPackage -Package $n -ErrorAction Stop }", Some(n), Duration::from_secs(180))
            .map(|_| ())
            .ok_or_else(|| format!("Windows no ha podido quitarla. {A_MANO}"));
    }
    // Lo que se va a ejecutar tiene que ser lo mismo que se enseñó.
    let e = entrada(&a.id).ok().flatten().ok_or("Ese programa ya no está instalado. Actualiza la lista.")?;
    let clave = a.id.split_once('\\').map_or("", |(_, c)| c);
    if e.nombre != a.nombre || orden(&e.quitar, clave, e.msi, &|p| Path::new(p).is_file()) != a.orden {
        return Err("Ha cambiado desde que lo viste. Actualiza la lista.".into());
    }
    match &a.orden {
        Desinstalador::Msi(codigo) => abrir(&sistema32().join("msiexec.exe"), &format!("/x {codigo}")),
        Desinstalador::Programa { ruta, argumentos } => {
            if !ruta.is_file() {
                return Err(format!("Su desinstalador ya no está. {A_MANO}"));
            }
            abrir(ruta, argumentos)
        }
        _ => Err(format!("No se sabe cómo quitarlo desde aquí. {A_MANO}")),
    }
}

/// Si no se puede saber, se da por instalada.
pub fn sigue_instalada(a: &App) -> bool {
    if de_pruebas() {
        return true;
    }
    match &a.orden {
        Desinstalador::Tienda(n) => powershell("Get-AppxPackage | ForEach-Object { $_.PackageFullName }", None, Duration::from_secs(60))
            .is_none_or(|l| l.lines().any(|x| familia(x.trim()) == familia(n))),
        _ => !matches!(entrada(&a.id), Ok(None)),
    }
}

/// Abre un programa o una dirección como si se hiciera doble clic: si necesita administrador, Windows lo pide.
pub(crate) fn abrir(que: &Path, argumentos: &str) -> Result<(), String> {
    // En la carpeta del sistema: en la del programa, Windows no dejaría borrarla.
    let (que, argumentos, donde) = (ancho(que), ancho(argumentos), ancho(&sistema32()));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Sin NOASYNC la orden podría perderse al terminar este hilo.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: que.as_ptr(),
        lpParameters: argumentos.as_ptr(),
        lpDirectory: donde.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: los textos terminan en cero y siguen vivos durante la llamada; COM se cierra solo si se abrió aquí.
    let error = unsafe {
        let com = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let e = if ShellExecuteExW(&mut i) != 0 { ERROR_SUCCESS } else { GetLastError().max(1) };
        if com >= 0 {
            CoUninitialize();
        }
        e
    };
    match error {
        ERROR_SUCCESS => Ok(()),
        ERROR_CANCELLED => Err("Has cancelado el permiso que pedía Windows.".into()),
        e => Err(format!("Windows no ha podido abrirlo (error {e}).")),
    }
}

/// La carpeta del sistema, preguntada a Windows: una variable de entorno se puede cambiar.
pub(crate) fn sistema32() -> PathBuf {
    let mut b = [0u16; 260];
    // SAFETY: se pasa el tamaño real de `b`.
    let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
    if n == 0 || n >= b.len() { PathBuf::from(r"C:\Windows\System32") } else { OsString::from_wide(&b[..n]).into() }
}

/// Ejecuta un texto fijo y devuelve lo que escribe, o nada si falla o tarda más de `limite`.
/// `argumento` se añade al final de la orden: quien llama tiene que haberlo validado.
pub(crate) fn powershell(texto: &'static str, argumento: Option<&str>, limite: Duration) -> Option<String> {
    let mut h = Command::new(sistema32().join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", texto])
        .args(argumento)
        // Heredada de otra versión de PowerShell, haría fallar los módulos de esta.
        .env_remove("PSModulePath")
        .creation_flags(SIN_CONSOLA)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut salida = h.stdout.take()?;
    let lector = std::thread::spawn(move || {
        let mut b = Vec::new();
        salida.read_to_end(&mut b).map(|_| b)
    });
    let fin = Instant::now() + limite;
    loop {
        match h.try_wait() {
            Ok(Some(e)) => {
                let b = lector.join().ok()?.ok()?;
                return e.success().then(|| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').trim().to_string());
            }
            Ok(None) if Instant::now() < fin => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = h.kill();
                let _ = h.wait();
                return None;
            }
        }
    }
}

// ---------- Registro

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sitio {
    Usuario,
    Equipo,
    /// Los programas de 32 bits se apuntan aparte.
    Equipo32,
}

impl Sitio {
    fn nombre(self) -> &'static str {
        match self {
            Sitio::Usuario => "usuario",
            Sitio::Equipo => "equipo",
            Sitio::Equipo32 => "equipo32",
        }
    }
}

pub(crate) struct Clave(HKEY);

impl Drop for Clave {
    fn drop(&mut self) {
        // SAFETY: solo se construye con una clave abierta.
        unsafe { RegCloseKey(self.0) };
    }
}

impl Clave {
    pub(crate) fn abrir(sitio: Sitio, ruta: &str) -> Result<Clave, u32> {
        let (raiz, vista) = match sitio {
            Sitio::Usuario => (HKEY_CURRENT_USER, 0),
            Sitio::Equipo => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
            Sitio::Equipo32 => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        };
        let mut k: HKEY = std::ptr::null_mut();
        // SAFETY: la ruta termina en cero y `k` recibe la clave solo si va bien.
        match unsafe { RegOpenKeyExW(raiz, ancho(ruta).as_ptr(), 0, KEY_READ | vista, &mut k) } {
            ERROR_SUCCESS => Ok(Clave(k)),
            e => Err(e),
        }
    }

    /// Los valores que guardan datos sin formato, con su nombre. Los de más de 4 KB no interesan.
    pub(crate) fn binarios(&self) -> Vec<(String, Vec<u8>)> {
        let mut v = Vec::new();
        for i in 0.. {
            let (mut b, mut n) = (vec![0u16; 16_384], 16_384u32);
            let (mut d, mut m, mut tipo) = (vec![0u8; 4096], 4096u32, 0u32);
            // SAFETY: se pasan los tamaños reales de `b` y `d`; lo demás es opcional.
            match unsafe { RegEnumValueW(self.0, i, b.as_mut_ptr(), &mut n, std::ptr::null(), &mut tipo, d.as_mut_ptr(), &mut m) } {
                ERROR_SUCCESS if tipo == REG_BINARY => {
                    d.truncate(m as usize);
                    v.push((texto_de(&b), d));
                }
                ERROR_SUCCESS | ERROR_MORE_DATA => {}
                _ => break,
            }
        }
        v
    }

    pub(crate) fn subclaves(&self) -> Vec<String> {
        let mut v = Vec::new();
        for i in 0.. {
            // El nombre de una clave tiene como mucho 255 letras.
            let (mut b, mut n) = ([0u16; 256], 256u32);
            // SAFETY: se pasa el tamaño real de `b`; lo demás es opcional.
            let e = unsafe { RegEnumKeyExW(self.0, i, b.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
            if e != ERROR_SUCCESS {
                break;
            }
            v.push(texto_de(&b));
        }
        v
    }

    /// Windows cambia él mismo las variables como `%ProgramFiles%` y asegura el cero final.
    fn texto(&self, valor: &str) -> Option<String> {
        let valor = ancho(valor);
        let mut b = vec![0u16; 512];
        loop {
            let mut n = (b.len() * 2) as u32;
            // SAFETY: se pasa el tamaño real de `b` en bytes.
            match unsafe { RegGetValueW(self.0, std::ptr::null(), valor.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) } {
                ERROR_SUCCESS => return Some(texto_de(&b).trim().to_string()).filter(|t| !t.is_empty()),
                ERROR_MORE_DATA if b.len() < 65_536 => b = vec![0; b.len() * 2],
                _ => return None,
            }
        }
    }

    fn numero(&self, valor: &str) -> Option<u32> {
        let (mut d, mut n) = (0u32, 4u32);
        // SAFETY: `d` ocupa los 4 bytes que se indican.
        let e = unsafe { RegGetValueW(self.0, std::ptr::null(), ancho(valor).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut d).cast(), &mut n) };
        (e == ERROR_SUCCESS).then_some(d)
    }
}

/// Un programa tal como está apuntado en el registro.
#[derive(Debug, Clone, Default)]
struct Entrada {
    nombre: String,
    quitar: String,
    fabricante: Option<String>,
    version: Option<String>,
    lugar: Option<String>,
    fecha: Option<String>,
    kb: Option<u32>,
    msi: bool,
    /// Pieza de Windows o de otro programa, o que no se puede quitar.
    oculta: bool,
    /// Actualización, parche…
    clase: Option<String>,
}

impl Entrada {
    fn se_ensena(&self, clave: &str) -> bool {
        let parche = |c: &str| {
            let c = c.to_lowercase();
            c.contains("update") || c.contains("hotfix") || c.contains("service pack") || c.contains("servicepack")
        };
        let kb = clave.strip_prefix("KB").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
        !self.oculta && !kb && !self.clase.as_deref().is_some_and(parche) && !clave.eq_ignore_ascii_case(MIA)
    }
}

/// `None` si no está, o si no tiene nombre o forma de quitarlo.
fn leer(sitio: Sitio, clave: &str) -> Result<Option<Entrada>, u32> {
    let k = match Clave::abrir(sitio, &format!(r"{PROGRAMAS}\{clave}")) {
        Ok(k) => k,
        Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => return Ok(None),
        Err(e) => return Err(e),
    };
    let (Some(nombre), Some(quitar)) = (k.texto("DisplayName"), k.texto("UninstallString")) else { return Ok(None) };
    let si = |v: &str| k.numero(v) == Some(1);
    Ok(Some(Entrada {
        nombre,
        quitar,
        fabricante: k.texto("Publisher"),
        version: k.texto("DisplayVersion"),
        lugar: k.texto("InstallLocation"),
        fecha: k.texto("InstallDate"),
        kb: k.numero("EstimatedSize"),
        msi: si("WindowsInstaller"),
        oculta: si("SystemComponent") || si("NoRemove") || k.texto("ParentKeyName").is_some(),
        clase: k.texto("ReleaseType"),
    }))
}

fn entrada(id: &str) -> Result<Option<Entrada>, u32> {
    let Some((s, clave)) = id.split_once('\\') else { return Ok(None) };
    match [Sitio::Usuario, Sitio::Equipo, Sitio::Equipo32].into_iter().find(|x| x.nombre() == s) {
        Some(sitio) => leer(sitio, clave),
        None => Ok(None),
    }
}

/// El desinstalador de CleanBOX que hay apuntado en el equipo.
pub(crate) fn mi_desinstalador() -> Vec<PathBuf> {
    if de_pruebas() {
        return vec![];
    }
    [Sitio::Usuario, Sitio::Equipo, Sitio::Equipo32]
        .into_iter()
        .filter_map(|s| leer(s, MIA).ok().flatten())
        .filter_map(|e| separar(&e.quitar, &|p| Path::new(p).is_file()))
        .map(|(p, _)| PathBuf::from(p))
        .collect()
}

// ---------- Leer lo apuntado

/// Separa el programa de sus argumentos, también si la ruta lleva espacios y no va entre comillas.
fn separar(texto: &str, existe: &dyn Fn(&str) -> bool) -> Option<(String, String)> {
    let t = texto.trim();
    if let Some(r) = t.strip_prefix('"') {
        let (p, a) = r.split_once('"')?;
        return Some((p.trim().into(), a.trim().into()));
    }
    // Solo cambia letras sin acento: las posiciones siguen valiendo en `t`.
    let min = t.to_ascii_lowercase();
    if let Some(a) = min.strip_prefix("msiexec").filter(|r| r.starts_with([' ', '/'])) {
        return Some(("msiexec.exe".into(), t[t.len() - a.len()..].trim().into()));
    }
    let cortes: Vec<usize> = min.match_indices(".exe").map(|(i, _)| i + 4).filter(|&i| min[i..].chars().next().is_none_or(|c| c.is_whitespace() || c == '/')).collect();
    let i = cortes.iter().copied().find(|&i| existe(&t[..i])).or(cortes.first().copied())?;
    Some((t[..i].into(), t[i..].trim().into()))
}

/// Un código de programa: `{` + 8-4-4-4-12 cifras + `}`.
fn codigo(texto: &str) -> Option<String> {
    let i = texto.find('{')?;
    let c = texto.get(i..i + 38)?;
    let bien = c.char_indices().all(|(i, l)| match i {
        0 => l == '{',
        37 => l == '}',
        9 | 14 | 19 | 24 => l == '-',
        _ => l.is_ascii_hexdigit(),
    });
    bien.then(|| c.to_string())
}

fn en_disco(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

fn orden(texto: &str, clave: &str, msi: bool, existe: &dyn Fn(&str) -> bool) -> Desinstalador {
    let Some((programa, argumentos)) = separar(texto, existe) else { return Desinstalador::Desconocido };
    let archivo = programa.rsplit(['\\', '/']).next().unwrap_or_default().to_ascii_lowercase();
    if archivo == "msiexec.exe" || archivo == "msiexec" {
        // Muchos apuntan /I, que abre "reparar o cambiar": aquí siempre se pide quitar.
        let c = codigo(&argumentos).or_else(|| if msi { codigo(clave) } else { None });
        return c.map_or(Desinstalador::Desconocido, Desinstalador::Msi);
    }
    // Los programas sin ruta se buscarían por el equipo: solo se admite este, que es de Windows.
    let ruta = if programa.eq_ignore_ascii_case("rundll32.exe") { sistema32().join("rundll32.exe") } else { PathBuf::from(&programa) };
    if !archivo.ends_with(".exe") || !(en_disco(&programa) || programa.eq_ignore_ascii_case("rundll32.exe")) {
        return Desinstalador::Desconocido;
    }
    Desinstalador::Programa { ruta, argumentos }
}

/// Segundos desde 1970 de una fecha como `20260131`.
fn fecha(t: &str) -> Option<i64> {
    if t.len() != 8 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (a, m, d): (i64, i64, i64) = (t[..4].parse().ok()?, t[4..6].parse().ok()?, t[6..].parse().ok()?);
    if a < 1980 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Días del calendario, contando los años desde marzo para que el bisiesto quede al final.
    let a = if m <= 2 { a - 1 } else { a };
    let dias = a * 365 + a / 4 - a / 100 + a / 400 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some((dias - 719_468) * 86_400)
}

/// La que apunta el programa o, si no, la de su desinstalador cuando se ve que es suyo.
fn carpeta(lugar: Option<&str>, orden: &Desinstalador) -> Option<PathBuf> {
    let limpia = |t: &str| PathBuf::from(t.trim().trim_matches('"').trim_end_matches(['\\', '/']));
    lugar.map(limpia).filter(|p| propia(p)).or_else(|| {
        let Desinstalador::Programa { ruta, .. } = orden else { return None };
        let suyo = ruta.file_name()?.to_string_lossy().to_lowercase().starts_with("unins");
        let p = ruta.parent()?;
        (suyo && propia(p)).then(|| p.to_path_buf())
    })
}

/// Si es una carpeta de un solo programa, y no una común como Archivos de programa.
fn propia(p: &Path) -> bool {
    let min = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let m = min(p);
    let comunes = ["USERPROFILE", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA", "CommonProgramFiles", "CommonProgramFiles(x86)", "SystemRoot"];
    en_disco(&p.to_string_lossy())
        && !comunes.iter().filter_map(std::env::var_os).any(|c| min(Path::new(&c)).starts_with(&m))
        && !sistema32().parent().is_some_and(|w| m.starts_with(min(w)))
        && p.is_dir()
}

// ---------- Microsoft Store

/// Texto fijo. El nombre en el idioma del usuario solo lo sabe el menú Inicio.
const TIENDA: &str = "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; \
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; $n=@{}; \
try { Get-StartApps | ForEach-Object { $i=$_.AppID.IndexOf('!'); if ($i -gt 0) { $f=$_.AppID.Substring(0,$i); if (-not $n.ContainsKey($f)) { $n[$f]=$_.Name } } } } catch {}; \
$l=@(Get-AppxPackage | Where-Object { $_.SignatureKind -ne 'System' -and -not $_.IsFramework -and -not $_.IsResourcePackage -and -not $_.NonRemovable } | ForEach-Object { \
$p=$null; $x=$_; try { $p=(Get-AppxPackageManifest $x).Package.Properties } catch {}; \
@{ completo=[string]$x.PackageFullName; nombre=[string]$x.Name; version=[string]$x.Version; carpeta=[string]$x.InstallLocation; \
inicio=[string]$n[$x.PackageFamilyName]; visible=[string]$p.DisplayName; fabricante=[string]$p.PublisherDisplayName } }); \
ConvertTo-Json -Compress -InputObject $l";

/// Windows deja quitarlas, pero se usan para instalar otras, para la seguridad o son la otra cara de Edge.
const DE_WINDOWS: &[&str] = &[
    "Microsoft.WindowsStore", "Microsoft.StorePurchaseApp", "Microsoft.Services.Store", "Microsoft.DesktopAppInstaller", "Microsoft.Winget", "Microsoft.SecHealthUI",
    "Microsoft.MicrosoftEdge", "Microsoft.LanguageExperiencePack", "Microsoft.VCLibs", "Microsoft.UI.Xaml", "Microsoft.NET.", "Microsoft.WindowsAppRuntime",
    "MicrosoftCorporationII.WinAppRuntime", "Microsoft.WinAppRuntime", "MicrosoftWindows.", "Windows.",
];

#[derive(Deserialize)]
struct Paquete {
    completo: String,
    nombre: String,
    version: String,
    carpeta: String,
    inicio: String,
    visible: String,
    fabricante: String,
}

fn de_tienda(avisos: &Avisos) -> Vec<App> {
    let Some(t) = powershell(TIENDA, None, Duration::from_secs(60)) else { return vec![] };
    let v: Vec<Paquete> = serde_json::from_str(&t).unwrap_or_default();
    v.into_iter()
        .filter(|p| paquete_valido(&p.completo) && !DE_WINDOWS.iter().any(|d| p.nombre.starts_with(d)))
        .filter_map(|p| {
            let nombre = nombre_de_tienda(&p.inicio, &p.visible, &p.nombre)?;
            Some(App {
                id: format!(r"tienda\{}", p.completo),
                fabricante: legible(&p.fabricante).and_then(|f| fabricante(&f)),
                version: Some(p.version).filter(|v| !v.is_empty()),
                carpeta: Some(PathBuf::from(p.carpeta)).filter(|c| propia(c)),
                bytes: None,
                instalada: None,
                ultimo_uso: None,
                de_tienda: true,
                pide_admin: false,
                avisos: avisos.de(&nombre),
                para: avisos.para(&nombre),
                nombre,
                orden: Desinstalador::Tienda(p.completo),
            })
        })
        .collect()
}

/// `ms-resource:` es una referencia a un texto, no un nombre.
fn legible(t: &str) -> Option<String> {
    let t = t.trim();
    (!t.is_empty() && !t.to_ascii_lowercase().starts_with("ms-resource:")).then(|| t.to_string())
}

/// El del menú Inicio, el que declara o el del paquete. `None` si no hay ninguno que se entienda.
fn nombre_de_tienda(inicio: &str, visible: &str, paquete: &str) -> Option<String> {
    legible(inicio).or_else(|| legible(visible)).or_else(|| {
        let n = paquete.rsplit('.').next()?;
        let letras = n.chars().filter(|c| c.is_ascii_alphabetic()).count();
        // Algunos son solo un código, como "1527c705-839a-4832-9118-54d4Bd6a0c89".
        (letras >= 3 && letras * 2 > n.len() && !n.contains('-')).then(|| n.to_string())
    })
}

fn paquete_valido(n: &str) -> bool {
    n.len() <= 255 && n.starts_with(|c: char| c.is_ascii_alphanumeric()) && n.contains('_') && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Nombre y fabricante de un paquete, sin la versión: si se actualiza, sigue siendo la misma.
fn familia(completo: &str) -> Option<(&str, &str)> {
    Some((completo.split_once('_')?.0, completo.rsplit_once('_')?.1))
}

// ---------- Textos de Windows

fn ancho<T: AsRef<std::ffi::OsStr> + ?Sized>(t: &T) -> Vec<u16> {
    t.as_ref().encode_wide().chain([0]).collect()
}

/// Hasta el primer cero.
fn texto_de(b: &[u16]) -> String {
    String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or_default())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const GUID: &str = "{90160000-008C-0000-1000-0000000FF1CE}";

    fn programa(ruta: &str, argumentos: &str) -> Desinstalador {
        Desinstalador::Programa { ruta: ruta.into(), argumentos: argumentos.into() }
    }

    #[test]
    fn se_separa_el_programa_de_sus_argumentos() {
        let nada = |_: &str| false;
        assert_eq!(orden(r#""C:\Archivos de programa\Uno\unins000.exe" /LOG"#, "Uno", false, &nada), programa(r"C:\Archivos de programa\Uno\unins000.exe", "/LOG"));
        assert_eq!(orden(r"C:\Program Files\Uno Dos\uninstall.exe --user  x", "Uno", false, &nada), programa(r"C:\Program Files\Uno Dos\uninstall.exe", "--user  x"));
        assert_eq!(orden(r"C:\Uno\Quitar.EXE", "Uno", false, &nada), programa(r"C:\Uno\Quitar.EXE", ""));
        // Si hay varios cortes posibles, manda el que existe.
        let real = r"C:\Mi app.exe vieja\quitar.exe";
        assert_eq!(orden(&format!("{real} /S"), "Uno", false, &|p| p == real), programa(real, "/S"));
    }

    #[test]
    fn lo_que_no_se_entiende_no_se_ejecuta() {
        for t in ["", "quitar.exe /S", r"..\quitar.exe", r"C:\Uno\quitar.cmd", r"cmd /c del C:\", r"\\otro\equipo\quitar.exe", r#""C:\Uno\quitar.exe"#] {
            assert_eq!(orden(t, "Uno", false, &|_| true), Desinstalador::Desconocido, "{t}");
        }
    }

    #[test]
    fn el_instalador_de_windows_siempre_quita() {
        let nada = |_: &str| false;
        let bien = Desinstalador::Msi(GUID.into());
        for t in [format!("MsiExec.exe /I{GUID}"), format!("MsiExec.exe /X{GUID}"), format!("msiexec /x {GUID} /qb"), format!(r#""C:\Windows\System32\msiexec.exe" /i {GUID}"#), format!("MsiExec.exe/X{GUID}")] {
            assert_eq!(orden(&t, "Uno", false, &nada), bien, "{t}");
        }
        assert_eq!(orden("MsiExec.exe /X", GUID, true, &nada), bien);
        assert_eq!(orden("MsiExec.exe /X{90160000 & calc}", "Uno", false, &nada), Desinstalador::Desconocido);
        assert_eq!(codigo("{ñ0160000-008C-0000-1000-0000000FF1CE}"), None);
    }

    #[test]
    fn solo_valen_nombres_de_paquete_normales() {
        let n = "5319275A.WhatsAppDesktop_2.2546.3.0_x64__cv1g1gvanyjgm";
        assert!(paquete_valido(n) && paquete_valido("SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0"));
        for malo in ["", "Uno", "-Uno_1", "Uno_1; calc", "Uno_1 $x", "Uno_1`n", "Uno_1'", "Uño_1", "*_"] {
            assert!(!paquete_valido(malo), "{malo}");
        }
        assert_eq!(familia(n), familia("5319275A.WhatsAppDesktop_9.0.0.0_x64__cv1g1gvanyjgm"));
        assert_ne!(familia(n), familia("5319275A.Otra_2.2546.3.0_x64__cv1g1gvanyjgm"));
    }

    #[test]
    fn nombres_de_la_tienda() {
        assert_eq!(nombre_de_tienda("Correo", "Mail", "a.b").as_deref(), Some("Correo"));
        assert_eq!(nombre_de_tienda("", "ms-resource:AppName", "Uno.Radio").as_deref(), Some("Radio"));
        assert_eq!(nombre_de_tienda("", "", "1527c705-839a-4832-9118-54d4Bd6a0c89"), None);
    }

    #[test]
    fn fechas_de_instalacion() {
        assert_eq!(fecha("20000301"), Some(951_868_800));
        assert_eq!(fecha("20260131"), Some(1_769_817_600));
        for t in ["", "2026", "20261301", "31/01/26", "20260100"] {
            assert_eq!(fecha(t), None, "{t}");
        }
    }

    #[test]
    fn no_se_ensenan_piezas_ni_parches() {
        let e = |clase: Option<&str>, oculta| Entrada { nombre: "Uno".into(), clase: clase.map(String::from), oculta, ..Default::default() };
        assert!(e(None, false).se_ensena("Uno") && e(None, false).se_ensena("KBuno"));
        assert!(!e(None, true).se_ensena("Uno") && !e(None, false).se_ensena("KB5031356") && !e(None, false).se_ensena("CleanBOX"));
        assert!(!e(Some("Security Update"), false).se_ensena("Uno") && !e(Some("Hotfix"), false).se_ensena("Uno"));
    }

    #[test]
    fn el_catalogo_se_lee_y_encaja() {
        let a = avisos();
        assert!(a.para("Google Chrome").is_some() && a.para("Mozilla Firefox (x64 es-ES)").is_some());
        assert!(a.para("Algo que nadie conoce").is_none());
        assert_ne!(a.para("Microsoft Visual Studio Code (User)"), a.para("Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.38.33135"));
        assert!(!a.de("Microsoft OneDrive").is_empty());
        for c in &a.cerrar {
            // Se comparan en minúsculas y sin ".exe".
            assert!(!c.programas.is_empty() && c.programas.iter().all(|p| *p == p.to_lowercase() && !p.ends_with(".exe")), "{}", c.texto);
        }
    }

    #[test]
    fn se_dice_que_pasa_al_cerrar() {
        let a = avisos_al_cerrar();
        assert!(al_cerrar(Path::new("chrome.exe"), true, &a).contains("pestañas"));
        assert!(al_cerrar(Path::new("python3.15.exe"), false, &a).contains("Ejecuta código"));
        assert!(al_cerrar(Path::new("Idea64.EXE"), true, &a).contains("proyectos"));
        assert!(al_cerrar(Path::new("nodemon.exe"), false, &a).contains("No sé"));
        assert!(al_cerrar(Path::new("rara.exe"), true, &a).contains("No la conozco"));
    }
}
