// Solo lectura: mide las rutas indicadas o, sin argumentos, todo el catálogo.
use std::{path::Path, time::Instant};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    if args.is_empty() {
        let casa = std::env::var("HOME").unwrap();
        for f in nucleo::catalogo::mac() {
            let b: u64 = f.objetivos(Path::new(&casa), &[]).iter().map(|c| nucleo::medir::medir(c).bytes).sum();
            println!("{:>8.1} MB  {}", b as f64 / 1e6, f.nombre);
        }
    }
    for a in &args {
        let m = nucleo::medir::medir(Path::new(a));
        println!("{} KiB, {} elementos, {} sin leer", m.bytes / 1024, m.elementos, m.sin_leer);
    }
    println!("{:.2} s", t.elapsed().as_secs_f64());
}
