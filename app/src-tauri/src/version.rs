//! Buscar versiones nuevas en GitHub e instalarlas. Solo se instala lo que lleva la firma de CleanBOX.
//! No se envía nada: es la misma petición que hace un navegador al abrir la página.
use super::*;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::process::Command;

const LISTA: &str = "https://raw.githubusercontent.com/mochhdev/CleanBOX/main/versiones.json";
const DESCARGAS: &str = "https://github.com/mochhdev/CleanBOX/releases/download";
const PAGINA: &str = "https://github.com/mochhdev/CleanBOX/releases";
/// La mitad pública de la clave de `firmar.mjs`.
const CLAVE: &str = "RWTr4uYi7Zn5TNLuPFpBlUo8ca6NgEP9Ini3j7++s7ZfnXK3XrPAOzaG";
const EQUIPO: &str = if cfg!(windows) { "windows" } else { "mac" };
const TEMPORAL: &str = "cleanbox-version-";
const MAXIMO: u64 = 60_000_000;

/// Lo que dice `versiones.json` de cada sistema.
#[derive(Deserialize, Clone)]
struct Publicada {
    version: String,
    /// La etiqueta de GitHub en la que está.
    etiqueta: String,
    firma: String,
    #[serde(default)]
    novedades: Vec<String>,
}

#[derive(Serialize)]
pub struct Nueva {
    version: String,
    novedades: Vec<String>,
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let n: Vec<u32> = v.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    n.try_into().ok()
}

fn es_mayor(nueva: &str, actual: &str) -> bool {
    matches!((numeros(nueva), numeros(actual)), (Some(n), Some(a)) if n > a)
}

impl Publicada {
    fn archivo(&self) -> String {
        format!("CleanBOX_{}_{}", self.version, if cfg!(windows) { "x64-setup.exe" } else { "aarch64.dmg" })
    }
    /// La firma cubre también el nombre: así una versión antigua no puede hacerse pasar por nueva.
    fn comprobar(&self, datos: &[u8]) -> Res<()> {
        let mal = || String::from("La descarga no lleva la firma de CleanBOX. No se ha instalado nada.");
        let f = Signature::decode(&self.firma).map_err(|_| mal())?;
        PublicKey::from_base64(CLAVE).and_then(|k| k.verify(datos, &f, false)).map_err(|_| mal())?;
        if f.trusted_comment() == format!("archivo:{}", self.archivo()) { Ok(()) } else { Err(mal()) }
    }
}

/// En las pruebas se usa una carpeta con lo mismo que habría en GitHub, o "github" para el de verdad.
fn de_prueba() -> Option<PathBuf> {
    casa_falsa()?;
    std::env::var_os("CLEANBOX_VERSIONES").map(PathBuf::from).filter(|p| p != Path::new("github"))
}

/// Con el curl que ya trae el sistema: solo https, sin leer la configuración del usuario.
fn descargar(url: &str, a: &Path, segundos: u32) -> Res<()> {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(secciones::windows().join("System32").join("curl.exe"));
        c.creation_flags(secciones::SIN_CONSOLA);
        c
    };
    #[cfg(not(windows))]
    let mut c = Command::new("/usr/bin/curl");
    let s = c
        .args(["-q", "-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "8"])
        .args(["--max-time", &segundos.to_string(), "--max-filesize", &MAXIMO.to_string(), "-o"])
        .arg(a)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if s.is_ok_and(|s| s.success()) { Ok(()) } else { Err("No se ha podido conectar con GitHub. Mira tu conexión y prueba otra vez.".into()) }
}

/// Carpeta nueva solo para esto. Antes se quitan las que quedaran de otra vez.
fn carpeta() -> Res<PathBuf> {
    let t = std::env::temp_dir();
    for e in std::fs::read_dir(&t).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(TEMPORAL) && e.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    let d = t.join(format!("{TEMPORAL}{}", std::process::id()));
    std::fs::create_dir(&d).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    std::fs::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o700)).map_err(|e| e.to_string())?;
    Ok(d)
}

fn leer(d: &Path) -> Res<Option<Publicada>> {
    let r = match de_prueba() {
        Some(p) => p.join("versiones.json"),
        None if casa_falsa().is_some() && std::env::var_os("CLEANBOX_VERSIONES").is_none() => return Ok(None),
        None => {
            let r = d.join("versiones.json");
            descargar(LISTA, &r, 15)?;
            r
        }
    };
    let t = std::fs::read_to_string(r).map_err(|e| e.to_string())?;
    let mut v: HashMap<String, Publicada> = serde_json::from_str(&t).map_err(|_| "GitHub no ha dado una respuesta válida. Prueba más tarde.")?;
    Ok(v.remove(EQUIPO).filter(|p| es_mayor(&p.version, &actual())))
}

/// En las pruebas se puede hacer pasar por una versión anterior.
fn actual() -> String {
    #[cfg(feature = "prueba")]
    if let Ok(v) = std::env::var("CLEANBOX_SOY") {
        return v;
    }
    env!("CARGO_PKG_VERSION").into()
}

static UNA: Mutex<()> = Mutex::new(());

/// La versión nueva, si la hay.
#[tauri::command]
pub async fn buscar_version() -> Res<Option<Nueva>> {
    aparte(|| {
        let _una = UNA.lock().map_err(|e| e.to_string())?;
        let d = carpeta()?;
        let p = leer(&d);
        let _ = std::fs::remove_dir_all(&d);
        Ok(p?.map(|p| Nueva { version: p.version, novedades: p.novedades }))
    })
    .await
}

/// Descarga la versión nueva, comprueba su firma, la instala y vuelve a abrir CleanBOX.
#[tauri::command]
pub async fn actualizar_app(app: AppHandle) -> Res<()> {
    aparte(move || {
        // Nunca a mitad de una limpieza.
        let estado = app.state::<Analisis>();
        let _nadie_mas = (estado.tomar()?, turno()?, UNA.lock().map_err(|e| e.to_string())?);
        let d = carpeta()?;
        let r = preparar_version(&d);
        if r.is_err() {
            let _ = std::fs::remove_dir_all(&d);
        }
        r?;
        app.exit(0);
        Ok(())
    })
    .await
}

fn preparar_version(d: &Path) -> Res<()> {
    let p = leer(d)?.ok_or("Ya tienes la última versión.")?;
    if !p.etiqueta.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') || p.etiqueta.contains("..") {
        return Err("GitHub no ha dado una respuesta válida. Prueba más tarde.".into());
    }
    let archivo = d.join(p.archivo());
    match de_prueba() {
        Some(t) => std::fs::copy(t.join(p.archivo()), &archivo).map(|_| ()).map_err(|e| e.to_string())?,
        None => descargar(&format!("{DESCARGAS}/{}/{}", p.etiqueta, p.archivo()), &archivo, 600)?,
    }
    p.comprobar(&std::fs::read(&archivo).map_err(|e| e.to_string())?)?;
    instalar(d, &archivo, &p.version)
}

/// El instalador enseña su progreso, sustituye la versión anterior y vuelve a abrir la app.
#[cfg(windows)]
fn instalar(d: &Path, archivo: &Path, _: &str) -> Res<()> {
    Command::new(archivo).args(["/P", "/R", "/UPDATE"]).current_dir(d).spawn().map(|_| ()).map_err(|e| format!("Windows no ha podido abrir el instalador: {e}"))
}

/// Espera a que CleanBOX se cierre, cambia una por otra y la abre. Si algo falla, vuelve a poner la anterior.
#[cfg(not(windows))]
const RELEVO: &str = r#"
pid=$1; app=$2; nueva=$3; vieja=$4; tmp=$5; abrir=$6
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
if mv "$app" "$vieja"; then
  if mv "$nueva" "$app"; then rm -rf "$vieja"; else mv "$vieja" "$app"; fi
fi
rm -rf "$nueva" "$tmp"
[ -n "$abrir" ] && /usr/bin/open "$app"
"#;

#[cfg(not(windows))]
fn instalar(d: &Path, archivo: &Path, version: &str) -> Res<()> {
    use std::os::unix::process::CommandExt;
    let a_mano = || String::from("CleanBOX no puede sustituirse donde está. Descarga la versión nueva y arrástrala a Aplicaciones.");
    let corre = |c: &mut Command| c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
    let app = std::env::current_exe().ok().and_then(|e| desinstalar::app_de(&e)).ok_or_else(a_mano)?;
    // Abierta desde el .dmg, o desde la copia de solo lectura que hace macOS con las descargas.
    if app.starts_with("/Volumes") || app.to_string_lossy().contains("/AppTranslocation/") {
        return Err(a_mano());
    }
    let junto = app.parent().ok_or_else(a_mano)?;
    let (nueva, vieja) = (junto.join(".CleanBOX-nueva.app"), junto.join(".CleanBOX-anterior.app"));
    for p in [&nueva, &vieja] {
        if p.symlink_metadata().is_ok() {
            std::fs::remove_dir_all(p).map_err(|_| a_mano())?;
        }
    }
    let disco = d.join("disco");
    std::fs::create_dir(&disco).map_err(|e| e.to_string())?;
    if !corre(Command::new("/usr/bin/hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"]).arg(&disco).arg(archivo)) {
        return Err("macOS no ha podido abrir la descarga. No se ha instalado nada.".into());
    }
    let copiada = corre(Command::new("/usr/bin/ditto").arg(disco.join("CleanBOX.app")).arg(&nueva));
    corre(Command::new("/usr/bin/hdiutil").args(["detach", "-force"]).arg(&disco));
    // Con otro certificado se perderían los permisos que ya ha dado el usuario.
    let misma = format!("-R=identifier \"{}\" and certificate leaf = H\"1776567B968E04285B27B3505A6077B75D8083B1\"", desinstalar::ID);
    if !copiada || !corre(Command::new("/usr/bin/codesign").args(["--verify", "--strict", &misma]).arg(&nueva)) {
        let _ = std::fs::remove_dir_all(&nueva);
        return Err(if copiada { format!("La versión {version} no lleva la firma de CleanBOX. No se ha instalado nada.") } else { a_mano() });
    }
    Command::new("/bin/sh")
        .args(["-c", RELEVO, "cleanbox", &std::process::id().to_string()])
        .args([&app, &nueva, &vieja])
        .arg(d)
        // Con un usuario inventado no se abre: la nueva miraría al de verdad.
        .arg(if casa_falsa().is_some() { "" } else { "si" })
        .current_dir("/")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// La página de descargas, por si no se puede actualizar sola.
#[tauri::command]
pub async fn abrir_descargas() -> Res<()> {
    aparte(|| secciones::abrir_web(PAGINA)).await
}

/// Si al abrir la app se mira si hay una versión nueva.
#[tauri::command]
pub fn avisar_version(app: AppHandle, valor: bool) -> Res<Preferencias> {
    cambiar(&app, |p| p.sin_buscar_version = !valor)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mayor("1.10.0", "1.9.9") && es_mayor("2.0.0", "1.9.9") && !es_mayor("1.2.0", "1.2.0") && !es_mayor("1.1.9", "1.2.0"));
        assert!(!es_mayor("9", "1.0.0") && !es_mayor("9.0.0-x", "1.0.0") && !es_mayor("../9.0.0", "1.0.0"));
    }

    #[test]
    fn solo_vale_lo_firmado() {
        let v = |version: &str, firma: &str| Publicada { version: version.into(), etiqueta: String::new(), firma: firma.into(), novedades: vec![] };
        let firma = if cfg!(windows) { include_str!("../../../pruebas/firma_windows.txt") } else { include_str!("../../../pruebas/firma_mac.txt") };
        assert!(v("9.9.9", firma).comprobar(b"prueba\n").is_ok());
        assert!(v("9.9.9", firma).comprobar(b"otra cosa").is_err(), "archivo cambiado");
        assert!(v("9.9.8", firma).comprobar(b"prueba\n").is_err(), "otra versión");
        assert!(v("9.9.9", "").comprobar(b"prueba\n").is_err(), "sin firma");
    }
}
