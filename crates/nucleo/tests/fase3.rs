//! Proyectos, duplicados y mapa. Todo falso y en carpetas temporales.
#![cfg(unix)]
use nucleo::limpiar::{quitar_uno, Estado, Huella, Modo, Sistema};
use nucleo::{duplicados, mapa, proyectos};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

struct Casa(PathBuf);
impl Casa {
    fn nueva() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("cleanbox-3-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&p).unwrap();
        Casa(p)
    }
    fn pon(&self, r: &str, dato: u8, n: usize) -> PathBuf {
        let p = self.0.join(r);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![dato; n]).unwrap();
        p
    }
}
impl Drop for Casa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const MB: usize = 1_000_000;

#[test]
fn proyectos_solo_lo_que_se_puede_recrear() {
    let c = Casa::nueva();
    c.pon("Proyectos/web/package.json", 1, 9);
    c.pon("Proyectos/web/node_modules/a/x", 1, 6 * MB);
    c.pon("Proyectos/net/App.csproj", 1, 9);
    c.pon("Proyectos/net/bin/x", 1, 4 * MB);
    c.pon("Proyectos/net/bin/Debug/tienda.db", 1, 10);
    c.pon("Proyectos/net/obj/x", 1, 4 * MB);
    c.pon("Proyectos/scripts/bin/mio", 1, 6 * MB); // sin proyecto al lado: es del usuario
    c.pon("Library/otra/package.json", 1, 9);
    c.pon("Library/otra/node_modules/x", 1, 6 * MB);
    c.pon("fuera/node_modules/x", 1, 6 * MB);
    fs::create_dir_all(c.0.join("Proyectos/enlace")).unwrap();
    c.pon("Proyectos/enlace/package.json", 1, 9);
    symlink(c.0.join("fuera/node_modules"), c.0.join("Proyectos/enlace/node_modules")).unwrap();
    let b = proyectos::buscar(&c.0);
    let v: Vec<_> = b.proyectos.iter().map(|p| (p.ruta.file_name().unwrap().to_str().unwrap(), p.carpetas.len())).collect();
    assert_eq!(v, [("net", 2), ("web", 1)]);
    assert!(b.proyectos[0].avisos.iter().any(|a| a.contains("tienda.db")));
    assert!(b.proyectos[1].avisos.iter().any(|a| a.contains("versiones exactas")));
    let vale = |r: &str| proyectos::permitida(&c.0, &c.0.join(r));
    assert!(vale("Proyectos/web/node_modules") && vale("Proyectos/net/bin"));
    for r in ["Proyectos/web", "Proyectos/scripts/bin", "Library/otra/node_modules", "Proyectos/enlace/node_modules", "Proyectos/web/../web/node_modules"] {
        assert!(!vale(r), "{r}");
    }
    c.pon("suelto/package.json", 1, 9);
    c.pon("suelto/node_modules/x", 1, 9);
    assert!(vale("suelto/node_modules"), "un proyecto que está directamente en tu carpeta");
    // Si desaparece lo que permite recrearla, ya no se borra.
    let h = &b.proyectos[1].carpetas[0].huella;
    let s = Sistema { usuario: &c.0, papelera: &|_| Err("no".into()), abierta: &|_| None };
    fs::remove_file(c.0.join("Proyectos/web/package.json")).unwrap();
    assert_eq!(quitar_uno("x", h, &[], Modo::Definitivo, &s, &|r| proyectos::permitida(&c.0, r)).estado, Estado::Omitido);
    c.pon("Proyectos/web/package.json", 1, 9);
    assert_eq!(quitar_uno("x", h, &[], Modo::Definitivo, &s, &|r| proyectos::permitida(&c.0, r)).estado, Estado::Hecho);
    assert!(!h.ruta.exists() && c.0.join("Proyectos/web/package.json").exists());
}

#[test]
fn proyecto_guardado_en_git() {
    let c = Casa::nueva();
    let git = |a: &[&str]| std::process::Command::new("/usr/bin/git").args(a).current_dir(c.0.join("P")).output().unwrap().status.success();
    for p in ["si", "no"] {
        c.pon(&format!("P/{p}/pom.xml"), 1, 9);
        c.pon(&format!("P/{p}/target/x"), 1, 6 * MB);
    }
    assert!(git(&["init", "-q"]) && git(&["add", "si", "no/pom.xml"]));
    for p in proyectos::buscar(&c.0).proyectos {
        assert_eq!(p.avisos.iter().any(|a| a.contains("Git")), p.ruta.ends_with("si"), "{:?}", p.avisos);
    }
}

#[test]
fn duplicados_identicos_de_verdad() {
    let c = Casa::nueva();
    let a = c.pon("Documents/tema.pdf", 7, 2 * MB);
    let b = c.pon("Downloads/tema (1).pdf", 7, 2 * MB);
    // Mismo tamaño, mismo principio y mismo final, pero cambia un byte en medio.
    let casi = c.pon("Documents/casi.pdf", 7, 2 * MB);
    let mut x = fs::read(&casi).unwrap();
    x[MB] = 8;
    fs::write(&casi, x).unwrap();
    fs::hard_link(&a, c.0.join("Documents/mismo.pdf")).unwrap();
    symlink(&a, c.0.join("Documents/enlace.pdf")).unwrap();
    c.pon("Documents/web/node_modules/tema.pdf", 7, 2 * MB);
    c.pon("Documents/Cosa.app/tema.pdf", 7, 2 * MB);
    let r = duplicados::buscar(&c.0, 1_000_000);
    assert_eq!(r.grupos.len(), 1);
    let g = &r.grupos[0];
    assert_eq!(g.copias.len(), 2);
    assert_eq!(g.copias[1].huella.ruta, b, "propone quedarse la de Documentos");
    assert!(g.sobra() >= 2 * MB as u64 && !g.copias[0].comparte);
    assert!(duplicados::iguales(&a, &b).unwrap() && !duplicados::iguales(&a, &casi).unwrap());
}

/// Finder duplica sin gastar disco: borrar esa copia no libera nada.
#[cfg(target_os = "macos")]
#[test]
fn copias_que_comparten_disco() {
    let c = Casa::nueva();
    let a = c.pon("Documents/a.bin", 3, 3 * MB);
    let ok = std::process::Command::new("/bin/cp").arg("-c").arg(&a).arg(c.0.join("Documents/a copia.bin")).status().unwrap().success();
    assert!(ok);
    std::process::Command::new("/bin/sync").status().unwrap();
    let g = duplicados::buscar(&c.0, 1_000_000).grupos;
    assert!(g[0].copias.iter().all(|c| c.comparte) && g[0].sobra() == 0, "{g:?}");
}

#[test]
fn mapa_suma_ordena_y_no_entra() {
    let c = Casa::nueva();
    c.pon("Library/Grande/x", 1, 30 * MB);
    c.pon("Library/peque", 1, 1000);
    c.pon("Pictures/x", 1, 25 * MB);
    c.pon("Mia.app/dentro/x", 1, 40 * MB);
    let v = AtomicU64::new(0);
    let n = mapa::mirar(&c.0, &mapa::Mirada { saltar: &[c.0.join("Pictures")], vistos: &v }).unwrap();
    let h: Vec<_> = n.hijos.iter().map(|h| (h.nombre.as_str(), h.sin_medir, h.hijos.len())).collect();
    assert_eq!(h, [("Mia.app", false, 0), ("Library", false, 1), ("Pictures", true, 0)]);
    assert!(n.bytes >= 70 * MB as u64 && n.bytes < 90 * MB as u64 && v.load(Ordering::Relaxed) <= n.bytes);
    assert_eq!(mapa::conocida(&c.0, &c.0.join("Library/Caches")).1, "caches");
    let _ = Huella::de(&c.0);
}

#[test]
fn dice_que_carpeta_ha_crecido() {
    use mapa::{crecido, foto, Nodo};
    fn n(ruta: &str, bytes: u64, hijos: Vec<Nodo>) -> Nodo {
        Nodo { ruta: ruta.into(), bytes, hijos, ..Default::default() }
    }
    let antes = [n("/u", 100, vec![n("/u/a", 60, vec![n("/u/a/x", 50, vec![])]), n("/u/b", 30, vec![]), Nodo { ruta: "/u/c".into(), sin_medir: true, ..Default::default() }])];
    let f = foto(&antes, 1);
    let ahora = [n("/u", 290, vec![n("/u/a", 160, vec![n("/u/a/x", 148, vec![])]), n("/u/b", 30, vec![]), n("/u/c", 90, vec![])])];
    let v: Vec<_> = crecido(&ahora, &f, 20).into_iter().map(|(n, m)| (n.ruta.to_str().unwrap().to_string(), m)).collect();
    assert_eq!(v, [("/u/a/x".to_string(), 98)], "la más concreta, y sin contar lo que antes no se podía mirar");
    // Crece repartida entre muchas cosas: se señala la carpeta.
    let v = crecido(&[n("/u", 190, vec![n("/u/a", 90, vec![]), n("/u/b", 60, vec![])])], &f, 40).iter().map(|(n, m)| (n.ruta.clone(), *m)).collect::<Vec<_>>();
    assert_eq!(v, [("/u".into(), 90)]);
    // Una parte crece y otra mengua: el total no cambia, pero se ve.
    let v = crecido(&[n("/u", 100, vec![n("/u/a", 10, vec![]), n("/u/b", 90, vec![])])], &f, 40).iter().map(|(n, m)| (n.ruta.clone(), *m)).collect::<Vec<_>>();
    assert_eq!(v, [("/u/b".into(), 60)]);
    assert!(crecido(&antes, &f, 1).is_empty());
}
