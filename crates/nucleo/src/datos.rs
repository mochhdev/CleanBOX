//! Preferencias e historial, en dos archivos JSON dentro de la carpeta de la app.
use crate::limpiar::{Hecho, Modo};
use crate::proteger::Proteccion;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const MAXIMO: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferencias {
    /// Cachés del catálogo protegidas desde la lista.
    pub excluidas: Vec<String>,
    /// Carpetas y apps protegidas.
    pub protegidas: Vec<PathBuf>,
    pub aspecto: Aspecto,
    /// Lo que sale elegido al abrir la app.
    pub modo: Modo,
    /// Qué hacer con los permisos al cerrar. Vacío: todavía no se ha preguntado.
    pub permisos: Option<Recuerdo>,
    /// La última versión que se abrió. Las anteriores a la 0.5 no lo apuntaban.
    pub version: Option<String>,
    /// Los permisos que había la última vez, para saber cuáles se pierden al actualizar.
    pub dados: Vec<String>,
    /// No mirar al abrir si hay una versión nueva.
    pub sin_buscar_version: bool,
}

impl Preferencias {
    /// Apunta la versión y los permisos de ahora. Si la app se ha actualizado, devuelve los que se han perdido.
    pub fn al_abrir(&mut self, version: &str, usada: bool, ahora: Vec<String>) -> Option<Vec<String>> {
        let cambia = self.version.as_deref() != Some(version) && (self.version.is_some() || usada);
        // Los de sesión se olvidan a propósito: solo cuenta el acceso total, que nunca se olvida.
        let sesion = self.permisos == Some(Recuerdo::Sesion);
        let perdidos = self.dados.iter().filter(|d| !ahora.contains(d) && (!sesion || *d == "disco")).cloned().collect();
        self.version = Some(version.into());
        self.dados = ahora;
        cambia.then_some(perdidos)
    }

    pub fn protecciones(&self) -> Vec<Proteccion> {
        self.protegidas.iter().map(|r| Proteccion::de(r)).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Recuerdo {
    Siempre,
    /// Se olvidan al cerrar la app.
    Sesion,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aspecto {
    #[default]
    Automatico,
    Titanio,
    Gris,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    #[default]
    Caches,
    Archivos,
    Apps,
    Copias,
    Proyectos,
    Duplicados,
    Papelera,
    Restos,
    Virus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limpieza {
    /// Los historiales de la 0.2 no lo tienen: eran todos de cachés.
    #[serde(default)]
    pub tipo: Tipo,
    /// Segundos desde 1970.
    pub momento: u64,
    pub modo: Modo,
    /// `false` si la app se cerró a mitad.
    pub terminada: bool,
    pub hechos: Vec<Hecho>,
    pub libre_antes: u64,
    pub libre_despues: u64,
    /// Fue en el iPhone. No es otro `Tipo` para que las versiones anteriores sigan leyendo el historial.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub iphone: bool,
}

/// Lo que ocupaba cada carpeta un día concreto.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Foto {
    pub momento: i64,
    pub bytes: std::collections::BTreeMap<PathBuf, u64>,
    /// Lo que ese día no se pudo mirar: si hoy sí, no es que haya crecido.
    pub sin_medir: Vec<PathBuf>,
}

/// Se compara con la última de otro día, o con la primera que haya. De cada día queda solo la última.
fn apuntar_foto(v: &mut Vec<Foto>, nueva: Foto) -> Option<Foto> {
    const DIA: i64 = 20 * 3600;
    let i = v.iter().rposition(|f| nueva.momento - f.momento >= DIA).or(if v.is_empty() { None } else { Some(0) });
    let base = i.map(|i| v[i].clone());
    if let Some(i) = i {
        v.truncate(i + 1);
    }
    v.push(nueva);
    if v.len() > 5 {
        v.remove(0);
    }
    base
}

/// Un programa de Windows que ha estado instalado: si se va, sirve para reconocer lo que deja.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Visto {
    pub nombre: String,
    pub fabricante: Option<String>,
    /// La de las apps de Microsoft Store.
    pub familia: Option<String>,
}

pub struct Datos(PathBuf);

impl Datos {
    pub fn en(usuario: &Path) -> Self {
        let datos = if cfg!(windows) { "AppData/Roaming" } else { "Library/Application Support" };
        Datos(usuario.join(datos).join(crate::desinstalar::ID))
    }

    pub fn preferencias(&self) -> Result<Preferencias, String> {
        self.leer("preferencias.json")
    }

    pub fn guardar_preferencias(&self, p: &Preferencias) -> Result<(), String> {
        self.guardar("preferencias.json", p)
    }

    /// Suma estos programas a los que ya se han visto instalados y devuelve todos.
    pub fn recordar_vistos(&self, nuevos: &[Visto]) -> Result<Vec<Visto>, String> {
        let mut v: Vec<Visto> = self.leer("programas.json").unwrap_or_default();
        let antes = v.len();
        for n in nuevos {
            if !v.contains(n) {
                v.push(n.clone());
            }
        }
        if v.len() != antes {
            let sobran = v.len().saturating_sub(2000);
            v.drain(..sobran);
            self.guardar("programas.json", &v)?;
        }
        Ok(v)
    }

    /// La más reciente, primero.
    pub fn historial(&self) -> Result<Vec<Limpieza>, String> {
        self.leer("historial.json")
    }

    pub fn vaciar_historial(&self) -> Result<(), String> {
        self.guardar("historial.json", &Vec::<Limpieza>::new())
    }

    pub fn empezar(&self, l: &Limpieza) -> Result<(), String> {
        let mut h = self.historial()?;
        h.insert(0, l.clone());
        h.truncate(MAXIMO);
        self.guardar("historial.json", &h)
    }

    /// Sustituye la limpieza que está en curso, que siempre es la primera.
    pub fn actualizar(&self, l: &Limpieza) -> Result<(), String> {
        let mut h = self.historial()?;
        match h.first_mut() {
            Some(p) if p.momento == l.momento => *p = l.clone(),
            _ => return Err("El historial ha cambiado durante la limpieza.".into()),
        }
        self.guardar("historial.json", &h)
    }

    /// Cambia una limpieza ya apuntada, por ejemplo al devolver algo.
    pub fn corregir<T>(&self, momento: u64, f: impl FnOnce(&mut Limpieza) -> T) -> Result<T, String> {
        let mut h = self.historial()?;
        let l = h.iter_mut().find(|l| l.momento == momento).ok_or("Esa limpieza ya no está en el historial.")?;
        let r = f(l);
        self.guardar("historial.json", &h)?;
        Ok(r)
    }

    /// Al vaciar la Papelera ya no queda nada que devolver.
    pub fn olvidar_idas(&self) -> Result<(), String> {
        let mut h = self.historial()?;
        h.iter_mut().flat_map(|l| &mut l.hechos).for_each(|x| x.idas.clear());
        self.guardar("historial.json", &h)
    }

    /// Guarda cómo está el disco hoy y devuelve con qué día compararlo.
    pub fn comparar_foto(&self, nueva: Foto) -> Result<Option<Foto>, String> {
        let mut v: Vec<Foto> = self.leer("fotos.json").unwrap_or_default();
        let base = apuntar_foto(&mut v, nueva);
        self.guardar("fotos.json", &v)?;
        Ok(base)
    }

    // Un archivo dañado es un error: tratarlo como vacío haría perder las exclusiones.
    fn leer<T: DeserializeOwned + Default>(&self, nombre: &str) -> Result<T, String> {
        match fs::read(self.0.join(nombre)) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{nombre} está dañado: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
            Err(e) => Err(format!("No se puede leer {nombre}: {e}")),
        }
    }

    fn guardar<T: Serialize>(&self, nombre: &str, v: &T) -> Result<(), String> {
        let escribir = || -> std::io::Result<()> {
            fs::create_dir_all(&self.0)?;
            let nuevo = self.0.join(format!("{nombre}.nuevo"));
            let mut f = fs::File::create(&nuevo)?;
            f.write_all(&serde_json::to_vec_pretty(v)?)?;
            f.sync_all()?;
            drop(f);
            sustituir(&nuevo, &self.0.join(nombre))
        };
        escribir().map_err(|e| format!("No se puede guardar {nombre}: {e}"))
    }
}

#[cfg(not(windows))]
fn sustituir(nuevo: &Path, viejo: &Path) -> std::io::Result<()> {
    fs::rename(nuevo, viejo)
}

/// El antivirus puede tener el archivo abierto un instante. Si no se logra, el viejo sigue entero.
#[cfg(windows)]
fn sustituir(nuevo: &Path, viejo: &Path) -> std::io::Result<()> {
    for _ in 0..5 {
        if fs::rename(nuevo, viejo).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    fs::rename(nuevo, viejo)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_con_otro_dia() {
        let f = |h: i64| Foto { momento: h * 3600, ..Default::default() };
        let mut v = vec![];
        assert_eq!(apuntar_foto(&mut v, f(0)), None);
        assert_eq!(apuntar_foto(&mut v, f(1)), Some(f(0)), "el mismo día, con la primera");
        assert_eq!(apuntar_foto(&mut v, f(2)), Some(f(0)));
        assert_eq!(v, [f(0), f(2)]);
        assert_eq!(apuntar_foto(&mut v, f(30)), Some(f(2)), "otro día, con la última de antes");
        assert_eq!(apuntar_foto(&mut v, f(31)), Some(f(2)));
        for d in 3..10 {
            apuntar_foto(&mut v, f(d * 24));
        }
        assert_eq!(v.len(), 5);
    }

    #[test]
    fn avisa_solo_al_actualizar_y_dice_lo_perdido() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut p = Preferencias::default();
        assert_eq!(p.al_abrir("0.5.0", false, v(&[])), None, "recién instalada");
        p.dados = v(&["escritorio", "disco"]);
        assert_eq!(p.al_abrir("0.5.0", true, v(&["escritorio", "disco"])), None, "misma versión");
        assert_eq!(p.al_abrir("0.6.0", true, v(&["escritorio"])), Some(v(&["disco"])));
        assert_eq!(p.al_abrir("0.6.0", true, v(&["escritorio"])), None, "solo una vez");
        p.permisos = Some(Recuerdo::Sesion);
        assert_eq!(p.al_abrir("0.7.0", true, v(&[])), Some(v(&[])), "los de sesión no se pierden: se olvidan");
        assert_eq!(Preferencias::default().al_abrir("0.5.0", true, v(&[])), Some(v(&[])), "viene de una versión que no lo apuntaba");
    }
}
