//! Pulsa UN botón de borrar y enseña qué pregunta el iPhone después. No confirma nada.
//! `tanteo ficha NOMBRE BOTON` (Ajustes) o `tanteo aqui BOTON TEXTO...` en la pantalla abierta.
use iphone::{pantalla::{limpio, Como, Paso}, telefono::Telefono};
use std::time::Duration;
async fn ensena(t: &mut Telefono) {
    match t.ver().await {
        Ok(p) => {
            println!("== {} · encima {} · completa {}", p.app, p.encima, p.completa);
            for (i, e) in p.elementos.iter().enumerate().filter(|(_, e)| !e.texto.is_empty()) {
                println!("{i} {} p{:?} {:?} | {}", if e.boton { "B" } else { " " }, e.padre, e.marco.map(|m| (m.0 as i32, m.1 as i32, m.2 as i32, m.3 as i32)), limpio(&e.texto));
            }
        }
        Err(e) => println!("{e}"),
    }
}
#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut t = Telefono::conectar().await.expect("conectar");
    let (app, boton, textos) = if a[0] == "ficha" {
        let r = t.abrir_ficha(&a[1], false, &false.into()).await;
        println!("ficha: {r:?}");
        if r != Ok(true) { t.cerrar().await; return }
        ensena(&mut t).await;
        ("com.apple.Preferences".to_string(), a.get(2).cloned(), vec![a[1].clone()])
    } else {
        ensena(&mut t).await;
        (t.ver().await.map(|p| p.app).unwrap_or_default(), a.get(1).cloned(), a[2.min(a.len())..].to_vec())
    };
    if let Some(boton) = boton {
        println!("toco: {:?}", t.tocar(&Paso { app, boton, debe_haber: textos, como: Como::ConCifra, donde: None }).await);
        tokio::time::sleep(Duration::from_millis(1300)).await;
        ensena(&mut t).await;
    }
    t.cerrar().await;
}
