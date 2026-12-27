//! Ajustes > General > Almacenamiento del iPhone: es el único sitio con los tamaños de verdad.
//! Aquí se entienden los textos; moverse por la pantalla está en `telefono`.
use crate::pantalla::{limpio, Pantalla};
use serde::Serialize;

pub const TITULO: &str = "Almacenamiento del iPhone";
pub const MOSTRAR: &str = "Mostrar todo";
const SISTEMA: [&str; 2] = ["iOS", "Datos del sistema"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct App {
    pub nombre: String,
    pub bytes: u64,
    /// Como lo escribe el iPhone: "hoy", "ayer" o "23/12/26". Sin él, no se sabe.
    pub uso: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Almacen {
    pub total: u64,
    pub libre: u64,
    pub apps_bytes: u64,
    pub fotos: u64,
    pub ios: u64,
    pub sistema: u64,
    pub apps: Vec<App>,
    /// Se llegó al final de la lista.
    pub entera: bool,
}

/// "1,07 GB" o "753,9 MB". El iPhone cuenta de 1000 en 1000.
pub fn bytes(t: &str) -> Option<u64> {
    let t = limpio(t);
    let (n, unidad) = t.rsplit_once(' ')?;
    let por = match unidad {
        "bytes" => 1.0,
        "KB" | "kB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    if n == "Cero" {
        return Some(0);
    }
    if !n.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    n.replace('.', "").replace(',', ".").parse::<f64>().ok().map(|n| (n * por).round() as u64)
}

/// "TikTok, Último uso: hoy, 5,39 GB". El nombre puede llevar comas.
pub fn fila(t: &str) -> Option<App> {
    let t = limpio(t);
    let (resto, tam) = t.rsplit_once(", ")?;
    let bytes = bytes(tam)?;
    let (nombre, uso) = match resto.rsplit_once(", Último uso: ") {
        Some((n, u)) => (n, Some(u.to_string())),
        None => (resto, None),
    };
    (!nombre.is_empty()).then(|| App { nombre: nombre.into(), bytes, uso })
}

/// Lo que ha pasado al leer un trozo de la lista.
#[derive(Debug, PartialEq)]
pub enum Trozo {
    /// Todavía no hay apps: el iPhone está calculando.
    Cargando,
    /// Hay que pulsar "Mostrar todo" para ver las demás.
    HayMas,
    /// No se repite ninguna app de antes: puede haberse saltado alguna.
    Salto,
    Sigue,
    Fin,
}

impl Almacen {
    pub fn sumar(&mut self, p: &Pantalla) -> Trozo {
        for e in p.elementos.iter().filter(|e| !e.boton) {
            let t = limpio(&e.texto);
            if let Some(total) = t.strip_prefix("En uso: ").and_then(|t| t.rsplit_once(" de ")).and_then(|(_, n)| bytes(n)) {
                self.total = total;
            }
            let Some(b) = bytes(&e.valor) else { continue };
            match t.as_str() {
                "Aplicaciones" => self.apps_bytes = b,
                "Fotos" => self.fotos = b,
                "iOS" => self.ios = b,
                "Datos del sistema" => self.sistema = b,
                "Disponible" => self.libre = b,
                _ => {}
            }
        }
        let vistas: Vec<App> = p.elementos.iter().filter(|e| e.boton).filter_map(|e| fila(&e.texto)).collect();
        let al_final = vistas.iter().any(|a| a.nombre == SISTEMA[1]);
        let vistas: Vec<App> = vistas.into_iter().filter(|a| !SISTEMA.contains(&a.nombre.as_str())).collect();
        let habia = !self.apps.is_empty();
        let repite = vistas.iter().any(|a| self.apps.contains(a));
        if habia && !repite && !vistas.is_empty() {
            return Trozo::Salto;
        }
        for a in vistas {
            if !self.apps.contains(&a) {
                self.apps.push(a);
            }
        }
        if p.elementos.iter().any(|e| e.boton && limpio(&e.texto) == MOSTRAR) {
            Trozo::HayMas
        } else if al_final {
            self.entera = true;
            Trozo::Fin
        } else if self.apps.is_empty() {
            Trozo::Cargando
        } else {
            Trozo::Sigue
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pantalla::Elemento;

    fn p(botones: &[&str]) -> Pantalla {
        Pantalla { elementos: botones.iter().map(|t| Elemento { texto: t.to_string(), boton: true, ..Default::default() }).collect(), ..Default::default() }
    }

    #[test]
    fn entiende_los_tamanos() {
        assert_eq!(bytes("1,07 GB"), Some(1_070_000_000));
        assert_eq!(bytes("753,9\u{a0}MB"), Some(753_900_000));
        assert_eq!(bytes("1.023 KB"), Some(1_023_000));
        assert_eq!(bytes("Cero KB"), Some(0));
        assert_eq!((bytes("hoy"), bytes("mucho GB"), bytes("")), (None, None, None));
    }
    #[test]
    fn entiende_las_filas() {
        let a = fila("\u{200e}WhatsApp, Último uso: hoy, 9,39 GB").unwrap();
        assert_eq!((a.nombre.as_str(), a.bytes, a.uso.as_deref()), ("WhatsApp", 9_390_000_000, Some("hoy")));
        let a = fila("Notas, listas y más, 12 MB").unwrap();
        assert_eq!((a.nombre.as_str(), a.uso), ("Notas, listas y más", None));
        assert_eq!((fila("Ordenación, Tamaño"), fila("General")), (None, None));
    }
    #[test]
    fn junta_los_trozos_sin_repetir_y_nota_los_saltos() {
        let mut a = Almacen::default();
        assert_eq!(a.sumar(&p(&["General"])), Trozo::Cargando);
        assert_eq!(a.sumar(&p(&["A, 3 GB", "B, 2 GB"])), Trozo::Sigue);
        assert_eq!(a.sumar(&p(&["D, 1 GB"])), Trozo::Salto);
        assert_eq!(a.apps.len(), 2);
        assert_eq!(a.sumar(&p(&["B, 2 GB", "C, 1 GB", "Mostrar todo", "iOS, 14 GB", "Datos del sistema, 10 GB"])), Trozo::HayMas);
        assert_eq!(a.sumar(&p(&["C, 1 GB", "D, 1 GB", "iOS, 14 GB", "Datos del sistema, 10 GB"])), Trozo::Fin);
        assert_eq!(a.apps.iter().map(|a| a.nombre.as_str()).collect::<String>(), "ABCD");
        assert!(a.entera);
    }
    #[test]
    fn lee_el_reparto() {
        let e = |t: &str, v: &str| Elemento { texto: t.into(), valor: v.into(), ..Default::default() };
        let mut a = Almacen::default();
        a.sumar(&Pantalla { elementos: vec![e("En uso: 80,55 GB de 128 GB", ""), e("Fotos", "11,45 GB"), e("Fotos", ""), e("Disponible", "47,45 GB")], ..Default::default() });
        assert_eq!((a.total, a.fotos, a.libre), (128_000_000_000, 11_450_000_000, 47_450_000_000));
    }
}
