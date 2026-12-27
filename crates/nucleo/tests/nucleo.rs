#![cfg(unix)]
use nucleo::{catalogo, medir::medir};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// Carpeta temporal propia de cada prueba; se borra al terminar.
struct Temp(PathBuf);
impl Temp {
    fn nueva() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!("cleanbox-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&p).unwrap();
        Temp(p)
    }
    fn archivo(&self, r: &str, n: usize) -> PathBuf {
        let p = self.0.join(r);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![7u8; n]).unwrap();
        p
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ficha(rutas: &str, extra: &str) -> Result<Vec<catalogo::Ficha>, String> {
    catalogo::leer(&format!("[[cache]]\nid='x'\nnombre='x'\ngrupo='decide'\nexplicacion=''\netiqueta=''\nrutas={rutas}\n{extra}"))
}

fn nombres(v: Vec<PathBuf>) -> Vec<String> {
    v.iter().map(|p| p.file_name().unwrap().to_str().unwrap().to_string()).collect()
}

#[test]
fn mide_igual_que_du() {
    let t = Temp::nueva();
    for i in 0..60 {
        t.archivo(&format!("a/{}/f{i}", i % 7), 1000 * i);
    }
    let o = t.archivo("a/duro", 90_000);
    fs::hard_link(&o, t.0.join("a/duro2")).unwrap();
    let du = Command::new("du").arg("-sk").arg(&t.0).output().unwrap();
    let kib: u64 = String::from_utf8(du.stdout).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert_eq!(medir(&t.0).bytes / 1024, kib);
}

#[test]
fn no_sigue_enlaces() {
    let t = Temp::nueva();
    t.archivo("fuera/grande", 5_000_000);
    fs::create_dir(t.0.join("cache")).unwrap();
    symlink(t.0.join("fuera"), t.0.join("cache/trampa")).unwrap();
    assert!(medir(&t.0.join("cache")).bytes < 100_000);
}

#[test]
fn avisa_de_lo_que_no_puede_leer() {
    let t = Temp::nueva();
    t.archivo("c/privada/f", 10);
    let p = t.0.join("c/privada");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o000)).unwrap();
    let m = medir(&t.0.join("c"));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(m.sin_leer, 1);
}

#[test]
fn el_catalogo_de_mac_es_valido() {
    let c = catalogo::mac();
    assert!(c.len() > 10);
    assert!(c.iter().all(|f| !f.explicacion.is_empty() && !f.rutas.is_empty()));
}

#[test]
fn rechaza_rutas_peligrosas() {
    for r in ["['../x']", "['/etc']", "['']", "['*']", "['Library/*/x']", "['a/../../b']", "['.']"] {
        assert!(ficha(r, "").is_err(), "{r}");
    }
}

#[test]
fn ignora_carpetas_que_son_enlaces() {
    let t = Temp::nueva();
    t.archivo("real/c/f", 1);
    fs::create_dir(t.0.join("Library")).unwrap();
    symlink(t.0.join("real"), t.0.join("Library/Caches")).unwrap();
    symlink(t.0.join("real/c"), t.0.join("Library/c")).unwrap();
    for r in ["['Library/Caches/c']", "['Library/c']", "['Library/*']"] {
        assert!(ficha(r, "").unwrap()[0].carpetas(&t.0).is_empty(), "{r}");
    }
}

#[test]
fn separa_version_actual_y_antiguas() {
    let t = Temp::nueva();
    for d in ["IntelliJIdea2025.2", "IntelliJIdea2026.2", "IntelliJIdea2026.10", "CLion2024.1", "Daemon"] {
        fs::create_dir_all(t.0.join("J").join(d)).unwrap();
    }
    let v = |q: &str| nombres(ficha("['J/*']", &format!("versiones='{q}'")).unwrap()[0].carpetas(&t.0));
    assert_eq!(v("actual"), ["CLion2024.1", "IntelliJIdea2026.10"]);
    assert_eq!(v("antiguas"), ["IntelliJIdea2025.2", "IntelliJIdea2026.2"]);
}
