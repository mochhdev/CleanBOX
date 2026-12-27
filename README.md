<p align="center"><img src="docs/icono.png" width="120" alt=""></p>
<h1 align="center">CleanBOX</h1>
<p align="center">Mira qué ocupa espacio en tu Mac o en tu PC con Windows, entiende qué pasa si lo quitas y decide tú.</p>
<p align="center"><a href="../../releases/latest"><b>Descargar para Mac</b></a> · <a href="../../releases/tag/v1.3.0"><b>Descargar para Windows</b></a></p>

![Resumen de CleanBOX con el espacio libre y dónde se puede ganar más](docs/captura.jpg)

## Qué hace

- **Resumen**: el espacio libre real y dónde puedes ganar más.
- **Limpiar**: cachés, dependencias de proyectos de programación y Papelera. Cada caché explica qué notarás si la borras.
- **Archivos**: los más grandes, los duplicados y un mapa del disco que enseña qué ha crecido.
- **Apps**: cuánto ocupan, cuáles no usas, cómo quitarlas con sus restos y qué dejaron las que ya borraste.
- **Virus**: compara tus apps, tus descargas y lo que se abre solo con las reglas de virus que Apple incluye en macOS.
- **Memoria**: qué programas la usan y qué pasa si los cierras.
- **Time Machine**: las copias que macOS guarda en el propio disco, lo que ocupan y cuáles puedes borrar.
- **iPhone** (en desarrollo, solo en Mac): conéctalo por cable para ver qué ocupa cada app, vaciar la caché de Telegram, TikTok y Spotify, quitar apps y encontrar las fotos y vídeos que más pesan.
- **Historial**: todo lo que has limpiado. Lo que CleanBOX mandó a la Papelera se puede devolver a su sitio mientras siga allí.

**Nada se borra sin que lo confirmes.** No hay cuentas ni anuncios, y no envía datos tuyos: todo se queda en tu equipo. Solo se conecta a GitHub para ver si hay una versión nueva, y se puede desactivar en Ajustes. Si usas el apartado iPhone, también habla con Apple: mira [qué se conecta](#iphone-en-desarrollo).

### Qué cambia en Windows

| | Mac | Windows |
|---|---|---|
| **Resumen, Limpiar, Archivos y Memoria** | Sí | Sí |
| **Apps** | Las quita con sus restos | Abre el desinstalador de cada programa y después puede buscar lo que dejó |
| **Restos de apps borradas** | Todos los que no encajan con ninguna app | Solo los de programas que CleanBOX ha visto instalados |
| **Virus** | Busca con las reglas de Apple | Le pide un análisis rápido a Microsoft Defender y te dice el resultado |
| **Time Machine** | Sí | No existe en Windows |
| **iPhone** | En desarrollo | Todavía no |
| **Recuperar lo borrado** | Desde el Historial o la Papelera | Desde el Historial o la Papelera de reciclaje |

![CleanBOX en Windows](docs/captura-windows.jpg)

## iPhone (en desarrollo)

Hace falta un cable, un iPhone con **iOS 27** en español y el **Modo desarrollador** activado (Ajustes → Privacidad y seguridad). Reduce un poco la protección del iPhone: puedes apagarlo al terminar. CleanBOX te guía paso a paso.

- Maneja la pantalla del iPhone por ti y se para si ve algo que no espera. **No lo toques mientras trabaja.**
- **En el iPhone no hay Papelera.** «Eliminar para siempre» borra la app y todo lo que guarda. Siempre se pide confirmación.
- Las fotos y vídeos solo se ven y se copian: se borran desde la app Fotos.
- Necesita una pieza de Apple que viene con Xcode. Si no lo tienes, CleanBOX te ofrece descargarla (unos 40 MB) de una [copia pública](https://github.com/doronz88/DeveloperDiskImage). Esa descarga todavía no se ha probado.
- **Qué se conecta:** al preparar el iPhone, se pide a Apple una firma para ese aparato, y para eso Apple recibe su identificador. Tus fotos, apps y datos no salen de tus equipos.

## Instalar en Mac

Hace falta un **Mac con chip Apple** (M1 o posterior). Está probada en macOS 27; en versiones anteriores no se ha comprobado.

1. Descarga el archivo `.dmg` de la [última versión](../../releases/latest) y ábrelo.
2. Arrastra **CleanBOX** a **Applications**.
3. Ábrela desde Aplicaciones. macOS avisará de que no puede verificarla, porque no está registrada en Apple. Cierra el aviso.
4. Ve a **Ajustes del Sistema → Privacidad y seguridad**, baja hasta el final y pulsa **Abrir igualmente**. Solo hace falta la primera vez. [Así lo explica Apple](https://support.apple.com/es-es/102445).

## Instalar en Windows

Hace falta un PC de 64 bits con Windows 10 u 11.

1. Descarga el archivo `.exe` de la [1.3.0](../../releases/tag/v1.3.0), la última para Windows, y ábrelo.
2. Si sale «Windows protegió su PC», pulsa **Más información** y **Ejecutar de todas formas**. Sale porque la app no lleva una firma de pago.
3. Sigue los pasos. Se instala solo para tu usuario y no pide permisos de administrador.

Empieza por algo pequeño y con la Papelera de reciclaje. Hay una [guía para probarla paso a paso](https://github.com/mochhdev/CleanBOX/blob/main/docs/PROBAR-WINDOWS.md).

Descarga CleanBOX solo desde esta página, en Mac y en Windows.

## Permisos

**En Windows** no hay que dar ninguno a CleanBOX. Al desinstalar un programa, Windows puede pedirte permiso de administrador para su desinstalador.

**En Mac**, macOS te preguntará antes de dejarle mirar en Escritorio, Documentos, Descargas o Música. Puedes decir que no: esa carpeta no se mira y la app te lo dice.

El **Acceso total al disco** es opcional. Sirve para saber cuánto ocupa la Papelera, eliminar solo una parte y completar el mapa del disco. Se activa desde **Ajustes** dentro de CleanBOX, y después hay que cerrar la app y volver a abrirla.

## Cómo usarla

1. En **Resumen**, pulsa **Analizar**. Solo mira, no borra nada.
2. Entra en **Limpiar → Cachés** y empieza por las de «Se crean de nuevo solas». Cierra antes las apps que indique.
3. Deja elegida la **Papelera** y pulsa **Revisar limpieza**. Verás la lista exacta antes de confirmar.
4. Usa el equipo con normalidad un par de días. Si todo va bien, vacía la Papelera: **hasta entonces no ganas espacio**.

### Recomendaciones

- **Ten una copia de seguridad en otro disco** antes de borrar archivos o apps.
- **Protege lo importante.** En **Ajustes** puedes proteger carpetas y apps, y CleanBOX no las tocará. No hay nada protegido de fábrica.
- **«Eliminar del todo» no se puede deshacer.** Déjalo para lo que tengas claro.
- **No limpies las cachés cada día.** Las apps las vuelven a crear y van algo más lentas mientras tanto. Hazlo cuando te falte espacio.
- **Si no sabes qué es algo, déjalo.** Lo que tiene más riesgo sale sin marcar y con aviso.
- **No hace falta cerrar programas si la memoria va bien.** Mira mejor qué se abre solo al encender el equipo.
- **Si limpias y el espacio no sube**, mira la Papelera y, en Mac, las copias de Time Machine.

![Pantalla de Memoria](docs/memoria.jpg)

## Lo que no hace

- **No sustituye a un antivirus.** En Mac solo reconoce lo que está en las reglas de Apple, y un virus nuevo puede no estar. No vigila en segundo plano ni mira dentro de archivos comprimidos. En Windows el análisis lo hace Microsoft Defender.
- No funciona cuando está cerrada.
- No pide tu contraseña. Si algo la necesita, en Mac te lleva a Finder y en Windows lo pide el propio sistema.

## Actualizar

Al abrirse, CleanBOX mira si hay una versión nueva y te ofrece **Actualizar**. También puedes buscarla en **Ajustes → Buscar versión nueva**. Antes de instalarla comprueba que lleva la firma de CleanBOX.

Las versiones anteriores a la 1.2.0 todavía no lo hacen. Para actualizarlas, una sola vez:

**Mac:** descarga el `.dmg` nuevo, cierra CleanBOX y arrástrala otra vez a **Applications**, aceptando reemplazarla. Se conservan los ajustes, el historial y los permisos.

**Windows:** cierra CleanBOX, descarga el `.exe` nuevo y ábrelo.

## Desinstalar

En **Ajustes → Borrar CleanBOX**. Quita la app, tus ajustes y el historial. En Windows se abre al final su desinstalador. Lo que mandaste a la Papelera se queda en la Papelera.

## Código

Está hecha con Rust y [Tauri](https://tauri.app). Para crear la de Mac, con Rust y Node instalados:

```bash
./construir.sh anonima
```

Cómo está organizada y cómo se prueba: [docs/DESARROLLO.md](docs/DESARROLLO.md).

## Licencia

[GPL-3.0](LICENSE). Se ofrece sin garantía: revisa siempre lo que marcas antes de borrar. La letra es Instrument Sans, con licencia [OFL](app/ui/letra/OFL.txt).

El apartado iPhone usa [iphone-control](https://github.com/Derrors/iphone-control) e [idevice](https://github.com/jkcoxson/idevice), con licencia MIT: [autores y licencias](docs/LICENCIAS-IPHONE.md).
