// Solo lectura: qué diría el buscador en este equipo y cuánto tarda.
#[cfg(unix)]
use nucleo::{procesos, virus};
#[cfg(unix)]
use std::{path::PathBuf, sync::atomic::AtomicU64, time::Instant};
#[cfg(windows)]
fn main() {}
#[cfg(unix)]
fn main() {
    let casa = PathBuf::from(std::env::var("HOME").unwrap());
    let t = Instant::now();
    let r = virus::cargar(&virus::REGLAS.map(PathBuf::from), virus::REGLAS_MIN).unwrap();
    println!("{} reglas en {:?}", r.cuantas, t.elapsed());
    let a = virus::arranques(&[casa.join("Library/LaunchAgents"), "/Library/LaunchAgents".into(), "/Library/LaunchDaemons".into()]);
    for x in &a {
        println!("  {} -> {:?} {:?}", x.nombre, x.programas.len(), virus::sospechas(x, &casa, &virus::sin_firma));
    }
    let archivos = a.iter().flat_map(|x| x.programas.clone().into_iter().chain([x.ficha.clone()])).chain(procesos::abiertos()).filter(|p| !p.starts_with("/System") && !p.starts_with("/usr")).collect();
    let l = virus::Lugares { apps: vec!["/Applications".into(), casa.join("Applications")], sueltos: std::env::args().skip(1).map(PathBuf::from).collect(), archivos };
    let mut limpios = virus::Limpios::default();
    let t = Instant::now();
    let i = virus::buscar(&l, &r, &mut limpios, &AtomicU64::new(0));
    println!("{} mirados, {} sin leer, en {:?}", i.mirados, i.sin_leer, t.elapsed());
    for h in i.hallazgos { println!("COINCIDE {:?}", h); }
    if std::env::var("DOS").is_ok() {
        let t = Instant::now();
        virus::buscar(&l, &r, &mut limpios, &AtomicU64::new(0));
        println!("segunda vez en {:?}", t.elapsed());
    }
}
