//! Fotos y vídeos del carrete por cable. Solo lee y copia: borrar por aquí dejaría la app Fotos con huecos.
use crate::telefono::explica;
use ictl_device::Device;
use idevice::{
    afc::{opcode::AfcFopenMode, AfcClient},
    IdeviceService,
};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

const VIDEOS: [&str; 4] = ["mov", "mp4", "m4v", "avi"];
const FOTOS: [&str; 9] = ["heic", "heif", "jpg", "jpeg", "png", "gif", "dng", "webp", "tiff"];
/// Cuántos se enseñan: los que más ocupan.
pub const TOPE: usize = 60;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Archivo {
    pub ruta: String,
    pub nombre: String,
    pub bytes: u64,
    /// Segundos desde 1970.
    pub fecha: i64,
    pub video: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Carrete {
    pub videos: usize,
    pub videos_bytes: u64,
    pub fotos: usize,
    pub fotos_bytes: u64,
    pub mayores: Vec<Archivo>,
}

/// Si es una foto o un vídeo, por su extensión. `None`: otra cosa, como los ajustes de una edición.
fn tipo(nombre: &str) -> Option<bool> {
    let e = nombre.rsplit_once('.')?.1.to_lowercase();
    if VIDEOS.contains(&e.as_str()) { Some(true) } else { FOTOS.contains(&e.as_str()).then_some(false) }
}

impl Carrete {
    fn suma(&mut self, a: Archivo) {
        let (n, b) = if a.video { (&mut self.videos, &mut self.videos_bytes) } else { (&mut self.fotos, &mut self.fotos_bytes) };
        *n += 1;
        *b += a.bytes;
        self.mayores.push(a);
    }

    fn ordena(&mut self) {
        self.mayores.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.ruta.cmp(&b.ruta)));
        self.mayores.truncate(TOPE);
    }
}

/// Solo archivos sueltos dentro de una carpeta del carrete.
pub fn del_carrete(ruta: &str) -> bool {
    let p: Vec<&str> = ruta.split('/').collect();
    !ruta.contains(['\\', ':']) && matches!(p[..], ["", "DCIM", c, n] if !c.is_empty() && !c.starts_with('.') && !n.starts_with('.') && tipo(n).is_some())
}

async fn conecta() -> Result<AfcClient, String> {
    let d = Device::find(None).await.map_err(|e| explica(&e))?;
    let p = d.usb_provider().map_err(|e| explica(&e))?;
    AfcClient::connect(&*p).await.map_err(|_| "No puedo leer las fotos. Desbloquea el iPhone y vuelve a intentarlo.".to_string())
}

/// Lee nombre, tamaño y fecha de todo el carrete. `None` si se ha parado.
pub async fn leer(parar: &AtomicBool, mut va: impl FnMut(usize)) -> Result<Option<Carrete>, String> {
    let corte = |_| "Se ha cortado la conexión con el iPhone. Revisa el cable y que esté desbloqueado.".to_string();
    let mut c = conecta().await?;
    let mut r = Carrete::default();
    let mut n = 0;
    for carpeta in c.list_dir("/DCIM").await.map_err(corte)? {
        if carpeta.starts_with('.') {
            continue;
        }
        let Ok(dentro) = c.list_dir(format!("/DCIM/{carpeta}")).await else { continue };
        for nombre in dentro {
            if parar.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let ruta = format!("/DCIM/{carpeta}/{nombre}");
            let (true, Some(video)) = (del_carrete(&ruta), tipo(&nombre)) else { continue };
            let i = c.get_file_info(ruta.clone()).await.map_err(corte)?;
            r.suma(Archivo { ruta, nombre, bytes: i.size as u64, fecha: i.creation.and_utc().timestamp(), video });
            n += 1;
            if n % 100 == 0 {
                va(n);
            }
        }
    }
    r.ordena();
    Ok(Some(r))
}

/// Las miniaturas que ya guarda el iPhone, en JPEG. `None` en las que no la tienen.
pub async fn miniaturas(rutas: &[String]) -> Result<Vec<Option<Vec<u8>>>, String> {
    let mut c = conecta().await?;
    let mut v = vec![];
    for r in rutas {
        v.push(if del_carrete(r) { miniatura(&mut c, r).await } else { None });
    }
    Ok(v)
}

async fn miniatura(c: &mut AfcClient, ruta: &str) -> Option<Vec<u8>> {
    let carpeta = format!("/PhotoData/Thumbnails/V2{ruta}");
    let nombre = c.list_dir(carpeta.clone()).await.ok()?.into_iter().find(|n| n.to_lowercase().ends_with(".jpg"))?;
    let mut f = c.open(format!("{carpeta}/{nombre}"), AfcFopenMode::RdOnly).await.ok()?;
    let b = f.read_entire().await.ok();
    let _ = f.close().await;
    b
}

/// Copia uno al ordenador y comprueba que ha llegado entero. No pisa nada: `destino` no debe existir.
pub async fn copiar(ruta: &str, destino: &std::path::Path, parar: &AtomicBool, mut va: impl FnMut(u64)) -> Result<bool, String> {
    use std::io::Write;
    if !del_carrete(ruta) {
        return Err("Eso no es una foto ni un vídeo del iPhone.".into());
    }
    let corte = |_| "Se ha cortado la copia. Revisa el cable y que el iPhone esté desbloqueado.".to_string();
    let mut c = conecta().await?;
    let total = c.get_file_info(ruta).await.map_err(corte)?.size as u64;
    let mut sale = std::fs::OpenOptions::new().write(true).create_new(true).open(destino).map_err(|e| format!("No puedo guardar la copia: {e}"))?;
    let r = async {
        let mut f = c.open(ruta, AfcFopenMode::RdOnly).await.map_err(corte)?;
        let mut van = 0u64;
        while van < total {
            if parar.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let b = f.read_n((total - van).min(4 << 20) as usize).await.map_err(corte)?;
            if b.is_empty() {
                break;
            }
            sale.write_all(&b).map_err(|e| format!("No puedo guardar la copia: {e}"))?;
            van += b.len() as u64;
            va(van);
        }
        let _ = f.close().await;
        sale.sync_all().map_err(|e| e.to_string())?;
        if van == total { Ok(true) } else { Err("La copia no ha llegado entera.".to_string()) }
    }
    .await;
    if !matches!(r, Ok(true)) {
        let _ = std::fs::remove_file(destino);
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_fotos_y_videos_del_carrete() {
        assert!(del_carrete("/DCIM/100APPLE/IMG_0001.MOV"));
        for r in ["/DCIM/100APPLE/IMG_0001.AAE", "/DCIM/100APPLE/../IMG_1.MOV", "/DCIM/.MISC/a.jpg", "/PhotoData/Photos.sqlite", "/DCIM/IMG_1.MOV", "DCIM/100APPLE/a.jpg", "/DCIM/100APPLE/..\\a.jpg", "/DCIM/100APPLE/.a.jpg"] {
            assert!(!del_carrete(r), "{r}");
        }
        assert_eq!((tipo("a.Mp4"), tipo("a.heic"), tipo("a")), (Some(true), Some(false), None));
    }

    #[test]
    fn primero_lo_que_mas_ocupa() {
        let mut c = Carrete::default();
        for n in 0..100u64 {
            c.suma(Archivo { ruta: format!("/DCIM/1/{n}.mov"), nombre: String::new(), bytes: n, fecha: 0, video: n % 2 == 0 });
        }
        c.ordena();
        assert_eq!((c.mayores.len(), c.mayores[0].bytes, c.videos, c.fotos_bytes), (TOPE, 99, 50, 2500));
    }
}
