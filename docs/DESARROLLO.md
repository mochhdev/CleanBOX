# CleanBOX por dentro

Notas para quien quiera leer o cambiar el código. App para ver qué ocupa espacio y decidir qué limpiar. La parte de Mac está completa (cachés, archivos grandes, apps, segundo plano, Time Machine, protecciones, historial, ajustes y borrar CleanBOX). Versión 1.0.0.

- `crates/nucleo/`: mide, protege, borra y guarda el historial (Rust). Lo único que borra es `limpiar.rs`; las protecciones del usuario están en `proteger.rs`; quitar CleanBOX, en `desinstalar.rs`.
- `crates/iphone/`: iPhone por cable. `pantalla.rs` decide si se puede tocar, `almacen.rs` entiende la lista de Almacenamiento y `telefono.rs` se conecta, lee y toca.
- `catalogo/mac.toml`: una ficha por caché.
- `app/src-tauri/`: une las pantallas con el núcleo (Tauri).
- `app/ui/`: pantallas en HTML, CSS y TypeScript.

## Uso

- `./construir.sh anonima` crea `salida/CleanBOX.app` y su instalador. Necesita Rust y Node. Sin `anonima` usa el certificado de las versiones publicadas.
- `cargo test -p nucleo` pasa las pruebas, siempre en carpetas temporales.
- `cargo test -p nucleo --test limpiar -- --ignored` prueba la Papelera real con un archivo falso y lo retira.
- `cargo run -p nucleo --example objetivos` enseña las rutas exactas que se podrían limpiar en este equipo. Solo lee.
- `./pruebas/recorrido.sh` recorre la app real con un usuario falso, limpia y comprueba los archivos.
- `./pruebas/medir-app.sh` mide tiempos y memoria. Hay que esperar a que `construir.sh` termine.

## Antes de añadir un comodín al catálogo

**No hay nada protegido de fábrica:** cada persona protege lo suyo en Ajustes. Lo que tiene riesgo sale sin marcar y, si se elimina del todo, pide marcar una casilla.

Proteger una carpeta o app cubre su ruta y todo lo que lleve su nombre o su identificador como palabra completa. `Documentos/Codex` cubre también `.cache/codex-runtimes`.

`*ShipIt` incluye carpetas de cualquier app que se actualice así. Pasa siempre el ejemplo `objetivos` y revisa la lista.

## Dónde guarda sus datos

`~/Library/Application Support/app.cleanbox.escritorio/`: `preferencias.json` e `historial.json`. Si uno está dañado, la app avisa y no limpia.

## Medidas (MacBook M3, 26 de diciembre de 2026)

| Qué | Objetivo | Fase 0 | Fase 1 |
|---|---|---|---|
| Tamaño de la app | 20 MB | 4,4 MB | 4,6 MB (0.2.0) |
| Cachés analizadas y pintadas | 3 s | 0,90 s | 1,2 s (0.2.0, con otras tareas en marcha) |
| Primeros resultados, desde que se abre | menos de 1 s | 0,59 s | 0,54 s (0.1.0) |
| Memoria, ya estable (una medición) | 200 MB | 112 MB | 118 MB (0.1.0) |
| Memoria, 1 s después de pintar | sin objetivo | 277 MB | 234 MB (0.2.0) |
| Todo `~/Library` | no más lento que `du` | 5,1-5,4 s; `du`, 12,6-17,0 s | sin repetir |
| Diferencia con `du` | menos del 1 % | 0 % | sin repetir |
| Procesos al cerrar | ninguno | ninguno | ninguno |

Los tiempos son la vuelta del medio de cinco. La primera apertura tras compilar tarda unos 2 s.

La letra es Instrument Sans (licencia OFL, en `app/ui/letra/OFL.txt`).

## Fase 2 (versión 0.3.0)

- **Núcleo:** `archivos.rs` busca, `apps.rs` lista apps y restos, `procesos.rs` mide y cierra, `copias.rs` usa `tmutil`. Las órdenes de la app están en `app/src-tauri/src/secciones.rs`. Los avisos de cada app están en `catalogo/apps_mac.toml`.
- **Restos de una app:** solo por su identificador exacto. Los que pueden tener datos salen sin marcar.
- **Apps de otro dueño** (App Store y Office): se quitan desde Finder, que pide la contraseña. Se mira el dueño y no `access()`, porque macOS también dice que no por su "Gestión de apps".
- **Widgets:** no cuentan como app abierta. macOS los abre por su cuenta.
- **Cerrar:** siempre se pide, nunca se fuerza.
- **Copias:** después de borrar se vuelve a leer la lista, sin fiarse de lo que diga `tmutil`.

Solo lectura en este Mac (27 de diciembre): 38 apps y 46,6 GB medidos en 5-7 s; archivos de más de 50 MB en 3-4 s. La app ocupa 4,9 MB, pinta las cachés en 1,3 s (mediana de cinco) y usa 231 MB un segundo después. La memoria ya estable no se ha repetido.

`cargo run -p nucleo --example secciones` enseña lo que verían las secciones, sin tocar nada.

## Versión 0.4.0

- `catalogo/apps_mac.toml` explica para qué sirve cada app en `[para]`. Si no se sabe con seguridad, no se pone: la app lo dice y ofrece buscarla en el navegador.
- Time Machine aconseja según el espacio libre, señala las copias de más de 48 horas y crea puntos de restauración con `tmutil localsnapshot`.
- Los símbolos del menú están en `MENU` (`app.ts`); las animaciones solo mueven y giran, y se apagan con "Reducir movimiento".
- Probado en la app real con cosas creadas para eso: cerrar un programa, mover una app y su caché a la Papelera, y borrar una copia. Ninguna pidió contraseña.

## iPhone (en desarrollo, rama `iphone`)

- **Base:** `iphone-control` e `idevice`, con licencia MIT y fijados a un código revisado. Antes de subir de versión hay que volver a revisarlos. Necesita iOS 27, Modo desarrollador y la pieza de desarrollo de Apple: la de Xcode o, si no está, la que se descarga al pulsar el botón, en los datos de CleanBOX. Windows, aparcado por decisión del usuario (27-12-2026).
- **Tocar:** siempre con `Telefono::tocar`. Lee la pantalla, exige la app y los textos esperados y el nombre exacto del botón, y pregunta al iPhone qué hay en ese punto. Ante cualquier duda, para.
- **Borrar:** `limpieza.rs`. Toca el botón una sola vez, espera la pregunta exacta del iPhone y solo entonces acepta. Si pregunta otra cosa, cancela. Quitar una app se comprueba en la lista de apps por cable, no en la pantalla.
- **Cachés:** una ficha por app en `catalogo/iphone.toml`. Para probar una nueva sin borrar: `cargo run -p iphone --example medir ensayo ID`, que llega a la pregunta y pulsa Cancelar.
- **Ficha nueva:** `cargo run -p iphone --example explora APP [enlace:URL] [BOTÓN | + | entra:BOTÓN]` recorre una app y enseña lo que hay; se niega a tocar botones de borrar. `marcos TEXTO` da el texto entero y la posición. Un enlace directo ahorra casi todo el tiempo. Hay que esperar a que termine: Telegram tarda más de 12 s, y si se corta pierde el enlace.
- **Miradas y sin ficha:** Instagram, WhatsApp y Drive no tienen botón para vaciar la caché. Amazon corta la lectura de pantalla y AliExpress da los botones cambiados de sitio, así que no se tocan. Chrome mezcla la caché con pestañas y sesiones y solo libera unos 200 MB: fuera.
- **Archivos:** `archivos.rs` lee el carrete por cable (AFC): tamaño, fecha y miniatura, en unos 3 s. Solo lee y copia; borrar por ahí dejaría Fotos con huecos. En WhatsApp se abre su lista de archivos grandes y elige el usuario.
- **Historial:** lo del iPhone va como `apps` con `iphone: true`. Con un tipo nuevo, la 1.3.0 daría el historial por dañado.
- **Tamaños:** se leen en Ajustes. Los que da el cable no coinciden: WhatsApp salía con 1,15 GB y ocupaba 9,39. Leer 128 apps tardó 40 s.
- **Pruebas:** con `CLEANBOX_CASA` el iPhone sale de `pruebas/iphone.json` y nunca se usa uno real. `cargo run -p iphone --example almacen` lee el conectado sin borrar nada.

## Logo

C de metal con un cubo de cristal, siempre en oscuro. `diseno/logo/generar.py` tiene los dibujos y `diseno/logo/icono.py` crea los iconos (usa Chrome). El menú lleva la versión simple, dentro de `index.html`.

## Versión 0.4.1

- El claro es "Aluminio" (en el código sigue siendo `gris`): tono medio con luces difuminadas y un 40 % menos de luz que el anterior. Se prueba con `diseno/color/generar.py`.
- Todo usa el mismo cristal: `--vidrio` (relleno), `--filo` (brillo del borde), `--brillo` (al pasar el ratón) y `--hueco` (huecos). El desenfoque real solo está en la barra inferior y en los avisos, por rendimiento.
- Copias en uso: si macOS tiene montada una copia, no deja borrarla. `copias::en_uso` lo mira con `mount`; la app la desactiva y pide reiniciar.

## Versión 0.4.2: permisos

- **Por qué se repiten:** con firma anónima, cada versión es otra app para macOS y sus permisos no valen. Desde la 0.8.1 ya no pasa.
- **Una sola app (27 de diciembre):** `./construir.sh` crea `salida/CleanBOX.app` y `salida/CleanBOX.zip`, siempre con firma anónima. Es la misma para todos y se puede compartir. Los permisos se repiten en cada versión, y la app avisa.
- **Aviso de la biblioteca multimedia:** saltaba al entrar en `Library/Caches/com.apple.Music`. Ahora esa caché solo se mira si el permiso ya está dado.
- `permisos.rs` consulta el estado con `TCCAccessPreflight`, que no es una función pública de Apple. Si desaparece, la app muestra "No se sabe" y sigue funcionando.
- "Olvidar al cerrar" usa `tccutil reset` al cerrar y también al abrir, por si se cerró a la fuerza. No quita el acceso total al disco, porque macOS obliga a reabrir la app para activarlo.

### Memoria (antes "Segundo plano")

- El total sale de las mismas cuentas que Monitor de Actividad (`memoria_equipo`) y se muestra en GB de 1024, como él. "macOS" es lo usado menos tus programas, así que es aproximado.
- Los ayudantes que macOS abre para una app se suman a esa app (`responsable`, función no pública; si falta, no se agrupan).
- Los procesos de macOS se enseñan en total y no se pueden cerrar desde la app.

## Versión 0.5.0: Proyectos, Duplicados y Mapa del disco

- **Proyectos** (`proyectos.rs`): solo salen carpetas con el archivo que permite recrearlas al lado (`package.json`, `.csproj`, `pom.xml`...). Avisa de bases de datos dentro, de carpetas guardadas en Git, de `node_modules` sin versiones exactas y de programas trabajando ahí. `permitida` lo comprueba otra vez al borrar.
- **Duplicados** (`duplicados.rs`): compara tamaño, principio y final, y después el archivo entero. Desde 1 MB. No entra en apps, bibliotecas ni dependencias. Detecta las copias que comparten disco (las de Finder), que no liberan nada. Antes de quitar una, la compara otra vez con otra que se queda.
- **Mapa** (`mapa.rs`): solo mira. Sin acceso total no entra en carpetas que harían saltar avisos (`DELICADAS`), y nunca en discos en la nube.
- **Apps** se ordena por tamaño, último uso o nombre, y se filtra por tiempo sin abrir. Las que macOS no tiene apuntadas salen en "Sin fecha", nunca como sin usar.
- **Papelera** (`papelera.rs`): la vacía Finder, con permiso de Automatización. Con acceso total al disco enseña cuánto ocupa; sin él, dice que no lo sabe. Siempre pide la casilla.
- **Al actualizar**, la app compara los permisos con los de la última vez (`version` y `dados` en `preferencias.json`), dice cuáles faltan y deja volver a pedirlos. macOS no permite que una app se los ponga sola.
- Arreglado: con "Olvidar al cerrar" los permisos se olvidaban después de cada limpieza.
- **Memoria** dice qué pasa al cerrar cada programa. Los textos están en `catalogo/apps_mac.toml`, en `[[cerrar]]`. Lo desconocido se dice.

## Pendiente

- Nada apuntado.

## Publicar una versión

1. Sube la versión en `app/src-tauri/Cargo.toml` y `tauri.conf.json`. `./construir.sh` crea el `.dmg`; el `.exe` lo crea GitHub al subir la rama `windows`.
2. Firma los dos con `node firmar.mjs ARCHIVO` y pon la versión, la etiqueta y la firma en `versiones.json`.
3. Prueba la actualización con `pruebas/actualizar_mac.sh PROGRAMA_DE_PRUEBA ARCHIVO.dmg`.
4. Crea la versión en GitHub con esos mismos archivos y, **lo último**, sube `versiones.json` a `main`: ahí es donde miran las apps.

`version.rs` solo instala lo que lleva esa firma. La clave está fuera del proyecto: si se pierde, nadie podrá actualizarse desde la app.

## Versión 1.0.0: el Mac, completo

- **Resumen:** "Buscar" en Proyectos y Archivos grandes busca y enseña el tamaño sin salir de la página; después, "Ver" lleva a su apartado. Si macOS no deja mirar en una carpeta, lo dice.
- **Memoria:** el consejo sobre los ítems de inicio está arriba.
- Pendiente: Windows, guía del iPhone, Android y Linux, y avisar de versiones nuevas.

## Versión 0.8.1: los permisos se conservan al actualizar

- Todas las versiones se firman con el mismo certificado propio, que solo lleva el nombre "CleanBOX". macOS reconoce la nueva como la misma app y conserva los permisos de cada usuario. Sustituye a lo que dice la 0.4.2 sobre repetir los permisos.
- Al pasar de una versión anterior a la 0.8.1 hay que darlos una última vez.
- El certificado no está en este repositorio. Caduca en 2051.
- `construir.sh` se detiene si falta o si la firma no coincide.
- No evita el aviso de macOS la primera vez que se abre la app en otro Mac: eso exige la cuenta de pago de Apple.
- Ajustes, protecciones e historial están en `~/Library/Application Support/app.cleanbox.escritorio` y no dependen de la versión.

## Versión 0.8.0: Virus

- `virus.rs` usa YARA-X con las reglas que Apple deja en el Mac (`XProtect.yara` y `XPScripts.yr`). No se copian ni se descargan: se leen de su sitio y las actualiza macOS. Con menos de 200 reglas válidas, no busca.
- Mira apps, Descargas, lo que se abre solo y lo que está abierto. En una app, solo lo que puede ejecutarse, por su contenido y sus permisos, no por su nombre. No entra en archivos comprimidos ni imágenes de disco. Lo que no se puede leer se cuenta y se dice.
- Más de 200 MB no se mira: ninguna regla de Apple para programas llega a ese tamaño.
- Lo limpio se recuerda solo mientras la app está abierta, con la fecha de cambio que pone el sistema. No se guarda en el disco, para que un virus no pueda apuntarse como limpio.
- "Se abren solos y son raros": sin firma de desarrollador, en carpetas de todos o que descargan órdenes. Nunca sale marcado, y solo se quita la ficha de arranque.
- Al quitar: ficha de arranque, cierre (a la fuerza si hace falta), Papelera y nueva búsqueda. Lo que pide contraseña se deja para Finder.
- **Pruebas:** `tests/virus.rs` monta en memoria muestras inofensivas con los textos que buscan las reglas de Apple (reconoce 374 de 484, ninguna falsa) y `recorrido.sh` prueba el borrado con una regla inventada. No se usan virus ni EICAR.
- `cargo run --release -p nucleo --example virus -- ~/Downloads` mira el equipo sin tocar nada.
- **Permisos al actualizar:** macOS conservaba el acceso total de la versión anterior; salía activado y no valía. La primera vez que se abre cada versión se quita esa entrada (`renovar_total`).

## Versión 0.7.0

- **Resumen** avisa si una copia vieja de Time Machine retiene 1 GB o más: reiniciar si macOS la tiene abierta, o borrarla si no.
- **Apps → Restos de otras** (`huerfanos.rs`): carpetas de apps que ya no están. Necesita la lista de Spotlight; sin ella no busca. Ante la duda no sale: mismo fabricante, nombre parecido o pieza común se descartan.
- **Historial → Devolver** (`devolver.rs`): saca de la Papelera lo que mandó CleanBOX y lo deja en su sitio. No pisa nada y comprueba que es el mismo elemento. Solo funciona con limpiezas hechas desde esta versión.
- **Mapa del disco → Lo que ha crecido**: compara con el último día que se miró. Se guardan cinco días en `fotos.json`.
- Cada limpieza tiene un momento distinto, aunque haya dos en el mismo segundo.

## Versión 0.6.0: menos menú, copias con tamaño y Papelera por partes

- **Menú:** seis apartados. Limpiar reúne Cachés, Proyectos y Papelera; Archivos reúne Grandes, Duplicados y Mapa del disco. Las pestañas salen de `PESTANAS` en `app.ts`. iPhone no aparece hasta que funcione.
- **Resumen:** al analizar mide también la Papelera y las copias, y lleva a cada apartado.
- **Tamaño de las copias** (`copias::ocupan`): la misma consulta de solo lectura que hace Utilidad de Discos (`fsctl` 0xC0184A13, no documentada). Si macOS deja de responder, sale "–". Las copias seguidas comparten archivos, así que se preguntan juntas (`liberan`). Comprobado con una copia propia: decía 0,42 GB y se liberaron 422 MB.
- **Importancia:** la base es la que macOS apunta como `ReferenceLocalSnapshotDate`. Las demás no dependen unas de otras.
- **Ojo:** crear una copia puede hacer que macOS quite las de más de un día. No crear copias en las pruebas.
- **Papelera:** se puede eliminar solo lo marcado. Necesita acceso total al disco.
