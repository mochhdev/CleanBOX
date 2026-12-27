//! Todo ocurre en carpetas temporales y con una Papelera falsa.
#![cfg(unix)]
use nucleo::catalogo::{self, Ficha};
use nucleo::datos::{Datos, Limpieza, Preferencias};
use nucleo::limpiar::{limpiar, Estado, Hecho, Huella, Modo, Sistema};
use nucleo::procesos;
use std::cell::Cell;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Casa(PathBuf);
impl Casa {
    fn nueva() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("cleanbox-l-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(p.join(".Trash")).unwrap();
        Casa(p)
    }
    fn pon(&self, r: &str) -> PathBuf {
        let p = self.0.join(r);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![1u8; 20_000]).unwrap();
        p
    }
    fn hay(&self, r: &str) -> bool {
        fs::symlink_metadata(self.0.join(r)).is_ok()
    }
    fn analiza(&self, f: &Ficha) -> Vec<Huella> {
        f.objetivos(&self.0, &[]).iter().filter_map(|p| Huella::de(p)).collect()
    }
    fn limpia(&self, f: &Ficha, h: &[Huella], p: &Preferencias, m: Modo) -> Hecho {
        self.limpia_con(f, h, p, m, &|_| None)
    }
    fn limpia_con(&self, f: &Ficha, h: &[Huella], p: &Preferencias, m: Modo, abierta: &dyn Fn(&[String]) -> Option<String>) -> Hecho {
        let papelera = |r: &Path| {
            let a = self.0.join(".Trash").join(r.file_name().unwrap());
            fs::rename(r, &a).map(|()| a).map_err(|e| e.to_string())
        };
        limpiar(f, h, p, m, &Sistema { usuario: &self.0, papelera: &papelera, abierta })
    }
}
impl Drop for Casa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ficha(rutas: &str, extra: &str) -> Ficha {
    let grupo = "grupo='decide'";
    catalogo::leer(&format!("[[cache]]\nid='x'\nnombre='X'\nexplicacion=''\netiqueta=''\nrutas={rutas}\n{grupo}\n{extra}")).unwrap().remove(0)
}

#[test]
fn papelera_y_definitivo() {
    let c = Casa::nueva();
    let f = ficha("['Library/Caches/A']", "");
    c.pon("Library/Caches/A/s/f");
    c.pon("Library/Caches/otra/f");
    let r = c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Papelera);
    assert_eq!(r.estado, Estado::Hecho);
    assert!(r.bytes >= 20_000 && c.hay(".Trash/A/s/f") && !c.hay("Library/Caches/A"));
    c.pon("Library/Caches/A/s/f");
    let r = c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo);
    assert_eq!(r.estado, Estado::Hecho);
    assert!(!c.hay("Library/Caches/A") && c.hay("Library/Caches/otra/f"));
}

/// Una app falsa con su identificador.
fn app(c: &Casa, nombre: &str, id: &str) -> PathBuf {
    let a = c.0.join(format!("Applications/{nombre}.app"));
    fs::create_dir_all(a.join("Contents")).unwrap();
    fs::write(a.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>")).unwrap();
    a
}

fn protege(r: PathBuf) -> Preferencias {
    Preferencias { protegidas: vec![r], ..Default::default() }
}

#[test]
fn proteger_una_app_cubre_todo_lo_suyo() {
    let c = Casa::nueva();
    c.pon("Library/Caches/com.electron.smowlcm.ShipIt/f");
    c.pon("Library/Caches/bueno.ShipIt/f");
    let p = protege(app(&c, "SmowlCM", "com.electron.smowlcm"));
    let f = catalogo::mac().into_iter().find(|f| f.id == "actualizadores").unwrap();
    // Con las huellas de antes de protegerla.
    let r = c.limpia(&f, &c.analiza(&f), &p, Modo::Definitivo);
    assert_eq!(r.estado, Estado::Parcial);
    assert!(c.hay("Library/Caches/com.electron.smowlcm.ShipIt/f") && !c.hay("Library/Caches/bueno.ShipIt"));
}

#[test]
fn proteger_documentos_codex_cubre_la_cache_de_codex() {
    let c = Casa::nueva();
    c.pon("Documents/Codex/x");
    c.pon(".cache/codex-runtimes/f");
    c.pon("Library/Logs/com.openai.codex/f");
    c.pon("Library/Logs/codexia/f");
    let p = protege(c.0.join("Documents/Codex"));
    let de = |id: &str| catalogo::mac().into_iter().find(|f| f.id == id).unwrap();
    assert_eq!(c.limpia(&de("codex"), &c.analiza(&de("codex")), &p, Modo::Definitivo).estado, Estado::Omitido);
    c.limpia(&de("registros"), &c.analiza(&de("registros")), &p, Modo::Definitivo);
    assert!(c.hay(".cache/codex-runtimes/f") && c.hay("Library/Logs/com.openai.codex/f"));
    // Solo palabras completas: "codexia" no es Codex.
    assert!(!c.hay("Library/Logs/codexia"));
}

#[test]
fn proteger_una_app_por_su_nombre_cubre_su_ficha() {
    let c = Casa::nueva();
    c.pon("Library/Caches/Google/Chrome/f");
    let p = protege(app(&c, "Google Chrome", "com.google.Chrome"));
    let f = catalogo::mac().into_iter().find(|f| f.id == "chrome").unwrap();
    assert_eq!(c.limpia(&f, &c.analiza(&f), &p, Modo::Papelera).estado, Estado::Omitido);
    assert!(c.hay("Library/Caches/Google/Chrome/f"));
}

#[test]
fn una_app_protegida_escondida_dentro_frena_la_carpeta() {
    let c = Casa::nueva();
    c.pon("L/A/b/com.electron.smowlcm/datos");
    let f = ficha("['L/A']", "");
    let p = protege(app(&c, "SmowlCM", "com.electron.smowlcm"));
    let r = c.limpia(&f, &c.analiza(&f), &p, Modo::Definitivo);
    assert_eq!((r.estado, r.bytes), (Estado::Omitido, 0));
}

#[test]
fn sin_protecciones_todo_lo_decide_el_usuario() {
    let c = Casa::nueva();
    c.pon("Library/Caches/JetBrains/IntelliJIdea2026.2/f");
    c.pon("Library/Caches/rara/f");
    let actual = catalogo::mac().into_iter().find(|f| f.id == "ide-actual").unwrap();
    let rara = catalogo::desconocidas(&c.0, &catalogo::mac()).remove(0);
    for f in [actual, rara] {
        assert_eq!(c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Papelera).estado, Estado::Hecho);
    }
    assert!(c.hay(".Trash/rara/f"));
}

#[test]
fn rastros_de_cleanbox_solo_los_suyos() {
    let c = Casa::nueva();
    let r = nucleo::desinstalar::rastros(&c.0, &[c.0.join("T")]);
    assert!(r.iter().all(|p| p.starts_with(&c.0) && p.to_str().unwrap().contains("app.cleanbox.escritorio")));
    let a = app(&c, "CleanBOX", "app.cleanbox.escritorio");
    assert_eq!(nucleo::desinstalar::app_de(&a.join("Contents/MacOS/CleanBOX")), Some(a));
    let b = app(&c, "Otra", "com.otra");
    assert_eq!(nucleo::desinstalar::app_de(&b.join("Contents/MacOS/Otra")), None);
}

#[test]
fn enlaces_puestos_despues_del_analisis() {
    let c = Casa::nueva();
    c.pon("L/C/A/f");
    let intacto = c.pon("Documentos/A/importante");
    let f = ficha("['L/C/A']", "");
    let h = c.analiza(&f);
    // El padre pasa a ser un enlace hacia Documentos.
    fs::rename(c.0.join("L/C"), c.0.join("L/viejo")).unwrap();
    symlink(c.0.join("Documentos"), c.0.join("L/C")).unwrap();
    assert_eq!(c.limpia(&f, &h, &Default::default(), Modo::Definitivo).estado, Estado::Omitido);
    assert!(intacto.exists());
}

#[test]
fn enlaces_de_dentro_no_se_siguen() {
    let c = Casa::nueva();
    c.pon("L/A/f");
    let intacto = c.pon("Documentos/importante");
    symlink(c.0.join("Documentos"), c.0.join("L/A/trampa")).unwrap();
    let f = ficha("['L/A']", "");
    assert_eq!(c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo).estado, Estado::Hecho);
    assert!(intacto.exists() && !c.hay("L/A"));
}

#[test]
fn carpeta_cambiada_por_otra() {
    let c = Casa::nueva();
    c.pon("L/A/f");
    let f = ficha("['L/A']", "");
    let h = c.analiza(&f);
    fs::rename(c.0.join("L/A"), c.0.join("L/vieja")).unwrap();
    c.pon("L/A/nueva");
    assert_eq!(c.limpia(&f, &h, &Default::default(), Modo::Papelera).estado, Estado::Omitido);
    assert!(c.hay("L/A/nueva"));
}

#[test]
fn ruta_fuera_de_la_ficha() {
    let c = Casa::nueva();
    c.pon("L/A/f");
    c.pon("Documentos/f");
    let h = Huella::de(&c.0.join("Documentos")).unwrap();
    assert_eq!(c.limpia(&ficha("['L/A']", ""), &[h], &Default::default(), Modo::Definitivo).estado, Estado::Omitido);
    assert!(c.hay("Documentos/f"));
}

#[test]
fn protegidas_desde_la_lista_o_por_carpeta() {
    let c = Casa::nueva();
    c.pon("L/A/b/f");
    let f = ficha("['L/A']", "");
    let h = c.analiza(&f);
    let excluida = Preferencias { excluidas: vec!["x".into()], ..Default::default() };
    let dentro = Preferencias { protegidas: vec![c.0.join("L/A/b")], ..Default::default() };
    let encima = Preferencias { protegidas: vec![c.0.join("L")], ..Default::default() };
    for p in [excluida, dentro, encima] {
        assert_eq!(c.limpia(&f, &h, &p, Modo::Definitivo).estado, Estado::Omitido, "{p:?}");
    }
    assert!(c.hay("L/A/b/f"));
}

#[test]
fn app_abierta_desde_el_principio_o_a_mitad() {
    let c = Casa::nueva();
    c.pon("L/A/f");
    c.pon("L/B/f");
    let f = ficha("['L/A', 'L/B']", "cerrar=['Chrome']");
    let h = c.analiza(&f);
    let r = c.limpia_con(&f, &h, &Default::default(), Modo::Definitivo, &|a| a.first().cloned());
    assert_eq!(r.estado, Estado::Omitido);
    assert!(r.motivo.unwrap().contains("Chrome"));
    let n = Cell::new(0);
    let r = c.limpia_con(&f, &h, &Default::default(), Modo::Definitivo, &|a| {
        n.set(n.get() + 1);
        (n.get() > 1).then(|| a[0].clone())
    });
    assert_eq!(r.estado, Estado::Parcial);
    assert!(!c.hay("L/A") && c.hay("L/B/f"));
}

#[test]
fn sin_permiso_cuenta_solo_lo_que_se_fue() {
    let c = Casa::nueva();
    c.pon("L/A/a/f");
    c.pon("L/A/z/f");
    let z = c.0.join("L/A/z");
    fs::set_permissions(&z, fs::Permissions::from_mode(0o500)).unwrap();
    let f = ficha("['L/A']", "");
    let r = c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Definitivo);
    fs::set_permissions(&z, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(r.estado != Estado::Hecho && r.motivo.is_some());
    assert!(c.hay("L/A/z/f"));
    assert_eq!(r.bytes > 0, !c.hay("L/A/a/f"));
}

#[test]
fn la_papelera_falla_y_no_se_borra_nada() {
    let c = Casa::nueva();
    c.pon("L/A/f");
    fs::remove_dir(c.0.join(".Trash")).unwrap();
    let f = ficha("['L/A']", "");
    assert_eq!(c.limpia(&f, &c.analiza(&f), &Default::default(), Modo::Papelera).estado, Estado::Omitido);
    assert!(c.hay("L/A/f"));
}

#[test]
fn registros_se_vacian_sin_quitar_la_carpeta_ni_lo_nuevo() {
    let c = Casa::nueva();
    c.pon("L/Logs/uno/f");
    c.pon("L/Logs/suelto.log");
    let f = ficha("['L/Logs']", "contenido=true");
    let h = c.analiza(&f);
    c.pon("L/Logs/nuevo.log");
    assert_eq!(c.limpia(&f, &h, &Default::default(), Modo::Definitivo).estado, Estado::Hecho);
    assert!(c.hay("L/Logs/nuevo.log") && !c.hay("L/Logs/uno") && !c.hay("L/Logs/suelto.log"));
}

#[test]
fn desconocidas_sin_las_del_catalogo() {
    let c = Casa::nueva();
    for d in ["Google/Chrome", "raro", "pip"] {
        c.pon(&format!("Library/Caches/{d}/f"));
    }
    let v = catalogo::desconocidas(&c.0, &catalogo::mac());
    assert_eq!(v.iter().map(|f| f.nombre.as_str()).collect::<Vec<_>>(), ["raro"]);
}

#[test]
fn reconoce_apps_abiertas() {
    let p = |s: &str| vec![PathBuf::from(s)];
    let a = |s: &str| vec![s.to_string()];
    assert!(procesos::abierta(&a("IntelliJ IDEA"), &p("/Applications/IntelliJ IDEA CE.app/Contents/MacOS/idea")).is_some());
    assert!(procesos::abierta(&a("Codex"), &p("/opt/homebrew/bin/codex")).is_some());
    assert!(procesos::abierta(&a("Xcode"), &p("/Applications/Xcoder/bin/x")).is_none());
    let yo = std::env::current_exe().unwrap();
    assert!(procesos::abiertos().iter().any(|p| p.file_name() == yo.file_name()));
}

#[test]
fn preferencias_e_historial() {
    let c = Casa::nueva();
    let d = Datos::en(&c.0);
    assert_eq!(d.preferencias().unwrap(), Preferencias::default());
    let p = Preferencias { excluidas: vec!["npm".into()], protegidas: vec!["/a".into()], permisos: Some(nucleo::datos::Recuerdo::Sesion), ..Default::default() };
    d.guardar_preferencias(&p).unwrap();
    assert_eq!(d.preferencias().unwrap(), p);
    let mut l = Limpieza { momento: 7, tipo: Default::default(), modo: Modo::Papelera, terminada: false, hechos: vec![], libre_antes: 1, libre_despues: 1 , iphone: false};
    d.empezar(&l).unwrap();
    // Si la app se cierra aquí, queda como no terminada.
    assert!(!d.historial().unwrap()[0].terminada);
    l.terminada = true;
    d.actualizar(&l).unwrap();
    assert!(d.historial().unwrap()[0].terminada);
    assert_eq!(d.historial().unwrap().len(), 1);
    // Un archivo dañado da error: no se pierden las exclusiones sin avisar.
    fs::write(c.0.join("Library/Application Support/app.cleanbox.escritorio/preferencias.json"), "{mal").unwrap();
    assert!(d.preferencias().is_err());
}

/// Usa la Papelera real con un archivo de prueba y lo retira después.
#[test]
#[ignore]
fn papelera_real() {
    let c = Casa::nueva();
    let p = c.pon("cleanbox-prueba-papelera/f");
    let destino = nucleo::sistema::a_papelera(p.parent().unwrap()).unwrap();
    assert!(!p.exists());
    assert!(destino.file_name().unwrap().to_str().unwrap().starts_with("cleanbox-prueba-papelera"));
    fs::remove_dir_all(&destino).unwrap();
}
