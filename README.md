<p align="center"><img src="docs/icono.png" width="120" alt=""></p>
<h1 align="center">CleanBOX</h1>
<p align="center">Mira qué ocupa espacio en tu Mac, entiende qué pasa si lo quitas y decide tú.</p>
<p align="center"><a href="../../releases/latest"><b>Descargar la última versión</b></a></p>

![Resumen de CleanBOX con el espacio libre y dónde se puede ganar más](docs/captura.jpg)

## Qué hace

- **Resumen**: el espacio libre real y dónde puedes ganar más.
- **Limpiar**: cachés, dependencias de proyectos de programación y Papelera. Cada caché explica qué notarás si la borras.
- **Archivos**: los más grandes, los duplicados y un mapa del disco que enseña qué ha crecido.
- **Apps**: cuánto ocupan, cuáles no usas, cómo quitarlas con sus restos y qué dejaron las que ya borraste.
- **Virus**: compara tus apps, tus descargas y lo que se abre solo con las reglas de virus que Apple incluye en macOS.
- **Memoria**: qué programas la usan y qué pasa si los cierras.
- **Time Machine**: las copias que macOS guarda en el propio disco, lo que ocupan y cuáles puedes borrar.
- **Historial**: todo lo que has limpiado. Lo que CleanBOX mandó a la Papelera se puede devolver a su sitio mientras siga allí.

**Nada se borra sin que lo confirmes.** No hay cuentas ni anuncios, y no envía datos: todo se queda en tu Mac.

## Instalar

Hace falta un **Mac con chip Apple** (M1 o posterior). Está probada en macOS 27; en versiones anteriores no se ha comprobado.

1. Descarga el archivo `.dmg` de la [última versión](../../releases/latest) y ábrelo.
2. Arrastra **CleanBOX** a **Applications**.
3. Ábrela desde Aplicaciones. macOS avisará de que no puede verificarla, porque no está registrada en Apple. Cierra el aviso.
4. Ve a **Ajustes del Sistema → Privacidad y seguridad**, baja hasta el final y pulsa **Abrir igualmente**. Solo hace falta la primera vez. [Así lo explica Apple](https://support.apple.com/es-es/102445).

Descárgala solo desde esta página.

## Permisos

macOS te preguntará antes de dejarle mirar en Escritorio, Documentos, Descargas o Música. Puedes decir que no: esa carpeta no se mira y la app te lo dice.

El **Acceso total al disco** es opcional. Sirve para saber cuánto ocupa la Papelera, eliminar solo una parte y completar el mapa del disco. Se activa desde **Ajustes** dentro de CleanBOX, y después hay que cerrar la app y volver a abrirla.

## Cómo usarla

1. En **Resumen**, pulsa **Analizar**. Solo mira, no borra nada.
2. Entra en **Limpiar → Cachés** y empieza por las de «Se crean de nuevo solas». Cierra antes las apps que indique.
3. Deja elegida la **Papelera** y pulsa **Revisar limpieza**. Verás la lista exacta antes de confirmar.
4. Usa el Mac con normalidad un par de días. Si todo va bien, vacía la Papelera: **hasta entonces no ganas espacio**.

### Recomendaciones

- **Ten una copia de seguridad en otro disco** antes de borrar archivos o apps.
- **Protege lo importante.** En **Ajustes** puedes proteger carpetas y apps, y CleanBOX no las tocará. No hay nada protegido de fábrica.
- **«Eliminar del todo» no se puede deshacer.** Déjalo para lo que tengas claro.
- **No limpies las cachés cada día.** Las apps las vuelven a crear y van algo más lentas mientras tanto. Hazlo cuando te falte espacio.
- **Si no sabes qué es algo, déjalo.** Lo que tiene más riesgo sale sin marcar y con aviso.
- **No hace falta cerrar programas si la memoria va bien.** Mira mejor qué se abre solo al encender el Mac.
- **Si limpias y el espacio no sube**, mira la Papelera y las copias de Time Machine.

![Pantalla de Memoria](docs/memoria.jpg)

## Lo que no hace

- **No sustituye a un antivirus.** Solo reconoce lo que está en las reglas de Apple, y un virus nuevo puede no estar. No vigila en segundo plano ni mira dentro de archivos comprimidos.
- No funciona cuando está cerrada.
- No pide tu contraseña. Si algo la necesita, te lleva a Finder.
- Todavía no avisa de versiones nuevas.

## Actualizar

Descarga el `.dmg` nuevo, cierra CleanBOX y arrástrala otra vez a **Applications**, aceptando reemplazarla. Se conservan los ajustes, el historial y los permisos.

## Desinstalar

En **Ajustes → Borrar CleanBOX**. Quita la app, tus ajustes y el historial. Lo que mandaste a la Papelera se queda en la Papelera.

## Código

Está hecha con Rust y [Tauri](https://tauri.app). Para crearla tú, con Rust y Node instalados:

```bash
./construir.sh anonima
```

Cómo está organizada y cómo se prueba: [docs/DESARROLLO.md](docs/DESARROLLO.md).

## Licencia

[GPL-3.0](LICENSE). Se ofrece sin garantía: revisa siempre lo que marcas antes de borrar. La letra es Instrument Sans, con licencia [OFL](app/ui/letra/OFL.txt).
