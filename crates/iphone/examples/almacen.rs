//! Lee la lista de Almacenamiento del iPhone conectado. No borra nada.
use iphone::telefono::{estado, Telefono};
#[tokio::main]
async fn main() {
    println!("{:?}", estado().await);
    let i = std::time::Instant::now();
    let mut t = Telefono::conectar().await.expect("conectar");
    let r = t.leer_almacen(&false.into(), |a| println!("{:?} · {} apps", i.elapsed(), a.apps.len())).await;
    let _ = t.inicio().await;
    t.cerrar().await;
    match r {
        Ok(Some(a)) => {
            println!("entera {} · total {} · libre {} · {} apps · {:?}", a.entera, a.total, a.libre, a.apps.len(), i.elapsed());
            println!("suma {} · dice {}", a.apps.iter().map(|x| x.bytes).sum::<u64>() / 1_000_000, (a.apps_bytes + a.fotos) / 1_000_000);
            println!("{:?}", a.apps.iter().map(|x| format!("{} {} MB", x.nombre, x.bytes / 1_000_000)).collect::<Vec<_>>());
        }
        r => println!("{r:?}"),
    }
}
