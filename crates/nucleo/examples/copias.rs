// Solo lectura: qué copias de Time Machine hay, cuánto ocupa cada una y cuál es la base de la próxima.
#[cfg(unix)]
use nucleo::copias::{self, liberan, ocupan};
#[cfg(unix)]
use std::{path::Path, time::Instant};
#[cfg(windows)]
fn main() {}
#[cfg(unix)]
fn main() {
    let t = Instant::now();
    let v = copias::numeros(Path::new(copias::DISKUTIL));
    println!("lista en {:?}", t.elapsed());
    for (n, x) in &v {
        let t = Instant::now();
        println!("{n} {:.2} GB en {:?}", ocupan(*x, *x).unwrap_or(0) as f64 / 1e9, t.elapsed());
    }
    let todas: Vec<String> = v.iter().map(|c| c.0.clone()).collect();
    println!("todas juntas: {:.2} GB", liberan(&v, &todas, &ocupan).unwrap_or(0) as f64 / 1e9);
    println!("{:?}", copias::estado(Path::new(copias::TMUTIL), Path::new("/usr/bin/defaults")));
}
