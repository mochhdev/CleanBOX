//! Cuenta lo que hay en el carrete por cable. No enseña nombres ni borra. Con `copia`, copia el más pequeño de los grandes a una carpeta temporal y lo borra de allí.
#[tokio::main]
async fn main() {
    let t = std::time::Instant::now();
    let c = iphone::archivos::leer(&false.into(), |_| {}).await.expect("leer").expect("parado");
    println!("{} vídeos {} MB · {} fotos {} MB · {:?}", c.videos, c.videos_bytes / 1_000_000, c.fotos, c.fotos_bytes / 1_000_000, t.elapsed());
    println!("mayores {:?} MB", c.mayores.iter().take(12).map(|a| a.bytes / 1_000_000).collect::<Vec<_>>());
    let rutas: Vec<String> = c.mayores.iter().map(|a| a.ruta.clone()).collect();
    let m = iphone::archivos::miniaturas(&rutas).await.expect("miniaturas");
    println!("{} con miniatura de {} · {} KB · {:?}", m.iter().flatten().count(), m.len(), m.iter().flatten().map(Vec::len).sum::<usize>() / 1000, t.elapsed());
    if let (Some("copia"), Some(a)) = (std::env::args().nth(1).as_deref(), c.mayores.last()) {
        let d = std::env::temp_dir().join(format!("cleanbox-{}", std::process::id()));
        println!("copia {:?} de {} MB · {:?}", iphone::archivos::copiar(&a.ruta, &d, &false.into(), |_| {}).await, a.bytes / 1_000_000, t.elapsed());
        let _ = std::fs::remove_file(d);
    }
}
