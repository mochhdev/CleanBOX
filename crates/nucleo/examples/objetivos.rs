// Solo lectura: enseña las rutas exactas que CleanBOX podría limpiar en este equipo con tus protecciones.
use nucleo::{catalogo, datos::Datos, limpiar};
fn main() {
    let casa = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    let prefs = Datos::en(&casa).preferencias().expect("preferencias legibles");
    let ps = prefs.protecciones();
    let mut fichas = catalogo::mac();
    fichas.extend(catalogo::desconocidas(&casa, &fichas));
    for f in fichas {
        if let Some(m) = limpiar::protegida(&f, &prefs) {
            println!("{}: {m}", f.nombre);
            continue;
        }
        let (todas, libres) = (f.objetivos(&casa, &[]), f.objetivos(&casa, &ps));
        libres.iter().for_each(|r| println!("  {}", r.display()));
        todas.iter().filter(|r| !libres.contains(r)).for_each(|r| println!("  PROTEGIDA {}", r.display()));
    }
}
