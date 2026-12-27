// Solo lectura: qué enseñarían las secciones nuevas en este equipo, y cuánto tardan.
#[cfg(unix)]
use nucleo::{apps, archivos, copias, sistema, medir::medir, procesos};
#[cfg(unix)]
use std::{path::Path, time::Instant};
#[cfg(windows)]
fn main() {}
#[cfg(unix)]
fn main() {
    let casa = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    let t = Instant::now();
    let v = apps::listar(&[casa.join("Applications"), "/Applications".into()], Path::new("/"));
    println!("{} apps en {:?}", v.len(), t.elapsed());
    for a in &v {
        let restos = a.id.as_deref().map(|i| apps::restos(&casa, i)).unwrap_or_default();
        println!("  {} | finder {} | {} restos, {} con datos | {} | {:?}", a.nombre, a.con_finder, restos.len(), restos.iter().filter(|r| r.datos).count(), a.para.as_deref().unwrap_or("SIN EXPLICAR"), apps::detalle(&a.huella.ruta));
    }
    let t = Instant::now();
    let suma: u64 = v.iter().map(|a| medir(&a.huella.ruta).bytes).sum();
    println!("medidas: {:.1} GB en {:?}", suma as f64 / 1e9, t.elapsed());
    let t = Instant::now();
    let b = archivos::buscar(&casa, 50_000_000);
    println!("{} archivos de más de 50 MB en {:?}; sin permiso: {:?}; en iCloud: {}", b.archivos.len(), t.elapsed(), b.sin_permiso, b.archivos.iter().filter(|a| sistema::en_icloud(&a.huella.ruta)).count());
    let t = Instant::now();
    let p = procesos::programas(Path::new("/"));
    println!("{} programas en {:?}", p.len(), t.elapsed());
    p.iter().for_each(|p| println!("  {} {} MB app={} {}", p.nombre, p.memoria / 1_000_000, p.es_app, p.ruta.display()));
    println!("{:?}", copias::estado(Path::new(copias::TMUTIL), Path::new("/usr/bin/defaults")));
    println!("copias: {:?}", copias::listar(Path::new(copias::TMUTIL)));
}
