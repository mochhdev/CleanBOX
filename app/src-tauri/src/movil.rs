//! El iPhone conectado por cable. De momento solo se mira: aquí no hay ninguna orden que borre.
use crate::{aparte, casa_falsa, Res};
use ::iphone::correr;
use ::iphone::telefono::{self, Telefono};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{ipc::Channel, State};

/// Solo se maneja el iPhone una vez a la vez.
#[derive(Default, Clone)]
pub struct Trabajo(Arc<Marcha>);

#[derive(Default)]
struct Marcha {
    ocupado: Mutex<()>,
    parar: AtomicBool,
}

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

/// Abre Ajustes en el iPhone y lee el espacio de cada app. `null` si se ha parado.
#[tauri::command]
pub async fn iphone_analizar(trabajo: State<'_, Trabajo>, canal: Channel<Value>) -> Res<Value> {
    if let Some(v) = falso("almacen") {
        return if v.is_null() { Err("No encuentro ningún iPhone conectado por cable.".into()) } else { Ok(v) };
    }
    let m = trabajo.0.clone();
    aparte(move || {
        let _uno = m.ocupado.try_lock().map_err(|_| "CleanBOX ya está usando el iPhone. Espera a que termine.")?;
        m.parar.store(false, Ordering::Relaxed);
        correr(async {
            let mut t = Telefono::conectar().await?;
            let r = t.leer_almacen(&m.parar, |a| {
                let _ = canal.send(serde_json::to_value(a).unwrap_or_default());
            }).await;
            let _ = t.inicio().await;
            t.cerrar().await;
            valor(r?)
        })?
    })
    .await
}

#[tauri::command]
pub fn iphone_parar(trabajo: State<'_, Trabajo>) {
    trabajo.0.parar.store(true, Ordering::Relaxed);
}
