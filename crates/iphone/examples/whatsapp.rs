//! Deja WhatsApp en Libera espacio y dice lo que ocupan sus archivos grandes. No borra.
#[tokio::main]
async fn main() {
    let i = std::time::Instant::now();
    let mut t = iphone::telefono::Telefono::conectar().await.expect("conectar");
    println!("{:?} · {:?}", iphone::limpieza::whatsapp(&mut t, &false.into()).await, i.elapsed());
    t.cerrar().await;
}
