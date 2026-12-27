//! Archivos, apps, programas y copias. Todo falso y en carpetas temporales.
#![cfg(unix)]
use nucleo::limpiar::{quitar_uno, Estado, Hecho, Huella, Modo, Sistema};
use nucleo::proteger::Proteccion;
use nucleo::{apps, archivos, copias, procesos};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Casa(PathBuf);
impl Casa {
    fn nueva() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let p = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("cleanbox-2-{}-{n}", std::process::id()));
        fs::create_dir_all(p.join(".Trash")).unwrap();
        Casa(p)
    }
    fn pon(&self, r: &str, n: usize) -> PathBuf {
        let p = self.0.join(r);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, vec![1u8; n]).unwrap();
        p
    }
    fn app(&self, r: &str, id: &str) -> PathBuf {
        let i = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>");
        self.pon(&format!("{r}/Contents/datos"), 50_000);
        fs::write(self.0.join(r).join("Contents/Info.plist"), i).unwrap();
        self.0.join(r)
    }
    fn quita(&self, h: &Huella, ps: &[Proteccion], m: Modo, vale: &dyn Fn(&Path) -> bool) -> Hecho {
        let papelera = |r: &Path| {
            let a = self.0.join(".Trash").join(r.file_name().unwrap());
            fs::rename(r, &a).map(|()| a).map_err(|e| e.to_string())
        };
        quitar_uno("x", h, ps, m, &Sistema { usuario: &self.0, papelera: &papelera, abierta: &|_| None }, vale)
    }
    fn nombres(&self, min: u64) -> Vec<String> {
        archivos::buscar(&self.0, min).archivos.iter().map(|a| a.huella.ruta.strip_prefix(&self.0).unwrap().display().to_string()).collect()
    }
}
impl Drop for Casa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn encuentra_solo_lo_grande_y_no_abre_bibliotecas() {
    let c = Casa::nueva();
    c.pon("Downloads/grande.iso", 900_000);
    c.pon("Downloads/pequeno", 1000);
    c.pon("Documents/clase/a/video.mov", 600_000);
    c.pon("Documents/repo/.git/objects/pack", 900_000);
    c.pon("Music/Music/Music Library.musiclibrary/x/y", 700_000);
    c.pon("Otra/fuera", 900_000);
    symlink(c.0.join("Otra"), c.0.join("Downloads/enlace")).unwrap();
    assert_eq!(c.nombres(500_000), ["Downloads/grande.iso", "Music/Music/Music Library.musiclibrary", "Documents/clase/a/video.mov"]);
    assert!(archivos::buscar(&c.0, 500_000).archivos[1].biblioteca);
}

#[test]
fn avisa_de_carpetas_sin_permiso() {
    let c = Casa::nueva();
    c.pon("Desktop/f", 1);
    fs::set_permissions(c.0.join("Desktop"), fs::Permissions::from_mode(0)).unwrap();
    let b = archivos::buscar(&c.0, 1);
    fs::set_permissions(c.0.join("Desktop"), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(b.sin_permiso, ["Escritorio"]);
}

#[test]
fn archivos_papelera_definitivo_cambiados_y_protegidos() {
    let c = Casa::nueva();
    for n in ["a", "b", "c", "clase/d"] {
        c.pon(&format!("Documents/{n}"), 300_000);
    }
    let vale = |p: &Path| archivos::permitida(&c.0, p);
    let h = |n: &str| Huella::exacta(&c.0.join("Documents").join(n)).unwrap();
    assert_eq!(c.quita(&h("a"), &[], Modo::Papelera, &vale).estado, Estado::Hecho);
    assert!(c.0.join(".Trash/a").exists());
    assert_eq!(c.quita(&h("b"), &[], Modo::Definitivo, &vale).estado, Estado::Hecho);
    // Alguien lo edita después de verlo en la lista.
    let vieja = h("c");
    fs::write(c.0.join("Documents/c"), "trabajo nuevo").unwrap();
    assert_eq!(c.quita(&vieja, &[], Modo::Definitivo, &vale).estado, Estado::Omitido);
    let p = [Proteccion::de(&c.0.join("Documents/clase"))];
    assert_eq!(c.quita(&h("clase/d"), &p, Modo::Definitivo, &vale).estado, Estado::Omitido);
    assert!(c.0.join("Documents/c").exists() && c.0.join("Documents/clase/d").exists());
}

#[test]
fn ruta_ajena_o_por_un_enlace_no_vale() {
    let c = Casa::nueva();
    c.pon("Library/importante", 10);
    c.pon("Downloads/x", 10);
    symlink(c.0.join("Library"), c.0.join("Downloads/enlace")).unwrap();
    for r in ["Library/importante", "Downloads/enlace/importante", "Downloads", "Downloads/../Library/importante"] {
        assert!(!archivos::permitida(&c.0, &c.0.join(r)), "{r}");
    }
    assert!(archivos::permitida(&c.0, &c.0.join("Downloads/x")));
}

#[test]
fn lista_apps_con_sus_avisos() {
    let c = Casa::nueva();
    c.app("Applications/Docker.app", "com.docker.docker");
    c.app("Applications/Adobe/Acrobat.app", "com.adobe.Acrobat.Pro");
    c.app("Applications/CleanBOX.app", "app.cleanbox.escritorio");
    let ajena = c.app("Applications/Zeta.app", "com.zeta.app");
    c.pon("Library/LaunchDaemons/com.adobe.ARMDC.plist", 1);
    fs::set_permissions(&ajena, fs::Permissions::from_mode(0o555)).unwrap();
    let v = apps::listar(&[c.0.join("Applications")], &c.0);
    fs::set_permissions(&ajena, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(v.iter().map(|a| a.nombre.as_str()).collect::<Vec<_>>(), ["Acrobat", "Docker", "Zeta"]);
    assert!(v[0].avisos[0].contains("piezas") && v[1].avisos[0].contains("contenedores"));
    assert!(v[2].con_finder && v[2].avisos.is_empty() && !v[0].con_finder);
}

#[test]
fn restos_solo_por_identificador_exacto() {
    let c = Casa::nueva();
    for r in [
        "Caches/com.a.uno/f", "Caches/com.a.uno.dos/f", "Caches/uno/f", "Preferences/com.a.uno.plist", "Containers/com.a.uno/f",
        "Group Containers/ABCDE12345.com.a.uno/f", "Group Containers/ABCDE12345.com.a.otra/f", "Group Containers/x.com.a.uno/f",
    ] {
        c.pon(&format!("Library/{r}"), 10);
    }
    let v = apps::restos(&c.0, "com.a.uno");
    let n: Vec<_> = v.iter().map(|r| (r.huella.ruta.strip_prefix(c.0.join("Library")).unwrap().display().to_string(), r.datos)).collect();
    let esperado = [("Caches/com.a.uno", false), ("Preferences/com.a.uno.plist", true), ("Containers/com.a.uno", true), ("Group Containers/ABCDE12345.com.a.uno", true)];
    assert_eq!(n, esperado.map(|(a, b)| (a.to_string(), b)));
    for malo in ["../../Documents", "", ".", "..", "sinpunto", "com.a/../../x"] {
        assert!(apps::restos(&c.0, malo).is_empty(), "{malo}");
    }
}

#[test]
fn una_app_que_no_se_puede_borrar_entera_se_detecta_antes() {
    let c = Casa::nueva();
    let a = c.app("Applications/A.app", "com.a.a");
    assert!(apps::borrable(&a));
    let d = a.join("Contents");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).unwrap();
    let b = apps::borrable(&a);
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!b);
}

#[test]
fn mide_y_cierra_un_programa_falso() {
    let c = Casa::nueva();
    let exe = c.app("Applications/Falsa.app", "com.falsa.app").join("Contents/MacOS/Falsa");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::copy("/bin/sleep", &exe).unwrap();
    // Un widget de una app cerrada no cuenta como app abierta.
    let otra = c.app("Applications/Otra.app", "com.otra.app");
    let w = otra.join("Contents/PlugIns/W.appex/W");
    fs::create_dir_all(w.parent().unwrap()).unwrap();
    fs::copy("/bin/sleep", &w).unwrap();
    let mut widget = std::process::Command::new(&w).arg("30").spawn().unwrap();
    let mut hijo = std::process::Command::new(&exe).arg("30").spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let v = procesos::programas(&c.0);
    assert_eq!(v.iter().map(|p| (p.nombre.as_str(), p.es_app)).collect::<Vec<_>>(), [("Falsa", true)]);
    assert!(v[0].memoria > 0 && procesos::app_abierta(&v[0].ruta) && !procesos::app_abierta(&otra));
    widget.kill().unwrap();
    widget.wait().unwrap();
    let espera = std::thread::spawn(move || hijo.wait());
    assert!(procesos::cerrar(&v[0]));
    espera.join().unwrap().unwrap();
    assert!(procesos::programas(&c.0).is_empty());
    let m = procesos::memoria_equipo().unwrap();
    assert!(m.total > 1_000_000_000 && m.usada > m.total / 20 && m.usada + m.archivos <= m.total + m.total / 20 && m.encendido > 0);
}

/// Un `tmutil` falso: guarda las fechas en un archivo y se niega con las del día 20.
fn tmutil(c: &Casa) -> PathBuf {
    let p = c.pon("tmutil", 0);
    let l = c.0.join("copias");
    fs::write(&l, "2026-12-26-012023\n2026-12-20-171917\n").unwrap();
    let l = l.display();
    fs::write(&p, format!("#!/bin/sh\nif [ $1 = destinationinfo ]; then printf 'Name : T7\\nKind : Local\\nName : T7\\n'; exit; fi\nif [ $1 = localsnapshot ]; then echo 2026-12-27-090000 >> '{l}'; exit; fi\nif [ $1 = listlocalsnapshotdates ]; then echo 'Snapshot dates for disk /:'; cat '{l}'; exit; fi\ncase $2 in 2026-12-20*) echo 'Operation not permitted' >&2; exit 1;; esac\ngrep -v \"$2\" '{l}' > '{l}.n'; mv '{l}.n' '{l}'\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn copias_de_time_machine() {
    let c = Casa::nueva();
    let t = tmutil(&c);
    let nada = c.0.join("no-existe");
    assert_eq!(copias::listar(&t).unwrap(), ["2026-12-20-171917", "2026-12-26-012023"]);
    assert!(copias::borrar(&t, &nada, "2026-12-20-171917").unwrap_err().contains("not permitted"));
    copias::borrar(&t, &nada, "2026-12-26-012023").unwrap();
    assert_eq!(copias::listar(&t).unwrap(), ["2026-12-20-171917"]);
    assert!(copias::borrar(&t, &nada, "2026-12-26-012023").unwrap_err().contains("ya la había"));
    for mala in ["/", "", "2026-12-26", "2026-12-26-01202x", "; rm -rf /xxxxxxx"] {
        assert!(!copias::es_fecha(mala) && copias::borrar(&t, &nada, mala).is_err());
    }
}

#[test]
fn copia_que_macos_tiene_en_uso() {
    let c = Casa::nueva();
    let t = tmutil(&c);
    let m = c.pon("mount", 0);
    fs::write(&m, "#!/bin/sh\necho '/dev/disk3s5 on /System/Volumes/Data (apfs, local)'\necho 'com.apple.TimeMachine.2026-12-20-171917.local@/dev/disk3s5 on /Volumes/x y/Data (apfs, read-only)'\n").unwrap();
    fs::set_permissions(&m, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(copias::en_uso(&m), ["2026-12-20-171917"]);
    assert!(copias::en_uso(&c.0.join("no-existe")).is_empty());
    assert!(copias::borrar(&t, &m, "2026-12-20-171917").unwrap_err().contains("en uso"));
    copias::borrar(&t, &m, "2026-12-26-012023").unwrap();
}

#[test]
fn estado_y_punto_de_restauracion() {
    let c = Casa::nueva();
    let t = tmutil(&c);
    let e = copias::estado(&t, &c.0.join("no-existe"));
    assert_eq!(e, copias::Estado { discos: vec!["T7".into()], ..Default::default() });
    assert_eq!(copias::crear(&t).unwrap(), "2026-12-27-090000");
    assert_eq!(copias::listar(&t).unwrap().len(), 3);
}

#[test]
fn ultima_copia_completa_y_su_base() {
    let c = Casa::nueva();
    let t = tmutil(&c);
    let d = c.pon("defaults", 0);
    // La hora de la ficha es universal y la del nombre, la de este equipo.
    let utc = std::process::Command::new("/bin/date").args(["-ju", "-f", "%s", "+%Y-%m-%dT%H:%M:%SZ"]).arg(String::from_utf8(std::process::Command::new("/bin/date").args(["-j", "-f", "%Y-%m-%d-%H%M%S", "2026-12-26-012023", "+%s"]).output().unwrap().stdout).unwrap().trim()).output().unwrap();
    let utc = String::from_utf8(utc.stdout).unwrap();
    fs::write(&d, format!("#!/bin/sh\n[ $1 = export ] || {{ echo 1; exit; }}\necho '<dict><key>ReferenceLocalSnapshotDate</key><date>{}</date><key>SnapshotDates</key><array><date>1970-01-02T00:00:00Z</date><date>1970-01-03T00:00:00Z</date></array><key>Otra</key><date>2030-01-01T00:00:00Z</date></dict>'\n", utc.trim())).unwrap();
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
    let e = copias::estado(&t, &d);
    assert_eq!((e.automaticas, e.ultima, e.leido), (Some(true), Some(172_800), true));
    assert_eq!(e.base, ["2026-12-26-012023"]);
}

#[test]
fn cuanto_liberan_las_copias() {
    let c = Casa::nueva();
    let d = c.pon("diskutil", 0);
    fs::write(&d, "#!/bin/sh\ncat <<X\nSnapshots for disk3s5 (3 found)\n|\n+-- A\n|   Name:        com.apple.TimeMachine.2026-12-26-023043.local\n|   XID:         20\n|\n+-- B\n|   Name:        otra.app\n|   XID:         30\n|\n+-- C\n    Name:        com.apple.TimeMachine.2026-12-20-171917.local\n    XID:         10\nX\n").unwrap();
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
    let v = copias::numeros(&d);
    assert_eq!(v, [("2026-12-20-171917".to_string(), 10), ("2026-12-26-023043".into(), 20), ("otra.app".into(), 30)]);
    let mide = |a: u64, b: u64| Some(b * 1000 + a);
    let l = |xs: &[&str]| copias::liberan(&v, &xs.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &mide);
    assert_eq!(l(&["2026-12-26-023043", "2026-12-20-171917"]), Some(20_010), "seguidas: una sola pregunta");
    assert_eq!(l(&["2026-12-20-171917", "otra.app"]), Some(10_010 + 30_030), "separadas: se suman");
    assert_eq!((l(&[]), l(&["2020-01-01-000000"])), (Some(0), None));
    assert_eq!(copias::liberan(&v, &["otra.app".into()], &|_, _| None), None);
}

#[test]
fn explica_las_apps_y_no_inventa() {
    let c = Casa::nueva();
    c.app("Applications/Docker.app", "com.docker.docker");
    c.app("Applications/Rara.app", "com.rara.app");
    let v = apps::listar(&[c.0.join("Applications")], &c.0);
    assert!(v[0].para.as_deref().unwrap().contains("contenedores") && v[1].para.is_none());
    for (t, n) in [
        ("Copyright © 2015-2026 Docker Inc.All Rights Reserved.", Some("Docker Inc")),
        ("Copyright © 2012, 2013, 2014 Analog Devices, Inc", Some("Analog Devices, Inc")),
        ("© 2003–2024 Apple Inc. All rights reserved.", Some("Apple Inc")),
        ("2025 Anthropic PBC", Some("Anthropic PBC")),
        ("©1992-2024 Bare Bones Software, Inc.", Some("Bare Bones Software, Inc")),
        ("© 2024", None),
    ] {
        assert_eq!(apps::fabricante(t).as_deref(), n, "{t}");
    }
}

#[test]
fn explica_que_pasa_al_cerrar() {
    let c = Casa::nueva();
    let a = apps::avisos_al_cerrar();
    let chrome = c.app("Applications/Navega.app", "com.google.Chrome");
    let rara = c.app("Applications/Rara.app", "com.nadie.rara");
    assert!(apps::al_cerrar(&chrome, true, &a).contains("pestañas"));
    assert!(apps::al_cerrar(&rara, true, &a).contains("No la conozco"));
    assert!(apps::al_cerrar(Path::new("/x/python3.15"), false, &a).contains("Ejecuta código"));
    assert!(apps::al_cerrar(Path::new("/x/nodemon"), false, &a).contains("No sé"));
}

#[test]
fn devuelve_de_la_papelera_a_su_sitio() {
    use nucleo::devolver::{devolver, Fallo};
    let c = Casa::nueva();
    let bases = [c.0.clone()];
    let tira = |r: &str| {
        let p = c.pon(r, 5000);
        let h = c.quita(&Huella::exacta(&p).unwrap(), &[], Modo::Papelera, &|_| true);
        assert!(h.estado == Estado::Hecho && !p.exists());
        h.idas[0].clone()
    };
    let i = tira("Documents/notas/uno.txt");
    fs::remove_dir(c.0.join("Documents/notas")).unwrap();
    devolver(&c.0, &bases, &i).unwrap();
    assert_eq!(fs::read(c.0.join("Documents/notas/uno.txt")).unwrap().len(), 5000, "vuelve entero y crea su carpeta");
    assert_eq!(devolver(&c.0, &bases, &i), Err(Fallo::Perdido), "ya no está en la Papelera");
    // No pisa lo que haya ahora en su sitio.
    let i = tira("Documents/dos.txt");
    c.pon("Documents/dos.txt", 7);
    assert!(matches!(devolver(&c.0, &bases, &i), Err(Fallo::Ahora(m)) if m.contains("otro en su sitio")));
    assert!(fs::read(c.0.join("Documents/dos.txt")).unwrap().len() == 7 && i.a.exists());
    // Otro archivo con el mismo nombre en la Papelera no vale.
    let i = tira("Documents/tres.txt");
    fs::rename(&i.a, c.0.join("aparte")).unwrap();
    c.pon(".Trash/tres.txt", 9);
    assert_eq!(devolver(&c.0, &bases, &i), Err(Fallo::Perdido));
    // Rutas trucadas en el historial, y un enlace que lleva fuera.
    let i = tira("Documents/cuatro.txt");
    let fuera = Casa::nueva();
    symlink(&fuera.0, c.0.join("enlace")).unwrap();
    for de in [fuera.0.join("x"), c.0.join("../x"), c.0.join("enlace/x"), c.0.join("enlace/y/x"), c.0.clone()] {
        assert!(devolver(&c.0, &bases, &nucleo::limpiar::Ida { de, ..i.clone() }).is_err());
    }
    assert!(devolver(&c.0, &bases, &nucleo::limpiar::Ida { a: c.0.join("aparte"), ..i.clone() }).is_err(), "solo desde la Papelera");
    assert!(i.a.exists() && !fuera.0.join("x").exists() && !fuera.0.join("y").exists());
    let definitivo = c.quita(&Huella::de(&c.pon("cinco", 10)).unwrap(), &[], Modo::Definitivo, &|_| true);
    assert!(definitivo.idas.is_empty());
}

#[test]
fn restos_solo_de_apps_que_no_estan() {
    use nucleo::huerfanos;
    let c = Casa::nueva();
    for r in [
        "Library/Application Support/com.vieja.Limpiador-Pro/datos", "Library/Caches/com.vieja.Limpiador-Pro/x", "Library/Preferences/com.vieja.Limpiador-Pro.plist",
        "Library/Group Containers/AB12CD34EF.com.vieja.grupo/x",
        // Con dueño: el mismo fabricante, un nombre que se parece, una pieza común, macOS y CleanBOX.
        "Library/Caches/com.viva.otra.cosa/x", "Library/Caches/com.smowl.registro/x", "Library/Preferences/com.segment.storage.abc.plist", "Library/Caches/com.apple.algo/x", "Library/Caches/app.cleanbox.escritorio/x",
        // No parecen de una app.
        "Library/Application Support/Carpeta mía/x", "Library/Caches/node.js.cache.v2/x", "Library/Logs/2026.01.02/x",
    ] {
        c.pon(r, 100);
    }
    let i: Vec<String> = ["com.viva.App", "Viva", "com.electron.smowlcm", "SmowlCM"].map(String::from).into();
    let v = huerfanos::buscar(&c.0, &i);
    assert_eq!(v.iter().map(|h| (h.id.as_str(), h.restos.len())).collect::<Vec<_>>(), [("com.vieja.grupo", 1), ("com.vieja.Limpiador-Pro", 3)]);
    assert!(v[1].nombre == "Limpiador Pro" && v[1].restos.iter().any(|r| r.datos) && v[1].tocado > 0);
    // Sin una lista fiable de apps no se busca nada.
    let m = c.pon("mdfind", 0);
    fs::write(&m, "#!/bin/sh\necho '/Applications/Viva.app   kMDItemCFBundleIdentifier = com.viva.App'\n").unwrap();
    fs::set_permissions(&m, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(huerfanos::instaladas(&m).unwrap_err().contains("Spotlight"));
    fs::write(&m, "#!/bin/sh\nfor i in $(seq 30); do echo \"/System/A$i.app   kMDItemCFBundleIdentifier = com.apple.a$i\"; done; echo '/Applications/Mi App.app   kMDItemCFBundleIdentifier = com.viva.App'; echo '/x/Rara.app   kMDItemCFBundleIdentifier = (null)'\n").unwrap();
    let v = huerfanos::instaladas(&m).unwrap();
    assert!(["com.viva.App", "Mi App", "Rara"].iter().all(|x| v.iter().any(|y| y == x)) && !v.iter().any(|x| x == "(null)"));
}
