// Solo para el Windows desechable de GitHub: usa su Papelera, sus programas y sus apps de verdad.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use nucleo::{apps, papelera, procesos, sistema, virus};
    use std::{fs, path::{Path, PathBuf}, process::Command, thread::sleep, time::{Duration, Instant}};
    assert!(std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true"), "vacía la Papelera: solo en GitHub");
    let mut mal = 0;
    let mut ok = |v: bool, que: &str| {
        println!("{}: {que}", if v { "bien" } else { mal += 1; "MAL" });
    };
    let casa = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());

    let antes = papelera::mirar(&casa);
    println!("papelera al empezar: {:?}", antes.as_ref().map(Vec::len));
    let d = casa.join("cleanbox prueba ñ");
    fs::create_dir_all(d.join("carpeta/dentro")).unwrap();
    fs::write(d.join("uno.txt"), vec![1; 300_000]).unwrap();
    fs::write(d.join("carpeta/dentro/dos.txt"), vec![1; 300_000]).unwrap();
    for n in ["uno.txt", "carpeta"] {
        let r = sistema::a_papelera(&d.join(n));
        println!("a la Papelera {n}: {r:?}");
        ok(r.is_ok() && !d.join(n).exists(), "se lleva a la Papelera de reciclaje");
    }
    // De ida y vuelta: a la Papelera de verdad y otra vez a su sitio.
    let vuelta = d.join("vuelta.txt");
    fs::write(&vuelta, "ida y vuelta").unwrap();
    let ino = nucleo::meta::identidad(&vuelta).unwrap().1;
    let quedo = sistema::a_papelera(&vuelta).unwrap_or_default();
    println!("ha quedado en {quedo:?}");
    let ida = nucleo::limpiar::Ida { de: vuelta.clone(), a: quedo, ino };
    let r = nucleo::devolver::devolver(&casa, &nucleo::discos::todos(), &ida);
    println!("devolver: {r:?}");
    ok(r.is_ok() && fs::read_to_string(&vuelta).is_ok_and(|t| t == "ida y vuelta"), "devuelve a su sitio lo de la Papelera de reciclaje");
    ok(papelera::mirar(&casa).is_some_and(|v| v.iter().all(|c| c.nombre != "vuelta.txt")), "y ya no sale en la Papelera");
    let v = papelera::mirar(&casa).unwrap_or_default();
    println!("{:?}", v.iter().map(|c| (&c.nombre, c.bytes)).collect::<Vec<_>>());
    let uno = v.iter().find(|c| c.nombre == "uno.txt");
    ok(uno.is_some() && v.iter().any(|c| c.nombre == "carpeta" && c.bytes >= 300_000), "enseña el nombre original y el tamaño");
    if let Some(c) = uno {
        ok(papelera::dentro(&casa, &c.huella.ruta) && papelera::pareja(&c.huella.ruta).is_some(), "reconoce lo que está en la Papelera");
    }
    ok(!papelera::dentro(&casa, Path::new(r"C:\Windows\win.ini")), "no confunde lo de fuera");
    let mut larga = d.clone();
    for _ in 0..12 {
        larga.push("una carpeta con un nombre bastante largo");
    }
    let creada = fs::create_dir_all(format!(r"\\?\{}", larga.display()));
    let primera = d.join("una carpeta con un nombre bastante largo");
    let r = sistema::a_papelera(&primera);
    println!("rutas largas ({creada:?}): {r:?}");
    ok(r.is_err() && fs::symlink_metadata(&primera).is_ok(), "con rutas demasiado largas se niega y no borra");
    let otros = nucleo::discos::otros(&casa);
    println!("discos: {:?}, otros: {otros:?}", nucleo::discos::todos());
    ok(!otros.is_empty() && !otros.contains(&PathBuf::from(r"C:\")), "ve los demás discos y no busca en todo el del sistema");
    if let Some(o) = otros.first() {
        let e = o.join("cleanbox prueba");
        for (r, n) in [("video.mp4", 120_000_000), ("web/node_modules/x", 6_000_000), ("web/package.json", 2), ("juego/uno.exe", 9), ("juego/uno.dll", 9), ("juego/datos/uno.pak", 120_000_000)] {
            fs::create_dir_all(e.join(r).parent().unwrap()).unwrap();
            fs::write(e.join(r), vec![1; n]).unwrap();
        }
        let t = Instant::now();
        let v = nucleo::archivos::buscar(&casa, 100_000_000).archivos;
        println!("{} grandes en {:?}", v.len(), t.elapsed());
        let hay = |r: &str| v.iter().any(|a| a.huella.ruta == e.join(r));
        ok(hay("video.mp4") && !hay("juego/datos/uno.pak"), "otro disco: enseña el vídeo y no lo del juego");
        ok(nucleo::archivos::permitida(&casa, &e.join("video.mp4")) && !nucleo::archivos::permitida(&casa, &e.join("juego/datos/uno.pak")), "otro disco: solo deja quitar lo que enseña");
        ok(nucleo::proyectos::buscar(&casa).proyectos.iter().any(|p| p.ruta == e.join("web")) && nucleo::proyectos::permitida(&casa, &e.join("web").join("node_modules")), "otro disco: encuentra proyectos");
        let r = sistema::a_papelera(&e.join("video.mp4"));
        ok(r.is_ok() && papelera::mirar(&casa).is_some_and(|v| v.iter().any(|c| c.nombre == "video.mp4")), "otro disco: va a su propia Papelera de reciclaje");
        let _ = fs::remove_dir_all(&e);
    }
    println!("vaciar: {:?}", papelera::vaciar());
    ok(papelera::mirar(&casa).is_some_and(|v| v.is_empty()), "vacía la Papelera de reciclaje");
    let _ = fs::remove_dir_all(format!(r"\\?\{}", d.display()));

    println!("memoria: {:?}", procesos::memoria_equipo().is_some());
    let mut hijo = Command::new(r"C:\Windows\System32\charmap.exe").spawn().unwrap();
    let mut msi = Command::new(r"C:\Program Files\Git\usr\bin\mintty.exe").spawn().ok();
    sleep(Duration::from_secs(4));
    let t = Instant::now();
    let v = procesos::programas(Path::new(""));
    println!("{} programas en {:?}", v.len(), t.elapsed());
    for p in &v {
        println!("  {} | app {} | {} MB | {}", p.nombre, p.es_app, p.memoria / 1_000_000, p.ruta.display());
    }
    if msi.is_some() {
        let p = v.iter().find(|p| p.ruta.to_string_lossy().to_lowercase().contains("mintty"));
        ok(p.is_some_and(|p| p.es_app), "ve un programa con ventana");
        if let Some(p) = p {
            println!("cerrar: {}", procesos::cerrar(p));
            sleep(Duration::from_secs(1));
            ok(msi.as_mut().unwrap().try_wait().ok().flatten().is_some(), "lo cierra");
        }
    }
    ok(hijo.try_wait().unwrap().is_none(), "no toca los demás programas");
    let _ = hijo.kill();

    let t = Instant::now();
    let v = apps::listar();
    println!("{} apps en {:?}", v.len(), t.elapsed());
    for a in &v {
        println!("  {} | {:?} | {:?} | tienda {} | admin {} | {:?}", a.nombre, a.fabricante, a.bytes, a.de_tienda, a.pide_admin, a.orden);
    }
    ok(v.iter().any(|a| a.nombre.contains("Git")), "encuentra las apps instaladas");
    ok(v.iter().any(|a| a.de_tienda), "encuentra las de Microsoft Store");
    // Una app inventada cuyo desinstalador es quitar su propia entrada.
    let k = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PruebaCleanbox";
    for (n, x) in [("DisplayName", "Prueba inventada".to_string()), ("UninstallString", format!(r"C:\Windows\System32\reg.exe delete {k} /f"))] {
        assert!(Command::new("reg").args(["add", k, "/v", n, "/d", &x, "/f"]).status().unwrap().success());
    }
    match apps::listar().into_iter().find(|a| a.nombre == "Prueba inventada") {
        None => ok(false, "ve la app inventada"),
        Some(a) => {
            println!("desinstalar: {:?} -> {:?}", a.orden, apps::desinstalar(&a));
            let fin = Instant::now() + Duration::from_secs(20);
            while apps::sigue_instalada(&a) && Instant::now() < fin {
                sleep(Duration::from_millis(500));
            }
            ok(!apps::sigue_instalada(&a), "abre el desinstalador de la app y ve que ya no está");
        }
    }

    let t = Instant::now();
    println!("con fecha de uso: {}", v.iter().filter(|a| a.ultimo_uso.is_some()).count());
    let antes = virus::estado();
    println!("defensa antes de analizar: {antes:?}");
    let (t, r) = (Instant::now(), virus::analizar(Duration::from_secs(90)));
    println!("análisis de Defender: {r:?} en {:?}", t.elapsed());
    let e = virus::estado();
    println!("defensa: {e:?} en {:?}", t.elapsed());
    ok(antes.activo.is_some() && antes.nombre.is_some(), "entiende el estado de Defender aunque nunca haya analizado");
    ok(r.is_err() || e.ultima.is_some(), "solo da por hecho un análisis que Windows confirma");
    println!("{}", if mal == 0 { "EQUIPO CORRECTO".into() } else { format!("{mal} fallos") });
    std::process::exit(mal.min(1));
}
