//! Entra en cada app con ficha y lee lo que ocupa su caché. No borra nada. Con `ensayo ID`, llega hasta la pregunta y cancela.
#[tokio::main]
async fn main() {
    let t0 = std::time::Instant::now();
    let mut t = iphone::telefono::Telefono::conectar().await.expect("conectar");
    if let Some(id) = std::env::args().nth(2) {
        println!("ensayo {:?}", iphone::limpieza::ensayar(&mut t, &id).await);
    } else {
        println!("{:?}", iphone::limpieza::medir(&mut t, &["telegram", "tiktok", "spotify"].map(String::from), &false.into(), |n| println!("midiendo {n}")).await);
    }
    let _ = t.inicio().await;
    t.cerrar().await;
    println!("{:?}", t0.elapsed());
}
