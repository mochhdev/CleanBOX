//! Decide dónde tocar. No habla con el iPhone: recibe una pantalla leída y, ante cualquier duda, para.
use std::fmt;

#[derive(Debug, Clone, Default)]
pub struct Elemento {
    pub texto: String,
    pub valor: String,
    /// x, y, ancho y alto, en puntos de la pantalla.
    pub marco: Option<(f64, f64, f64, f64)>,
    /// Posición de su contenedor en la lista.
    pub padre: Option<usize>,
    pub boton: bool,
    pub activo: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Pantalla {
    /// Identificador de la app que está delante.
    pub app: String,
    pub ancho: f64,
    pub alto: f64,
    /// En el orden en que se dibujan: lo último queda encima.
    pub elementos: Vec<Elemento>,
    /// Hay un aviso, una llamada o una pregunta del sistema por encima.
    pub encima: bool,
    /// Se leyó entera.
    pub completa: bool,
}

/// Lo que tiene que verse para poder tocar.
#[derive(Debug, Clone, Default)]
pub struct Paso {
    pub app: String,
    /// Textos exactos que identifican la pantalla.
    pub debe_haber: Vec<String>,
    pub boton: String,
    pub como: Como,
    /// Dónde tocar dentro del botón, si no es en el centro: puntos desde la izquierda y desde arriba. En negativo, desde la derecha o desde abajo.
    pub donde: Option<(f64, f64)>,
}

/// Cómo se reconoce el texto del botón.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Como {
    #[default]
    Exacto,
    /// Lleva detrás una cifra que cambia ("Borrar toda la caché 442,6 MB").
    ConCifra,
    /// El texto sigue con una explicación ("Caché: 674.9 MB. Borra la memoria caché…").
    Empieza,
    /// Es la fila de una app en Almacenamiento: "TikTok, Último uso: hoy, 5,39 GB".
    Fila,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Parada {
    Incompleta,
    OtraApp,
    AlgoEncima,
    OtraPantalla(String),
    NoEsta(String),
    Repetido(String),
    Apagado(String),
    Fuera(String),
    Tapado(String),
    Moviendose,
    Conexion(String),
    /// Se ha pulsado Parar.
    Pedida,
    /// El iPhone ha preguntado algo que no se conoce, y se ha cancelado.
    OtraPregunta,
    Otra(String),
}

impl fmt::Display for Parada {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Parada::Incompleta => write!(f, "No se ha podido leer la pantalla entera."),
            Parada::OtraApp => write!(f, "Hay otra app delante."),
            Parada::AlgoEncima => write!(f, "Hay un aviso encima de la pantalla."),
            Parada::OtraPantalla(t) => write!(f, "No es la pantalla esperada: falta «{t}»."),
            Parada::NoEsta(b) => write!(f, "No aparece «{b}»."),
            Parada::Repetido(b) => write!(f, "«{b}» aparece más de una vez."),
            Parada::Apagado(b) => write!(f, "«{b}» está desactivado."),
            Parada::Fuera(b) => write!(f, "«{b}» queda fuera de la pantalla."),
            Parada::Tapado(b) => write!(f, "«{b}» está tapado."),
            Parada::Moviendose => write!(f, "La pantalla del iPhone no se queda quieta."),
            Parada::Pedida => write!(f, "Parado."),
            Parada::OtraPregunta => write!(f, "El iPhone ha preguntado algo que no conozco y lo he cancelado."),
            Parada::Otra(t) => write!(f, "{t}"),
            Parada::Conexion(e) => write!(f, "Se ha perdido la conexión con el iPhone: {e}"),
        }
    }
}

/// Sin marcas invisibles y con los espacios iguales, que cada app escribe a su manera.
pub fn limpio(t: &str) -> String {
    let t: String = t
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
        .collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "442,6 MB" y nada más.
fn cifra(t: &str) -> bool {
    let Some((n, unidad)) = t.trim().rsplit_once(' ') else { return false };
    matches!(unidad, "bytes" | "KB" | "kB" | "MB" | "GB")
        && n.starts_with(|c: char| c.is_ascii_digit())
        && n.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

impl Pantalla {
    fn dentro_de(&self, mut i: usize, de: usize) -> bool {
        // Con tope, por si la lista llega mal hecha y se muerde la cola.
        for _ in 0..self.elementos.len() {
            if i == de {
                return true;
            }
            match self.elementos.get(i).and_then(|e| e.padre) {
                Some(p) => i = p,
                None => return false,
            }
        }
        false
    }

    /// El punto que se puede tocar, o por qué no se toca.
    pub fn decidir(&self, paso: &Paso) -> Result<(f64, f64), Parada> {
        self.elegir(paso).map(|(_, x, y)| (x, y))
    }

    /// Lo mismo, con la posición del botón en la lista.
    pub fn elegir(&self, paso: &Paso) -> Result<(usize, f64, f64), Parada> {
        if self.app != paso.app {
            return Err(Parada::OtraApp);
        }
        if self.encima {
            return Err(Parada::AlgoEncima);
        }
        if !self.completa {
            return Err(Parada::Incompleta);
        }
        if let Some(t) = paso.debe_haber.iter().find(|t| !self.elementos.iter().any(|e| limpio(&e.texto) == limpio(t))) {
            return Err(Parada::OtraPantalla(t.clone()));
        }
        let nombre = limpio(&paso.boton);
        let es = |e: &Elemento| {
            let t = limpio(&e.texto);
            match paso.como {
                Como::Exacto => t == nombre,
                Como::ConCifra => t == nombre || t.strip_prefix(&nombre).is_some_and(|r| r.starts_with([' ', ',']) && cifra(r.trim_start_matches(','))),
                Como::Empieza => t.starts_with(&nombre),
                Como::Fila => crate::almacen::fila(&t).is_some_and(|a| a.nombre == nombre),
            }
        };
        let quien: Vec<usize> = (0..self.elementos.len()).filter(|&i| self.elementos[i].boton && es(&self.elementos[i])).collect();
        // Un botón dentro de otro con el mismo texto es el mismo botón.
        let mut fuera = quien.iter().copied().filter(|&i| !quien.iter().any(|&o| o != i && self.dentro_de(i, o)));
        let b = || paso.boton.clone();
        let cual = fuera.next().ok_or_else(|| Parada::NoEsta(b()))?;
        if fuera.next().is_some() {
            return Err(Parada::Repetido(b()));
        }
        let e = &self.elementos[cual];
        if !e.activo {
            return Err(Parada::Apagado(b()));
        }
        let (x, y, w, h) = e.marco.filter(|m| m.2 > 0.0 && m.3 > 0.0).ok_or_else(|| Parada::Fuera(b()))?;
        // Un punto de margen: el iPhone da posiciones como -0,00000003.
        if x < -1.0 || y < -1.0 || x + w > self.ancho + 1.0 || y + h > self.alto + 1.0 {
            return Err(Parada::Fuera(b()));
        }
        let desde = |v: f64, inicio: f64, largo: f64| if v < 0.0 { inicio + largo + v } else { inicio + v };
        let (px, py) = paso.donde.map_or((x + w / 2.0, y + h / 2.0), |(dx, dy)| (desde(dx, x, w), desde(dy, y, h)));
        if px < x || px > x + w || py < y || py > y + h {
            return Err(Parada::Fuera(b()));
        }
        let tapa = self.elementos.iter().enumerate().skip(cual + 1).any(|(i, o)| {
            !self.dentro_de(i, cual) && o.marco.is_some_and(|(x, y, w, h)| px >= x && px <= x + w && py >= y && py <= y + h)
        });
        if tapa {
            return Err(Parada::Tapado(b()));
        }
        Ok((cual, px, py))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn e(texto: &str, y: f64, boton: bool) -> Elemento {
        Elemento { texto: texto.into(), marco: Some((20.0, y, 350.0, 50.0)), padre: Some(0), boton, activo: true, ..Default::default() }
    }
    fn ficha() -> Pantalla {
        let raiz = Elemento { texto: "Ajustes".into(), marco: Some((0.0, 0.0, 390.0, 844.0)), activo: true, ..Default::default() };
        Pantalla {
            app: "com.apple.Preferences".into(),
            ancho: 390.0,
            alto: 844.0,
            elementos: vec![raiz, e("\u{200e}Telegram", 60.0, false), e("Desinstalar app", 360.0, true), e("Eliminar app", 540.0, true)],
            encima: false,
            completa: true,
        }
    }
    fn paso(boton: &str) -> Paso {
        Paso { app: "com.apple.Preferences".into(), debe_haber: vec!["Telegram".into()], boton: boton.into(), como: Como::Exacto, donde: None }
    }

    #[test]
    fn toca_el_centro_del_boton() {
        assert_eq!(ficha().decidir(&paso("Desinstalar app")), Ok((195.0, 385.0)));
    }
    #[test]
    fn para_con_un_aviso_encima() {
        let p = Pantalla { encima: true, ..ficha() };
        assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::AlgoEncima));
    }
    #[test]
    fn para_en_otra_app_o_si_no_se_leyo_entera() {
        assert_eq!(Pantalla { app: "otra".into(), ..ficha() }.decidir(&paso("Eliminar app")), Err(Parada::OtraApp));
        assert_eq!(Pantalla { completa: false, ..ficha() }.decidir(&paso("Eliminar app")), Err(Parada::Incompleta));
    }
    #[test]
    fn para_en_la_ficha_de_otra_app() {
        let mut p = ficha();
        p.elementos[1].texto = "Telegram X".into();
        assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::OtraPantalla("Telegram".into())));
    }
    #[test]
    fn para_si_el_boton_cambia_se_corta_o_no_es_un_boton() {
        for t in ["Eliminar", "Eliminar app…", "Eliminar apps", "eliminar app"] {
            let mut p = ficha();
            p.elementos[3].texto = t.into();
            assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::NoEsta("Eliminar app".into())), "{t}");
        }
        let mut p = ficha();
        p.elementos[3].boton = false;
        assert!(p.decidir(&paso("Eliminar app")).is_err());
    }
    #[test]
    fn para_si_esta_repetido_apagado_fuera_o_tapado() {
        let mut p = ficha();
        p.elementos.push(e("Eliminar app", 700.0, true));
        assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::Repetido("Eliminar app".into())));
        let mut p = ficha();
        p.elementos[3].activo = false;
        assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::Apagado("Eliminar app".into())));
        let mut p = ficha();
        p.elementos[3].marco = Some((20.0, 820.0, 350.0, 50.0));
        assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::Fuera("Eliminar app".into())));
        let mut p = ficha();
        p.elementos.push(e("Barra", 530.0, false));
        assert_eq!(p.decidir(&paso("Eliminar app")), Err(Parada::Tapado("Eliminar app".into())));
    }
    #[test]
    fn su_propio_texto_no_lo_tapa_ni_lo_repite() {
        let mut p = ficha();
        p.elementos.push(Elemento { padre: Some(3), ..e("Eliminar app", 540.0, true) });
        assert_eq!(p.decidir(&paso("Eliminar app")), Ok((195.0, 565.0)));
    }
    #[test]
    fn la_fila_es_la_de_esa_app_y_no_una_parecida() {
        let mut p = ficha();
        p.elementos[3].texto = "Telegram X, 90 MB".into();
        let q = Paso { boton: "Telegram".into(), como: Como::Fila, ..paso("") };
        assert!(p.decidir(&q).is_err());
        p.elementos[3].texto = "Telegram, Último uso: hoy, 1,04 GB".into();
        assert!(p.decidir(&q).is_ok());
    }
    #[test]
    fn acepta_la_cifra_solo_si_se_pide_y_es_una_cifra() {
        let mut p = ficha();
        p.elementos[3].texto = "Borrar toda la caché 442,6\u{a0}MB".into();
        let mut q = paso("Borrar toda la caché");
        assert!(p.decidir(&q).is_err());
        q.como = Como::ConCifra;
        assert!(p.decidir(&q).is_ok());
        p.elementos[3].texto = "Borrar toda la caché y los chats".into();
        assert!(p.decidir(&q).is_err());
    }
}
