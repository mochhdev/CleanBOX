// Solo lectura: qué restos de apps borradas saldrían en este equipo.
use nucleo::{huerfanos, medir::medir};
use std::path::{Path, PathBuf};
fn main() {
    let casa = PathBuf::from(std::env::var("HOME").unwrap());
    let i = huerfanos::instaladas(Path::new(huerfanos::MDFIND)).unwrap();
    println!("{} nombres de apps", i.len());
    for h in huerfanos::buscar(&casa, &i) {
        println!("{:.1} MB {} — {}", h.restos.iter().map(|r| medir(&r.huella.ruta).bytes).sum::<u64>() as f64 / 1e6, h.id, h.restos.len());
    }
}
