//! La Papelera del Mac. La vacía Finder, que es quien puede con todo lo que hay dentro.
use crate::limpiar::Huella;
use crate::medir::medir;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct Cosa {
    pub huella: Huella,
    pub nombre: String,
    pub bytes: u64,
}

/// Lo que hay dentro, de mayor a menor. `None` si macOS no deja mirar.
pub fn mirar(usuario: &Path) -> Option<Vec<Cosa>> {
    let mut v: Vec<Cosa> = std::fs::read_dir(usuario.join(".Trash"))
        .ok()?
        .flatten()
        .filter(|e| e.file_name() != ".DS_Store")
        .filter_map(|e| Some(Cosa { huella: Huella::de(&e.path())?, nombre: e.file_name().to_string_lossy().into_owned(), bytes: medir(&e.path()).bytes }))
        .collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.bytes));
    Some(v)
}

/// Si `ruta` está suelta en la Papelera del usuario. Lo de dentro de una carpeta no vale.
pub fn dentro(usuario: &Path, ruta: &Path) -> bool {
    let p = usuario.join(".Trash");
    ruta.parent() == Some(p.as_path()) && ruta.file_name().is_some() && crate::limpiar::sin_enlaces(usuario, &p)
}

/// Finder puede tardar minutos si hay muchos archivos.
pub const ORDEN: &str = r#"with timeout of 3600 seconds
	tell application "Finder"
		set cuantas to count (items of trash)
		if cuantas > 0 then empty trash
		return cuantas
	end tell
end timeout"#;

/// Pide a Finder que vacíe la Papelera y devuelve cuántas cosas había.
pub fn vaciar() -> Result<usize, String> {
    let s = Command::new("/usr/bin/osascript").args(["-e", ORDEN]).output().map_err(|e| e.to_string())?;
    if s.status.success() {
        return Ok(String::from_utf8_lossy(&s.stdout).trim().parse().unwrap_or(1));
    }
    Err(explicar(&String::from_utf8_lossy(&s.stderr)))
}

fn explicar(e: &str) -> String {
    if e.contains("-1743") {
        "macOS no deja que CleanBOX le pida a Finder que la vacíe. Actívalo en Privacidad y seguridad → Automatización, o vacíala tú desde Finder.".into()
    } else if e.contains("-128") {
        "Lo has cancelado en Finder.".into()
    } else {
        format!("Finder no ha podido vaciarla: {}", e.trim())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mira_de_mayor_a_menor_y_explica_los_fallos() {
        let d = std::env::temp_dir().join(format!("cleanbox-papelera-{}", std::process::id()));
        std::fs::create_dir_all(d.join(".Trash/carpeta")).unwrap();
        std::fs::write(d.join(".Trash/.DS_Store"), "x").unwrap();
        std::fs::write(d.join(".Trash/poco"), "x").unwrap();
        std::fs::write(d.join(".Trash/carpeta/mucho"), vec![1; 300_000]).unwrap();
        let v = mirar(&d).unwrap();
        assert_eq!(v.iter().map(|c| c.nombre.as_str()).collect::<Vec<_>>(), ["carpeta", "poco"]);
        assert!(dentro(&d, &d.join(".Trash/poco")) && !dentro(&d, &d.join(".Trash/carpeta/mucho")) && !dentro(&d, &d.join("poco")) && !dentro(&d, &d.join(".Trash/..")));
        std::fs::remove_dir_all(&d).unwrap();
        assert!(mirar(&d).is_none());
        assert!(explicar("execution error: Not authorized (-1743)").contains("Automatización"));
        assert!(explicar("User canceled. (-128)").contains("cancelado"));
    }
}
