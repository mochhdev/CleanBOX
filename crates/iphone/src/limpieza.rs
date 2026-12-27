//! Lo que borra en el iPhone: apps enteras y cachés. Cada toque pasa por `Telefono::tocar`.
use crate::almacen::{self, Almacen};
use crate::pantalla::{limpio, Como, Pantalla, Parada, Paso};
use crate::telefono::{explica, instaladas, pausa, Telefono, AJUSTES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const INICIO: &str = "com.apple.springboard";

#[derive(Debug, Clone, Deserialize)]
pub struct Ficha {
    pub id: String,
    pub nombre: String,
    pub app: String,
    pub explica: String,
    enlace: Option<String>,
    llega: String,
    #[serde(default)]
    pasos: Vec<Camino>,
    medida: Option<String>,
    borra: Boton,
    confirma: Boton,
    #[serde(default = "cancelar_normal")]
    cancela: String,
}

fn cancelar_normal() -> String {
    "Cancelar".into()
}

#[derive(Debug, Clone, Deserialize)]
struct Camino {
    boton: String,
    #[serde(default)]
    como: Como,
    ve: String,
    llega: String,
    #[serde(default)]
    abajo: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct Boton {
    boton: String,
    #[serde(default)]
    como: Como,
    donde: Option<(f64, f64)>,
    ve: Vec<String>,
}

impl Ficha {
    fn paso(&self, b: &Boton) -> Paso {
        Paso { app: self.app.clone(), debe_haber: b.ve.clone(), boton: b.boton.clone(), como: b.como, donde: b.donde }
    }

    /// Lo que ocupa su caché, si la pantalla ya lo dice.
    fn ocupa(&self, p: &Pantalla) -> Option<u64> {
        match &self.medida {
            Some(m) => p.elementos.iter().find_map(|e| {
                let t = limpio(&e.texto);
                cifra(&t[t.find(m.as_str())? + m.len()..])
            }),
            // La primera cifra suelta es el total.
            None => p.elementos.iter().filter(|e| !e.boton).find_map(|e| {
                let t = limpio(&e.texto);
                cifra(&t).filter(|_| t.split(' ').count() <= 2)
            }),
        }
    }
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

/// La cifra con la que empieza un texto: "445.3 MB", "1,48 GB, Libre…" o "674.9MB. Borra…". Cada app usa su separador, siempre para los decimales.
fn cifra(t: &str) -> Option<u64> {
    let t = t.trim_start();
    let fin = t.find(|c: char| !c.is_ascii_digit() && c != ',' && c != '.')?;
    let unidad: String = t[fin..].trim_start().chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if unidad == "B" {
        return t[..fin].parse().ok();
    }
    almacen::bytes(&format!("{} {unidad}", t[..fin].replace('.', ",")))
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
    let ficha = Paso { app: AJUSTES.into(), debe_haber: vec![almacen::TITULO.into(), nombre.into()], boton: boton.into(), como: Como::Exacto, donde: None };
    (ficha, Paso { app: app.into(), debe_haber: ve, boton: si.into(), como: Como::Exacto, donde: None })
}

const PARADO: &str = "Parado antes de tocarla.";

fn parado(parar: &AtomicBool) -> Result<(), Parada> {
    if parar.load(Ordering::Relaxed) { Err(Parada::Pedida) } else { Ok(()) }
}

/// Toca una sola vez. Repite solo cuando no ha llegado a tocar: la pantalla puede estar cambiando.
/// Con `baja`, busca el botón más abajo si no se ve.
async fn una_vez(t: &mut Telefono, paso: &Paso, baja: bool) -> Result<(), Parada> {
    let mut r = Ok(());
    for n in 0..12 {
        r = t.tocar(paso).await;
        match r {
            Ok(()) | Err(Parada::Conexion(_) | Parada::Repetido(_) | Parada::Apagado(_)) => return r,
            Err(Parada::NoEsta(_) | Parada::Fuera(_) | Parada::Tapado(_)) if baja && n > 0 => {
                t.mover(0.3).await?;
                pausa(200).await;
            }
            Err(_) => pausa(300).await,
        }
    }
    r
}

/// Si el iPhone pregunta otra cosa, se cancela y no se toca nada más.
async fn cancelar(t: &mut Telefono, boton: &str) {
    let Ok(p) = t.ver().await else { return };
    let _ = t.tocar(&Paso { app: p.app, debe_haber: vec![], boton: boton.into(), como: Como::Exacto, donde: None }).await;
}

/// Toca el botón, espera la pregunta conocida y la acepta.
async fn preguntar(t: &mut Telefono, boton: &Paso, si: &Paso, no: &str, baja: bool, parar: &AtomicBool) -> Result<(), Parada> {
    parado(parar)?;
    una_vez(t, boton, baja).await?;
    pausa(300).await;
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
        Ok(()) => una_vez(t, si, false).await,
        e => e,
    };
    match r {
        Ok(()) => Ok(()),
        Err(e @ Parada::Conexion(_)) => Err(e),
        Err(e) => {
            cancelar(t, no).await;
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
    preguntar(t, &boton, &si, "Cancelar", false, parar).await?;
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
    t.de_cero(&f.app, f.enlace.as_deref()).await.map_err(Parada::Conexion)?;
    // Telegram tarda más de 12 s en ponerse delante; las demás, uno o dos.
    let desde = Instant::now();
    let mut repetido = false;
    loop {
        parado(parar)?;
        // Hay veces que al arrancar no hace caso del enlace: ya abierta, sí.
        if let Some(e) = f.enlace.as_deref().filter(|_| !repetido && desde.elapsed().as_secs() > 5) {
            repetido = true;
            t.abrir_enlace(&f.app, e).await.map_err(|e| Parada::Conexion(explica(&e)))?;
        }
        match t.ver().await {
            Ok(p) if p.app == f.app && p.elementos.iter().any(|e| limpio(&e.texto) == f.llega) => break,
            Err(e) if desde.elapsed().as_secs() > 25 => return Err(e),
            Ok(_) if desde.elapsed().as_secs() > 25 => return Err(Parada::OtraPantalla(f.llega.clone())),
            _ => pausa(250).await,
        }
    }
    for c in &f.pasos {
        parado(parar)?;
        let paso = Paso { app: f.app.clone(), debe_haber: vec![c.ve.clone()], boton: c.boton.clone(), como: c.como, donde: None };
        t.entrar(&paso, &c.llega, c.abajo).await?;
    }
    for n in 0..30 {
        parado(parar)?;
        if let Some(n) = f.ocupa(&t.ver().await?) {
            return Ok(Some(n));
        }
        // Puede estar más abajo, o estar calculándose todavía.
        if n % 4 == 3 && n < 16 && f.medida.is_some() {
            t.mover(0.25).await?;
        }
        pausa(350).await;
    }
    Ok(None)
}

async fn vaciar_cache(t: &mut Telefono, f: &Ficha, parar: &AtomicBool) -> Result<u64, Parada> {
    let antes = llegar(t, f, parar).await?.ok_or_else(|| Parada::Otra("No dice cuánto ocupa su caché.".into()))?;
    if antes == 0 {
        return Ok(0);
    }
    let si = f.paso(&f.confirma);
    preguntar(t, &f.paso(&f.borra), &si, &f.cancela, true, parar).await?;
    for _ in 0..20 {
        pausa(400).await;
        let p = t.ver().await?;
        if p.app != f.app || p.decidir(&si).is_ok() {
            continue;
        }
        match f.ocupa(&p) {
            Some(n) if n < antes => return Ok(antes - n),
            _ => {}
        }
    }
    // Hay apps que no actualizan la cifra o dejan de enseñarla: se vuelve a mirar desde el principio.
    match llegar(t, f, &AtomicBool::new(false)).await? {
        Some(n) if n < antes => Ok(antes - n),
        Some(_) => Err(Parada::Otra("Se ha pulsado borrar, pero la app sigue ocupando lo mismo.".into())),
        None => Ok(antes),
    }
}

/// Para probar una ficha nueva: llega hasta la pregunta, comprueba que es la conocida y la cancela.
pub async fn ensayar(t: &mut Telefono, id: &str) -> Result<Option<u64>, String> {
    let f = fichas().into_iter().find(|f| f.id == id).ok_or("no hay ficha")?;
    let texto = |e: Parada| e.to_string();
    let antes = llegar(t, &f, &AtomicBool::new(false)).await.map_err(texto)?;
    let si = f.paso(&f.confirma);
    una_vez(t, &f.paso(&f.borra), true).await.map_err(texto)?;
    pausa(1000).await;
    let r = t.ver().await.and_then(|p| p.decidir(&si));
    una_vez(t, &Paso { boton: f.cancela.clone(), como: Como::Exacto, donde: None, ..si.clone() }, false).await.map_err(texto)?;
    pausa(900).await;
    r.map_err(texto)?;
    if t.ver().await.map_err(texto)?.decidir(&si).is_ok() {
        return Err("La pregunta sigue abierta.".into());
    }
    Ok(antes)
}

const WHATSAPP: &str = "net.whatsapp.WhatsApp";
const GRANDES: &str = "De más de 5 MB";

/// Deja WhatsApp en su lista de archivos que más ocupan, para que el usuario elija allí. No toca nada más.
/// Devuelve lo que ocupan los grandes, si lo dice. `None` si se ha parado.
pub async fn whatsapp(t: &mut Telefono, parar: &AtomicBool) -> Result<Option<Grandes>, String> {
    if !instaladas().await?.contains(WHATSAPP) {
        return Err("No tienes WhatsApp en este iPhone.".into());
    }
    t.de_cero(WHATSAPP, None).await?;
    let paso = |ve: &str, boton: &str| Paso { app: WHATSAPP.into(), debe_haber: vec![ve.into()], boton: boton.into(), como: Como::Exacto, donde: None };
    for (ve, boton, llega, abajo) in [("Tú", "Tú", "Editar perfil", false), ("Editar perfil", "Almacenamiento y datos", "Red", true), ("Almacenamiento y datos", "Libera espacio", "Libera espacio", false)] {
        if parar.load(Ordering::Relaxed) {
            return Ok(None);
        }
        t.entrar(&paso(ve, boton), llega, abajo).await.map_err(|e| e.to_string())?;
    }
    // La cifra tarda un poco en salir.
    for _ in 0..25 {
        if parar.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if let Some(n) = grandes(&t.ver().await.map_err(|e| e.to_string())?) {
            return Ok(Some(Grandes { bytes: Some(n) }));
        }
        pausa(300).await;
    }
    Ok(Some(Grandes { bytes: None }))
}

#[derive(Debug, Clone, Serialize)]
pub struct Grandes {
    pub bytes: Option<u64>,
}

/// La cifra que va justo después de su título.
fn grandes(p: &Pantalla) -> Option<u64> {
    let i = p.elementos.iter().position(|e| limpio(&e.texto) == GRANDES)?;
    p.elementos[i + 1..].iter().take(3).find_map(|e| cifra(&limpio(&e.texto)))
}

/// Las apps instaladas que se saben vaciar. No abre ninguna.
pub async fn conocidas() -> Result<Vec<Medida>, String> {
    let hay = instaladas().await?;
    Ok(fichas().into_iter().filter(|f| hay.contains(&f.app)).map(|f| Medida { id: f.id, nombre: f.nombre, explica: f.explica, bytes: None, motivo: None }).collect())
}

/// Mira, sin borrar, lo que ocupa la caché de las apps que se saben vaciar y están instaladas.
pub async fn medir(t: &mut Telefono, cuales: &[String], parar: &AtomicBool, mut va: impl FnMut(&str)) -> Result<Option<Vec<Medida>>, String> {
    let mut v = vec![];
    let hay = t.instaladas().await?;
    for f in fichas().into_iter().filter(|f| hay.contains(&f.app) && cuales.contains(&f.id)) {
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
        assert!(v.iter().all(|f| !f.llega.is_empty() && !f.confirma.ve.is_empty() && !f.borra.ve.is_empty()));
        assert_eq!(v.iter().map(|f| &f.id).collect::<BTreeSet<_>>().len(), v.len());
    }

    #[test]
    fn cada_app_escribe_los_decimales_a_su_manera() {
        assert_eq!(cifra("445.3 MB"), Some(445_300_000));
        assert_eq!(cifra("1,04 GB"), Some(1_040_000_000));
        assert_eq!(cifra("674.9 MB. Borra la memoria"), Some(674_900_000));
        assert_eq!(cifra("1,48 GB, Libre, 47,54 GB"), Some(1_480_000_000));
        assert_eq!(cifra("0 kB, Caché"), Some(0));
        assert_eq!(cifra("0 B"), Some(0));
        assert_eq!(cifra(". Borra la memoria"), None);
        assert_eq!(cifra("Telegram usa un 1.5 % del espacio libre."), None);
    }

    #[test]
    fn mide_la_cache_y_no_otra_cosa() {
        let de = |id: &str| fichas().into_iter().find(|f| f.id == id).unwrap();
        let p = pantalla("x", &[("3.86GB", false), ("Caché: 677.4\u{a0}MB. Borra la memoria caché para liberar espacio.", true), ("Descargas: 406.4 MB.", true)]);
        assert_eq!(de("tiktok").ocupa(&p), Some(677_400_000));
        let p = pantalla("x", &[("Desglose del almacenamiento, Otras aplicaciones, 76,68 GB, Descargas de Spotify, 0 kB, Caché de Spotify, 1,48 GB, Libre, 47,54 GB", false)]);
        assert_eq!(de("spotify").ocupa(&p), Some(1_480_000_000));
        let p = pantalla("x", &[("Caché:. Borra la memoria caché para liberar espacio.", true)]);
        assert_eq!(de("tiktok").ocupa(&p), None);
    }

    #[test]
    fn los_grandes_de_whatsapp() {
        let p = pantalla(WHATSAPP, &[("40,47 GB de espacio libre", false), (GRANDES, false), ("3,06 GB", false), ("Reenviados muchas veces", false), ("9,3 MB", false)]);
        assert_eq!(grandes(&p), Some(3_060_000_000));
        assert_eq!(grandes(&pantalla(WHATSAPP, &[("40,47 GB", false)])), None);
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
