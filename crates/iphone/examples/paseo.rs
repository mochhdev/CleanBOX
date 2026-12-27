//! Paseo de prueba: `paseo APP orden orden...`. Órdenes: texto de un botón, `+` baja, `-` sube, `?` enseña los textos.
//! No toca nada que suene a borrar.
use iphone::{pantalla::{limpio, Paso}, telefono::Telefono};
use std::time::{Duration, Instant};
const NO: [&str; 9] = ["borrar", "eliminar", "desinstalar", "descargar", "vaciar", "comprar", "enviar", "optimizar", "activar"];
#[tokio::main]
async fn main() {
    let mut a = std::env::args().skip(1);
    let app = a.next().expect("app");
    let mut t = Telefono::conectar().await.expect("conectar");
    if app != "." { t.abrir(&app).await.expect("abrir"); }
    for o in a {
        tokio::time::sleep(Duration::from_millis(1300)).await;
        let r = match o.as_str() {
            "+" => { let _ = t.ver().await; t.mover(0.45).await }
            "-" => { let _ = t.ver().await; t.mover(-0.45).await }
            "inicio" => t.inicio().await,
            "?" => {
                let i = Instant::now();
                match t.ver().await {
                    Ok(p) => {
                        println!("== {} · {} elementos · encima {} · completa {} · {:?}", p.app, p.elementos.len(), p.encima, p.completa, i.elapsed());
                        for e in p.elementos.iter().filter(|e| !e.texto.is_empty()).take(70) {
                            println!("{} y{} | {} | {}", if e.boton { "B" } else { " " }, e.marco.map_or(-1, |m| m.1 as i32), limpio(&e.texto).chars().take(90).collect::<String>(), e.valor.chars().take(30).collect::<String>());
                        }
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            b if NO.iter().any(|n| b.to_lowercase().contains(n)) => { println!("no toco {b}"); break }
            b => {
                let app = t.ver().await.map(|p| p.app).unwrap_or_default();
                t.tocar(&Paso { app, boton: b.into(), como: Default::default(), donde: None, debe_haber: vec![] }).await
            }
        };
        if let Err(e) = r { println!("PARO en {o}: {e}"); break }
    }
    t.cerrar().await;
}
