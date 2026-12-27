//! Para escribir fichas: abre una app y sigue botones exactos, y enseña la última pantalla con los textos recortados.
//! `entra:BOTÓN` deja tocar uno de esos si solo abre otra pantalla.
//! `explora APP|. [enlace:URL] [BOTÓN | + | ~X,Y]...`  "." sigue donde está, "+" baja. No toca nada que suene a borrar.
use iphone::{pantalla::{limpio, Como, Paso}, telefono::Telefono};
use std::time::{Duration, Instant};
const NO: [&str; 12] = ["borrar", "eliminar", "vaciar", "liberar", "limpiar", "cerrar sesión", "comprar", "pagar", "enviar", "clear", "delete", "suscri"];
#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut t = Telefono::conectar().await.expect("conectar");
    let t0 = Instant::now();
    let mut resto = &a[1..];
    if a[0] != "." {
        let _ = t.cerrar_app(&a[0]).await;
        match resto.first().and_then(|r| r.strip_prefix("enlace:")) {
            Some(e) => { let _ = t.abrir_enlace(&a[0], e).await; resto = &resto[1..]; }
            None => { let _ = t.abrir(&a[0]).await; }
        }
        for _ in 0..25 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if t.ver().await.is_ok_and(|p| p.app == a[0] && p.elementos.len() > 4) { break; }
        }
    }
    for b in resto {
        if b == "+" { let _ = t.mover(0.45).await; tokio::time::sleep(Duration::from_millis(700)).await; continue; }
        let (b, seguro) = b.strip_prefix("entra:").map_or((b.clone(), false), |b| (b.to_string(), true));
        if !seguro && !b.starts_with("pulsa:") && NO.iter().any(|n| b.to_lowercase().contains(n)) { println!("no toco {b}"); break; }
        // Para ver qué pregunta una app antes de vaciar su caché. Solo si el botón habla de caché.
        let (b, como) = b.strip_prefix("pulsa:").map_or((b.clone(), Como::Exacto), |b| (b.to_string(), Como::Empieza));
        if como == Como::Empieza && !b.to_lowercase().contains("cach") { println!("no pulso {b}"); break; }
        let (b, donde) = b.split_once("@").map_or((b.clone(), None), |(b, d)| (b.to_string(), d.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()))));
        let mut r = Ok(());
        for _ in 0..12 {
            let app = t.ver().await.map(|p| p.app).unwrap_or_default();
            r = t.tocar(&Paso { app, debe_haber: vec![], boton: b.clone(), como, donde }).await;
            if r.is_ok() { break; }
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        if let Err(e) = r { println!("PARO en {b}: {e}"); break; }
        tokio::time::sleep(Duration::from_millis(1100)).await;
    }
    match t.ver().await {
        Ok(p) => {
            println!("== {} encima {} completa {} · {:?}", p.app, p.encima, p.completa, t0.elapsed());
            for e in p.elementos.iter().filter(|e| !e.texto.is_empty() && e.marco.is_some_and(|m| m.1 > -40.0 && m.1 < 860.0)) {
                let m = e.marco.unwrap();
                println!("{} {},{} {} | {}", if e.boton { "B" } else { " " }, m.0 as i32, m.1 as i32, limpio(&e.texto).chars().take(90).collect::<String>(), limpio(&e.valor).chars().take(14).collect::<String>());
            }
        }
        Err(e) => println!("{e}"),
    }
    t.cerrar().await;
}
