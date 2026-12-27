//! Lo que borra en el iPhone: apps enteras y cachés. Cada toque pasa por `Telefono::tocar`.
use crate::almacen::{self, Almacen};
use crate::pantalla::{limpio, Como, Pantalla, Parada, Paso};
use crate::telefono::{pausa, Telefono, AJUSTES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};

const INICIO: &str = "com.apple.springboard";

#[derive(Debug, Clone, Deserialize)]
pub struct Ficha {
    pub id: String,
    pub nombre: String,
    pub app: String,
    pub explica: String,
    pasos: Vec<Camino>,
    borra: Boton,
    confirma: Boton,
}

#[derive(Debug, Clone, Deserialize)]
struct Camino {
    boton: String,
    ve: String,
    llega: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Boton {
    boton: String,
    ve: Vec<String>,
}

pub fn fichas() -> Vec<Ficha> {
    #[derive(Deserialize)]
    struct Todo {
        app: Vec<Ficha>,
    }
    toml::from_str::<Todo>(include_str!("../../../catalogo/iphone.toml")).expect("las fichas incluidas en la app son válidas").app
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accion {
    /// Quita la app y deja sus datos en el iPhone.
    Quitar,
    /// Quita la app con sus datos.
    Eliminar,
    /// Vacía la caché de una app. Aquí `nombre` es el id de su ficha.
    Cache,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Tarea {
    pub accion: Accion,
    pub nombre: String,
}

/// Lo medido en una app que sabe vaciar su caché.
#[derive(Debug, Clone, Serialize)]
pub struct Medida {
    pub id: String,
    pub nombre: String,
    pub explica: String,
    pub bytes: Option<u64>,
    pub motivo: Option<String>,
}

#[derive(Debug)]
pub enum Aviso {
    /// Lo que está haciendo ahora.
    Va(String),
    /// Una tarea terminada: los bytes que libera, o por qué no se ha hecho.
    Hecho(Tarea, Result<u64, String>),
}

/// "445.3 MB" o "445,3 MB": cada app usa su separador, siempre para los decimales.
fn cifra(t: &str) -> Option<u64> {
    almacen::bytes(&limpio(t).replace('.', ","))
}

/// La primera cifra suelta de la pantalla es el total.
fn total(p: &Pantalla) -> Option<u64> {
    p.elementos.iter().filter(|e| !e.boton).find_map(|e| cifra(&e.texto))
}

/// De la ficha de una app: "Tamaño de la app, 5, 1 MB".
fn de_ficha(p: &Pantalla, que: &str) -> Option<u64> {
    p.elementos.iter().find_map(|e| almacen::bytes(&limpio(&e.texto).strip_prefix(que)?.strip_prefix(", ")?.replace(", ", ",")))
}

/// El botón de la ficha y la pregunta que tiene que hacer el iPhone después. Son distintas: así no se confunden.
fn preguntas(accion: Accion, nombre: &str) -> (Paso, Paso) {
    let (boton, app, si, ve) = if accion == Accion::Quitar {
        ("Desinstalar app", AJUSTES, "Desinstalar app", vec![format!("Al desinstalar {nombre}, se eliminará la app, pero se conservarán todos los documentos y datos que contiene.")])
    } else {
        ("Eliminar app", INICIO, "Eliminar", vec![format!("¿Quieres eliminar {nombre}?"), "Al eliminar esta app, también se eliminarán sus datos.".into()])
    };
    let ficha = Paso { app: AJUSTES.into(), debe_haber: vec![almacen::TITULO.into(), nombre.into()], boton: boton.into(), como: Como::Exacto };
    (ficha, Paso { app: app.into(), debe_haber: ve, boton: si.into(), como: Como::Exacto })
}

const PARADO: &str = "Parado antes de tocarla.";

fn parado(parar: &AtomicBool) -> Result<(), Parada> {
    if parar.load(Ordering::Relaxed) { Err(Parada::Pedida) } else { Ok(()) }
}

/// Toca una sola vez. Repite solo cuando no ha llegado a tocar: la pantalla puede estar cambiando.
async fn una_vez(t: &mut Telefono, paso: &Paso) -> Result<(), Parada> {
    let mut r = Ok(());
    for _ in 0..8 {
        r = t.tocar(paso).await;
        match r {
            Ok(()) | Err(Parada::Conexion(_) | Parada::Repetido(_) | Parada::Apagado(_)) => return r,
            Err(_) => pausa(400).await,
        }
    }
    r
}

/// Si el iPhone pregunta otra cosa, se cancela y no se toca nada más.
async fn cancelar(t: &mut Telefono) {
    let Ok(p) = t.ver().await else { return };
    let _ = t.tocar(&Paso { app: p.app, debe_haber: vec![], boton: "Cancelar".into(), como: Como::Exacto }).await;
}

/// Toca el botón, espera la pregunta conocida y la acepta.
async fn preguntar(t: &mut Telefono, boton: &Paso, si: &Paso, parar: &AtomicBool) -> Result<(), Parada> {
    parado(parar)?;
    una_vez(t, boton).await?;
    pausa(500).await;
    // Se espera a la pregunta sin tocar nada.
    let mut r = Err(Parada::NoEsta(si.boton.clone()));
    for _ in 0..10 {
        r = t.ver().await?.decidir(si).map(|_| ());
        if r.is_ok() {
            break;
        }
        pausa(400).await;
    }
    let r = match r.and_then(|_| parado(parar)) {
        Ok(()) => una_vez(t, si).await,
        e => e,
    };
    match r {
        Ok(()) => Ok(()),
        Err(e @ Parada::Conexion(_)) => Err(e),
        Err(e) => {
            cancelar(t).await;
            Err(if e == Parada::Pedida { e } else { Parada::OtraPregunta })
        }
    }
}

async fn quitar_app(t: &mut Telefono, tarea: &Tarea, seguir: bool, parar: &AtomicBool) -> Result<u64, Parada> {
    let nombre = &tarea.nombre;
    if !t.abrir_ficha(nombre, seguir, parar).await.map_err(Parada::Otra)? {
        parado(parar)?;
        return Err(Parada::Otra("Ya no aparece en Almacenamiento.".into()));
    }
    let (boton, si) = preguntas(tarea.accion, nombre);
    // La ficha puede tardar en calcular los tamaños y enseñar los botones.
    let mut p = t.ver().await?;
    for _ in 0..8 {
        if p.decidir(&boton).is_ok() && de_ficha(&p, "Documentos y datos").is_some() {
            break;
        }
        pausa(400).await;
        p = t.ver().await?;
    }
    if p.decidir(&boton) == Err(Parada::NoEsta(boton.boton.clone())) {
        let no = if tarea.accion == Accion::Quitar { "El iPhone no ofrece quitarla conservando sus datos." } else { "El iPhone no deja eliminarla." };
        return Err(Parada::Otra(no.into()));
    }
    let app = de_ficha(&p, "Tamaño de la app").unwrap_or(0);
    let datos = de_ficha(&p, "Documentos y datos").unwrap_or(0);
    let antes = t.instaladas().await.map_err(Parada::Conexion)?;
    preguntar(t, &boton, &si, parar).await?;
    // Lo confirma la lista de apps del iPhone, no la pantalla.
    for _ in 0..25 {
        pausa(800).await;
        let ahora: BTreeSet<String> = t.instaladas().await.map_err(Parada::Conexion)?;
        if antes.difference(&ahora).next().is_some() {
            return Ok(if tarea.accion == Accion::Quitar { app } else { app + datos });
        }
    }
    Err(Parada::Otra("El iPhone ha aceptado la orden, pero la app sigue ahí. Compruébalo en el iPhone.".into()))
}

/// Entra en la app hasta donde dice lo que ocupa su caché. `None` si no aparece ninguna cifra.
async fn llegar(t: &mut Telefono, f: &Ficha, parar: &AtomicBool) -> Result<Option<u64>, Parada> {
    t.de_cero(&f.app).await.map_err(Parada::Conexion)?;
    for c in &f.pasos {
        parado(parar)?;
        let paso = Paso { app: f.app.clone(), debe_haber: vec![c.ve.clone()], boton: c.boton.clone(), como: Como::Exacto };
        t.entrar(&paso, &c.llega).await?;
    }
    for _ in 0..20 {
        parado(parar)?;
        let p = t.ver().await?;
        if let Some(n) = total(&p) {
            return Ok(Some(n));
        }
        pausa(500).await;
    }
    Ok(None)
}

async fn vaciar_cache(t: &mut Telefono, f: &Ficha, parar: &AtomicBool) -> Result<u64, Parada> {
    let antes = llegar(t, f, parar).await?.ok_or_else(|| Parada::Otra("No dice cuánto ocupa su caché.".into()))?;
    let paso = |b: &Boton| Paso { app: f.app.clone(), debe_haber: b.ve.clone(), boton: b.boton.clone(), como: Como::ConCifra };
    let si = paso(&f.confirma);
    preguntar(t, &paso(&f.borra), &si, parar).await?;
    for _ in 0..25 {
        pausa(600).await;
        let p = t.ver().await?;
        if p.app != f.app || p.decidir(&si).is_ok() {
            continue;
        }
        match total(&p) {
            Some(n) if n < antes => return Ok(antes - n),
            _ => {}
        }
    }
    // Hay apps que al quedar vacías dejan de enseñar la cifra: se vuelve a mirar desde el principio.
    match llegar(t, f, &AtomicBool::new(false)).await? {
        Some(n) if n < antes => Ok(antes - n),
        Some(_) => Err(Parada::Otra("Se ha pulsado borrar, pero la app sigue ocupando lo mismo.".into())),
        None => Ok(antes),
    }
}

/// Para probar una ficha nueva: llega hasta la pregunta, comprueba que es la conocida y pulsa Cancelar.
pub async fn ensayar(t: &mut Telefono, id: &str) -> Result<Option<u64>, String> {
    let nada = AtomicBool::new(false);
    let f = fichas().into_iter().find(|f| f.id == id).ok_or("no hay ficha")?;
    let antes = llegar(t, &f, &nada).await.map_err(|e| e.to_string())?;
    let paso = |b: &Boton| Paso { app: f.app.clone(), debe_haber: b.ve.clone(), boton: b.boton.clone(), como: Como::ConCifra };
    let si = paso(&f.confirma);
    una_vez(t, &paso(&f.borra)).await.map_err(|e| e.to_string())?;
    pausa(1000).await;
    let r = t.ver().await.and_then(|p| p.decidir(&si));
    una_vez(t, &Paso { boton: "Cancelar".into(), como: Como::Exacto, ..si }).await.map_err(|e| e.to_string())?;
    pausa(800).await;
    let ahora = t.ver().await.map(|p| total(&p)).map_err(|e| e.to_string())?;
    r.map_err(|e| e.to_string())?;
    if ahora != antes { return Err(format!("ha cambiado: {antes:?} y {ahora:?}")); }
    Ok(ahora)
}

/// Mira, sin borrar, lo que ocupa la caché de las apps que se saben vaciar y están instaladas.
pub async fn medir(t: &mut Telefono, parar: &AtomicBool, mut va: impl FnMut(&str)) -> Result<Option<Vec<Medida>>, String> {
    let mut v = vec![];
    let hay = t.instaladas().await?;
    for f in fichas().into_iter().filter(|f| hay.contains(&f.app)) {
        va(&f.nombre);
        let (bytes, motivo) = match llegar(t, &f, parar).await {
            Ok(Some(n)) => (Some(n), None),
            Ok(None) => (None, Some("No dice cuánto ocupa su caché.".into())),
            Err(Parada::Pedida) => return Ok(None),
            Err(Parada::Conexion(e)) => return Err(e),
            Err(e) => (None, Some(e.to_string())),
        };
        v.push(Medida { id: f.id, nombre: f.nombre, explica: f.explica, bytes, motivo });
    }
    Ok(Some(v))
}

/// Hace todas las tareas seguidas. Avisa de cada una y, si algo se corta, dice cuáles no se han tocado.
pub async fn limpiar(t: &mut Telefono, tareas: &[Tarea], parar: &AtomicBool, mut avisa: impl FnMut(Aviso) -> Result<(), String>) -> Result<Option<u64>, String> {
    let fichas = fichas();
    let mut corte: Option<String> = None;
    // Tras una app, la lista de Ajustes sigue abierta y se continúa desde ahí.
    let mut seguir = false;
    for tarea in tareas {
        if corte.is_none() && parar.load(Ordering::Relaxed) {
            corte = Some(PARADO.into());
        }
        if let Some(m) = &corte {
            avisa(Aviso::Hecho(tarea.clone(), Err(m.clone())))?;
            continue;
        }
        let r = if tarea.accion == Accion::Cache {
            seguir = false;
            match fichas.iter().find(|f| f.id == tarea.nombre) {
                Some(f) => {
                    avisa(Aviso::Va(format!("Vaciando la caché de {}", f.nombre)))?;
                    vaciar_cache(t, f, parar).await
                }
                None => Err(Parada::Otra("CleanBOX no sabe vaciar esta app.".into())),
            }
        } else {
            avisa(Aviso::Va(format!("Quitando {}", tarea.nombre)))?;
            let r = quitar_app(t, tarea, seguir, parar).await;
            seguir = r.is_ok();
            r
        };
        if let Err(Parada::Conexion(_)) = &r {
            corte = Some("Se ha cortado la conexión antes de tocarla.".into());
        }
        let r = r.map_err(|e| if e == Parada::Pedida { PARADO.to_string() } else { e.to_string() });
        avisa(Aviso::Hecho(tarea.clone(), r))?;
    }
    if corte.as_deref().is_some_and(|c| c != PARADO) {
        return Ok(None);
    }
    avisa(Aviso::Va("Midiendo el espacio libre".into()))?;
    Ok(libre(t).await.ok())
}

async fn libre(t: &mut Telefono) -> Result<u64, String> {
    t.abrir_almacen().await?;
    let mut a = Almacen::default();
    for _ in 0..25 {
        a.sumar(&t.ver().await.map_err(|e| e.to_string())?);
        if a.libre > 0 {
            return Ok(a.libre);
        }
        pausa(500).await;
    }
    Err("El iPhone no dice cuánto queda libre.".into())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pantalla::Elemento;

    fn pantalla(app: &str, textos: &[(&str, bool)]) -> Pantalla {
        let elementos = textos
            .iter()
            .enumerate()
            .map(|(i, (t, boton))| Elemento { texto: t.to_string(), boton: *boton, activo: true, marco: Some((51.0, 100.0 + 60.0 * i as f64, 288.0, 48.0)), ..Default::default() })
            .collect();
        Pantalla { app: app.into(), ancho: 390.0, alto: 844.0, elementos, encima: false, completa: true }
    }

    #[test]
    fn las_fichas_se_leen_y_no_se_repiten() {
        let v = fichas();
        assert!(v.iter().all(|f| !f.pasos.is_empty() && !f.confirma.ve.is_empty() && !f.borra.ve.is_empty()));
        assert_eq!(v.iter().map(|f| &f.id).collect::<BTreeSet<_>>().len(), v.len());
    }

    #[test]
    fn cada_app_escribe_los_decimales_a_su_manera() {
        assert_eq!(cifra("445.3 MB"), Some(445_300_000));
        assert_eq!(cifra("1,04 GB"), Some(1_040_000_000));
        assert_eq!(cifra("Telegram usa un 1.5 % del espacio libre."), None);
    }

    #[test]
    fn lee_los_tamanos_de_la_ficha() {
        let p = pantalla(AJUSTES, &[("Tamaño de la app, 5, 1 MB", false), ("Documentos y datos, 753 MB", false)]);
        assert_eq!(de_ficha(&p, "Tamaño de la app"), Some(5_100_000));
        assert_eq!(de_ficha(&p, "Documentos y datos"), Some(753_000_000));
    }

    #[test]
    fn conservar_y_eliminar_no_se_confunden() {
        let conserva = pantalla(AJUSTES, &[("Al desinstalar Juego, se eliminará la app, pero se conservarán todos los documentos y datos que contiene.", false), ("Desinstalar app", true), ("Cancelar", true)]);
        let elimina = pantalla(INICIO, &[("¿Quieres eliminar Juego?", false), ("Al eliminar esta app, también se eliminarán sus datos.", false), ("Cancelar", true), ("Eliminar", true)]);
        let (_, quitar) = preguntas(Accion::Quitar, "Juego");
        let (_, eliminar) = preguntas(Accion::Eliminar, "Juego");
        assert!(conserva.decidir(&quitar).is_ok() && elimina.decidir(&eliminar).is_ok());
        assert!(conserva.decidir(&eliminar).is_err() && elimina.decidir(&quitar).is_err());
    }

    #[test]
    fn no_acepta_la_pregunta_de_otra_app() {
        let otra = pantalla(INICIO, &[("¿Quieres eliminar Banco?", false), ("Al eliminar esta app, también se eliminarán sus datos.", false), ("Eliminar", true)]);
        assert!(otra.decidir(&preguntas(Accion::Eliminar, "Juego").1).is_err());
    }
}
