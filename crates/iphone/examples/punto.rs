//! Qué hay en unos puntos de la pantalla. Solo lee: `punto X Y [X Y...]`
#[tokio::main]
async fn main() {
    let n: Vec<f64> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let mut t = iphone::telefono::Telefono::conectar().await.expect("conectar");
    let _ = t.ver().await;
    for p in n.chunks(2) { println!("{p:?}: {:?}", t.que_hay(p[0], p[1]).await); }
    t.cerrar().await;
}
