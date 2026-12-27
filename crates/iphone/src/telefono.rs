//! El iPhone conectado: abrir apps, leer la pantalla y tocarla solo si `pantalla` lo permite.
use crate::almacen::{self, Almacen, Trozo};
use crate::pantalla::{limpio, Como, Elemento, Pantalla, Parada, Paso};
use ictl_ax::tree::trait_bit;
use ictl_device::{apps::bundle_of_process, AppInfo, Button, Device, DeviceError, ScreenSize, Tunnel, LOW_BANDWIDTH_BITRATE};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub(crate) const AJUSTES: &str = "com.apple.Preferences";
/// La pieza de desarrollo de Apple que deja Xcode. Sin ella no se puede ver ni tocar la pantalla.
const PIEZA: &str = "/Library/Developer/DeveloperDiskImages/iOS_DDI/Restore";
const ESPERA: Duration = Duration::from_secs(8);

pub struct Telefono {
    pub equipo: Device,
    tunel: Tunnel,
    apps: Vec<AppInfo>,
    medida: ScreenSize,
}

/// Por dónde va la conexión, para enseñar el paso que falta.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Paso0 {
    SinCable,
    Confiar,
    Bloqueado,
    Antiguo,
    Desarrollador,
    Listo,
}

#[derive(Debug, Clone, Serialize)]
pub struct Estado {
    pub paso: Paso0,
    pub ios: Option<String>,
}

/// Lo que ha ido mal, en español.
pub fn explica(e: &DeviceError) -> String {
    match e {
        DeviceError::NotConnected => "No encuentro ningún iPhone conectado por cable.".into(),
        DeviceError::NotPaired | DeviceError::PairingPending => "Falta pulsar «Confiar» en el iPhone.".into(),
        DeviceError::PairingDenied => "En el iPhone se ha pulsado «No confiar». Desconéctalo y vuelve a conectarlo.".into(),
        DeviceError::PasswordProtected => "El iPhone está bloqueado. Desbloquéalo y vuelve a intentarlo.".into(),
        DeviceError::DeveloperModeOff => "Falta activar el Modo desarrollador en el iPhone.".into(),
        DeviceError::Timeout(_) | DeviceError::AxUnanswered { .. } | DeviceError::AxEmpty(_) => "El iPhone no responde. Desbloquéalo y vuelve a intentarlo.".into(),
        e if e.is_connection() => "Se ha cortado la conexión con el iPhone. Revisa el cable y que esté desbloqueado.".into(),
        _ => "El iPhone no ha aceptado la orden. Desbloquéalo y vuelve a intentarlo.".into(),
    }
}

fn fallo(e: DeviceError) -> Parada {
    Parada::Conexion(explica(&e))
}

pub async fn estado() -> Estado {
    let sin = |paso| Estado { paso, ios: None };
    let Ok(d) = Device::find(None).await else { return sin(Paso0::SinCable) };
    if !d.paired().await.unwrap_or(false) {
        return sin(Paso0::Confiar);
    }
    let info = match d.info().await {
        Ok(i) => i,
        Err(DeviceError::PasswordProtected) => return sin(Paso0::Bloqueado),
        Err(DeviceError::NotConnected) => return sin(Paso0::SinCable),
        Err(_) => return sin(Paso0::Confiar),
    };
    let paso = if info.major_version() < 27 {
        Paso0::Antiguo
    } else if !d.developer_mode_enabled().await.unwrap_or(false) {
        Paso0::Desarrollador
    } else {
        Paso0::Listo
    };
    Estado { paso, ios: Some(info.product_version) }
}

/// Hace que el iPhone pregunte si confía en este equipo.
pub async fn confiar() -> Result<(), String> {
    let d = Device::find(None).await.map_err(|e| explica(&e))?;
    match d.pair("CleanBOX").await {
        Ok(()) | Err(DeviceError::PairingPending) => Ok(()),
        Err(e) => Err(explica(&e)),
    }
}

/// Hace que aparezca la opción en Ajustes. Activarla es cosa del usuario.
pub async fn ensenar_modo() -> Result<(), String> {
    Device::find(None).await.map_err(|e| explica(&e))?.reveal_developer_mode().await.map_err(|e| explica(&e))
}

pub(crate) fn en_ajustes(boton: &str, titulo: &str) -> Paso {
    Paso { app: AJUSTES.into(), debe_haber: vec![titulo.into()], boton: boton.into(), como: Como::Exacto }
}

pub(crate) async fn pausa(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

impl Telefono {
    pub async fn conectar() -> Result<Self, String> {
        let e = |e: DeviceError| explica(&e);
        let equipo = Device::find(None).await.map_err(e)?;
        let mut apps = equipo.list_apps(false).await.map_err(e)?;
        apps.extend(equipo.list_apps(true).await.map_err(e)?);
        let mut tunel = equipo.open_tunnel().await.map_err(e)?;
        if tunel.ddi_mounted().await.map_err(e)?.is_none() {
            // Se quita al reiniciar el iPhone. Solo se usa la que ya esté en este equipo.
            if !Path::new(PIEZA).exists() {
                tunel.close().await;
                return Err("Falta una pieza de Apple para manejar el iPhone, que viene con Xcode.".into());
            }
            tunel.mount_ddi(Path::new(PIEZA)).await.map_err(e)?;
            tunel.close().await;
            tunel = equipo.open_tunnel().await.map_err(e)?;
        }
        Ok(Telefono { equipo, tunel, apps, medida: ScreenSize { width: 0.0, height: 0.0 } })
    }

    pub async fn abrir(&mut self, app: &str) -> Result<(), DeviceError> {
        self.tunel.launch_foreground(app, None).await.map(|_| ())
    }

    pub async fn ver(&mut self) -> Result<Pantalla, Parada> {
        let p = self.tunel.ax_screen(ESPERA, true).await.map_err(fallo)?;
        let procesos = self.tunel.processes().await.map_err(fallo)?;
        let app = procesos
            .iter()
            .find(|(pid, _)| *pid as i64 == p.app_pid)
            .and_then(|(_, ruta)| bundle_of_process(ruta, &self.apps))
            .unwrap_or_default();
        let (_, _, ancho, alto) = p.app.first().and_then(|e| e.frame).unwrap_or_default();
        self.medida = ScreenSize { width: ancho, height: alto };
        Ok(Pantalla {
            app,
            ancho,
            alto,
            // La hora y la batería también van "encima": no cuentan.
            encima: p.overlays.iter().any(|e| e.traits & trait_bit::STATUS_BAR == 0),
            completa: p.app_complete && p.overlays_complete,
            elementos: p
                .app
                .iter()
                .map(|e| Elemento {
                    texto: e.label.clone(),
                    valor: e.value.clone(),
                    // En trozos de otro proceso la posición es relativa a su hueco: mejor no usarla.
                    marco: e.frame.filter(|_| !e.remote),
                    padre: e.parent,
                    boton: e.traits & (trait_bit::BUTTON | trait_bit::LINK | trait_bit::SWITCH) != 0,
                    activo: e.enabled,
                })
                .collect(),
        })
    }

    /// Qué dice el iPhone que hay en un punto: su texto y su marco.
    pub async fn que_hay(&mut self, x: f64, y: f64) -> Result<Option<(String, (f64, f64, f64, f64))>, Parada> {
        let Some(o) = self.tunel.ax_element_at(x, y, ESPERA).await.map_err(fallo)? else { return Ok(None) };
        let e = self.tunel.ax_element(o, ESPERA).await.map_err(fallo)?;
        Ok(e.map(|e| (e.label, e.frame.unwrap_or_default())))
    }

    /// Lee dos veces para saber que no se mueve, comprueba, pregunta al iPhone qué hay en ese punto y toca.
    pub async fn tocar(&mut self, paso: &Paso) -> Result<(), Parada> {
        let (_, x0, y0) = self.ver().await?.elegir(paso)?;
        pausa(150).await;
        let p = self.ver().await?;
        let (cual, x, y) = p.elegir(paso)?;
        if (x - x0).abs() > 1.0 || (y - y0).abs() > 1.0 {
            return Err(Parada::Moviendose);
        }
        // Responde con lo de más adentro: tiene que ser el botón o una parte suya.
        let boton = &p.elementos[cual];
        let (bx, by, bw, bh) = boton.marco.unwrap_or_default();
        let suyo = self.que_hay(x, y).await?.is_some_and(|(t, (ex, ey, ew, eh))| {
            limpio(&boton.texto).contains(&limpio(&t)) && ex >= bx - 1.0 && ey >= by - 1.0 && ex + ew <= bx + bw + 1.0 && ey + eh <= by + bh + 1.0
        });
        if !suyo {
            return Err(Parada::Tapado(paso.boton.clone()));
        }
        let medida = self.medida;
        self.tunel.hid(medida, LOW_BANDWIDTH_BITRATE).await.map_err(fallo)?.tap(x, y).await.map_err(fallo)
    }

    /// Los identificadores de las apps que hay ahora en el iPhone.
    pub async fn instaladas(&self) -> Result<BTreeSet<String>, String> {
        let mut v = self.equipo.list_apps(false).await.map_err(|e| explica(&e))?;
        v.extend(self.equipo.list_apps(true).await.map_err(|e| explica(&e))?);
        Ok(v.into_iter().map(|a| a.bundle_id).collect())
    }

    /// Cierra la app si estaba abierta y la abre desde el principio, no donde se dejó.
    pub(crate) async fn de_cero(&mut self, app: &str) -> Result<(), String> {
        let abiertos = self.tunel.processes().await.map_err(|e| explica(&e))?;
        for (pid, _) in abiertos.iter().filter(|(_, r)| bundle_of_process(r, &self.apps).as_deref() == Some(app)) {
            let _ = self.tunel.signal(*pid, 9).await;
        }
        pausa(500).await;
        self.abrir(app).await.map_err(|e| explica(&e))?;
        pausa(900).await;
        Ok(())
    }

    /// Espera a que aparezca un texto que no sea el del botón que se acaba de tocar.
    async fn llega(&mut self, titulo: &str, boton: &str) -> Result<bool, Parada> {
        for _ in 0..6 {
            pausa(400).await;
            if self.ver().await?.elementos.iter().any(|e| limpio(&e.texto) == titulo && (!e.boton || titulo != boton)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Entra en otra pantalla, bajando si su botón aún no se ve. No sirve para borrar: puede tocar dos veces.
    pub(crate) async fn entrar(&mut self, paso: &Paso, titulo: &str) -> Result<(), Parada> {
        let mut r = Ok(());
        for n in 0..10 {
            r = self.tocar(paso).await;
            match &r {
                Ok(()) => {
                    if self.llega(titulo, &paso.boton).await? {
                        return Ok(());
                    }
                    r = Err(Parada::OtraPantalla(titulo.into()));
                    continue;
                }
                // La pantalla puede estar cambiando todavía.
                Err(Parada::NoEsta(_) | Parada::Fuera(_) | Parada::Tapado(_)) if n > 1 => self.mover(0.25).await?,
                Err(Parada::Conexion(_)) => return r,
                Err(_) if n > 3 => return r,
                Err(_) => {}
            }
            pausa(700).await;
        }
        r
    }

    /// Abre Ajustes > General > Almacenamiento.
    pub async fn abrir_almacen(&mut self) -> Result<(), String> {
        self.de_cero(AJUSTES).await?;
        self.entrar(&en_ajustes("General", "Ajustes"), "General").await.map_err(|e| e.to_string())?;
        self.entrar(&en_ajustes(almacen::TITULO, "General"), almacen::TITULO).await.map_err(|e| e.to_string())
    }

    /// Busca una app en la lista de Almacenamiento y abre su ficha. `false` si se ha parado o no está.
    /// Con `seguir`, continúa desde donde está la lista y, si no aparece, empieza otra vez por arriba.
    pub async fn abrir_ficha(&mut self, nombre: &str, seguir: bool, parar: &AtomicBool) -> Result<bool, String> {
        if seguir && self.volver_a_la_lista().await.is_ok() && self.buscar_ficha(nombre, parar).await? {
            return Ok(true);
        }
        if parar.load(Ordering::Relaxed) {
            return Ok(false);
        }
        self.abrir_almacen().await?;
        self.buscar_ficha(nombre, parar).await
    }

    /// Al eliminar una app, Ajustes vuelve solo a la lista. Al quitarla conservando datos, se queda en su ficha.
    async fn volver_a_la_lista(&mut self) -> Result<(), Parada> {
        pausa(700).await;
        let atras = |e: &Elemento| e.boton && limpio(&e.texto) == almacen::TITULO;
        if !self.ver().await?.elementos.iter().any(atras) {
            return Ok(());
        }
        self.entrar(&Paso { app: AJUSTES.into(), debe_haber: vec![], boton: almacen::TITULO.into(), como: Como::Exacto }, almacen::TITULO).await
    }

    async fn buscar_ficha(&mut self, nombre: &str, parar: &AtomicBool) -> Result<bool, String> {
        let fila = Paso { como: Como::Fila, ..en_ajustes(nombre, almacen::TITULO) };
        let mut visto = Almacen::default();
        for _ in 0..140 {
            if parar.load(Ordering::Relaxed) {
                return Ok(false);
            }
            pausa(400).await;
            match self.tocar(&fila).await {
                Ok(()) => if self.llega(nombre, "").await.map_err(|e| e.to_string())? {
                    return Ok(true);
                } else {
                    continue;
                },
                Err(Parada::NoEsta(_)) => {}
                // Asoma por un borde: se acerca un poco.
                Err(Parada::Fuera(_) | Parada::Tapado(_)) => {
                    self.mover(0.15).await.map_err(|e| e.to_string())?;
                    continue;
                }
                Err(e @ (Parada::Conexion(_) | Parada::Repetido(_) | Parada::Apagado(_))) => return Err(e.to_string()),
                Err(_) => continue,
            }
            let p = self.ver().await.map_err(|e| e.to_string())?;
            match visto.sumar(&p) {
                Trozo::Fin => return Ok(false),
                Trozo::Cargando => {}
                Trozo::Salto => self.mover(-0.3).await.map_err(|e| e.to_string())?,
                Trozo::HayMas => if self.tocar(&en_ajustes(almacen::MOSTRAR, almacen::TITULO)).await.is_err() {
                    self.mover(0.2).await.map_err(|e| e.to_string())?;
                },
                Trozo::Sigue => self.mover(0.5).await.map_err(|e| e.to_string())?,
            }
        }
        Ok(false)
    }

    /// Va a Almacenamiento y lee la lista entera. No abre la ficha de ninguna app. `None` si se ha parado.
    pub async fn leer_almacen(&mut self, parar: &AtomicBool, mut avisa: impl FnMut(&Almacen)) -> Result<Option<Almacen>, String> {
        self.abrir_almacen().await?;
        let mut a = Almacen::default();
        let (mut raras, mut quietas) = (0, 0);
        for _ in 0..120 {
            if parar.load(Ordering::Relaxed) {
                return Ok(None);
            }
            pausa(450).await;
            let p = self.ver().await.map_err(|e| e.to_string())?;
            if p.app != AJUSTES || p.encima || !p.elementos.iter().any(|e| !e.boton && limpio(&e.texto) == almacen::TITULO) {
                raras += 1;
                if raras > 8 {
                    return Err("La pantalla del iPhone ha cambiado y me he parado. No lo toques mientras lo analizo.".into());
                }
                continue;
            }
            raras = 0;
            let antes = a.apps.len();
            let t = a.sumar(&p);
            if a.apps.len() > antes {
                quietas = 0;
                avisa(&a);
            } else {
                quietas += 1;
            }
            match t {
                Trozo::Fin => return Ok(Some(a)),
                Trozo::Cargando if quietas > 60 => return Err("El iPhone tarda demasiado en calcular su espacio. Inténtalo otra vez.".into()),
                Trozo::Cargando => {}
                _ if quietas > 12 => return Ok(Some(a)),
                Trozo::Salto => self.mover(-0.3).await.map_err(|e| e.to_string())?,
                // Si el botón asoma tapado, se baja un poco más.
                Trozo::HayMas => if self.tocar(&en_ajustes(almacen::MOSTRAR, almacen::TITULO)).await.is_err() {
                    self.mover(0.2).await.map_err(|e| e.to_string())?;
                },
                Trozo::Sigue => self.mover(0.5).await.map_err(|e| e.to_string())?,
            }
        }
        Ok(Some(a))
    }

    /// Mueve la lista. `cuanto` es la parte de la pantalla: positivo baja, negativo sube.
    pub async fn mover(&mut self, cuanto: f64) -> Result<(), Parada> {
        let m = self.medida;
        let (x, y) = (m.width / 2.0, m.height / 2.0);
        let d = m.height * cuanto.clamp(-0.6, 0.6) / 2.0;
        self.tunel.hid(m, LOW_BANDWIDTH_BITRATE).await.map_err(fallo)?.drag((x, y + d), (x, y - d), 0.8).await.map_err(fallo)
    }

    pub async fn inicio(&mut self) -> Result<(), Parada> {
        let m = self.medida;
        self.tunel.hid(m, LOW_BANDWIDTH_BITRATE).await.map_err(fallo)?.press(Button::Home).await.map_err(fallo)
    }

    /// Hay que llamarlo siempre: apaga la señal de pantalla que el iPhone mantiene para los toques.
    pub async fn cerrar(self) {
        self.tunel.close().await;
    }
}
