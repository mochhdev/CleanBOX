//! Lo que dejaron programas que ya no están. En Windows una carpeta no dice de quién es: solo salen las que
//! llevan el nombre exacto de un programa que CleanBOX vio instalado o que ayudó a quitar.
use crate::datos::Visto;
use crate::limpiar::Huella;
use crate::meta::Meta;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Resto {
    pub huella: Huella,
    /// Siempre: no se puede saber qué guardaba el programa.
    pub datos: bool,
}

#[derive(Debug, Clone)]
pub struct Huerfano {
    pub id: String,
    pub nombre: String,
    pub restos: Vec<Resto>,
    /// El último cambio de cualquiera de ellos, en segundos desde 1970.
    pub tocado: i64,
}

/// Carpetas de Windows o que comparten muchos programas.
const COMUNES: &[&str] = &["microsoft", "windows", "packages", "programs", "temp", "google", "apple", "adobe", "nvidia", "intel", "amd", "mozilla", "python", "java", "node", "npm", "steam", "games", "game", "backup", "cache", "data", "publishers", "history", "comms"];

pub(crate) fn llano(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// "Mi programa 2.4.1 (64-bit)" queda en "miprograma".
fn sin_version(nombre: &str) -> String {
    let n = nombre.split('(').next().unwrap_or(nombre);
    let sobra = |p: &str| {
        let p = p.to_lowercase();
        let v = p.strip_prefix('v').unwrap_or(&p);
        matches!(p.as_str(), "x64" | "x86" | "64-bit" | "32-bit" | "version" | "-") || (v.contains('.') && v.chars().all(|c| c.is_ascii_digit() || c == '.'))
    };
    llano(&n.split_whitespace().filter(|p| !sobra(p)).collect::<Vec<_>>().join(" "))
}

/// Si puede ser el mismo programa con otro nombre, o de la misma familia. Ante la duda, sí.
fn parecidos(a: &str, b: &str) -> bool {
    a == b || (a.len() >= 3 && b.contains(a)) || (b.len() >= 3 && a.contains(b))
}

fn carpetas(d: &Path) -> Vec<(PathBuf, String)> {
    fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| (e.path(), llano(&e.file_name().to_string_lossy()))).collect()
}

pub fn buscar(usuario: &Path, vistos: &[Visto], instalados: &[Visto]) -> Vec<Huerfano> {
    let datos = usuario.join("AppData");
    let hay: Vec<String> = instalados.iter().map(|v| sin_version(&v.nombre)).collect();
    let fabricantes: Vec<String> = instalados.iter().filter_map(|v| v.fabricante.as_deref()).map(llano).collect();
    let bases: Vec<(PathBuf, String)> = ["Roaming", "Local", "LocalLow", r"Local\Programs"].iter().flat_map(|b| carpetas(&datos.join(b))).collect();
    let mut salen: Vec<Huerfano> = Vec::new();
    for v in vistos {
        let n = sin_version(&v.nombre);
        if n.len() < 3 || hay.iter().any(|h| parecidos(h, &n)) || salen.iter().any(|h| sin_version(&h.nombre) == n) {
            continue;
        }
        let fabricante = v.fabricante.as_deref().map(llano).unwrap_or_default();
        let mut rutas = Vec::new();
        for (ruta, c) in bases.iter().filter(|(_, c)| c.len() >= 3) {
            if *c == n {
                // Si es también el nombre de un fabricante que sigue, dentro puede haber cosas de otro.
                if !COMUNES.contains(&n.as_str()) && !fabricantes.iter().any(|f| f.starts_with(c.as_str())) {
                    rutas.push(ruta.clone());
                }
            } else if fabricante.starts_with(c.as_str()) || n.starts_with(c.as_str()) {
                // Fabricante\Programa, o "Google\Chrome" para "Google Chrome".
                rutas.extend(carpetas(ruta).into_iter().filter(|(_, d)| *d == n || format!("{c}{d}") == n).map(|(r, _)| r));
            }
        }
        if let Some(f) = v.familia.as_deref().filter(|f| f.contains('_') && !f.contains(['\\', '/']) && !instalados.iter().any(|i| i.familia.as_deref() == Some(f))) {
            rutas.push(datos.join(r"Local\Packages").join(f));
        }
        let restos: Vec<Resto> = rutas.iter().filter_map(|r| Huella::de(r)).map(|huella| Resto { huella, datos: true }).collect();
        let Some(tocado) = restos.iter().filter_map(|r| fs::symlink_metadata(&r.huella.ruta).ok()).map(|m| m.mtime()).max() else { continue };
        salen.push(Huerfano { id: v.nombre.clone(), nombre: v.nombre.clone(), restos, tocado });
    }
    salen
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn v(nombre: &str, fabricante: &str) -> Visto {
        Visto { nombre: nombre.into(), fabricante: (!fabricante.is_empty()).then(|| fabricante.into()), familia: None }
    }

    #[test]
    fn solo_nombres_exactos_de_programas_que_no_estan() {
        let casa = std::env::temp_dir().join(format!("cleanbox-restos-{}", std::process::id()));
        for d in ["Roaming/Vieja", "Roaming/Vieja dos", "Local/Taller/Vieja", "Local/Google/Chrome", "Local/Google/Otra", "Roaming/Microsoft", "Roaming/Sigue", "Local/Taller/Sigue", "Local/Packages/Tienda.App_abc", "Local/Desconocida"] {
            fs::create_dir_all(casa.join("AppData").join(d)).unwrap();
        }
        let vistos = [v("Vieja 1.2.3 (64-bit)", "Taller S.L."), v("Google Chrome", ""), v("Microsoft", ""), v("Sigue 1.0", "Taller"), Visto { familia: Some("Tienda.App_abc".into()), ..v("De tienda", "") }];
        let r = buscar(&casa, &vistos, &[v("Sigue 2.0", "Taller S.L.")]);
        let mut rutas: Vec<String> = r.iter().flat_map(|h| &h.restos).map(|x| x.huella.ruta.strip_prefix(casa.join("AppData")).unwrap().to_string_lossy().replace('\\', "/")).collect();
        rutas.sort();
        assert_eq!(rutas, ["Local/Google/Chrome", "Local/Packages/Tienda.App_abc", "Local/Taller/Vieja", "Roaming/Vieja"]);
        // Con otro de la misma familia instalado, no sale.
        assert!(buscar(&casa, &vistos[..1], &[v("Vieja Pro", "")]).is_empty());
        fs::remove_dir_all(&casa).unwrap();
    }
}
