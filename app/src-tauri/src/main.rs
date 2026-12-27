#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod movil;
mod secciones;
mod version;

use nucleo::catalogo::{self, Ficha, Grupo};
use nucleo::datos::{Aspecto, Datos, Limpieza, Preferencias, Tipo};
use nucleo::espacio::{espacio, Espacio};
use nucleo::limpiar::{self, Hecho, Huella, Modo, Sistema};
use nucleo::medir::medir;
#[cfg(not(windows))]
use nucleo::desinstalar;
use nucleo::meta::canonica;
use nucleo::{sistema, procesos, proteger as proteccion};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{ipc::Channel, AppHandle, Manager, Theme};

static INICIO: OnceLock<Instant> = OnceLock::new();
/// Tamaño desde el que se informa de una caché que no está en el catálogo.
const DESCONOCIDA_MIN: u64 = 50_000_000;

type Res<T> = Result<T, String>;

/// Lo último que se analizó. Mientras está bloqueado no se puede analizar ni limpiar a la vez.
#[derive(Default)]
struct Analisis(Mutex<HashMap<String, (Vec<Huella>, u64)>>);

impl Analisis {
    fn tomar(&self) -> Res<MutexGuard<'_, HashMap<String, (Vec<Huella>, u64)>>> {
        self.0.try_lock().map_err(|_| "CleanBOX ya está trabajando. Espera a que termine.".to_string())
    }
}

#[derive(Serialize, Clone)]
struct Resultado {
    id: String,
    nombre: String,
    grupo: Grupo,
    explicacion: String,
    etiqueta: String,
    bytes: u64,
    sin_leer: u64,
    /// Rutas medidas, abreviadas con `~`.
    carpetas: Vec<String>,
    /// Quién la protege. Si es por la lista, se puede quitar ahí mismo.
    protegida: Option<String>,
    /// Aviso que no impide marcarla: app abierta o una parte protegida.
    aviso: Option<String>,
}

/// Catálogo más las carpetas que no conoce.
fn fichas(casa: &Path) -> Vec<Ficha> {
    let mut v = catalogo::del_equipo();
    let mut otras = catalogo::desconocidas(casa, &v);
    // Entrar en la caché de Música haría saltar el aviso de la biblioteca multimedia.
    if !secciones::puede("musica") {
        otras.retain(|f| f.nombre != nucleo::permisos::MUSICA);
    }
    v.extend(otras);
    v
}

#[derive(Serialize)]
struct Inicio {
    preferencias: Preferencias,
    historial: Vec<Limpieza>,
    nombres: HashMap<String, String>,
    version: &'static str,
    medir: bool,
    /// Para que la pantalla se adapte: `mac` o `windows`.
    equipo: &'static str,
}

/// Con CLEANBOX_CASA la app trabaja en una carpeta de usuario falsa, para las pruebas.
fn casa_falsa() -> Option<PathBuf> {
    std::env::var_os("CLEANBOX_CASA").map(PathBuf::from)
}

fn casa(app: &AppHandle) -> Res<PathBuf> {
    let c = casa_falsa().map_or_else(|| app.path().home_dir().map_err(|e| e.to_string()), Ok)?;
    canonica(&c).map_err(|e| e.to_string())
}

fn a_papelera(casa: &Path, ruta: &Path) -> Res<PathBuf> {
    if casa_falsa().is_some() {
        let nombre = ruta.file_name().ok_or("Ruta sin nombre")?;
        let mut a = casa.join(".Trash").join(nombre);
        // Como la de verdad: si el nombre está cogido, usa otro.
        for n in 2.. {
            if a.symlink_metadata().is_err() {
                break;
            }
            a = casa.join(".Trash").join(format!("{} {n}", nombre.to_string_lossy()));
        }
        return std::fs::rename(ruta, &a).map(|()| a).map_err(|e| e.to_string());
    }
    sistema::a_papelera(ruta)
}

fn corta(casa: &Path, ruta: &Path) -> String {
    ruta.strip_prefix(casa).map_or_else(|_| ruta.display().to_string(), |r| format!("~{}{}", std::path::MAIN_SEPARATOR, r.display()))
}

async fn aparte<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Con un usuario falso, lo que esté abierto de verdad no cuenta.
fn abiertos_de(casa: &Path) -> Vec<PathBuf> {
    let falsa = casa_falsa().is_some();
    procesos::abiertos().into_iter().filter(|p| !falsa || p.starts_with(casa)).collect()
}

/// Llama a `f` con el sistema real: Papelera y programas abiertos ahora.
fn con_sistema<T>(casa: &Path, f: impl FnOnce(&Sistema) -> T) -> T {
    f(&Sistema {
        usuario: casa,
        papelera: &|r| a_papelera(casa, r),
        abierta: &|apps| if apps.is_empty() { None } else { procesos::abierta(apps, &abiertos_de(casa)) },
    })
}

#[tauri::command]
fn inicio(app: AppHandle) -> Res<Inicio> {
    let d = Datos::en(&casa(&app)?);
    let preferencias = d.preferencias()?;
    // Si la última vez se cerró a la fuerza, los permisos de sesión siguen puestos.
    secciones::olvidar_al_abrir(&app);
    poner_aspecto(&app, preferencias.aspecto);
    Ok(Inicio {
        preferencias,
        historial: d.historial()?,
        nombres: catalogo::del_equipo().into_iter().map(|f| (f.id, f.nombre)).collect(),
        version: env!("CARGO_PKG_VERSION"),
        medir: std::env::var_os("CLEANBOX_MEDIR").is_some(),
        equipo: if cfg!(windows) { "windows" } else { "mac" },
    })
}

#[tauri::command]
fn espacio_libre(app: AppHandle) -> Res<Espacio> {
    espacio(&casa(&app)?).map_err(|e| e.to_string())
}

/// Mide el catálogo y envía cada caché en cuanto la tiene. Solo lee.
#[tauri::command]
async fn analizar(app: AppHandle, canal: Channel<Resultado>) -> Res<()> {
    aparte(move || {
        let casa = casa(&app)?;
        let prefs = Datos::en(&casa).preferencias()?;
        let estado = app.state::<Analisis>();
        let mut analisis = estado.tomar()?;
        analisis.clear();
        let ps = prefs.protecciones();
        for f in fichas(&casa) {
            let todas = f.objetivos(&casa, &[]);
            let libres = f.objetivos(&casa, &ps);
            let mut protegida = limpiar::protegida(&f, &prefs);
            if protegida.is_none() && libres.is_empty() {
                protegida = todas
                    .first()
                    .and_then(|t| proteccion::de_ruta(t, &casa, &ps))
                    .map(|x| format!("La protege «{}», de tus ajustes.", x.nombre));
            }
            // La huella se toma antes de medir: si algo cambia después, no se borrará.
            let huellas: Vec<Huella> = libres.iter().filter_map(|r| Huella::de(r)).collect();
            let medidas = if protegida.is_some() { &todas } else { &libres };
            let (bytes, sin_leer) = sumar(medidas);
            if bytes == 0 || (f.grupo == Grupo::Desconocida && bytes < DESCONOCIDA_MIN) {
                continue;
            }
            let aviso = if protegida.is_some() {
                None
            } else if libres.len() < todas.len() {
                Some("Una parte está protegida y no se tocará.".into())
            } else {
                con_sistema(&casa, |s| limpiar::impedimento(&f, &prefs, s))
            };
            let carpetas = if f.contenido { f.carpetas(&casa) } else { medidas.clone() };
            if protegida.is_none() {
                analisis.insert(f.id.clone(), (huellas, bytes));
            }
            let r = Resultado {
                id: f.id,
                nombre: f.nombre,
                grupo: f.grupo,
                explicacion: f.explicacion,
                etiqueta: f.etiqueta,
                bytes,
                sin_leer,
                carpetas: carpetas.iter().map(|r| corta(&casa, r)).collect(),
                protegida,
                aviso,
            };
            canal.send(r).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
}

fn sumar(rutas: &[PathBuf]) -> (u64, u64) {
    rutas.iter().map(|r| medir(r)).fold((0, 0), |(b, s), m| (b + m.bytes, s + m.sin_leer))
}

fn elegidas(casa: &Path, ids: &[String]) -> Vec<Ficha> {
    fichas(casa).into_iter().filter(|f| ids.contains(&f.id)).collect()
}

#[derive(Serialize)]
struct Previsto {
    nombre: String,
    bytes: u64,
    explicacion: String,
    /// Se pueden perder datos, o no se sabe.
    riesgo: bool,
    impedimento: Option<String>,
}

fn con_riesgo(f: &Ficha) -> bool {
    matches!(f.grupo, Grupo::Riesgo | Grupo::Desconocida)
}

/// La lista exacta de lo que se limpiaría, con lo que ahora mismo lo impide.
#[tauri::command]
async fn preparar(app: AppHandle, ids: Vec<String>) -> Res<Vec<Previsto>> {
    aparte(move || {
        let casa = casa(&app)?;
        let prefs = Datos::en(&casa).preferencias()?;
        let estado = app.state::<Analisis>();
        let analisis = estado.tomar()?;
        Ok(con_sistema(&casa, |s| {
            elegidas(&casa, &ids)
                .into_iter()
                .filter_map(|f| {
                    let bytes = analisis.get(&f.id)?.1;
                    let impedimento = limpiar::impedimento(&f, &prefs, s);
                    Some(Previsto { riesgo: con_riesgo(&f), nombre: f.nombre, bytes, explicacion: f.explicacion, impedimento })
                })
                .collect()
        }))
    })
    .await
}

#[tauri::command]
async fn limpiar_caches(app: AppHandle, ids: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        let casa = casa(&app)?;
        let prefs = Datos::en(&casa).preferencias()?;
        let estado = app.state::<Analisis>();
        let mut analisis = estado.tomar()?;
        let elegidas = elegidas(&casa, &ids);
        if modo == Modo::Definitivo && !entiendo && elegidas.iter().any(con_riesgo) {
            return Err("Falta confirmar que entiendes el riesgo.".into());
        }
        anotar(&casa, Tipo::Caches, modo, &canal, |hecho| {
            for f in elegidas {
                // Cada análisis sirve para una sola limpieza.
                let Some((huellas, _)) = analisis.remove(&f.id) else { continue };
                hecho(con_sistema(&casa, |s| limpiar::limpiar(&f, &huellas, &prefs, modo, s)))?;
            }
            Ok(())
        })
    })
    .await
}

/// Lo libre en el disco del usuario y, en Windows, también en los demás: lo que se borra puede estar en cualquiera.
fn libre(casa: &Path) -> Res<u64> {
    let otros: u64 = nucleo::discos::otros(casa).iter().filter_map(|d| espacio(d).ok()).map(|e| e.libre).sum();
    espacio(casa).map(|e| e.libre + otros).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Disco {
    nombre: String,
    total: u64,
    libre: u64,
}

/// Los demás discos en los que también busca. Uno bloqueado o sin leer no sale.
#[tauri::command]
async fn otros_discos(app: AppHandle) -> Res<Vec<Disco>> {
    aparte(move || {
        let v = nucleo::discos::otros(&casa(&app)?);
        Ok(v.iter().filter_map(|d| Some((d, espacio(d).ok()?))).map(|(d, e)| Disco { nombre: secciones::nombre_disco(d), total: e.total, libre: e.libre }).collect())
    })
    .await
}

/// Solo se borra una cosa a la vez, sea de la sección que sea.
static BORRANDO: Mutex<()> = Mutex::new(());

fn turno() -> Res<MutexGuard<'static, ()>> {
    BORRANDO.try_lock().map_err(|_| "CleanBOX ya está borrando algo. Espera a que termine.".to_string())
}

/// Hace `trabajo` y apunta en el historial cada resultado según ocurre.
fn anotar(casa: &Path, tipo: Tipo, modo: Modo, canal: &Channel<Hecho>, trabajo: impl FnOnce(&mut dyn FnMut(Hecho) -> Res<()>) -> Res<()>) -> Res<Limpieza> {
    anotar_en(casa, tipo, modo, false, canal, || libre(casa), trabajo)
}

/// Como `anotar`, con otra forma de medir el espacio libre: la del iPhone.
fn anotar_en(casa: &Path, tipo: Tipo, modo: Modo, iphone: bool, canal: &Channel<Hecho>, libre: impl Fn() -> Res<u64>, trabajo: impl FnOnce(&mut dyn FnMut(Hecho) -> Res<()>) -> Res<()>) -> Res<Limpieza> {
    let _turno = turno()?;
    let datos = Datos::en(casa);
    let antes = libre()?;
    // Sirve para reconocerla después: dos en el mismo segundo no pueden compartirlo.
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let momento = datos.historial()?.iter().map(|l| l.momento + 1).max().unwrap_or(0).max(ahora);
    let mut l = Limpieza {
        tipo,
        momento,
        modo,
        terminada: false,
        hechos: vec![],
        libre_antes: antes,
        libre_despues: antes,
        iphone,
    };
    // Se apunta antes de borrar: si la app se cierra a mitad, queda constancia.
    datos.empezar(&l)?;
    trabajo(&mut |h| {
        l.hechos.push(h.clone());
        datos.actualizar(&l)?;
        let _ = canal.send(h);
        Ok(())
    })?;
    l.libre_despues = libre()?;
    l.terminada = true;
    datos.actualizar(&l)?;
    Ok(l)
}

fn cambiar(app: &AppHandle, f: impl FnOnce(&mut Preferencias)) -> Res<Preferencias> {
    static UNO: Mutex<()> = Mutex::new(());
    let _uno = UNO.lock().map_err(|e| e.to_string())?;
    let d = Datos::en(&casa(app)?);
    let mut p = d.preferencias()?;
    f(&mut p);
    d.guardar_preferencias(&p)?;
    Ok(p)
}

#[tauri::command]
fn excluir(app: AppHandle, id: String, fuera: bool) -> Res<Preferencias> {
    cambiar(&app, |p| {
        p.excluidas.retain(|x| *x != id);
        if fuera {
            p.excluidas.push(id);
        }
    })
}

fn poner_aspecto(app: &AppHandle, a: Aspecto) {
    app.set_theme(match a {
        Aspecto::Automatico => None,
        Aspecto::Titanio => Some(Theme::Dark),
        Aspecto::Gris => Some(Theme::Light),
    });
}

#[tauri::command]
fn aspecto(app: AppHandle, valor: Aspecto) -> Res<Preferencias> {
    poner_aspecto(&app, valor);
    cambiar(&app, |p| p.aspecto = valor)
}

#[tauri::command]
fn modo_inicial(app: AppHandle, valor: Modo) -> Res<Preferencias> {
    cambiar(&app, |p| p.modo = valor)
}

#[tauri::command]
fn vaciar_historial(app: AppHandle) -> Res<()> {
    Datos::en(&casa(&app)?).vaciar_historial()
}

#[derive(Serialize)]
struct Protegido {
    preferencias: Preferencias,
    nombre: String,
    /// Cachés de este equipo que deja de tocar, enteras o en parte.
    cubre: Vec<String>,
}

/// Abre el selector del sistema y protege la carpeta o la app elegida.
#[tauri::command]
async fn proteger(app: AppHandle, una_app: bool) -> Res<Option<Protegido>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let d = rfd::AsyncFileDialog::new();
        let elegir: std::pin::Pin<Box<dyn std::future::Future<Output = _> + Send>> = if una_app {
            #[cfg(not(windows))]
            let d = d.set_title("Elige la app que quieres proteger").set_directory("/Applications").add_filter("Apps", &["app"]);
            #[cfg(windows)]
            let d = d.set_title("Elige el programa que quieres proteger").set_directory(secciones::programas_de_64()).add_filter("Programas", &["exe"]);
            Box::pin(d.pick_file())
        } else {
            Box::pin(d.set_title("Elige la carpeta que quieres proteger").set_show_hidden_files(true).pick_folder())
        };
        tauri::async_runtime::spawn(async move {
            let _ = tx.send(elegir.await.map(|h| h.path().to_path_buf()));
        });
    })
    .map_err(|e| e.to_string())?;
    let Some(ruta) = aparte(move || rx.recv().map_err(|e| e.to_string())).await? else { return Ok(None) };
    aparte(move || proteger_ruta(&app, &ruta)).await.map(Some)
}

fn proteger_ruta(app: &AppHandle, ruta: &Path) -> Res<Protegido> {
    let casa = casa(app)?;
    let ruta = canonica(ruta).map_err(|e| e.to_string())?;
    if casa.starts_with(&ruta) {
        return Err("Eso protegería todo tu usuario y no se podría limpiar nada. Elige una carpeta más concreta.".into());
    }
    let p = [proteccion::Proteccion::de(&ruta)];
    let cubre = fichas(&casa)
        .iter()
        .filter(|f| {
            let hay = f.objetivos(&casa, &[]);
            !hay.is_empty() && (proteccion::de_ficha(f, &p).is_some() || hay.iter().any(|r| proteccion::de_ruta(r, &casa, &p).is_some()))
        })
        .map(|f| f.nombre.clone())
        .collect();
    let preferencias = cambiar(app, |x| {
        if !x.protegidas.contains(&ruta) {
            x.protegidas.push(ruta);
        }
    })?;
    let [p] = p;
    Ok(Protegido { preferencias, nombre: p.nombre, cubre })
}

/// Crea un archivo en la carpeta falsa, para que el mapa tenga algo que ha crecido.
#[cfg(feature = "prueba")]
#[tauri::command]
fn engorda() -> Res<()> {
    let c = casa_falsa().ok_or("Solo en las pruebas")?;
    std::fs::write(c.join("Downloads/nuevo.bin"), vec![1u8; 31_000_000]).map_err(|e| e.to_string())
}

/// La misma protección sin el selector, que una prueba no puede pulsar.
#[cfg(feature = "prueba")]
#[tauri::command]
fn proteger_prueba(app: AppHandle, ruta: PathBuf) -> Res<Protegido> {
    proteger_ruta(&app, &casa(&app)?.join(ruta))
}

#[tauri::command]
fn desproteger(app: AppHandle, ruta: PathBuf) -> Res<Preferencias> {
    cambiar(&app, |p| p.protegidas.retain(|r| *r != ruta))
}

/// Espera a que CleanBOX se cierre y borra las rutas que recibe. No deja ningún archivo propio.
#[cfg(not(windows))]
const DESPEDIDA: &str = r#"
pid=$1; id=$2; shift 2
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
sleep 1
if [ -n "$id" ]; then
  defaults delete "$id"
  tccutil reset All "$id"
fi
rm -rf -- "$@"
"#;

#[cfg(not(windows))]
fn lanzar_despedida(casa: &Path) -> Res<()> {
    use std::os::unix::process::CommandExt;
    let falsa = casa_falsa().is_some();
    let temporales = if falsa { vec![casa.join("T")] } else { desinstalar::temporales() };
    let mut rutas = desinstalar::rastros(casa, &temporales);
    rutas.extend(std::env::current_exe().ok().and_then(|e| desinstalar::app_de(&e)));
    std::process::Command::new("/bin/sh")
        .args(["-c", DESPEDIDA, "cleanbox", &std::process::id().to_string(), if falsa { "" } else { desinstalar::ID }])
        .args(rutas)
        .current_dir("/")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
use secciones::lanzar_despedida;

/// Quita la app y todo lo que ha guardado, y se cierra.
#[tauri::command]
async fn borrar_cleanbox(app: AppHandle, entiendo: bool) -> Res<()> {
    if !entiendo {
        return Err("Falta confirmar que quieres borrar CleanBOX.".into());
    }
    aparte(move || {
        let casa = casa(&app)?;
        let estado = app.state::<Analisis>();
        let _nadie_mas = (estado.tomar()?, turno()?);
        lanzar_despedida(&casa)?;
        app.exit(0);
        Ok(())
    })
    .await
}

/// Solo para medir la app: con CLEANBOX_MEDIR=1 analiza al abrir y escribe los tiempos.
#[tauri::command]
fn marca(texto: String) {
    if std::env::var_os("CLEANBOX_MEDIR").is_some() {
        eprintln!("{} ms  {texto}", INICIO.get().map_or(0, |i| i.elapsed().as_millis()));
    }
}

fn main() {
    // La copia que se queda un momento para borrar los datos cuando CleanBOX ya se ha cerrado.
    #[cfg(windows)]
    if std::env::args_os().nth(1).is_some_and(|a| a == secciones::DESPEDIDA) {
        return secciones::despedida(std::env::args_os().nth(2).and_then(|p| p.to_str()?.parse().ok()));
    }
    let _ = INICIO.set(Instant::now());
    #[cfg(feature = "prueba")]
    assert!(casa_falsa().is_some(), "la prueba necesita CLEANBOX_CASA");
    tauri::Builder::default()
        .manage(Analisis::default())
        .manage(secciones::Vistos::default())
        .manage(movil::Trabajo::default())
        .invoke_handler(tauri::generate_handler![
            version::buscar_version, version::actualizar_app, version::abrir_descargas, version::avisar_version,
            inicio, espacio_libre, otros_discos, analizar, preparar, limpiar_caches, excluir, aspecto, modo_inicial, vaciar_historial,
            proteger, desproteger, borrar_cleanbox, marca,
            secciones::buscar_archivos, secciones::quitar_archivos, secciones::listar_apps, secciones::medir_apps, secciones::preparar_app,
            secciones::desinstalar_app, secciones::programas, secciones::cerrar_programa, secciones::ver_en_finder, secciones::abrir_ajustes,
            secciones::detalle_app, secciones::buscar_app, secciones::buscar_proyectos, secciones::quitar_proyectos, secciones::buscar_duplicados,
            secciones::quitar_duplicados, secciones::mirar_disco, secciones::ver_disco, secciones::ver_papelera, secciones::abrir_papelera,
            secciones::vaciar_papelera, secciones::quitar_de_papelera, secciones::permisos, secciones::novedades, secciones::pedir_permisos,
            secciones::recordar_permisos,
            movil::iphone_estado, movil::iphone_confiar, movil::iphone_modo, movil::iphone_analizar, movil::iphone_parar, movil::iphone_caches, movil::iphone_medir, movil::iphone_limpiar,
            movil::iphone_pieza, movil::iphone_archivos, movil::iphone_ver, movil::iphone_guardar, movil::iphone_whatsapp,
            #[cfg(not(windows))]
            secciones::listar_copias,
            #[cfg(not(windows))]
            secciones::borrar_copias,
            #[cfg(not(windows))]
            secciones::estado_copias,
            #[cfg(not(windows))]
            secciones::crear_copia,
            #[cfg(not(windows))]
            secciones::medir_copias,
            secciones::devolver,
            secciones::buscar_restos,
            secciones::quitar_restos,
            #[cfg(not(windows))]
            secciones::buscar_virus,
            #[cfg(not(windows))]
            secciones::quitar_virus,
            #[cfg(windows)]
            secciones::estado_defensa,
            #[cfg(windows)]
            secciones::analizar_defensa,
            #[cfg(windows)]
            secciones::abrir_seguridad,
            #[cfg(feature = "prueba")]
            proteger_prueba,
            #[cfg(feature = "prueba")]
            engorda
        ])
        .setup(|_app| {
            if let Ok(d) = _app.path().app_data_dir() {
                let _ = ::iphone::telefono::PIEZA_PROPIA.set(d.join("pieza-iphone"));
            }
            // En portátiles pequeños la ventana no cabe y la barra de tareas taparía los botones.
            #[cfg(windows)]
            if let Some(v) = _app.get_webview_window("main") {
                if let (Ok(Some(m)), Ok(t)) = (v.current_monitor(), v.outer_size()) {
                    let sitio = m.work_area().size;
                    if t.width > sitio.width || t.height > sitio.height {
                        let _ = v.maximize();
                    }
                }
            }
            Ok(())
        })
        .on_page_load(|_vista, _carga| {
            #[cfg(feature = "prueba")]
            if _carga.event() == tauri::webview::PageLoadEvent::Finished {
                #[cfg(not(windows))]
                let guion = include_str!("../../../pruebas/recorrido.js");
                #[cfg(windows)]
                let guion = include_str!("../../../pruebas/recorrido_win.js");
                let otro = std::env::var_os("CLEANBOX_GUION").and_then(|r| std::fs::read_to_string(r).ok());
                _vista.eval(otro.as_deref().unwrap_or(guion)).expect("no se pudo lanzar la prueba");
            }
        })
        .build(tauri::generate_context!())
        .expect("no se pudo abrir CleanBOX")
        .run(|app, ev| {
            // En macOS cerrar la ventana no cierra la app: aquí sí, para no quedar en segundo plano.
            if let tauri::RunEvent::WindowEvent { event: tauri::WindowEvent::Destroyed, .. } = ev {
                app.exit(0);
            }
            if let tauri::RunEvent::Exit = ev {
                secciones::olvidar_si_toca(app);
            }
        });
}
