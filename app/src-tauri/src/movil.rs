//! El iPhone conectado por cable. Solo borra `iphone_limpiar`, y solo lo que se acaba de enseñar en pantalla.
use crate::{anotar_en, aparte, casa, casa_falsa, Res};
use ::iphone::almacen::Almacen;
use ::iphone::limpieza::{self, Accion, Aviso, Medida, Tarea};
use ::iphone::archivos;
use ::iphone::correr;
use ::iphone::telefono::{self, Telefono};
use nucleo::datos::{Limpieza, Tipo};
use nucleo::limpiar::{Estado, Hecho, Modo};
use serde_json::Value;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{ipc::Channel, AppHandle, State};

/// Solo se maneja el iPhone una vez a la vez.
#[derive(Default, Clone)]
pub struct Trabajo(Arc<Marcha>);

#[derive(Default)]
struct Marcha {
    ocupado: Mutex<()>,
    parar: AtomicBool,
    visto: Mutex<Visto>,
}

/// Lo último que se ha leído. No se borra nada que no esté aquí.
#[derive(Default)]
struct Visto {
    /// Nombre de cada app, repetidos incluidos.
    apps: Vec<String>,
    caches: Vec<(String, String)>,
    libre: u64,
    /// Rutas de las fotos y vídeos enseñados.
    archivos: Vec<String>,
}

const OCUPADO: &str = "CleanBOX ya está usando el iPhone. Espera a que termine.";

/// En las pruebas, el iPhone es un archivo de la carpeta falsa: nunca se toca uno de verdad.
fn falso(parte: &str) -> Option<Value> {
    let casa = casa_falsa()?;
    let todo = std::fs::read(casa.join("iphone.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    Some(todo.map_or(Value::Null, |v| v[parte].clone()))
}

fn valor(v: impl serde::Serialize) -> Res<Value> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn iphone_estado() -> Res<Value> {
    match falso("estado") {
        Some(Value::Null) => Ok(serde_json::json!({ "paso": "sin_cable", "ios": null })),
        Some(v) => Ok(v),
        None => aparte(|| valor(correr(telefono::estado())?)).await,
    }
}

#[tauri::command]
pub async fn iphone_confiar() -> Res<()> {
    if casa_falsa().is_some() { Ok(()) } else { aparte(|| correr(telefono::confiar())?).await }
}

#[tauri::command]
pub async fn iphone_modo() -> Res<()> {
    if casa_falsa().is_some() { Ok(()) } else { aparte(|| correr(telefono::ensenar_modo())?).await }
}

/// Descarga la pieza de Apple. Solo cuando el usuario lo pide.
#[tauri::command]
pub async fn iphone_pieza() -> Res<()> {
    if casa_falsa().is_some() { Ok(()) } else { aparte(|| correr(telefono::bajar_pieza())?).await }
}

/// Abre Ajustes en el iPhone y lee el espacio de cada app. `null` si se ha parado.
#[tauri::command]
pub async fn iphone_analizar(trabajo: State<'_, Trabajo>, canal: Channel<Value>) -> Res<Value> {
    if let Some(v) = falso("almacen") {
        if v.is_null() {
            return Err("No encuentro ningún iPhone conectado por cable.".into());
        }
        let apps = v["apps"].as_array().into_iter().flatten().filter_map(|a| a["nombre"].as_str().map(String::from)).collect();
        let mut visto = trabajo.0.visto.lock().map_err(|e| e.to_string())?;
        visto.apps = apps;
        visto.libre = v["libre"].as_u64().unwrap_or(0);
        return Ok(v);
    }
    let m = trabajo.0.clone();
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| OCUPADO)?;
        m.parar.store(false, Ordering::Relaxed);
        correr(async {
            let mut t = Telefono::conectar().await?;
            let r = t.leer_almacen(&m.parar, |a| {
                let _ = canal.send(serde_json::to_value(a).unwrap_or_default());
            }).await;
            let _ = t.inicio().await;
            t.cerrar().await;
            let r: Option<Almacen> = r?;
            if let Some(a) = &r {
                let mut visto = m.visto.lock().map_err(|e| e.to_string())?;
                visto.apps = a.apps.iter().map(|a| a.nombre.clone()).collect();
                visto.libre = a.libre;
            }
            valor(r)
        })?
    })
    .await
}

#[tauri::command]
pub fn iphone_parar(trabajo: State<'_, Trabajo>) {
    trabajo.0.parar.store(true, Ordering::Relaxed);
}

/// Las apps instaladas que se saben vaciar. No abre ninguna.
#[tauri::command]
pub async fn iphone_caches(trabajo: State<'_, Trabajo>) -> Res<Value> {
    let recuerda = |m: &Marcha, v: Vec<(String, String)>| m.visto.lock().map(|mut x| x.caches = v).map_err(|e| e.to_string());
    let m = trabajo.0.clone();
    if let Some(mut v) = falso("caches") {
        let de = |c: &Value, k: &str| c[k].as_str().unwrap_or_default().to_string();
        recuerda(&m, v.as_array().into_iter().flatten().map(|c| (de(c, "id"), de(c, "nombre"))).collect())?;
        for c in v.as_array_mut().into_iter().flatten() {
            c["bytes"] = Value::Null;
        }
        return Ok(v);
    }
    aparte(move || {
        let v = correr(limpieza::conocidas())??;
        recuerda(&m, v.iter().map(|c| (c.id.clone(), c.nombre.clone())).collect())?;
        valor(v)
    })
    .await
}

/// Entra en las apps elegidas y lee lo que ocupa su caché. No borra. `null` si se ha parado.
#[tauri::command]
pub async fn iphone_medir(trabajo: State<'_, Trabajo>, ids: Vec<String>, marcha: Channel<String>) -> Res<Value> {
    let m = trabajo.0.clone();
    if let Some(v) = falso("caches") {
        return Ok(v.as_array().into_iter().flatten().filter(|c| ids.iter().any(|i| c["id"] == i.as_str())).cloned().collect());
    }
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| OCUPADO)?;
        m.parar.store(false, Ordering::Relaxed);
        let r: Option<Vec<Medida>> = correr(async {
            let mut t = Telefono::conectar().await?;
            let r = limpieza::medir(&mut t, &ids, &m.parar, |n| {
                let _ = marcha.send(n.to_string());
            })
            .await;
            let _ = t.inicio().await;
            t.cerrar().await;
            r
        })??;
        valor(r)
    })
    .await
}

/// Las fotos y vídeos que más ocupan, con su miniatura. Solo lee por cable. `null` si se ha parado.
#[tauri::command]
pub async fn iphone_archivos(trabajo: State<'_, Trabajo>, marcha: Channel<usize>) -> Res<Value> {
    use base64::Engine;
    let m = trabajo.0.clone();
    let recuerda = |m: &Marcha, v: &Value| {
        let rutas = v["mayores"].as_array().into_iter().flatten().filter_map(|a| a["ruta"].as_str().map(String::from)).collect();
        m.visto.lock().map(|mut x| x.archivos = rutas).map_err(|e| e.to_string())
    };
    if let Some(v) = falso("archivos") {
        recuerda(&m, &v)?;
        return Ok(v);
    }
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| OCUPADO)?;
        m.parar.store(false, Ordering::Relaxed);
        let r = correr(async {
            let Some(c) = archivos::leer(&m.parar, |n| {
                let _ = marcha.send(n);
            })
            .await?
            else {
                return Ok::<_, String>(None);
            };
            let rutas: Vec<String> = c.mayores.iter().map(|a| a.ruta.clone()).collect();
            // Sin miniaturas la lista sirve igual.
            let minis = archivos::miniaturas(&rutas).await.unwrap_or_default();
            Ok(Some((c, minis)))
        })??;
        let Some((c, minis)) = r else { return Ok(Value::Null) };
        let mut v = valor(c)?;
        for (a, mini) in v["mayores"].as_array_mut().into_iter().flatten().zip(minis) {
            a["mini"] = mini.map(|b| base64::engine::general_purpose::STANDARD.encode(b)).into();
        }
        recuerda(&m, &v)?;
        Ok(v)
    })
    .await
}

/// Un sitio libre para la copia. Si ya está ahí con otro nombre igual, añade un número: nunca pisa nada.
fn sitio(carpeta: &Path, nombre: &str) -> PathBuf {
    let (base, ext) = nombre.rsplit_once('.').unwrap_or((nombre, ""));
    (2..).map(|n| if n == 2 { nombre.to_string() } else { format!("{base} ({}).{ext}", n - 1) }).map(|n| carpeta.join(n)).find(|r| !r.exists()).unwrap_or_default()
}

async fn copia(trabajo: &Trabajo, ruta: String, carpeta: PathBuf, marcha: Channel<u64>) -> Res<Option<PathBuf>> {
    let m = trabajo.0.clone();
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| OCUPADO)?;
        m.parar.store(false, Ordering::Relaxed);
        if !m.visto.lock().map_err(|e| e.to_string())?.archivos.contains(&ruta) {
            return Err("Ya no está en la lista. Actualízala.".into());
        }
        std::fs::create_dir_all(&carpeta).map_err(|e| format!("No puedo guardar la copia: {e}"))?;
        let destino = sitio(&carpeta, ruta.rsplit('/').next().unwrap_or("copia"));
        if casa_falsa().is_some() {
            std::fs::write(&destino, "copia de prueba").map_err(|e| e.to_string())?;
            return Ok(Some(destino));
        }
        let bien = correr(archivos::copiar(&ruta, &destino, &m.parar, |n| {
            let _ = marcha.send(n);
        }))??;
        Ok(bien.then_some(destino))
    })
    .await
}

/// Lo trae a una carpeta temporal y lo abre. La copia anterior se borra al abrir otra.
#[tauri::command]
pub async fn iphone_ver(trabajo: State<'_, Trabajo>, ruta: String, marcha: Channel<u64>) -> Res<()> {
    let carpeta = casa_falsa().unwrap_or_else(std::env::temp_dir).join("cleanbox-iphone");
    let _ = std::fs::remove_dir_all(&carpeta);
    match copia(&trabajo, ruta, carpeta, marcha).await? {
        Some(r) => crate::secciones::abrir_archivo(&r),
        None => Ok(()),
    }
}

/// Guarda una copia en Descargas y la señala. Falso si se ha parado.
#[tauri::command]
pub async fn iphone_guardar(app: AppHandle, trabajo: State<'_, Trabajo>, ruta: String, marcha: Channel<u64>) -> Res<bool> {
    use tauri::Manager;
    let descargas = match casa_falsa() {
        Some(c) => c.join("Downloads"),
        None => app.path().download_dir().map_err(|e| e.to_string())?,
    };
    match copia(&trabajo, ruta, descargas.join("Fotos del iPhone"), marcha).await? {
        Some(r) => crate::secciones::senalar(&r).map(|()| true),
        None => Ok(false),
    }
}

/// Deja WhatsApp abierto en Libera espacio y dice cuánto ocupan sus archivos grandes. No borra. `null` si se ha parado.
#[tauri::command]
pub async fn iphone_whatsapp(trabajo: State<'_, Trabajo>) -> Res<Value> {
    if let Some(v) = falso("whatsapp") {
        return Ok(v);
    }
    let m = trabajo.0.clone();
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| OCUPADO)?;
        m.parar.store(false, Ordering::Relaxed);
        correr(async {
            let mut t = Telefono::conectar().await?;
            let r = limpieza::whatsapp(&mut t, &m.parar).await;
            t.cerrar().await;
            valor(r?)
        })?
    })
    .await
}

fn apuntar(tarea: &Tarea, nombre: &str, r: Result<u64, String>) -> Hecho {
    let nombre = match tarea.accion {
        Accion::Quitar => format!("{nombre}, conservando sus datos"),
        Accion::Eliminar => format!("{nombre}, con sus datos"),
        Accion::Cache => format!("{nombre}, caché"),
    };
    match r {
        Ok(bytes) => Hecho { nombre, bytes, estado: Estado::Hecho, ..Default::default() },
        Err(m) => Hecho { nombre, estado: Estado::Omitido, motivo: Some(m), ..Default::default() },
    }
}

/// Hace seguido lo confirmado. `marcha` dice lo que está haciendo.
#[tauri::command]
pub async fn iphone_limpiar(app: AppHandle, trabajo: State<'_, Trabajo>, tareas: Vec<Tarea>, entiendo: bool, canal: Channel<Hecho>, marcha: Channel<String>) -> Res<Limpieza> {
    if tareas.iter().any(|t| t.accion == Accion::Eliminar) && !entiendo {
        return Err("Falta confirmar que entiendes que se perderán los datos de esas apps.".into());
    }
    let m = trabajo.0.clone();
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| OCUPADO)?;
        m.parar.store(false, Ordering::Relaxed);
        let (libre_antes, nombres) = {
            let v = m.visto.lock().map_err(|e| e.to_string())?;
            let mut nombres = vec![];
            for t in &tareas {
                nombres.push(if t.accion == Accion::Cache {
                    v.caches.iter().find(|c| c.0 == t.nombre).map(|c| c.1.clone()).ok_or("Vuelve a medir el iPhone: lo marcado ha cambiado.")?
                } else if v.apps.iter().filter(|a| **a == t.nombre).count() == 1 {
                    t.nombre.clone()
                } else {
                    return Err(format!("No puedo saber con seguridad cuál es «{}». Vuelve a analizar el iPhone.", t.nombre));
                });
            }
            (v.libre, nombres)
        };
        let nombre = |t: &Tarea| tareas.iter().position(|x| x == t).map_or(t.nombre.clone(), |i| nombres[i].clone());
        let ahora = Cell::new(libre_antes);
        anotar_en(&casa(&app)?, Tipo::Apps, Modo::Definitivo, true, &canal, || Ok(ahora.get()), |hecho| {
            if casa_falsa().is_some() {
                return limpiar_falso(&tareas, &m.parar, &ahora, |t, r| hecho(apuntar(t, &nombre(t), r)));
            }
            correr(async {
                let mut t = Telefono::conectar().await?;
                let r = limpieza::limpiar(&mut t, &tareas, &m.parar, |a| match a {
                    Aviso::Va(que) => {
                        let _ = marcha.send(que);
                        Ok(())
                    }
                    Aviso::Hecho(t, r) => hecho(apuntar(&t, &nombre(&t), r)),
                })
                .await;
                let _ = t.inicio().await;
                t.cerrar().await;
                if let Some(n) = r? {
                    // Si solo se ha vaciado una caché sin analizar antes, no se sabía cuánto había.
                    ahora.set(n);
                }
                Ok(())
            })?
        })
    })
    .await
}

/// En las pruebas se cambia el archivo del iPhone inventado. "fijas" son las que no deja quitar.
fn limpiar_falso(tareas: &[Tarea], parar: &AtomicBool, ahora: &Cell<u64>, mut hecho: impl FnMut(&Tarea, Result<u64, String>) -> Res<()>) -> Res<()> {
    let ruta = casa_falsa().ok_or("sin carpeta de prueba")?.join("iphone.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&ruta).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    for t in tareas {
        std::thread::sleep(std::time::Duration::from_millis(400));
        if parar.load(Ordering::Relaxed) {
            hecho(t, Err("Parado antes de tocarla.".into()))?;
            continue;
        }
        let (lista, clave) = if t.accion == Accion::Cache { ("/caches", "id") } else { ("/almacen/apps", "nombre") };
        if v["fijas"].as_array().into_iter().flatten().any(|f| f == &t.nombre) {
            hecho(t, Err("El iPhone no deja eliminarla.".into()))?;
            continue;
        }
        let xs = v.pointer_mut(lista).and_then(Value::as_array_mut).ok_or("iPhone de prueba mal hecho")?;
        let i = xs.iter().position(|a| a[clave] == t.nombre.as_str()).ok_or("no está")?;
        let bytes = xs[i]["bytes"].as_u64().unwrap_or(0);
        if t.accion == Accion::Cache { xs[i]["bytes"] = 0.into() } else { xs.remove(i); }
        ahora.set(ahora.get() + bytes);
        hecho(t, Ok(bytes))?;
    }
    v["almacen"]["libre"] = ahora.get().into();
    std::fs::write(&ruta, v.to_string()).map_err(|e| e.to_string())
}
