//! Archivos grandes, Apps, Segundo plano y Time Machine.
//! Las pantallas solo mandan el identificador de algo que ya se les enseñó.
use crate::{anotar, aparte, cambiar, casa, casa_falsa, con_sistema, corta, turno, Res};
use nucleo::apps::{self, App};
#[cfg(not(windows))]
use nucleo::apps::Resto;
use nucleo::archivos::{self, Archivo};
use nucleo::datos::{Datos, Limpieza, Preferencias, Recuerdo, Tipo};
use nucleo::limpiar::{quitar_uno, Estado, Hecho, Modo};
#[cfg(not(windows))]
use nucleo::limpiar::{sin_enlaces, Huella};
use nucleo::medir::medir;
use nucleo::meta::canonica;
use nucleo::permisos::{self, Estado as Acceso, Permiso, PERMISOS};
use nucleo::procesos::{self, Programa};
use nucleo::proteger::{self as proteccion, Proteccion};
use nucleo::devolver::{self, Fallo};
use nucleo::huerfanos::{self, Huerfano};
#[cfg(not(windows))]
use nucleo::{copias, virus};
use nucleo::{duplicados, sistema, mapa, papelera, proyectos};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::{ipc::Channel, AppHandle, Manager};

// Dentro de este módulo para que use lo común. Las órdenes que comparten nombre las ve igual la pantalla.
#[cfg(windows)]
#[path = "secciones_win.rs"]
mod win;
#[cfg(windows)]
pub use win::*;

/// Se busca desde aquí; la pantalla filtra por encima sin volver a buscar.
const GRANDE_MIN: u64 = 50_000_000;

/// Lo último que se enseñó en cada sección.
#[derive(Default)]
pub struct Vistos {
    archivos: Mutex<HashMap<String, Archivo>>,
    #[cfg(not(windows))]
    apps: Mutex<HashMap<String, (App, Vec<Resto>)>>,
    #[cfg(windows)]
    apps: Mutex<HashMap<String, win::Programada>>,
    programas: Mutex<HashMap<String, Programa>>,
    proyectos: Mutex<HashMap<String, proyectos::Proyecto>>,
    duplicados: Mutex<Vec<duplicados::Grupo>>,
    mapa: Mutex<Option<mapa::Nodo>>,
    papelera: Mutex<HashMap<String, papelera::Cosa>>,
    huerfanos: Mutex<HashMap<String, Huerfano>>,
    #[cfg(not(windows))]
    amenazas: Mutex<HashMap<String, Amenaza>>,
    #[cfg(not(windows))]
    limpios: Mutex<virus::Limpios>,
}

fn tomar<T>(m: &Mutex<T>) -> Res<MutexGuard<'_, T>> {
    m.lock().map_err(|e| e.to_string())
}

fn clave(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn quien(ruta: &Path, casa: &Path, ps: &[Proteccion]) -> Option<String> {
    proteccion::de_ruta(ruta, casa, ps).map(|p| format!("La protege «{}», de tus ajustes.", p.nombre))
}

fn protecciones(casa: &Path) -> Res<Vec<Proteccion>> {
    Ok(Datos::en(casa).preferencias()?.protecciones())
}

fn sin_confirmar(modo: Modo, entiendo: bool) -> Res<()> {
    if modo == Modo::Definitivo && !entiendo {
        return Err("Falta confirmar que entiendes que no se puede deshacer.".into());
    }
    Ok(())
}

fn omitido(nombre: &str, motivo: String) -> Hecho {
    Hecho { nombre: nombre.into(), bytes: 0, estado: Estado::Omitido, motivo: Some(motivo), ..Default::default() }
}

// ---------- Archivos grandes

#[derive(Serialize)]
pub struct Encontrado {
    id: String,
    nombre: String,
    /// Carpeta que lo contiene, abreviada.
    donde: String,
    carpeta: &'static str,
    bytes: u64,
    modificado: i64,
    /// Cuándo se abrió por última vez, si el sistema lo ha apuntado.
    abierto: Option<i64>,
    /// La fecha más reciente que se conoce: abrirlo, cambiarlo o llegar a su carpeta.
    ultimo: i64,
    biblioteca: bool,
    nube: bool,
    protegida: Option<String>,
}

#[derive(Serialize)]
pub struct Encontrados {
    archivos: Vec<Encontrado>,
    sin_permiso: Vec<&'static str>,
}

#[tauri::command]
pub async fn buscar_archivos(app: AppHandle) -> Res<Encontrados> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let b = archivos::buscar(&casa, GRANDE_MIN);
        #[cfg(windows)]
        let recientes = nucleo::uso::Recientes::leer(&casa);
        let lista = b
            .archivos
            .iter()
            .map(|a| {
                let r = &a.huella.ruta;
                #[cfg(not(windows))]
                let (abierto, llega) = sistema::uso_de_archivo(r);
                #[cfg(windows)]
                let (abierto, llega) = (std::fs::symlink_metadata(r).ok().and_then(|m| recientes.de(r, m.len())), None);
                let creado = std::fs::symlink_metadata(r).ok().and_then(|m| m.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
                Encontrado {
                    id: clave(r),
                    nombre: r.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    donde: r.parent().map(|p| corta(&casa, p)).unwrap_or_default(),
                    carpeta: a.carpeta,
                    bytes: a.bytes,
                    modificado: a.modificado,
                    abierto,
                    ultimo: [abierto, llega, creado].into_iter().flatten().fold(a.modificado, i64::max),
                    biblioteca: a.biblioteca,
                    nube: sistema::en_icloud(r),
                    protegida: quien(r, &casa, &ps),
                }
            })
            .collect();
        let vistos = app.state::<Vistos>();
        *tomar(&vistos.archivos)? = b.archivos.into_iter().map(|a| (clave(&a.huella.ruta), a)).collect();
        Ok(Encontrados { archivos: lista, sin_permiso: b.sin_permiso })
    })
    .await
}

#[tauri::command]
pub async fn quitar_archivos(app: AppHandle, ids: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(modo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.archivos)?;
        anotar(&casa, Tipo::Archivos, modo, &canal, |hecho| {
            for id in &ids {
                let Some(a) = lista.remove(id) else { continue };
                let nombre = a.huella.ruta.file_name().unwrap_or_default().to_string_lossy();
                hecho(con_sistema(&casa, |s| quitar_uno(&nombre, &a.huella, &ps, modo, s, &|r| archivos::permitida(&casa, r))))?;
            }
            Ok(())
        })
    })
    .await
}

// ---------- Apps

#[cfg(not(windows))]
fn raices(casa: &Path) -> Vec<PathBuf> {
    let mut v = vec![casa.join("Applications")];
    if casa_falsa().is_none() {
        v.push("/Applications".into());
    }
    v
}

#[cfg(not(windows))]
#[derive(Serialize)]
pub struct Instalada {
    id: String,
    /// Segundos desde 1970. macOS no siempre lo sabe.
    ultimo_uso: Option<i64>,
    nombre: String,
    con_finder: bool,
    avisos: Vec<String>,
    para: Option<String>,
    protegida: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Tamano {
    id: String,
    bytes: u64,
}

#[cfg(not(windows))]
/// Devuelve la lista enseguida. Los tamaños se piden aparte porque tardan más.
#[tauri::command]
pub async fn listar_apps(app: AppHandle) -> Res<Vec<Instalada>> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let sistema = if casa_falsa().is_some() { casa.clone() } else { "/".into() };
        let v = apps::listar(&raices(&casa), &sistema);
        let lista = v
            .iter()
            .map(|a| Instalada {
                ultimo_uso: sistema::ultimo_uso(&a.huella.ruta),
                id: clave(&a.huella.ruta),
                nombre: a.nombre.clone(),
                con_finder: a.con_finder,
                avisos: a.avisos.clone(),
                para: a.para.clone(),
                protegida: quien(&a.huella.ruta, &casa, &ps),
            })
            .collect();
        let vistos = app.state::<Vistos>();
        *tomar(&vistos.apps)? = v.into_iter().map(|a| (clave(&a.huella.ruta), (a, vec![]))).collect();
        Ok(lista)
    })
    .await
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn medir_apps(app: AppHandle, canal: Channel<Tamano>) -> Res<()> {
    aparte(move || {
        let vistos = app.state::<Vistos>();
        let ids: Vec<String> = tomar(&vistos.apps)?.keys().cloned().collect();
        for id in ids {
            let bytes = medir(Path::new(&id)).bytes;
            canal.send(Tamano { id, bytes }).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
}

#[derive(Serialize)]
pub struct DetalleApp {
    tipo: Option<&'static str>,
    fabricante: Option<String>,
    version: Option<String>,
    ultimo_uso: Option<i64>,
    donde: String,
}

#[cfg(not(windows))]
fn conocida(app: &AppHandle, id: &str) -> Res<App> {
    let vistos = app.state::<Vistos>();
    let a = tomar(&vistos.apps)?.get(id).map(|(a, _)| a.clone());
    a.ok_or_else(|| "Esa app ya no está en la lista. Actualízala.".into())
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn detalle_app(app: AppHandle, id: String) -> Res<DetalleApp> {
    aparte(move || {
        let r = conocida(&app, &id)?.huella.ruta;
        let d = apps::detalle(&r);
        Ok(DetalleApp { tipo: d.tipo, fabricante: d.fabricante, version: d.version, ultimo_uso: d.ultimo_uso, donde: corta(&casa(&app)?, &r) })
    })
    .await
}

#[cfg(not(windows))]
/// Abre el navegador con el nombre de la app. Solo cuando lo pide el usuario: CleanBOX no se conecta.
#[tauri::command]
pub async fn buscar_app(app: AppHandle, id: String) -> Res<()> {
    aparte(move || {
        let a = conocida(&app, &id)?;
        let q: String = format!("{} app Mac para qué sirve", a.nombre)
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") })
            .collect();
        abrir(&[&format!("https://duckduckgo.com/?q={q}")])
    })
    .await
}

#[cfg(not(windows))]
#[derive(Serialize)]
pub struct RestoVisto {
    id: String,
    donde: String,
    bytes: u64,
    datos: bool,
}

#[cfg(not(windows))]
#[derive(Serialize)]
pub struct Preparada {
    nombre: String,
    bytes: u64,
    /// `false` si ya la has quitado desde Finder y solo quedan sus restos.
    existe: bool,
    con_finder: bool,
    avisos: Vec<String>,
    impedimento: Option<String>,
    restos: Vec<RestoVisto>,
    /// Hay otra copia de la misma app: sus archivos se siguen usando.
    otra_copia: bool,
}

#[cfg(not(windows))]
fn existe(a: &App) -> bool {
    a.huella.ruta.symlink_metadata().is_ok()
}

#[cfg(not(windows))]
fn frena(a: &App, casa: &Path, ps: &[Proteccion]) -> Option<String> {
    quien(&a.huella.ruta, casa, ps).or_else(|| {
        let abierta = procesos::app_abierta(&a.huella.ruta);
        abierta.then(|| format!("{} está abierta. Ciérrala para poder quitarla.", a.nombre))
    })
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn preparar_app(app: AppHandle, id: String) -> Res<Preparada> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.apps)?;
        let (a, _) = lista.get(&id).ok_or("Esa app ya no está en la lista. Actualízala.")?.clone();
        let otra_copia = a.id.is_some() && lista.iter().any(|(k, (b, _))| *k != id && b.id == a.id && existe(b));
        let restos: Vec<Resto> = match &a.id {
            Some(i) if !otra_copia => {
                apps::restos(&casa, i).into_iter().filter(|r| proteccion::de_ruta(&r.huella.ruta, &casa, &ps).is_none()).collect()
            }
            _ => vec![],
        };
        let p = Preparada {
            nombre: a.nombre.clone(),
            bytes: medir(&a.huella.ruta).bytes,
            existe: existe(&a),
            con_finder: a.con_finder,
            avisos: a.avisos.clone(),
            impedimento: frena(&a, &casa, &ps),
            restos: restos
                .iter()
                .map(|r| RestoVisto {
                    id: clave(&r.huella.ruta),
                    donde: corta(&casa, &r.huella.ruta),
                    bytes: medir(&r.huella.ruta).bytes,
                    datos: r.datos,
                })
                .collect(),
            otra_copia,
        };
        lista.insert(id, (a, restos));
        Ok(p)
    })
    .await
}

#[cfg(not(windows))]
/// Quita la app y después los restos elegidos. Si la app no se va, los restos no se tocan.
#[tauri::command]
pub async fn desinstalar_app(app: AppHandle, id: String, restos: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(modo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.apps)?;
        let (a, suyos) = lista.get(&id).ok_or("Esa app ya no está en la lista. Actualízala.")?.clone();
        if existe(&a) && a.con_finder {
            return Err("macOS pide tu contraseña para quitar esta app. Hazlo desde Finder.".into());
        }
        let l = anotar(&casa, Tipo::Apps, modo, &canal, |hecho| {
            if existe(&a) {
                let vale = |r: &Path| r.extension().is_some_and(|e| e == "app") && raices(&casa).iter().any(|b| sin_enlaces(b, r));
                let h = if let Some(m) = frena(&a, &casa, &ps) {
                    omitido(&a.nombre, m)
                } else if modo == Modo::Definitivo && !apps::borrable(&a.huella.ruta) {
                    omitido(&a.nombre, "macOS no deja borrarla entera. Prueba con la Papelera.".into())
                } else {
                    con_sistema(&casa, |s| quitar_uno(&a.nombre, &a.huella, &ps, modo, s, &vale))
                };
                let quitada = h.estado == Estado::Hecho;
                hecho(h)?;
                if !quitada {
                    return Ok(());
                }
            }
            let i = a.id.as_deref().unwrap_or_default();
            for r in suyos.iter().filter(|r| restos.contains(&clave(&r.huella.ruta))) {
                let vale = |p: &Path| apps::restos(&casa, i).iter().any(|x| x.huella.ruta == p);
                hecho(con_sistema(&casa, |s| quitar_uno(&corta(&casa, &r.huella.ruta), &r.huella, &ps, modo, s, &vale)))?;
            }
            Ok(())
        })?;
        if !existe(&a) {
            lista.remove(&id);
        }
        Ok(l)
    })
    .await
}

// ---------- Restos de apps que ya no están

#[derive(Serialize)]
pub struct HuerfanoVisto {
    id: String,
    nombre: String,
    bytes: u64,
    datos: bool,
    tocado: i64,
    donde: Vec<String>,
    protegida: Option<String>,
}

#[cfg(not(windows))]
fn huerfanos_de(casa: &Path) -> Res<Vec<Huerfano>> {
    let mut ids: Vec<String> = apps::listar(&raices(casa), Path::new("/")).into_iter().flat_map(|a| [a.id.unwrap_or_default(), a.nombre]).filter(|i| !i.is_empty()).collect();
    if casa_falsa().is_none() {
        ids.extend(huerfanos::instaladas(Path::new(huerfanos::MDFIND))?);
        // Lo que está abierto o se abre solo también tiene dueño.
        ids.extend(procesos::programas(Path::new("/")).into_iter().map(|p| p.nombre));
        ids.extend(["/Library/LaunchDaemons", "/Library/LaunchAgents", "/Library/PrivilegedHelperTools"].iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|l| l.flatten()).map(|e| e.file_name().to_string_lossy().trim_end_matches(".plist").to_string()));
    }
    Ok(huerfanos::buscar(casa, &ids))
}

/// Los que CleanBOX ha visto instalados o ha ayudado a quitar, y ya no están.
#[cfg(windows)]
fn huerfanos_de(casa: &Path) -> Res<Vec<Huerfano>> {
    let hay = win::apuntadas(casa);
    if hay.is_empty() {
        return Err("Windows no da la lista de programas instalados, y sin ella no se puede saber qué sobra.".into());
    }
    let datos = Datos::en(casa);
    let mut vistos = datos.recordar_vistos(&hay)?;
    let quitadas = datos.historial()?.into_iter().filter(|l| l.tipo == Tipo::Apps && !l.iphone).flat_map(|l| l.hechos).filter(|h| h.estado == Estado::Hecho);
    vistos.extend(quitadas.map(|h| nucleo::datos::Visto { nombre: h.nombre, ..Default::default() }));
    Ok(huerfanos::buscar(casa, &vistos, &hay))
}

#[tauri::command]
pub async fn buscar_restos(app: AppHandle) -> Res<Vec<HuerfanoVisto>> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let v = huerfanos_de(&casa)?;
        let mut lista: Vec<HuerfanoVisto> = v
            .iter()
            .map(|h| HuerfanoVisto {
                id: h.id.clone(),
                nombre: h.nombre.clone(),
                bytes: h.restos.iter().map(|r| medir(&r.huella.ruta).bytes).sum(),
                datos: h.restos.iter().any(|r| r.datos),
                tocado: h.tocado,
                donde: h.restos.iter().map(|r| corta(&casa, &r.huella.ruta)).collect(),
                protegida: h.restos.iter().find_map(|r| quien(&r.huella.ruta, &casa, &ps)),
            })
            .collect();
        lista.sort_by_key(|h| std::cmp::Reverse(h.bytes));
        *tomar(&app.state::<Vistos>().huerfanos)? = v.into_iter().map(|h| (h.id.clone(), h)).collect();
        Ok(lista)
    })
    .await
}

#[tauri::command]
pub async fn quitar_restos(app: AppHandle, ids: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(modo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        // Se vuelve a mirar: puede que la app se haya instalado de nuevo mientras tanto.
        let siguen = huerfanos_de(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.huerfanos)?;
        anotar(&casa, Tipo::Restos, modo, &canal, |hecho| {
            for id in &ids {
                let Some(h) = lista.remove(id) else { continue };
                for r in &h.restos {
                    let nombre = corta(&casa, &r.huella.ruta);
                    let vale = |p: &Path| siguen.iter().any(|s| s.id == *id && s.restos.iter().any(|x| x.huella.ruta == p));
                    hecho(con_sistema(&casa, |s| quitar_uno(&nombre, &r.huella, &ps, modo, s, &vale)))?;
                }
            }
            Ok(())
        })
    })
    .await
}

// ---------- Virus

#[cfg(not(windows))]
/// Algo que se puede quitar desde la lista.
struct Amenaza {
    nombre: String,
    /// El virus. `None` si solo se quita que se abra solo.
    cosa: Option<Huella>,
    /// Lo que hace que macOS lo abra solo.
    fichas: Vec<Huella>,
}

#[cfg(not(windows))]
#[derive(Serialize)]
pub struct AmenazaVista {
    id: String,
    nombre: String,
    donde: String,
    bytes: u64,
    /// Coincide con una regla. Si no, solo es raro.
    conocido: bool,
    motivos: Vec<String>,
    se_abre_solo: bool,
    /// macOS pide la contraseña: hay que quitarlo desde Finder.
    con_finder: bool,
    protegida: Option<String>,
}

#[cfg(not(windows))]
#[derive(Serialize)]
pub struct Revision {
    reglas: usize,
    fecha: i64,
    mirados: usize,
    sin_leer: usize,
    /// Carpetas en las que macOS no deja mirar.
    no: Vec<&'static str>,
    lista: Vec<AmenazaVista>,
}

#[cfg(not(windows))]
fn carpetas_de_arranque(casa: &Path) -> Vec<PathBuf> {
    let mut v = vec![casa.join("Library/LaunchAgents")];
    if casa_falsa().is_none() {
        v.extend(["/Library/LaunchAgents".into(), "/Library/LaunchDaemons".into()]);
    }
    v
}

#[cfg(not(windows))]
fn con_finder(ruta: &Path) -> bool {
    !ruta.parent().is_some_and(apps::escribible) || (ruta.is_dir() && !apps::escribible(ruta))
}

#[cfg(not(windows))]
fn huella_de(ruta: &Path) -> Option<Huella> {
    if ruta.is_dir() { Huella::de(ruta) } else { Huella::exacta(ruta) }
}

#[cfg(not(windows))]
/// Solo lee. Las reglas son las de Apple; con un usuario falso, las que haya en su carpeta.
#[tauri::command]
pub async fn buscar_virus(app: AppHandle, canal: Channel<u64>) -> Res<Revision> {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let falsa = casa_falsa().is_some();
        let reglas = if falsa { virus::cargar(&[casa.join("reglas")], 1)? } else { virus::cargar(&virus::REGLAS.map(PathBuf::from), virus::REGLAS_MIN)? };
        let arranques = virus::arranques(&carpetas_de_arranque(&casa));
        let dentro = raiz(&casa);
        let archivos = arranques
            .iter()
            .flat_map(|a| a.programas.iter().cloned().chain([a.ficha.clone()]))
            .chain(procesos::abiertos())
            .filter(|p| p.starts_with(&dentro) && !virus::del_sistema(p) && !soy_yo(&virus::conjunto(p)))
            .collect();
        let descargas = puede("descargas");
        let lugares = virus::Lugares { apps: raices(&casa), sueltos: if descargas { vec![casa.join("Downloads")] } else { vec![] }, archivos };
        let (vistos, fin) = (AtomicU64::new(0), AtomicBool::new(false));
        let estado = app.state::<Vistos>();
        let mut limpios = tomar(&estado.limpios)?;
        let informe = std::thread::scope(|s| {
            s.spawn(|| {
                while !fin.load(Relaxed) {
                    let _ = canal.send(vistos.load(Relaxed));
                    std::thread::sleep(std::time::Duration::from_millis(300));
                }
            });
            let i = virus::buscar(&lugares, &reglas, &mut limpios, &vistos);
            fin.store(true, Relaxed);
            i
        });
        let mut lista = Vec::new();
        let mut amenazas = HashMap::new();
        for h in &informe.hallazgos {
            let fichas: Vec<Huella> = arranques.iter().filter(|a| a.ficha != h.ruta && a.programas.iter().any(|p| p.starts_with(&h.ruta))).filter_map(|a| Huella::exacta(&a.ficha)).collect();
            let Some(cosa) = huella_de(&h.ruta) else { continue };
            let nombre = apps::nombre(&h.ruta);
            lista.push(AmenazaVista {
                id: clave(&h.ruta),
                nombre: nombre.clone(),
                donde: corta(&casa, &h.ruta),
                bytes: medir(&h.ruta).bytes,
                conocido: true,
                motivos: vec![format!("Coincide con {}", h.reglas.join(", "))],
                se_abre_solo: !fichas.is_empty(),
                con_finder: con_finder(&h.ruta),
                protegida: quien(&h.ruta, &casa, &ps),
            });
            amenazas.insert(clave(&h.ruta), Amenaza { nombre, cosa: Some(cosa), fichas });
        }
        for a in &arranques {
            // Si ya sale como virus, no se repite.
            if informe.hallazgos.iter().any(|h| h.ruta == a.ficha || a.programas.iter().any(|p| p.starts_with(&h.ruta))) {
                continue;
            }
            let motivos = virus::sospechas(a, &casa, &virus::sin_firma);
            let (false, Some(ficha)) = (motivos.is_empty(), Huella::exacta(&a.ficha)) else { continue };
            lista.push(AmenazaVista {
                id: clave(&a.ficha),
                nombre: a.nombre.clone(),
                donde: corta(&casa, a.programas.iter().find(|p| !virus::del_sistema(p)).unwrap_or(&a.ficha)),
                bytes: medir(&a.ficha).bytes,
                conocido: false,
                motivos,
                se_abre_solo: true,
                con_finder: con_finder(&a.ficha),
                protegida: a.programas.iter().chain([&a.ficha]).find_map(|p| quien(p, &casa, &ps)),
            });
            amenazas.insert(clave(&a.ficha), Amenaza { nombre: a.nombre.clone(), cosa: None, fichas: vec![ficha] });
        }
        *tomar(&app.state::<Vistos>().amenazas)? = amenazas;
        Ok(Revision { reglas: reglas.cuantas, fecha: reglas.fecha, mirados: informe.mirados, sin_leer: informe.sin_leer, no: if descargas { vec![] } else { vec!["Descargas"] }, lista })
    })
    .await
}

#[cfg(not(windows))]
const PIDE_CLAVE: &str = "macOS pide la contraseña de administrador. Pulsa «Ver en Finder» y llévalo tú a la Papelera.";

#[cfg(not(windows))]
/// Quita primero lo que lo abre solo, después lo cierra y al final lo quita: así no vuelve a arrancar a mitad.
#[tauri::command]
pub async fn quitar_virus(app: AppHandle, ids: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(modo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.amenazas)?;
        if !ids.iter().any(|i| lista.contains_key(i)) {
            return Err("Ya no está en la lista. Busca otra vez.".into());
        }
        let vale = |r: &Path| !virus::del_sistema(r) && r.parent().is_some_and(|p| p != Path::new("/")) && sin_enlaces(if r.starts_with(&casa) { &casa } else { Path::new("/") }, r);
        anotar(&casa, Tipo::Virus, modo, &canal, |hecho| {
            for id in &ids {
                let Some(a) = lista.remove(id) else { continue };
                if let Some(m) = a.cosa.iter().chain(&a.fichas).find_map(|h| quien(&h.ruta, &casa, &ps)) {
                    hecho(omitido(&a.nombre, m))?;
                    continue;
                }
                for f in &a.fichas {
                    let nombre = corta(&casa, &f.ruta);
                    if con_finder(&f.ruta) {
                        hecho(omitido(&nombre, PIDE_CLAVE.into()))?;
                        continue;
                    }
                    if casa_falsa().is_none() && f.sigue_igual() {
                        procesos::no_abrir_solo(&f.ruta);
                    }
                    hecho(con_sistema(&casa, |s| quitar_uno(&nombre, f, &ps, modo, s, &vale)))?;
                }
                let Some(c) = &a.cosa else { continue };
                if con_finder(&c.ruta) {
                    hecho(omitido(&a.nombre, PIDE_CLAVE.into()))?;
                    continue;
                }
                // Si ya no es lo que se analizó, no se cierra nada.
                let cerrado = !c.sigue_igual() || !vale(&c.ruta) || procesos::detener(&c.ruta);
                let mut h = con_sistema(&casa, |s| quitar_uno(&a.nombre, c, &ps, modo, s, &vale));
                if !cerrado && h.estado == Estado::Hecho {
                    h.motivo = Some("No he podido cerrarlo del todo. Reinicia el Mac y busca otra vez.".into());
                }
                hecho(h)?;
            }
            Ok(())
        })
    })
    .await
}

// ---------- Deshacer

#[derive(Serialize)]
pub struct Devuelto {
    historial: Vec<Limpieza>,
    bien: usize,
    fallos: Vec<(String, String)>,
}

/// Devuelve a su sitio lo que una limpieza mandó a la Papelera: todo, o solo la línea `cual`.
#[tauri::command]
pub async fn devolver(app: AppHandle, momento: u64, cual: Option<usize>) -> Res<Devuelto> {
    aparte(move || {
        let casa = casa(&app)?;
        let _turno = turno()?;
        let datos = Datos::en(&casa);
        let mut bases = vec![casa.clone()];
        #[cfg(not(windows))]
        if casa_falsa().is_none() {
            bases.push("/Applications".into());
        }
        // En Windows lo borrado puede venir de cualquier disco.
        #[cfg(windows)]
        bases.extend(if casa_falsa().is_none() { nucleo::discos::todos() } else { nucleo::discos::otros(&casa) });
        let (mut bien, mut fallos) = (0, vec![]);
        datos.corregir(momento, |l| {
            for (_, h) in l.hechos.iter_mut().enumerate().filter(|(n, h)| cual.map_or(true, |c| c == *n) && !h.idas.is_empty()) {
                let mut perdidos = 0;
                h.idas.retain(|i| match devolver::devolver(&casa, &bases, i) {
                    Ok(()) => {
                        bien += 1;
                        false
                    }
                    Err(Fallo::Perdido) => {
                        perdidos += 1;
                        fallos.push((h.nombre.clone(), if cfg!(windows) { "Ya no está en la Papelera de reciclaje." } else { "Ya no está en la Papelera." }.to_string()));
                        false
                    }
                    Err(Fallo::Ahora(m)) => {
                        fallos.push((h.nombre.clone(), m));
                        true
                    }
                });
                h.devuelto = h.idas.is_empty() && perdidos == 0;
            }
        })?;
        Ok(Devuelto { historial: datos.historial()?, bien, fallos })
    })
    .await
}

// ---------- Segundo plano

#[derive(Serialize)]
pub struct Abierto {
    id: String,
    nombre: String,
    donde: String,
    es_app: bool,
    memoria: u64,
    al_cerrar: String,
    protegida: Option<String>,
}

#[derive(Serialize)]
pub struct Abiertos {
    equipo: Option<procesos::Memoria>,
    programas: Vec<Abierto>,
}

/// Con un usuario falso no se ven los programas de verdad.
fn raiz(casa: &Path) -> PathBuf {
    if casa_falsa().is_some() {
        casa.to_path_buf()
    } else if cfg!(windows) {
        // Cualquier disco: toda ruta empieza por la vacía.
        PathBuf::new()
    } else {
        "/".into()
    }
}

fn soy_yo(ruta: &Path) -> bool {
    // En Windows la misma ruta puede llegar con otras mayúsculas.
    let real = if cfg!(windows) { canonica(ruta).unwrap_or_else(|_| ruta.into()) } else { ruta.into() };
    std::env::current_exe().and_then(|e| canonica(&e)).is_ok_and(|e| e.starts_with(&real))
}

#[tauri::command]
pub async fn programas(app: AppHandle) -> Res<Abiertos> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let v = procesos::programas(&raiz(&casa));
        let avisos = apps::avisos_al_cerrar();
        let lista = v
            .iter()
            .map(|p| Abierto {
                id: clave(&p.ruta),
                nombre: p.nombre.clone(),
                donde: corta(&casa, &p.ruta),
                es_app: p.es_app,
                memoria: p.memoria,
                al_cerrar: apps::al_cerrar(&p.ruta, p.es_app, &avisos),
                protegida: if soy_yo(&p.ruta) { Some("Es esta app. Se libera al cerrarla.".into()) } else { quien(&p.ruta, &casa, &ps) },
            })
            .collect();
        let vistos = app.state::<Vistos>();
        *tomar(&vistos.programas)? = v.into_iter().map(|p| (clave(&p.ruta), p)).collect();
        Ok(Abiertos { equipo: procesos::memoria_equipo(), programas: lista })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Cierre {
    Cerrado,
    /// No se ha cerrado: quizá pregunta si quieres guardar.
    Sigue,
    /// Se cerró y algo lo ha vuelto a abrir.
    Reabierto,
}

#[tauri::command]
pub async fn cerrar_programa(app: AppHandle, id: String) -> Res<Cierre> {
    aparte(move || {
        let casa = casa(&app)?;
        let vistos = app.state::<Vistos>();
        let p = tomar(&vistos.programas)?.get(&id).cloned().ok_or("Ese programa ya no está en la lista. Actualízala.")?;
        if soy_yo(&p.ruta) {
            return Err("Es CleanBOX. Ciérrala desde su ventana.".into());
        }
        if let Some(m) = quien(&p.ruta, &casa, &protecciones(&casa)?) {
            return Err(m);
        }
        if !procesos::cerrar(&p) {
            return Ok(Cierre::Sigue);
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        let vuelve = procesos::app_abierta(&p.ruta);
        Ok(if vuelve { Cierre::Reabierto } else { Cierre::Cerrado })
    })
    .await
}

// ---------- Time Machine

#[cfg(not(windows))]
fn tmutil(casa: &Path) -> PathBuf {
    if casa_falsa().is_some() { casa.join("tmutil") } else { copias::TMUTIL.into() }
}

#[cfg(not(windows))]
fn montadas(casa: &Path) -> PathBuf {
    if casa_falsa().is_some() { casa.join("mount") } else { copias::MOUNT.into() }
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn listar_copias(app: AppHandle) -> Res<Vec<String>> {
    aparte(move || copias::listar(&tmutil(&casa(&app)?))).await
}

#[cfg(not(windows))]
#[derive(Serialize)]
pub struct EstadoCopias {
    automaticas: Option<bool>,
    discos: Vec<String>,
    en_uso: Vec<String>,
    ultima: Option<i64>,
    base: Vec<String>,
    leido: bool,
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn estado_copias(app: AppHandle) -> Res<EstadoCopias> {
    aparte(move || {
        let casa = casa(&app)?;
        let defaults = if casa_falsa().is_some() { casa.join("defaults") } else { "/usr/bin/defaults".into() };
        let e = copias::estado(&tmutil(&casa), &defaults);
        Ok(EstadoCopias { automaticas: e.automaticas, discos: e.discos, en_uso: copias::en_uso(&montadas(&casa)), ultima: e.ultima, base: e.base, leido: e.leido })
    })
    .await
}

#[cfg(not(windows))]
/// Lo que se liberaría borrando estas copias. `None` si macOS no lo dice.
fn liberan(casa: &Path, fechas: &[String]) -> Option<u64> {
    if casa_falsa().is_some() {
        // En las pruebas, 1 GB cada una y medio más por cada pareja seguida.
        let todas: Vec<_> = copias::listar(&tmutil(casa)).ok()?.into_iter().zip(1..).collect();
        return copias::liberan(&todas, fechas, &|a, b| Some((b - a + 1) * 1_000_000_000 + (b - a) * 500_000_000));
    }
    copias::liberan(&copias::numeros(Path::new(copias::DISKUTIL)), fechas, &copias::ocupan)
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn medir_copias(app: AppHandle, fechas: Vec<String>) -> Res<Option<u64>> {
    aparte(move || Ok(liberan(&casa(&app)?, &fechas))).await
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn crear_copia(app: AppHandle) -> Res<String> {
    aparte(move || copias::crear(&tmutil(&casa(&app)?))).await
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn borrar_copias(app: AppHandle, fechas: Vec<String>, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(Modo::Definitivo, entiendo)?;
        let casa = casa(&app)?;
        anotar(&casa, Tipo::Copias, Modo::Definitivo, &canal, |hecho| {
            for f in &fechas {
                // Se mide justo antes: lo que compartía con la anterior ya cuenta en esta.
                let bytes = liberan(&casa, std::slice::from_ref(f)).unwrap_or(0);
                hecho(match copias::borrar(&tmutil(&casa), &montadas(&casa), f) {
                    Ok(()) => Hecho { nombre: f.clone(), bytes, estado: Estado::Hecho, ..Default::default() },
                    Err(m) => omitido(f, m),
                })?;
            }
            Ok(())
        })
    })
    .await
}

// ---------- Abrir Finder y Ajustes

#[cfg(not(windows))]
fn abrir(args: &[&str]) -> Res<()> {
    if casa_falsa().is_some() {
        return Ok(());
    }
    let e = std::process::Command::new("/usr/bin/open").args(args).status().map_err(|e| e.to_string())?;
    if e.success() { Ok(()) } else { Err("macOS no ha podido abrirlo.".into()) }
}

/// Con el programa que use para eso, como al hacer doble clic.
#[cfg(not(windows))]
pub fn abrir_archivo(r: &Path) -> Res<()> {
    abrir(&[r.to_str().ok_or("Ruta rara")?])
}

#[cfg(not(windows))]
pub fn abrir_web(url: &str) -> Res<()> {
    abrir(&[url])
}

/// Dónde está una app de la lista o, en Mac, algo que ha salido en Virus.
#[cfg(not(windows))]
fn de_apps(vistos: &Vistos, id: &str) -> Res<Option<PathBuf>> {
    let esta = tomar(&vistos.apps)?.contains_key(id) || tomar(&vistos.amenazas)?.contains_key(id);
    Ok(esta.then(|| id.into()))
}

#[cfg(not(windows))]
pub(crate) fn senalar(ruta: &Path) -> Res<()> {
    abrir(&["-R", &ruta.to_string_lossy()])
}

/// Señala en Finder, o en el Explorador de archivos, algo de las listas.
#[tauri::command]
pub async fn ver_en_finder(app: AppHandle, id: String) -> Res<()> {
    aparte(move || {
        let vistos = app.state::<Vistos>();
        if let Some(r) = de_apps(&vistos, &id)? {
            return senalar(&r);
        }
        let conocido = tomar(&vistos.archivos)?.contains_key(&id)
            || tomar(&vistos.proyectos)?.contains_key(&id)
            || tomar(&vistos.duplicados)?.iter().flat_map(|g| &g.copias).any(|c| clave(&c.huella.ruta) == id)
            || tomar(&vistos.mapa)?.as_ref().is_some_and(|m| en_mapa(m, Path::new(&id)).is_some());
        if !conocido {
            return Err("Ya no está en la lista. Actualízala.".into());
        }
        senalar(Path::new(&id))
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    Arranque,
    Carpetas,
    Copias,
    Disco,
    Musica,
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn abrir_ajustes(panel: Panel) -> Res<()> {
    aparte(move || {
        abrir(&[match panel {
            Panel::Arranque => "x-apple.systempreferences:com.apple.LoginItems-Settings.extension",
            Panel::Carpetas => "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders",
            Panel::Disco => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
            Panel::Musica => "x-apple.systempreferences:com.apple.preference.security?Privacy_Media",
            Panel::Copias => "x-apple.systempreferences:com.apple.Time-Machine-Settings.extension",
        }])
    })
    .await
}

#[derive(Serialize)]
pub struct Permisos {
    total: Acceso,
    carpetas: Vec<Carpeta>,
}

#[derive(Serialize)]
pub struct Carpeta {
    id: &'static str,
    nombre: &'static str,
    estado: Acceso,
}

/// En las pruebas, los permisos dados son las líneas de un archivo del usuario falso.
fn estado(p: &Permiso) -> Acceso {
    if LIBRE {
        return Acceso::Permitido;
    }
    let Some(c) = casa_falsa() else {
        return if permisos::acceso_total() == Acceso::Permitido { Acceso::Permitido } else { p.estado() };
    };
    let dados = std::fs::read_to_string(c.join("permisos")).unwrap_or_default();
    if dados.lines().any(|l| l == p.id) { Acceso::Permitido } else { Acceso::SinPedir }
}

/// Windows no pide permiso para las carpetas del usuario.
const LIBRE: bool = cfg!(windows);

pub fn puede(id: &str) -> bool {
    LIBRE || PERMISOS.iter().any(|p| p.id == id && estado(p) == Acceso::Permitido)
}

fn leer_permisos() -> Permisos {
    Permisos {
        total: if LIBRE { Acceso::Permitido } else if casa_falsa().is_some() { Acceso::Denegado } else { permisos::acceso_total() },
        carpetas: PERMISOS.iter().map(|p| Carpeta { id: p.id, nombre: p.nombre, estado: estado(p) }).collect(),
    }
}

fn dados(p: &Permisos) -> Vec<String> {
    let total = (p.total == Acceso::Permitido).then(|| "disco".to_string());
    p.carpetas.iter().filter(|c| c.estado == Acceso::Permitido).map(|c| c.id.to_string()).chain(total).collect()
}

/// Lee los permisos y los apunta, para poder decir cuáles se pierden al actualizar.
fn notar_permisos(app: &AppHandle) -> Res<Permisos> {
    let p = leer_permisos();
    let ahora = dados(&p);
    if Datos::en(&casa(app)?).preferencias()?.dados != ahora {
        cambiar(app, |x| x.dados = ahora)?;
    }
    Ok(p)
}

#[tauri::command]
pub async fn permisos(app: AppHandle) -> Res<Permisos> {
    aparte(move || notar_permisos(&app)).await
}

#[derive(Serialize)]
pub struct Perdido {
    id: String,
    nombre: &'static str,
}

/// Si la app se ha actualizado desde la última vez, los permisos que macOS ha dejado de darle.
#[tauri::command]
pub async fn novedades(app: AppHandle) -> Res<Option<Vec<Perdido>>> {
    aparte(move || {
        let d = Datos::en(&casa(&app)?);
        let usada = d.preferencias()? != Preferencias::default() || !d.historial()?.is_empty();
        let ahora = dados(&leer_permisos());
        let mut r = None;
        cambiar(&app, |p| r = p.al_abrir(env!("CARGO_PKG_VERSION"), usada, ahora))?;
        // Solo la primera vez que se abre cada versión: después, lo que haya lo ha decidido el usuario.
        if r.is_some() && casa_falsa().is_none() {
            permisos::renovar_total(&casa(&app)?);
        }
        Ok(r.map(|v| {
            let nombre = |id: &str| PERMISOS.iter().find(|p| p.id == id).map_or("Acceso total al disco", |p| p.nombre);
            v.into_iter().map(|id| Perdido { nombre: nombre(&id), id }).collect()
        }))
    })
    .await
}

/// Hace que macOS pregunte por las carpetas pedidas que aún no se han decidido, una detrás de otra.
#[tauri::command]
pub async fn pedir_permisos(app: AppHandle, ids: Vec<String>) -> Res<Permisos> {
    aparte(move || {
        let casa = casa(&app)?;
        for p in PERMISOS.iter().filter(|p| ids.iter().any(|i| i == p.id) && estado(p) != Acceso::Permitido) {
            if casa_falsa().is_some() {
                let f = casa.join("permisos");
                let antes = std::fs::read_to_string(&f).unwrap_or_default();
                std::fs::write(&f, format!("{antes}{}\n", p.id)).map_err(|e| e.to_string())?;
            } else {
                p.pedir(&casa);
            }
        }
        notar_permisos(&app)
    })
    .await
}

#[tauri::command]
pub fn recordar_permisos(app: AppHandle, valor: Recuerdo) -> Res<Preferencias> {
    cambiar(&app, |p| p.permisos = Some(valor))
}

/// Las pantallas piden `inicio` también después de cada limpieza: ahí no toca olvidar nada.
pub fn olvidar_al_abrir(app: &AppHandle) {
    static UNA: std::sync::Once = std::sync::Once::new();
    UNA.call_once(|| olvidar_si_toca(app));
}

/// Al abrir y al cerrar, si el usuario eligió dar los permisos solo mientras usa la app.
pub fn olvidar_si_toca(app: &AppHandle) {
    let Ok(casa) = casa(app) else { return };
    if !Datos::en(&casa).preferencias().is_ok_and(|p| p.permisos == Some(Recuerdo::Sesion)) {
        return;
    }
    if casa_falsa().is_some() {
        let _ = std::fs::remove_file(casa.join("permisos"));
    } else {
        permisos::olvidar();
    }
}

// ---------- Proyectos

#[derive(Serialize)]
pub struct ProyectoVisto {
    id: String,
    nombre: String,
    donde: String,
    bytes: u64,
    /// Nombre de cada carpeta que se quitaría.
    carpetas: Vec<String>,
    explica: Vec<&'static str>,
    tocado: i64,
    avisos: Vec<String>,
    protegida: Option<String>,
}

#[derive(Serialize)]
pub struct Proyectos {
    proyectos: Vec<ProyectoVisto>,
    sin_permiso: Vec<String>,
}

fn ultimo(r: &Path) -> String {
    r.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

#[tauri::command]
pub async fn buscar_proyectos(app: AppHandle) -> Res<Proyectos> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let b = proyectos::buscar(&casa);
        let lista = b
            .proyectos
            .iter()
            .map(|p| {
                let mut explica: Vec<&'static str> = p.carpetas.iter().map(|c| c.explica).collect();
                explica.sort_unstable();
                explica.dedup();
                let mut avisos = p.avisos.clone();
                if sistema::en_icloud(&p.ruta) {
                    avisos.push(format!("Está en {}: también se quitará de tus otros dispositivos.", if cfg!(windows) { "OneDrive" } else { "iCloud" }));
                }
                ProyectoVisto {
                    id: clave(&p.ruta),
                    nombre: ultimo(&p.ruta),
                    donde: corta(&casa, &p.ruta),
                    bytes: p.bytes(),
                    carpetas: p.carpetas.iter().map(|c| ultimo(&c.huella.ruta)).collect(),
                    explica,
                    tocado: p.tocado,
                    avisos,
                    protegida: p.carpetas.iter().find_map(|c| quien(&c.huella.ruta, &casa, &ps)),
                }
            })
            .collect();
        let vistos = app.state::<Vistos>();
        *tomar(&vistos.proyectos)? = b.proyectos.into_iter().map(|p| (clave(&p.ruta), p)).collect();
        Ok(Proyectos { proyectos: lista, sin_permiso: b.sin_permiso })
    })
    .await
}

#[tauri::command]
pub async fn quitar_proyectos(app: AppHandle, ids: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(modo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.proyectos)?;
        anotar(&casa, Tipo::Proyectos, modo, &canal, |hecho| {
            for id in &ids {
                let Some(p) = lista.remove(id) else { continue };
                for c in &p.carpetas {
                    let nombre = format!("{}/{}", ultimo(&p.ruta), ultimo(&c.huella.ruta));
                    hecho(con_sistema(&casa, |s| quitar_uno(&nombre, &c.huella, &ps, modo, s, &|r| proyectos::permitida(&casa, r))))?;
                }
            }
            Ok(())
        })
    })
    .await
}

// ---------- Duplicados

/// Por debajo de esto, revisar copias da más trabajo que espacio.
const COPIA_MIN: u64 = 1_000_000;

#[derive(Serialize)]
pub struct CopiaVista {
    id: String,
    nombre: String,
    donde: String,
    modificado: i64,
    comparte: bool,
    nube: bool,
    protegida: Option<String>,
}

#[derive(Serialize)]
pub struct GrupoVisto {
    bytes: u64,
    sobra: u64,
    copias: Vec<CopiaVista>,
}

#[derive(Serialize)]
pub struct Duplicados {
    grupos: Vec<GrupoVisto>,
    sin_permiso: Vec<&'static str>,
}

#[tauri::command]
pub async fn buscar_duplicados(app: AppHandle) -> Res<Duplicados> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let b = duplicados::buscar(&casa, COPIA_MIN);
        let grupos = b
            .grupos
            .iter()
            .map(|g| GrupoVisto {
                bytes: g.bytes,
                sobra: g.sobra(),
                copias: g
                    .copias
                    .iter()
                    .map(|c| {
                        let r = &c.huella.ruta;
                        CopiaVista {
                            id: clave(r),
                            nombre: ultimo(r),
                            donde: r.parent().map(|p| corta(&casa, p)).unwrap_or_default(),
                            modificado: c.modificado,
                            comparte: c.comparte,
                            nube: sistema::en_icloud(r),
                            protegida: quien(r, &casa, &ps),
                        }
                    })
                    .collect(),
            })
            .collect();
        *tomar(&app.state::<Vistos>().duplicados)? = b.grupos;
        Ok(Duplicados { grupos, sin_permiso: b.sin_permiso })
    })
    .await
}

/// Nunca quita la última copia: antes de cada una compara el archivo entero con otro que se queda.
#[tauri::command]
pub async fn quitar_duplicados(app: AppHandle, ids: Vec<String>, modo: Modo, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(modo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut grupos = tomar(&vistos.duplicados)?;
        anotar(&casa, Tipo::Duplicados, modo, &canal, |hecho| {
            for g in grupos.iter_mut() {
                let (fuera, quedan): (Vec<_>, Vec<_>) = g.copias.drain(..).partition(|c| ids.contains(&clave(&c.huella.ruta)));
                for c in fuera {
                    let nombre = ultimo(&c.huella.ruta);
                    let otra = quedan.iter().any(|q| q.huella.sigue_igual() && duplicados::iguales(&q.huella.ruta, &c.huella.ruta).unwrap_or(false));
                    hecho(if otra {
                        con_sistema(&casa, |s| quitar_uno(&nombre, &c.huella, &ps, modo, s, &|r| archivos::permitida(&casa, r)))
                    } else {
                        omitido(&nombre, "No queda otra copia igual. Busca otra vez.".into())
                    })?;
                }
                g.copias = quedan;
            }
            Ok(())
        })
    })
    .await
}

// ---------- Mapa del disco

fn en_mapa<'a>(n: &'a mapa::Nodo, ruta: &Path) -> Option<&'a mapa::Nodo> {
    if n.ruta == ruta {
        return Some(n);
    }
    n.hijos.iter().filter(|h| !h.ruta.as_os_str().is_empty() && ruta.starts_with(&h.ruta)).find_map(|h| en_mapa(h, ruta))
}

/// Mira todo el disco del usuario y guarda el resultado, para pasear por él sin volver a leer.
#[tauri::command]
pub async fn mirar_disco(app: AppHandle, canal: Channel<u64>) -> Res<Crece> {
    aparte(move || {
        let casa = casa(&app)?;
        let total = LIBRE || casa_falsa().is_none() && permisos::acceso_total() == Acceso::Permitido;
        let mut saltar = vec![casa.join(mapa::NUBE)];
        if !total {
            saltar.extend(mapa::DELICADAS.iter().map(|r| casa.join(r)));
            if !puede("musica") {
                saltar.extend(mapa::MULTIMEDIA.iter().map(|r| casa.join(r)));
            }
            for (id, carpeta) in [("escritorio", "Desktop"), ("documentos", "Documents"), ("descargas", "Downloads")] {
                if !puede(id) {
                    saltar.push(casa.join(carpeta));
                }
            }
        }
        let vistos = std::sync::atomic::AtomicU64::new(0);
        let fin = std::sync::atomic::AtomicBool::new(false);
        let m = mapa::Mirada { saltar: &saltar, vistos: &vistos };
        let otros = nucleo::discos::otros(&casa);
        let hijos: Vec<mapa::Nodo> = std::thread::scope(|s| {
            s.spawn(|| {
                while !fin.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = canal.send(vistos.load(std::sync::atomic::Ordering::Relaxed));
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            });
            let mut v = Vec::new();
            v.extend(otros.iter().filter_map(|d| Some(mapa::Nodo { nombre: nombre_disco(d), ..mapa::mirar(d, &m)? })).collect::<Vec<_>>());
            v.extend(mapa::mirar(&casa, &m).map(|n| mapa::Nodo { nombre: "Tu usuario".into(), ..n }));
            if casa_falsa().is_none() {
                #[cfg(not(windows))]
                v.extend(mapa::mirar(Path::new("/Applications"), &m).map(|n| mapa::Nodo { nombre: "Apps".into(), ..n }));
                #[cfg(windows)]
                v.extend(win::de_programas().into_iter().filter_map(|(nombre, r)| Some(mapa::Nodo { nombre: nombre.into(), ..mapa::mirar(&r, &m)? })));
            }
            fin.store(true, std::sync::atomic::Ordering::Relaxed);
            v
        });
        let e = nucleo::espacio::espacio(&casa).map_err(|e| e.to_string())?;
        let usado = e.total.saturating_sub(e.libre);
        // Lo que falta por explicar es solo del disco principal: los demás se han mirado enteros.
        let (fuera, mio) = hijos.iter().fold((0, 0), |(f, m), h| if otros.contains(&h.ruta) { (f + h.bytes, m) } else { (f, m + h.bytes) });
        let mut raiz = mapa::Nodo { nombre: EQUIPO.into(), bytes: usado.max(mio) + fuera, hijos, ..Default::default() };
        raiz.hijos.push(mapa::Nodo { nombre: RESTO.into(), bytes: usado.saturating_sub(mio), ..Default::default() });
        raiz.hijos.sort_by_key(|h| std::cmp::Reverse(h.bytes));
        let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let antes = Datos::en(&casa).comparar_foto(mapa::foto(&raiz.hijos, ahora))?;
        let minimo = if casa_falsa().is_some() { 20_000_000 } else { CRECE_MIN };
        let crece = Crece {
            desde: antes.as_ref().map(|a| a.momento),
            trozos: antes.iter().flat_map(|a| mapa::crecido(&raiz.hijos, a, minimo)).take(8).map(|(n, mas)| {
                let (explica, seccion) = mapa::conocida(&casa, &n.ruta);
                Crecido { id: clave(&n.ruta), nombre: n.nombre.clone(), donde: n.ruta.parent().map(|p| corta(&casa, p)).unwrap_or_default(), mas, explica, seccion }
            }).collect(),
        };
        *tomar(&app.state::<Vistos>().mapa)? = Some(raiz);
        Ok(crece)
    })
    .await
}

/// `D:\` -> "Disco D:"
pub fn nombre_disco(d: &Path) -> String {
    format!("Disco {}", d.to_string_lossy().trim_end_matches('\\'))
}

const EQUIPO: &str = if cfg!(windows) { "Este equipo" } else { "Este Mac" };
const RESTO: &str = if cfg!(windows) { "Windows y lo demás" } else { "macOS y lo demás" };
/// Menos que esto entre dos días es lo normal.
const CRECE_MIN: u64 = 200_000_000;

#[derive(Serialize)]
pub struct Crece {
    /// Con qué día se compara. `None` la primera vez.
    desde: Option<i64>,
    trozos: Vec<Crecido>,
}

#[derive(Serialize)]
pub struct Crecido {
    id: String,
    nombre: String,
    donde: String,
    mas: u64,
    explica: &'static str,
    seccion: &'static str,
}

#[derive(Serialize)]
pub struct Trozo {
    /// Vacío si no es una carpeta concreta.
    id: String,
    nombre: String,
    bytes: u64,
    dentro: bool,
    sin_medir: bool,
    explica: &'static str,
    seccion: &'static str,
}

#[derive(Serialize)]
pub struct Vista {
    nombre: String,
    donde: String,
    bytes: u64,
    /// De "Este Mac" hasta aquí, para volver atrás.
    camino: Vec<(String, String)>,
    trozos: Vec<Trozo>,
}

#[tauri::command]
pub fn ver_disco(app: AppHandle, id: String) -> Res<Vista> {
    let casa = casa(&app)?;
    let vistos = app.state::<Vistos>();
    let mapa = tomar(&vistos.mapa)?;
    let raiz = mapa.as_ref().ok_or("Primero hay que mirar el disco.")?;
    let n = en_mapa(raiz, Path::new(&id)).ok_or("Esa carpeta ya no está en el mapa. Actualízalo.")?;
    let mut camino = vec![(String::new(), raiz.nombre.clone())];
    let mut pasos: Vec<&Path> = n.ruta.ancestors().filter(|a| !a.as_os_str().is_empty()).collect();
    pasos.reverse();
    camino.extend(pasos.into_iter().filter_map(|a| en_mapa(raiz, a)).map(|x| (clave(&x.ruta), if x.ruta.parent() == Some(casa.as_path()) { apps::nombre(&x.ruta) } else { x.nombre.clone() })));
    let mut trozos: Vec<Trozo> = n
        .hijos
        .iter()
        .map(|h| {
            let (explica, seccion) = if h.nombre == RESTO && h.ruta.as_os_str().is_empty() && cfg!(windows) {
                ("Windows, otros usuarios y lo que CleanBOX no puede mirar.", "")
            } else if h.nombre == RESTO && h.ruta.as_os_str().is_empty() {
                ("El sistema, las copias de Time Machine de este disco y lo que CleanBOX no puede mirar.", "tm")
            } else {
                mapa::conocida(&casa, &h.ruta)
            };
            // "Escritorio" en vez de "Desktop", como en Finder.
            let nombre = if h.ruta.parent() == Some(casa.as_path()) { apps::nombre(&h.ruta) } else { h.nombre.clone() };
            Trozo { id: clave(&h.ruta), nombre, bytes: h.bytes, dentro: !h.hijos.is_empty(), sin_medir: h.sin_medir, explica, seccion }
        })
        .collect();
    let resto = n.bytes.saturating_sub(trozos.iter().map(|t| t.bytes).sum());
    if resto >= 1_000_000 && !n.ruta.as_os_str().is_empty() {
        trozos.push(Trozo { id: String::new(), nombre: "Cosas pequeñas".into(), bytes: resto, dentro: false, sin_medir: false, explica: "Todo lo que ocupa menos de 20 MB, sumado.", seccion: "" });
    }
    Ok(Vista { nombre: n.nombre.clone(), donde: if n.ruta.as_os_str().is_empty() { String::new() } else { corta(&casa, &n.ruta) }, bytes: n.bytes, camino, trozos })
}

// ---------- Papelera

#[derive(Serialize)]
pub struct EnPapelera {
    id: String,
    nombre: String,
    bytes: u64,
    protegida: Option<String>,
}

fn mirar_papelera(casa: &Path) -> Option<Vec<papelera::Cosa>> {
    // Sin acceso total ni se intenta: macOS no pregunta, solo lo niega.
    if !LIBRE && casa_falsa().is_none() && permisos::acceso_total() != Acceso::Permitido {
        return None;
    }
    papelera::mirar(casa)
}

/// `None` si macOS no deja mirar dentro.
/// En la Papelera de Windows los archivos cambian de nombre: también cuenta el que tenían.
fn en_papelera(c: &papelera::Cosa, casa: &Path, ps: &[Proteccion]) -> Option<String> {
    quien(&c.huella.ruta, casa, ps).or_else(|| quien(Path::new(&c.nombre), casa, ps))
}

#[tauri::command]
pub async fn ver_papelera(app: AppHandle) -> Res<Option<Vec<EnPapelera>>> {
    aparte(move || {
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let Some(v) = mirar_papelera(&casa) else { return Ok(None) };
        let lista = v.iter().map(|c| EnPapelera { id: clave(&c.huella.ruta), nombre: c.nombre.clone(), bytes: c.bytes, protegida: en_papelera(c, &casa, &ps) }).collect();
        *tomar(&app.state::<Vistos>().papelera)? = v.into_iter().map(|c| (clave(&c.huella.ruta), c)).collect();
        Ok(Some(lista))
    })
    .await
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn abrir_papelera(app: AppHandle) -> Res<()> {
    aparte(move || abrir(&[&casa(&app)?.join(".Trash").to_string_lossy()])).await
}

/// Elimina solo lo elegido de la Papelera.
#[tauri::command]
pub async fn quitar_de_papelera(app: AppHandle, ids: Vec<String>, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(Modo::Definitivo, entiendo)?;
        let casa = casa(&app)?;
        let ps = protecciones(&casa)?;
        let vistos = app.state::<Vistos>();
        let mut lista = tomar(&vistos.papelera)?;
        if !ids.iter().any(|id| lista.contains_key(id)) {
            return Err("Ya no está en la lista. Actualízala.".into());
        }
        anotar(&casa, Tipo::Papelera, Modo::Definitivo, &canal, |hecho| {
            for id in &ids {
                let Some(c) = lista.remove(id) else { continue };
                if let Some(m) = en_papelera(&c, &casa, &ps) {
                    hecho(omitido(&c.nombre, m))?;
                    continue;
                }
                #[cfg(windows)]
                let pareja = papelera::pareja(&c.huella.ruta);
                let h = con_sistema(&casa, |s| quitar_uno(&c.nombre, &c.huella, &ps, Modo::Definitivo, s, &|r| papelera::dentro(&casa, r)));
                // Sin su ficha, Windows seguiría enseñando en la Papelera algo que ya no está.
                #[cfg(windows)]
                if let (Estado::Hecho, Some(p)) = (h.estado, pareja) {
                    let _ = std::fs::remove_file(p);
                }
                hecho(h)?;
            }
            Ok(())
        })
    })
    .await
}

#[tauri::command]
pub async fn vaciar_papelera(app: AppHandle, entiendo: bool, canal: Channel<Hecho>) -> Res<Limpieza> {
    aparte(move || {
        sin_confirmar(Modo::Definitivo, entiendo)?;
        let casa = casa(&app)?;
        let mide = || mirar_papelera(&casa).map(|v| v.iter().map(|c| c.bytes).sum::<u64>());
        let antes = mide();
        let l = anotar(&casa, Tipo::Papelera, Modo::Definitivo, &canal, |hecho| {
            let r = if casa_falsa().is_some() {
                // En las pruebas se aparta, para poder comprobar qué había.
                std::fs::rename(casa.join(".Trash"), casa.join(".Vaciada")).and_then(|()| std::fs::create_dir(casa.join(".Trash"))).map(|()| 1).map_err(|e| e.to_string())
            } else {
                papelera::vaciar()
            };
            let despues = mide().unwrap_or(0);
            hecho(match r {
                Err(e) => omitido("Papelera", e),
                Ok(0) => omitido("Papelera", "Ya estaba vacía.".into()),
                Ok(_) => Hecho {
                    nombre: "Papelera".into(),
                    bytes: antes.unwrap_or(0).saturating_sub(despues),
                    estado: if despues > 0 { Estado::Parcial } else { Estado::Hecho },
                    motivo: (despues > 0).then(|| format!("{} no ha podido quitar todo. Mira qué queda.", if cfg!(windows) { "Windows" } else { "Finder" })),
                    ..Default::default()
                },
            })
        })?;
        if l.hechos.iter().all(|h| h.estado == Estado::Hecho) {
            Datos::en(&casa).olvidar_idas()?;
        }
        Ok(l)
    })
    .await
}
