//! El iPhone conectado: abrir apps, leer la pantalla y tocarla solo si `pantalla` lo permite.
use crate::almacen::{self, Almacen, Trozo};
use crate::pantalla::{limpio, Como, Elemento, Pantalla, Parada, Paso};
use ictl_ax::tree::trait_bit;
use ictl_device::{ddi, apps::bundle_of_process, AppInfo, Button, Device, DeviceError, ScreenSize, Tunnel, LOW_BANDWIDTH_BITRATE};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

pub(crate) const AJUSTES: &str = "com.apple.Preferences";
/// La pieza de desarrollo de Apple que deja Xcode. Sin ella no se puede ver ni tocar la pantalla.
const PIEZA: &str = "/Library/Developer/DeveloperDiskImages/iOS_DDI/Restore";
/// Dónde la guarda CleanBOX en los equipos sin Xcode. Lo dice la app al arrancar.
pub static PIEZA_PROPIA: OnceLock<PathBuf> = OnceLock::new();

fn pieza() -> Option<PathBuf> {
    // Xcode pone a los archivos otros nombres, que cambian con cada versión: los dice su BuildManifest.
    let xcode = PathBuf::from(PIEZA);
    if ddi::cache_complete(&xcode, &["BuildManifest.plist"]) {
        return Some(xcode);
    }
    PIEZA_PROPIA.get().filter(|r| ddi::cache_complete(r, &ddi::FILES)).cloned()
}

/// La descarga de donde la toman las herramientas libres para iPhone. Es de Apple y el iPhone comprueba su firma: si alguien la cambia, no la acepta.
pub async fn bajar_pieza() -> Result<(), String> {
    let donde = PIEZA_PROPIA.get().ok_or("No sé dónde guardar la pieza de Apple.")?;
    ddi::ensure_cache(donde, ddi::DEFAULT_BASE_URL, &ddi::FILES).await.map(|_| ()).map_err(|_| "No se ha podido descargar la pieza de Apple. Comprueba la conexión a internet y vuelve a intentarlo.".into())
}
const ESPERA: Duration = Duration::from_secs(8);

pub struct Telefono {
    pub equipo: Device,
    tunel: Tunnel,
    apps: Vec<AppInfo>,
    medida: ScreenSize,
    /// De qué app es cada proceso ya visto, para no preguntarlo en cada lectura.
    procesos: HashMap<i64, String>,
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
    /// Falta la pieza de Apple en este equipo.
    Pieza,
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
    } else if pieza().is_none() {
        Paso0::Pieza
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

async fn de_equipo(d: &Device) -> Result<BTreeSet<String>, String> {
    let mut v = d.list_apps(false).await.map_err(|e| explica(&e))?;
    v.extend(d.list_apps(true).await.map_err(|e| explica(&e))?);
    Ok(v.into_iter().map(|a| a.bundle_id).collect())
}

/// Lo mismo sin abrir la conexión para manejar la pantalla: es inmediato.
pub(crate) async fn instaladas() -> Result<BTreeSet<String>, String> {
    de_equipo(&Device::find(None).await.map_err(|e| explica(&e))?).await
}

pub(crate) fn en_ajustes(boton: &str, titulo: &str) -> Paso {
    Paso { app: AJUSTES.into(), debe_haber: vec![titulo.into()], boton: boton.into(), como: Como::Exacto, donde: None }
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
            let Some(pieza) = pieza() else {
                tunel.close().await;
                return Err("Falta la pieza de Apple para manejar el iPhone.".into());
            };
            tunel.mount_ddi(&pieza).await.map_err(e)?;
            tunel.close().await;
            tunel = equipo.open_tunnel().await.map_err(e)?;
        }
        Ok(Telefono { equipo, tunel, apps, medida: ScreenSize { width: 0.0, height: 0.0 }, procesos: HashMap::new() })
    }

    pub async fn abrir(&mut self, app: &str) -> Result<(), DeviceError> {
        self.lanzar(app, None).await
    }

    /// Algunas apps tardan más de 10 s en contestar aunque ya estén delante: no se las espera, lo dirá la pantalla.
    async fn lanzar(&mut self, app: &str, enlace: Option<&str>) -> Result<(), DeviceError> {
        // Telegram tarda más de 12 s en contestar, y si no se le espera pierde el enlace.
        let espera = if enlace.is_some() { 20_000 } else { 1200 };
        match tokio::time::timeout(Duration::from_millis(espera), self.tunel.launch_foreground(app, enlace)).await {
            Ok(r) => r.map(|_| ()),
            Err(_) => Ok(()),
        }
    }

    /// Abre la app en la pantalla de ese enlace, si lo entiende.
    pub async fn abrir_enlace(&mut self, app: &str, enlace: &str) -> Result<(), DeviceError> {
        self.lanzar(app, Some(enlace)).await
    }

    pub async fn ver(&mut self) -> Result<Pantalla, Parada> {
        let p = self.tunel.ax_screen(ESPERA, true).await.map_err(fallo)?;
        if !self.procesos.contains_key(&p.app_pid) {
            let hay = self.tunel.processes().await.map_err(fallo)?;
            self.procesos = hay.iter().filter_map(|(pid, ruta)| Some((*pid as i64, bundle_of_process(ruta, &self.apps)?))).collect();
        }
        let app = self.procesos.get(&p.app_pid).cloned().unwrap_or_default();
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

    /// Lee, comprueba, pregunta dos veces al iPhone qué hay en ese punto y toca si es el botón y está quieto.
    pub async fn tocar(&mut self, paso: &Paso) -> Result<(), Parada> {
        let t0 = std::time::Instant::now();
        let r = self.tocar_si_es(paso).await;
        // Solo al desarrollar: en la app que se publica no existe.
        if cfg!(debug_assertions) {
            eprintln!("· {} {:?} en {:?}", paso.boton, r, t0.elapsed());
        }
        r
    }

    async fn tocar_si_es(&mut self, paso: &Paso) -> Result<(), Parada> {
        let p = self.ver().await?;
        let (cual, x, y) = p.elegir(paso)?;
        let ahi = self.que_hay(x, y).await?;
        // Responde con lo de más adentro: tiene que ser el botón o una parte suya, donde se acaba de ver.
        let boton = &p.elementos[cual];
        let (bx, by, bw, bh) = boton.marco.unwrap_or_default();
        let dentro = |(x, y, w, h): (f64, f64, f64, f64), (ex, ey, ew, eh): (f64, f64, f64, f64)| ex >= x - 1.0 && ey >= y - 1.0 && ex + ew <= x + w + 1.0 && ey + eh <= y + h + 1.0;
        let suyo = ahi.as_ref().is_some_and(|(t, m)| {
            // Una inicial o un dibujo dentro del botón también vale: "P" en la foto del perfil.
            (dentro((bx, by, bw, bh), *m) && (limpio(&boton.texto).contains(&limpio(t)) || limpio(t).chars().count() <= 2))
                // Hay apps que contestan con el cuadro de la pregunta: vale si está dibujado antes que el botón y lo contiene.
                || (dentro(*m, (bx, by, bw, bh)) && p.elementos[1..cual.max(1)].iter().any(|e| e.texto == *t && e.marco.is_some_and(|f| dentro(f, *m) && dentro(*m, f))))
        });
        if !suyo {
            return Err(Parada::Tapado(paso.boton.clone()));
        }
        pausa(70).await;
        if self.que_hay(x, y).await? != ahi {
            return Err(Parada::Moviendose);
        }
        let medida = self.medida;
        self.tunel.hid(medida, LOW_BANDWIDTH_BITRATE).await.map_err(fallo)?.tap(x, y).await.map_err(fallo)
    }

    /// Los identificadores de las apps que hay ahora en el iPhone.
    pub async fn instaladas(&self) -> Result<BTreeSet<String>, String> {
        de_equipo(&self.equipo).await
    }

    /// Cierra la app, para que no se abra donde se dejó.
    pub async fn cerrar_app(&mut self, app: &str) -> Result<(), String> {
        self.procesos.clear();
        for _ in 0..10 {
            let abiertos = self.tunel.processes().await.map_err(|e| explica(&e))?;
            let suyos: Vec<u64> = abiertos.iter().filter(|(_, r)| bundle_of_process(r, &self.apps).as_deref() == Some(app)).map(|(p, _)| *p as u64).collect();
            if suyos.is_empty() {
                break;
            }
            for pid in suyos {
                let _ = self.tunel.signal(pid as _, 9).await;
            }
            pausa(100).await;
        }
        Ok(())
    }

    /// La abre desde el principio o en la pantalla del enlace.
    pub(crate) async fn de_cero(&mut self, app: &str, enlace: Option<&str>) -> Result<(), String> {
        self.cerrar_app(app).await?;
        self.lanzar(app, enlace).await.map_err(|e| explica(&e))
    }

    /// Espera a que aparezca un texto que no sea el del botón que se acaba de tocar.
    pub(crate) async fn llega(&mut self, titulo: &str, boton: &str) -> Result<bool, Parada> {
        for _ in 0..10 {
            pausa(120).await;
            if self.ver().await?.elementos.iter().any(|e| limpio(&e.texto) == titulo && (!e.boton || titulo != boton)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Entra en otra pantalla, bajando si su botón aún no se ve. No sirve para borrar: puede tocar dos veces.
    pub(crate) async fn entrar(&mut self, paso: &Paso, titulo: &str, abajo: bool) -> Result<(), Parada> {
        let mut r = Ok(());
        for n in 0..18 {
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
                Err(Parada::NoEsta(_) | Parada::Fuera(_) | Parada::Tapado(_)) if abajo || n > 2 => self.mover(if abajo || n > 3 { 0.4 } else { 0.25 }).await?,
                Err(Parada::Conexion(_)) => return r,
                Err(_) if n > 9 => return r,
                Err(_) => {}
            }
            pausa(250).await;
        }
        r
    }

    /// Abre Ajustes > General > Almacenamiento.
    pub async fn abrir_almacen(&mut self) -> Result<(), String> {
        // Con el enlace se llega en un segundo. Si algún iOS deja de entenderlo, se va pulsando.
        self.de_cero(AJUSTES, Some("prefs:root=General&path=STORAGE_MGMT")).await?;
        if self.llega(almacen::TITULO, almacen::TITULO).await.map_err(|e| e.to_string())? {
            return Ok(());
        }
        self.de_cero(AJUSTES, None).await?;
        self.entrar(&en_ajustes("General", "Ajustes"), "General", false).await.map_err(|e| e.to_string())?;
        self.entrar(&en_ajustes(almacen::TITULO, "General"), almacen::TITULO, false).await.map_err(|e| e.to_string())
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
        self.entrar(&Paso { app: AJUSTES.into(), debe_haber: vec![], boton: almacen::TITULO.into(), como: Como::Exacto, donde: None }, almacen::TITULO, false).await
    }

    async fn buscar_ficha(&mut self, nombre: &str, parar: &AtomicBool) -> Result<bool, String> {
        let fila = Paso { como: Como::Fila, ..en_ajustes(nombre, almacen::TITULO) };
        let mut visto = Almacen::default();
        let mut tapada = 0;
        for _ in 0..200 {
            if parar.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let p = self.ver().await.map_err(|e| e.to_string())?;
            match p.decidir(&fila) {
                Err(Parada::NoEsta(_)) => {}
                Err(e @ (Parada::Repetido(_) | Parada::Apagado(_))) => return Err(e.to_string()),
                // Asoma por un borde: se acerca un poco.
                Err(Parada::Fuera(_)) => {
                    self.mover(0.15).await.map_err(|e| e.to_string())?;
                    continue;
                }
                Err(_) => {
                    pausa(150).await;
                    continue;
                }
                Ok(_) => {
                    match self.tocar(&fila).await {
                        Ok(()) if self.llega(nombre, "").await.map_err(|e| e.to_string())? => return Ok(true),
                        Err(e @ Parada::Conexion(_)) => return Err(e.to_string()),
                        Err(Parada::Tapado(_)) => {
                            tapada += 1;
                            // La primera vez suele ser que aún se mueve.
                            if tapada > 1 {
                                self.mover(0.15).await.map_err(|e| e.to_string())?;
                            }
                        }
                        _ => pausa(100).await,
                    }
                    continue;
                }
            }
            match visto.sumar(&p) {
                Trozo::Fin => return Ok(false),
                Trozo::Cargando => pausa(300).await,
                Trozo::Salto => self.mover(-0.3).await.map_err(|e| e.to_string())?,
                Trozo::HayMas => if self.tocar(&en_ajustes(almacen::MOSTRAR, almacen::TITULO)).await.is_err() {
                    self.mover(0.2).await.map_err(|e| e.to_string())?;
                },
                Trozo::Sigue => self.mover(0.43).await.map_err(|e| e.to_string())?,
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
            pausa(80).await;
            let p = self.ver().await.map_err(|e| e.to_string())?;
            if p.app != AJUSTES || p.encima || !p.elementos.iter().any(|e| !e.boton && limpio(&e.texto) == almacen::TITULO) {
                raras += 1;
                if raras > 14 {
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
                Trozo::Cargando if quietas > 110 => return Err("El iPhone tarda demasiado en calcular su espacio. Inténtalo otra vez.".into()),
                Trozo::Cargando => {}
                _ if quietas > 20 => return Ok(Some(a)),
                Trozo::Salto => self.mover(-0.3).await.map_err(|e| e.to_string())?,
                // Si el botón asoma tapado, se baja un poco más.
                Trozo::HayMas => if self.tocar(&en_ajustes(almacen::MOSTRAR, almacen::TITULO)).await.is_err() {
                    self.mover(0.2).await.map_err(|e| e.to_string())?;
                },
                Trozo::Sigue => self.mover(0.43).await.map_err(|e| e.to_string())?,
            }
        }
        Ok(Some(a))
    }

    /// Mueve la lista. `cuanto` es la parte de la pantalla: positivo baja, negativo sube.
    pub async fn mover(&mut self, cuanto: f64) -> Result<(), Parada> {
        let m = self.medida;
        let (x, y) = (m.width / 2.0, m.height / 2.0);
        let d = m.height * cuanto.clamp(-0.6, 0.6) / 2.0;
        self.tunel.hid(m, LOW_BANDWIDTH_BITRATE).await.map_err(fallo)?.drag((x, y + d), (x, y - d), 0.55).await.map_err(fallo)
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
