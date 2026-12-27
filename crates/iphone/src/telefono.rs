//! El iPhone conectado: abrir apps, leer la pantalla y tocarla solo si `pantalla` lo permite.
use crate::pantalla::{Elemento, Pantalla, Parada, Paso};
use ictl_ax::tree::trait_bit;
use ictl_device::{apps::bundle_of_process, AppInfo, Button, Device, DeviceError, ScreenSize, Tunnel, LOW_BANDWIDTH_BITRATE};
use std::time::Duration;

const ESPERA: Duration = Duration::from_secs(8);

pub struct Telefono {
    pub equipo: Device,
    tunel: Tunnel,
    apps: Vec<AppInfo>,
    medida: ScreenSize,
}

fn fallo(e: DeviceError) -> Parada {
    Parada::Conexion(e.to_string())
}

impl Telefono {
    pub async fn conectar() -> Result<Self, DeviceError> {
        let equipo = Device::find(None).await?;
        let mut apps = equipo.list_apps(false).await?;
        apps.extend(equipo.list_apps(true).await?);
        let tunel = equipo.open_tunnel().await?;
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
            encima: p.springboard_front || p.overlays.iter().any(|e| e.traits & trait_bit::STATUS_BAR == 0),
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
                    quien: e.object.map(|o| (o.pid, o.id)),
                })
                .collect(),
        })
    }

    /// Lee, comprueba, pregunta al iPhone qué hay en ese punto y, si todo cuadra, toca.
    pub async fn tocar(&mut self, paso: &Paso) -> Result<(), Parada> {
        let p = self.ver().await?;
        let (cual, x, y) = p.elegir(paso)?;
        let ahi = self.tunel.ax_element_at(x, y, ESPERA).await.map_err(fallo)?.map(|o| (o.pid, o.id));
        let suyo = ahi.is_some() && p.elementos.iter().enumerate().any(|(i, e)| e.quien == ahi && p.dentro_de(i, cual));
        if !suyo {
            return Err(Parada::Tapado(paso.boton.clone()));
        }
        let medida = self.medida;
        self.tunel.hid(medida, LOW_BANDWIDTH_BITRATE).await.map_err(fallo)?.tap(x, y).await.map_err(fallo)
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
