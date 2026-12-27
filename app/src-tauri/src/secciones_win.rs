//! Lo que en Windows funciona de otra manera: Apps, Virus, abrir cosas y quitar CleanBOX.
use super::*;
use nucleo::{desinstalar, virus};
use serde_json::Value;
use std::ffi::OsStr;
use std::os::windows::{ffi::OsStrExt, process::CommandExt};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

pub const SIN_CONSOLA: u32 = 0x0800_0000;

// ---------- Apps

/// Un programa de la lista. `real` falta en las pruebas: ahí no hay nada que lanzar.
#[derive(Clone)]
pub struct Programada {
    id: String,
    nombre: String,
    fabricante: Option<String>,
    version: Option<String>,
    carpeta: Option<PathBuf>,
    bytes: Option<u64>,
    de_tienda: bool,
    pide_admin: bool,
    ultimo_uso: Option<i64>,
    familia: Option<String>,
    avisos: Vec<String>,
    para: Option<String>,
    real: Option<App>,
}

impl From<App> for Programada {
    fn from(a: App) -> Self {
        Programada {
            id: a.id.clone(),
            nombre: a.nombre.clone(),
            fabricante: a.fabricante.clone(),
            version: a.version.clone(),
            carpeta: a.carpeta.clone(),
            bytes: a.bytes,
            de_tienda: a.de_tienda,
            pide_admin: a.pide_admin,
            ultimo_uso: a.ultimo_uso,
            familia: a.familia(),
            avisos: a.avisos.clone(),
            para: a.para.clone(),
            real: Some(a),
        }
    }
}

impl Programada {
    fn protegida(&self, casa: &Path, ps: &[Proteccion]) -> Option<String> {
        // Si Windows no dice dónde está, al menos se mira su nombre.
        self.carpeta.as_deref().and_then(|c| quien(c, casa, ps)).or_else(|| quien(Path::new(&self.nombre), casa, ps))
    }

    /// Lo que ocupa. Windows guarda un tamaño aproximado: solo se usa si no se puede medir.
    fn medida(&self) -> u64 {
        self.carpeta.as_deref().map(|c| medir(c).bytes).filter(|b| *b > 0).or(self.bytes).unwrap_or(0)
    }

    fn sigue(&self, casa: &Path) -> bool {
        match &self.real {
            Some(a) => apps::sigue_instalada(a),
            None => inventadas(casa).iter().any(|v| v["nombre"] == self.nombre.as_str()),
        }
    }
}

fn inventadas(casa: &Path) -> Vec<Value> {
    std::fs::read_to_string(casa.join("programas.json")).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_default()
}

/// Con un usuario falso, solo los programas inventados de su archivo.
fn instaladas(casa: &Path) -> Vec<Programada> {
    if casa_falsa().is_none() {
        return apps::listar().into_iter().map(Programada::from).collect();
    }
    let texto = |v: &Value, k: &str| v[k].as_str().map(String::from);
    inventadas(casa)
        .iter()
        .filter_map(|v| {
            let nombre = texto(v, "nombre")?;
            Some(Programada {
                id: format!("prueba:{nombre}"),
                nombre,
                fabricante: texto(v, "fabricante"),
                version: texto(v, "version"),
                carpeta: None,
                bytes: None,
                de_tienda: false,
                pide_admin: false,
                ultimo_uso: v["usado"].as_i64(),
                familia: None,
                avisos: vec![],
                para: None,
                real: None,
            })
        })
        .collect()
}

fn vistos_de(v: &[Programada]) -> Vec<nucleo::datos::Visto> {
    v.iter().map(|a| nucleo::datos::Visto { nombre: a.nombre.clone(), fabricante: a.fabricante.clone(), familia: a.familia.clone() }).collect()
}

/// Los programas que hay ahora.
pub(super) fn apuntadas(casa: &Path) -> Vec<nucleo::datos::Visto> {
    vistos_de(&instaladas(casa))
}

#[derive(Serialize)]
pub struct Instalada {
    id: String,
    /// Segundos desde 1970. Windows no siempre lo sabe.
    ultimo_uso: Option<i64>,
    nombre: String,
    con_finder: bool,
    avisos: Vec<String>,
    para: Option<String>,
    protegida: Option<String>,
    pide_admin: bool,
    de_tienda: bool,
}

#[tauri::command]
pub async fn listar_apps(app: AppHandle) -> Res<Vec<Instalada>> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let v = instaladas(&casa);
        // Para reconocer después lo que dejen. Si no se puede apuntar, la lista sirve igual.
        let _ = Datos::en(&casa).recordar_vistos(&vistos_de(&v));
        let lista = v
            .iter()
            .map(|a| Instalada {
                id: a.id.clone(),
                ultimo_uso: a.ultimo_uso,
                nombre: a.nombre.clone(),
                con_finder: false,
                avisos: a.avisos.clone(),
                para: a.para.clone(),
                protegida: a.protegida(&casa, &ps),
                pide_admin: a.pide_admin,
                de_tienda: a.de_tienda,
            })
            .collect();
        *tomar(&app.state::<Vistos>().apps)? = v.into_iter().map(|a| (a.id.clone(), a)).collect();
        Ok(lista)
    })
    .await
}

#[tauri::command]
pub async fn medir_apps(app: AppHandle, canal: Channel<Tamano>) -> Res<()> {
    aparte(move || {
        let todas: Vec<Programada> = tomar(&app.state::<Vistos>().apps)?.values().cloned().collect();
        for a in todas {
            canal.send(Tamano { bytes: a.medida(), id: a.id }).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
}

fn conocida(app: &AppHandle, id: &str) -> Res<Programada> {
    let a = tomar(&app.state::<Vistos>().apps)?.get(id).cloned();
    a.ok_or_else(|| "Ese programa ya no está en la lista. Actualízala.".into())
}

#[tauri::command]
pub async fn detalle_app(app: AppHandle, id: String) -> Res<DetalleApp> {
    aparte(move || {
        let a = conocida(&app, &id)?;
        let casa = casa(&app)?;
        Ok(DetalleApp {
            tipo: a.de_tienda.then_some("App de Microsoft Store"),
            fabricante: a.fabricante,
            version: a.version,
            ultimo_uso: a.ultimo_uso,
            donde: a.carpeta.map_or_else(|| "Windows no lo dice".into(), |c| corta(&casa, &c)),
        })
    })
    .await
}

/// Abre el navegador con el nombre del programa. Solo cuando lo pide el usuario: CleanBOX no se conecta.
#[tauri::command]
pub async fn buscar_app(app: AppHandle, id: String) -> Res<()> {
    aparte(move || {
        let a = conocida(&app, &id)?;
        let q: String = format!("{} programa Windows para qué sirve", a.nombre)
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") })
            .collect();
        abrir(OsStr::new(&format!("https://duckduckgo.com/?q={q}")))
    })
    .await
}

#[derive(Serialize)]
pub struct Preparada {
    nombre: String,
    bytes: u64,
    existe: bool,
    con_finder: bool,
    avisos: Vec<String>,
    impedimento: Option<String>,
    /// Siempre vacío: de sus archivos se encarga el desinstalador.
    restos: Vec<()>,
    otra_copia: bool,
    pide_admin: bool,
    de_tienda: bool,
}

fn frena(a: &Programada, casa: &Path, ps: &[Proteccion]) -> Option<String> {
    a.protegida(casa, ps).or_else(|| {
        let abierta = a.carpeta.as_deref().is_some_and(procesos::app_abierta);
        abierta.then(|| format!("{} está abierto. Ciérralo para poder quitarlo.", a.nombre))
    })
}

#[tauri::command]
pub async fn preparar_app(app: AppHandle, id: String) -> Res<Preparada> {
    aparte(move || {
        let casa = casa(&app)?;
        let a = conocida(&app, &id)?;
        Ok(Preparada {
            bytes: a.medida(),
            existe: a.sigue(&casa),
            con_finder: false,
            impedimento: frena(&a, &casa, &protecciones(&casa)?),
            restos: vec![],
            otra_copia: false,
            pide_admin: a.pide_admin,
            de_tienda: a.de_tienda,
            nombre: a.nombre,
            avisos: a.avisos,
        })
    })
    .await
}

/// Cuánto se espera al desinstalador antes de devolver el control.
const ESPERA: Duration = Duration::from_secs(45);

/// Abre el desinstalador del propio programa. CleanBOX no borra nada suyo, y solo lo apunta si ve que se ha quitado.
#[tauri::command]
pub async fn desinstalar_app(app: AppHandle, id: String, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(Modo::Definitivo, entiendo)?;
        let casa = casa(&app)?;
        let a = conocida(&app, &id)?;
        let libre = || crate::libre(&casa);
        let (antes, bytes) = (libre()?, a.medida());
        // Mientras se espera se puede seguir usando CleanBOX: solo se comprueba que no esté borrando.
        drop(turno()?);
        let motivo = frena(&a, &casa, &protecciones(&casa)?).or_else(|| {
            match &a.real {
                Some(r) => apps::desinstalar(r),
                None => quitar_inventada(&casa, &a.nombre),
            }
            .err()
        });
        // Las de Microsoft Store ya han terminado: basta con mirar una vez.
        let fin = Instant::now() + if a.de_tienda { Duration::ZERO } else { ESPERA };
        let mut quitado = false;
        while motivo.is_none() {
            quitado = !a.sigue(&casa);
            if quitado || Instant::now() >= fin {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        if quitado {
            tomar(&app.state::<Vistos>().apps)?.remove(&id);
            let mut l = anotar(&casa, Tipo::Apps, Modo::Definitivo, &canal, |hecho| {
                hecho(Hecho { nombre: a.nombre.clone(), bytes, estado: Estado::Hecho, ..Default::default() })
            })?;
            // Se apunta después de quitarla: el espacio de antes es el de antes de abrir el desinstalador.
            l.libre_antes = antes;
            Datos::en(&casa).actualizar(&l)?;
            return Ok(l);
        }
        let pendiente = if a.de_tienda { "Windows aún no la ha quitado. Vuelve a mirar la lista en un momento." } else { "El desinstalador se ha abierto. Termina ahí y vuelve a mirar la lista." };
        let h = omitido(&a.nombre, motivo.unwrap_or_else(|| pendiente.into()));
        let _ = canal.send(h.clone());
        Ok(Limpieza {
            tipo: Tipo::Apps,
            momento: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            modo: Modo::Definitivo,
            terminada: true,
            hechos: vec![h],
            iphone: false,
            libre_antes: antes,
            libre_despues: libre()?,
        })
    })
    .await
}

fn quitar_inventada(casa: &Path, nombre: &str) -> Res<()> {
    let quedan: Vec<Value> = inventadas(casa).into_iter().filter(|v| v["nombre"] != nombre).collect();
    std::fs::write(casa.join("programas.json"), Value::Array(quedan).to_string()).map_err(|e| e.to_string())
}

// ---------- Virus

#[tauri::command]
pub async fn estado_defensa() -> Res<virus::Defensa> {
    aparte(|| Ok(virus::estado())).await
}

/// Puede tardar varios minutos. No impide usar el resto de la app.
#[tauri::command]
pub async fn analizar_defensa() -> Res<u32> {
    aparte(|| virus::analizar(Duration::from_secs(40 * 60))).await
}

#[tauri::command]
pub async fn abrir_seguridad() -> Res<()> {
    aparte(|| {
        if casa_falsa().is_none() {
            virus::abrir_seguridad()?;
        }
        Ok(())
    })
    .await
}

// ---------- Mapa

fn del_entorno(nombre: &str, si_falta: &str) -> PathBuf {
    std::env::var_os(nombre).map_or_else(|| si_falta.into(), PathBuf::from)
}

pub fn programas_de_64() -> PathBuf {
    del_entorno("ProgramFiles", r"C:\Program Files")
}

/// Las carpetas de programas, con el nombre que enseña Windows.
pub(super) fn de_programas() -> Vec<(&'static str, PathBuf)> {
    vec![("Archivos de programa", programas_de_64()), ("Archivos de programa (x86)", del_entorno("ProgramFiles(x86)", r"C:\Program Files (x86)"))]
}

// ---------- Abrir el Explorador y Configuración

/// Abre una dirección, un panel de Configuración o un programa, como al hacer doble clic. No pasa por ninguna consola.
fn abrir(que: &OsStr) -> Res<()> {
    if casa_falsa().is_some() {
        return Ok(());
    }
    let ancho = |t: &OsStr| t.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (orden, que, dir) = (ancho(OsStr::new("open")), ancho(que), ancho(windows().as_os_str()));
    // SAFETY: los textos terminan en cero y siguen vivos; COM se cierra solo si aquí se ha abierto.
    let r = unsafe {
        let com = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let r = ShellExecuteW(std::ptr::null_mut(), orden.as_ptr(), que.as_ptr(), std::ptr::null(), dir.as_ptr(), SW_SHOWNORMAL);
        if com >= 0 {
            CoUninitialize();
        }
        r
    };
    if r as isize > 32 { Ok(()) } else { Err("Windows no ha podido abrirlo.".into()) }
}

pub fn windows() -> PathBuf {
    del_entorno("SystemRoot", r"C:\Windows")
}

pub(super) fn de_apps(vistos: &Vistos, id: &str) -> Res<Option<PathBuf>> {
    match tomar(&vistos.apps)?.get(id) {
        Some(a) => a.carpeta.clone().map(Some).ok_or_else(|| "Windows no dice en qué carpeta está.".into()),
        None => Ok(None),
    }
}

pub(crate) fn senalar(ruta: &Path) -> Res<()> {
    if casa_falsa().is_some() {
        return Ok(());
    }
    // El Explorador lee esto a su manera. Un nombre de Windows no puede llevar comillas, así que no se puede salir de ellas.
    let mut orden = std::ffi::OsString::from("/select,\"");
    orden.push(ruta);
    orden.push("\"");
    Command::new(windows().join("explorer.exe")).raw_arg(orden).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn abrir_ajustes(panel: Panel) -> Res<()> {
    aparte(move || match panel {
        Panel::Arranque => abrir(OsStr::new("ms-settings:startupapps")),
        _ => Err("En Windows no hace falta cambiar nada ahí.".into()),
    })
    .await
}

#[tauri::command]
pub async fn abrir_papelera() -> Res<()> {
    aparte(|| abrir(OsStr::new("shell:RecycleBinFolder"))).await
}

pub fn abrir_archivo(r: &Path) -> Res<()> {
    abrir(r.as_os_str())
}

pub fn abrir_web(url: &str) -> Res<()> {
    abrir(OsStr::new(url))
}

// ---------- Quitar CleanBOX

pub const DESPEDIDA: &str = "--despedida";

/// Deja otra copia de este programa esperando a que CleanBOX se cierre, porque hasta entonces sus datos están en uso.
pub fn lanzar_despedida(_casa: &Path) -> Res<()> {
    Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .args([DESPEDIDA, &std::process::id().to_string()])
        .current_dir(windows())
        .creation_flags(SIN_CONSOLA)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Espera a que se cierre `pid`, borra solo las rutas fijas de CleanBOX y abre su desinstalador.
pub fn despedida(pid: Option<u32>) {
    let Some(pid) = pid else { return };
    // SAFETY: si ya se ha cerrado no hay nada que esperar; el identificador se cierra una vez.
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !p.is_null() {
            let r = WaitForSingleObject(p, 60_000);
            CloseHandle(p);
            if r == WAIT_TIMEOUT {
                return;
            }
        }
    }
    let falsa = casa_falsa().is_some();
    let Some(casa) = casa_falsa().or_else(std::env::home_dir).and_then(|c| canonica(&c).ok()) else { return };
    let temporales = if falsa { vec![casa.join("T")] } else { desinstalar::temporales() };
    let mut rutas = desinstalar::rastros(&casa, &temporales);
    rutas.retain(|r| !falsa || r.starts_with(&casa));
    // El navegador interno tarda un poco más en cerrarse y soltar sus archivos.
    for _ in 0..60 {
        rutas.retain(|r| !quitada(r));
        if rutas.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if falsa {
        return;
    }
    let abierto = std::env::current_exe().ok().and_then(|e| desinstalar::desinstalador(&e)).is_some_and(|d| abrir(d.as_os_str()).is_ok());
    if !abierto {
        rfd::MessageDialog::new()
            .set_title("CleanBOX")
            .set_description("Los datos de CleanBOX se han borrado. Para quitar también el programa, ve a Configuración → Aplicaciones. Si no aparece ahí, borra su archivo.")
            .show();
    }
}

fn quitada(ruta: &Path) -> bool {
    match ruta.symlink_metadata() {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(ruta).is_ok(),
        Ok(_) => std::fs::remove_file(ruta).is_ok(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}
