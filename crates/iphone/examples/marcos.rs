//! Marcos y padres de los elementos cuyo texto contiene algo: `marcos TEXTO`. Solo lee.
#[tokio::main]
async fn main() {
    let q = std::env::args().nth(1).unwrap();
    let mut t = iphone::telefono::Telefono::conectar().await.expect("conectar");
    let p = t.ver().await.expect("ver");
    for (i, e) in p.elementos.iter().enumerate().filter(|(_, e)| e.texto.contains(&q)) {
        println!("{i} [{}] [{}] {:?} boton {} activo {}", e.texto, e.valor, e.marco, e.boton, e.activo);
        if std::env::args().count() < 3 { continue }
        let mut j = e.padre;
        while let Some(k) = j { let a = &p.elementos[k]; println!("   padre {k} {:?} {}", a.marco, a.texto.chars().take(20).collect::<String>()); j = a.padre; }
    }
    t.cerrar().await;
}
