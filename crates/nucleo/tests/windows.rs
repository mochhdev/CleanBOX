//! Lo que es distinto en Windows. Todo ocurre en carpetas temporales y con una Papelera falsa.
#![cfg(windows)]
use nucleo::catalogo::{self, Ficha};
use nucleo::datos::{Datos, Limpieza, Preferencias};
use nucleo::limpiar::{limpiar, quitar_uno, Estado, Hecho, Huella, Modo, Sistema};
use nucleo::{archivos, duplicados, mapa, medir::medir, proyectos};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

const MB: usize = 1_000_000;

struct Casa(PathBuf);
impl Casa {
    fn nueva() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = nucleo::meta::canonica(&std::env::temp_dir())
            .unwrap()
            .join(format!("cleanbox-w-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(p.join("Papelera")).unwrap();
        Casa(p)
    }
    /// Con «\»: para `mklink` y `attrib`, lo que va tras «/» es una opción.
    fn en(&self, r: &str) -> PathBuf {
        self.0.join(r.replace('/', "\\"))
    }
    fn pon(&self, r: &str, n: usize) -> PathBuf {
        let p = self.en(r);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![1u8; n]).unwrap();
        p
    }
    fn hay(&self, r: &str) -> bool {
        fs::symlink_metadata(self.en(r)).is_ok()
    }
    /// Una unión no necesita permisos especiales, al contrario que un enlace simbólico.
    fn une(&self, enlace: &str, destino: &str) {
        let e = self.en(enlace);
        fs::create_dir_all(e.parent().unwrap()).unwrap();
        let ok = Command::new(del_sistema("cmd.exe")).args(["/C", "mklink", "/J"]).arg(&e).arg(self.en(destino)).output().unwrap();
        assert!(ok.status.success(), "{ok:?}");
        assert!(fs::symlink_metadata(&e).unwrap().is_symlink());
    }
    fn analiza(&self, f: &Ficha) -> Vec<Huella> {
        f.objetivos(&self.0, &[]).iter().filter_map(|p| Huella::de(p)).collect()
    }
    fn limpia(&self, f: &Ficha, h: &[Huella], p: &Preferencias, m: Modo) -> Hecho {
        let papelera = |r: &Path| {
            let a = self.0.join("Papelera").join(r.file_name().unwrap());
            fs::rename(r, &a).map(|()| a).map_err(|e| e.to_string())
        };
        limpiar(f, h, p, m, &Sistema { usuario: &self.0, papelera: &papelera, abierta: &|_| None })
    }
}
impl Drop for Casa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn del_sistema(programa: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join(programa)
}

fn leer(rutas: &str, extra: &str) -> Result<Vec<Ficha>, String> {
    catalogo::leer(&format!("[[cache]]\nid='x'\nnombre='X'\ngrupo='decide'\nexplicacion=''\netiqueta=''\nrutas={rutas}\n{extra}"))
}

fn ficha(rutas: &str, extra: &str) -> Ficha {
    leer(rutas, extra).unwrap().remove(0)
}

fn del_catalogo(id: &str) -> Ficha {
    catalogo::del_equipo().into_iter().find(|f| f.id == id).unwrap()
}

fn protege(r: PathBuf) -> Preferencias {
    Preferencias { protegidas: vec![r], ..Default::default() }
}

fn solo_lectura(p: &Path) {
    let mut x = fs::metadata(p).unwrap().permissions();
    x.set_readonly(true);
    fs::set_permissions(p, x).unwrap();
}

#[test]
fn el_catalogo_es_valido_y_no_toca_datos() {
    let c = catalogo::del_equipo();
    assert!(c.len() > 15);
    for f in &c {
        assert!(!f.explicacion.is_empty() && !f.rutas.is_empty(), "{}", f.id);
        assert!(f.cerrar.iter().all(|a| a.ends_with(".exe")), "{}", f.id);
        for r in &f.rutas {
            assert!(r.starts_with("AppData/") || r.starts_with('.'), "{r}");
            for malo in ["Cookies", "Login", "Network", "Session", "Storage/", "IndexedDB", "Local State", "Documents"] {
                assert!(!r.contains(malo), "{r}");
            }
            assert!(!r.ends_with("User Data") && !r.ends_with("Default") && !r.ends_with("Profile *") && !r.ends_with("Profiles/*"), "{r}");
        }
    }
}

#[test]
fn comodines_en_medio_solo_en_sitios_concretos() {
    for r in ["['../x']", "['C:/x']", "['/x']", "['*']", "['AppData/*/x']", "['*/a/b']", "['a/../../b']", "['a\\..\\..\\b']"] {
        assert!(leer(r, "").is_err(), "{r}");
    }
    let c = Casa::nueva();
    let base = "AppData/Local/Google/Chrome/User Data";
    for p in ["Default", "Profile 1", "profile 2", "System Profile"] {
        c.pon(&format!("{base}/{p}/Cache/f"), 10);
        c.pon(&format!("{base}/{p}/Network/Cookies"), 10);
    }
    let f = del_catalogo("chrome");
    assert_eq!(f.objetivos(&c.0, &[]).len(), 3, "Default y los dos perfiles, sin distinguir mayúsculas");
    assert_eq!(c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo).estado, Estado::Hecho);
    assert!(!c.hay(&format!("{base}/Default/Cache")) && !c.hay(&format!("{base}/profile 2/Cache")));
    assert!(c.hay(&format!("{base}/System Profile/Cache/f")) && c.hay(&format!("{base}/Profile 1/Network/Cookies")));
}

#[test]
fn lo_que_no_esta_en_el_catalogo_no_se_propone() {
    let c = Casa::nueva();
    c.pon("AppData/Local/Rara/Cache/f", 10);
    c.pon("AppData/Local/Rara/datos", 10);
    assert!(catalogo::desconocidas(&c.0, &catalogo::del_equipo()).is_empty());
}

#[test]
fn una_union_no_se_sigue() {
    let c = Casa::nueva();
    c.pon("L/A/f", 20_000);
    let intacto = c.pon("Documents/importante", 5 * MB);
    c.une("L/A/sub/trampa", "Documents");
    assert!(medir(&c.0.join("L/A")).bytes < MB as u64);
    let f = ficha("['L/A']", "");
    let r = c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo);
    assert_eq!(r.estado, Estado::Hecho, "{r:?}");
    assert!(intacto.exists() && !c.hay("L/A"));
    // La propia carpeta es una unión.
    c.une("L/B", "Documents");
    assert!(ficha("['L/B']", "").objetivos(&c.0, &[]).is_empty());
    assert!(ficha("['L/*']", "").objetivos(&c.0, &[]).is_empty());
    // Dentro de una carpeta que se vacía, tampoco cuenta.
    c.une("T/B", "Documents");
    assert!(ficha("['T']", "contenido=true").objetivos(&c.0, &[]).is_empty());
    assert!(intacto.exists());
}

#[test]
fn una_union_puesta_despues_del_analisis() {
    let c = Casa::nueva();
    c.pon("L/C/A/f", 20_000);
    let intacto = c.pon("Documents/A/importante", 20_000);
    let normal = ficha("['L/C/A']", "");
    let vaciar = ficha("['L/C']", "contenido=true");
    let (h1, h2) = (c.analiza(&normal), c.analiza(&vaciar));
    assert!(h1.len() == 1 && h2.len() == 1);
    fs::rename(c.0.join("L/C"), c.0.join("L/viejo")).unwrap();
    c.une("L/C", "Documents");
    for (f, h) in [(normal, h1), (vaciar, h2)] {
        assert_eq!(c.limpia(&f, &h, &Default::default(), Modo::Definitivo).estado, Estado::Omitido);
    }
    assert!(intacto.exists());
}

#[test]
fn quita_lo_de_solo_lectura() {
    let c = Casa::nueva();
    solo_lectura(&c.pon("L/A/sub/f", 20_000));
    let f = ficha("['L/A']", "");
    let r = c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo);
    assert_eq!(r.estado, Estado::Hecho, "{r:?}");
    assert!(r.bytes >= 20_000 && !c.hay("L/A"));
}

#[test]
fn lo_que_esta_en_uso_se_queda_y_el_resto_se_va() {
    let c = Casa::nueva();
    c.pon("L/A/a/f", 20_000);
    let usado = c.pon("L/A/m/usado", 30_000);
    c.pon("L/A/z/f", 20_000);
    let abierto = fs::OpenOptions::new().read(true).share_mode(0).open(&usado).unwrap();
    let f = ficha("['L/A']", "");
    let r = c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo);
    assert_eq!(r.estado, Estado::Parcial, "{r:?}");
    assert!(r.motivo.unwrap().contains("en uso"));
    assert!((40_000..50_000).contains(&r.bytes), "solo cuenta lo que se fue: {}", r.bytes);
    assert!(c.hay("L/A/m/usado") && !c.hay("L/A/a") && !c.hay("L/A/z"));
    drop(abierto);
    assert_eq!(c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo).estado, Estado::Hecho);
}

#[test]
fn los_temporales_se_vacian_sin_quitar_la_carpeta() {
    let c = Casa::nueva();
    c.pon("AppData/Local/Temp/uno/f", 20_000);
    let usado = c.pon("AppData/Local/Temp/usado.tmp", 20_000);
    let f = del_catalogo("temporales");
    assert!(c.analiza(&f).is_empty(), "lo reciente no se ofrece");
    let hace = std::time::SystemTime::now() - std::time::Duration::from_secs(4 * 86_400);
    for r in ["uno/f", "usado.tmp"] {
        fs::OpenOptions::new().write(true).open(c.en(&format!("AppData/Local/Temp/{r}"))).unwrap().set_modified(hace).unwrap();
    }
    c.pon("AppData/Local/Temp/mezcla/viejo", 10);
    c.pon("AppData/Local/Temp/nuevo.tmp", 10);
    let h = c.analiza(&f);
    assert_eq!(h.len(), 2);
    let abierto = fs::OpenOptions::new().read(true).share_mode(0).open(&usado).unwrap();
    assert_eq!(c.limpia(&f, &h, &Default::default(), Modo::Definitivo).estado, Estado::Parcial);
    drop(abierto);
    assert!(c.hay("AppData/Local/Temp/nuevo.tmp") && usado.exists() && !c.hay("AppData/Local/Temp/uno"));
}

#[test]
fn proteger_no_distingue_mayusculas() {
    let c = Casa::nueva();
    c.pon("L/Uno/dentro/f", 20_000);
    let f = ficha("['L/Uno']", "");
    let h = c.analiza(&f);
    // Una carpeta que no existe no se puede normalizar: se compara tal cual se guardó.
    let mayusculas = PathBuf::from(c.0.join("L/Uno/dentro").to_string_lossy().to_uppercase());
    let ya_no_existe = PathBuf::from(c.0.join("L/uno/OTRA").to_string_lossy().to_uppercase());
    for p in [mayusculas, ya_no_existe] {
        assert_eq!(c.limpia(&f, &h, &protege(p.clone()), Modo::Definitivo).estado, Estado::Omitido, "{p:?}");
    }
    assert!(c.hay("L/Uno/dentro/f"));
}

#[test]
fn proteger_un_programa_cubre_su_cache() {
    let c = Casa::nueva();
    let f = del_catalogo("chrome");
    c.pon("AppData/Local/Google/Chrome/User Data/Default/Cache/f", 20_000);
    let h = c.analiza(&f);
    assert_eq!(h.len(), 1);
    for p in ["Programas/CHROME.EXE", "Programas/Chrome"] {
        assert_eq!(c.limpia(&f, &h, &protege(c.0.join(p)), Modo::Definitivo).estado, Estado::Omitido, "{p}");
    }
    assert_eq!(c.limpia(&f, &h, &protege(c.0.join("Programas/otro.exe")), Modo::Definitivo).estado, Estado::Hecho);
}

#[test]
fn si_cambia_despues_de_verlo_no_se_borra() {
    let c = Casa::nueva();
    let s = Sistema { usuario: &c.0, papelera: &|_| Err("no".into()), abierta: &|_| None };
    let quita = |h: &Huella| quitar_uno("x", h, &[], Modo::Definitivo, &s, &|r| archivos::permitida(&c.0, r)).estado;
    let p = c.pon("Downloads/f.zip", 1000);
    let h = Huella::exacta(&p).unwrap();
    c.pon("Downloads/f.zip", 1001);
    assert_eq!(quita(&h), Estado::Omitido);
    // Otra carpeta con el mismo nombre no es la que se analizó.
    c.pon("L/A/f", 10);
    let f = ficha("['L/A']", "");
    let vieja = c.analiza(&f);
    fs::rename(c.0.join("L/A"), c.0.join("L/vieja")).unwrap();
    c.pon("L/A/nueva", 10);
    assert_eq!(c.limpia(&f, &vieja, &Default::default(), Modo::Definitivo).estado, Estado::Omitido);
    assert!(c.hay("L/A/nueva"));
    assert_eq!(quita(&Huella::exacta(&p).unwrap()), Estado::Hecho);
    assert!(!p.exists());
}

#[test]
fn archivos_grandes_solo_en_sus_carpetas() {
    let c = Casa::nueva();
    let video = c.pon("Videos/v.mp4", 2 * MB);
    c.pon("Documents/peque", 10);
    c.pon("AppData/Local/x", 2 * MB);
    c.pon("Fuera/x", 2 * MB);
    c.une("Documents/enlace", "Fuera");
    let v = archivos::buscar(&c.0, MB as u64).archivos;
    assert_eq!(v.iter().map(|a| a.huella.ruta.clone()).collect::<Vec<_>>(), [video.clone()]);
    assert!(archivos::permitida(&c.0, &video));
    for r in ["Videos", "AppData/Local/x", "Fuera/x", "Documents/enlace/x", "Documents/../Fuera/x"] {
        assert!(!archivos::permitida(&c.0, &c.0.join(r)), "{r}");
    }
}

#[test]
fn duplicados_identicos_de_verdad() {
    let c = Casa::nueva();
    let a = c.pon("Documents/tema.pdf", 2 * MB);
    let b = c.pon("Downloads/tema (1).pdf", 2 * MB);
    let casi = c.pon("Documents/casi.pdf", 2 * MB);
    let mut x = fs::read(&casi).unwrap();
    x[MB] = 8;
    fs::write(&casi, x).unwrap();
    // El mismo archivo con dos nombres no es una copia.
    fs::hard_link(&b, c.0.join("Downloads/tema (2).pdf")).unwrap();
    c.pon("Documents/web/node_modules/tema.pdf", 2 * MB);
    let g = duplicados::buscar(&c.0, MB as u64).grupos;
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].copias.len(), 2, "{g:?}");
    assert_eq!(g[0].copias[0].huella.ruta, a, "propone quedarse la de Documentos");
    assert!(g[0].sobra() >= 2 * MB as u64 && g[0].copias.iter().all(|c| !c.comparte));
}

/// «attrib +O» marca el archivo como si solo estuviera en la nube.
#[test]
fn lo_que_esta_en_la_nube_ni_se_abre_ni_cuenta() {
    let c = Casa::nueva();
    let a = c.pon("Documents/a.bin", 30 * MB);
    let b = c.pon("Documents/b.bin", 30 * MB);
    assert!(Command::new(del_sistema("attrib.exe")).arg("+O").arg(&b).status().unwrap().success());
    assert!(nucleo::meta::en_la_nube(&fs::symlink_metadata(&b).unwrap()));
    assert_eq!(archivos::buscar(&c.0, MB as u64).archivos.len(), 1);
    assert!(duplicados::buscar(&c.0, MB as u64).grupos.is_empty());
    assert!(duplicados::iguales(&a, &b).is_err());
    let v = AtomicU64::new(0);
    let n = mapa::mirar(&c.0, &mapa::Mirada { saltar: &[], vistos: &v }).unwrap();
    assert!(n.bytes >= 30 * MB as u64 && n.bytes < 35 * MB as u64);
}

#[test]
fn mapa_no_entra_donde_no_debe() {
    let c = Casa::nueva();
    c.pon("Grande/x", 30 * MB);
    c.pon("Saltada/x", 30 * MB);
    c.une("Grande/union", "Saltada");
    let v = AtomicU64::new(0);
    let n = mapa::mirar(&c.0, &mapa::Mirada { saltar: &[c.0.join("SALTADA")], vistos: &v }).unwrap();
    let h: Vec<_> = n.hijos.iter().map(|h| (h.nombre.as_str(), h.sin_medir)).collect();
    assert_eq!(h, [("Grande", false), ("Saltada", true)]);
    assert!(n.bytes < 35 * MB as u64);
    assert_eq!(mapa::conocida(&c.0, &c.0.join("AppData").join("local").join("Temp")).1, "caches");
    assert_eq!(mapa::conocida(&c.0, &c.0.join("Downloads")).1, "archivos");
    assert!(!mapa::conocida(&c.0, Path::new(r"C:\Program Files")).0.is_empty());
}

#[test]
fn proyecto_con_dependencias() {
    let c = Casa::nueva();
    c.pon("Proyectos/web/package.json", 9);
    c.pon("Proyectos/web/node_modules/a/x", 6 * MB);
    let intacto = c.pon("Proyectos/comun/fuente.js", 100);
    // Los paquetes enlazados de npm y pnpm son uniones hacia otra carpeta.
    c.une("Proyectos/web/node_modules/comun", "Proyectos/comun");
    c.pon("Proyectos/scripts/bin/mio", 6 * MB);
    c.pon("AppData/Local/otra/package.json", 9);
    c.pon("AppData/Local/otra/node_modules/x", 6 * MB);
    let b = proyectos::buscar(&c.0);
    assert_eq!(b.proyectos.len(), 1, "{:?}", b.proyectos);
    let h = &b.proyectos[0].carpetas[0].huella;
    assert_eq!(h.ruta, c.0.join("Proyectos").join("web").join("node_modules"));
    for r in ["Proyectos/web", "Proyectos/scripts/bin", "AppData/Local/otra/node_modules", "appdata/Local/otra/node_modules"] {
        assert!(!proyectos::permitida(&c.0, &c.0.join(r)), "{r}");
    }
    let s = Sistema { usuario: &c.0, papelera: &|_| Err("no".into()), abierta: &|_| None };
    let r = quitar_uno("x", h, &[], Modo::Definitivo, &s, &|r| proyectos::permitida(&c.0, r));
    assert_eq!(r.estado, Estado::Hecho, "{r:?}");
    assert!(!h.ruta.exists() && intacto.exists() && c.hay("Proyectos/web/package.json"));
}

#[test]
fn preferencias_e_historial() {
    let c = Casa::nueva();
    let d = Datos::en(&c.0);
    assert_eq!(d.preferencias().unwrap(), Preferencias::default());
    let mut p = protege(PathBuf::from(r"C:\Datos\Ñandú"));
    d.guardar_preferencias(&p).unwrap();
    // La segunda vez sustituye un archivo que ya existe.
    p.excluidas.push("npm".into());
    d.guardar_preferencias(&p).unwrap();
    assert_eq!(d.preferencias().unwrap(), p);
    let mut l = Limpieza { momento: 7, tipo: Default::default(), modo: Modo::Papelera, terminada: false, hechos: vec![], libre_antes: 1, libre_despues: 1 , iphone: false};
    d.empezar(&l).unwrap();
    l.terminada = true;
    d.actualizar(&l).unwrap();
    assert!(d.historial().unwrap().len() == 1 && d.historial().unwrap()[0].terminada);
    let dir = "AppData/Roaming/app.cleanbox.escritorio";
    assert!(!c.hay(&format!("{dir}/preferencias.json.nuevo")));
    fs::write(c.0.join(dir).join("preferencias.json"), "{mal").unwrap();
    assert!(d.preferencias().is_err());
}
