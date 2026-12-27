/** Apartado iPhone. Nada sale marcado, y lo marcado en Limpiar y en Apps se confirma junto. */
type Fase = "sin_cable" | "confiar" | "bloqueado" | "antiguo" | "desarrollador" | "pieza" | "listo";
interface Estado { paso: Fase; ios: string | null }
interface AppMovil { nombre: string; bytes: number; uso: string | null }
interface Almacen { total: number; libre: number; apps_bytes: number; fotos: number; ios: number; sistema: number; apps: AppMovil[]; entera: boolean }
/** `bytes` sin `motivo` y a null: todavía no se ha medido. */
interface Cache { id: string; nombre: string; explica: string; bytes: number | null; motivo: string | null }
interface Archivo { ruta: string; nombre: string; bytes: number; fecha: number; video: boolean; mini?: string | null }
interface Carrete { videos: number; videos_bytes: number; fotos: number; fotos_bytes: number; mayores: Archivo[] }
type Accion = "quitar" | "eliminar";
/** Lo que presta app.ts, para no repetirlo aquí. */
interface Util {
  invoke<T>(orden: string, datos?: object): Promise<T>;
  Channel: new <T>() => { onmessage: (m: T) => void };
  $<E extends HTMLElement>(id: string): E;
  nodo(etiqueta: string, clase?: string, texto?: string): HTMLElement;
  dato(titulo: string, texto: string, ...resto: HTMLElement[]): HTMLElement;
  caja(filas: HTMLElement[], vacio: string): HTMLElement;
  boton(texto: string, clase: string, nombre: string, accion: () => void): HTMLButtonElement;
  tam(b: number): string;
  dia(t: number): string;
  ver(id: string): void;
  intentar(f: () => Promise<void>): Promise<void>;
  abrir(titulo: string, texto: string, filas: HTMLElement[], nota: string, si: string | null, no: string, casilla?: string): void;
  aceptado(): boolean;
  ejecutar(orden: string, datos: object, cuantas: number, despues: () => void, parar?: () => void): Promise<void>;
  esperar(titulo: string, texto: string, parar: () => void): { di(t: string): void; fin(): void };
}

let u: Util;
let estado: Estado = { paso: "sin_cable", ios: null };
let datos: Almacen | null = null;
let analizando = false;
let fallo = "";
let hora = "";
let uso = "todas";
let orden = "bytes";
let reloj = 0;
let caches: Cache[] | null = null;
let midiendo = "";
let falloCache = "";
let carrete: Carrete | null = null;
let tipo = "todo";
let falloFotos = "";
/** Lo que ocupan los archivos grandes de WhatsApp. `undefined`: sin mirar. */
let grandes: number | null | undefined;
let ocupado = false;
let bajando = false;
const apps = new Map<string, Accion>();
const vacias = new Set<string>();

const FOTOS = "Fotos";
/** Dónde se borra a mano en cada app. Solo caminos vistos en un iPhone de verdad. */
const RUTAS: [string, string, string][] = [
  ["WhatsApp", "Tú → Almacenamiento y datos → Libera espacio", "Fotos, vídeos y documentos de los chats. No se recuperan."],
  ["TikTok", "Perfil → Tres rayitas (arriba) → Ajustes y privacidad → Liberar espacio", "Descargas y borradores. Los borradores no se recuperan."],
  ["Spotify", "Tu foto → Configuración y privacidad → Ahorro de datos y reproducción sin conexión", "Música descargada. Puedes volver a bajarla."],
  ["Telegram", "Ajustes → Datos y almacenamiento → Uso de almacenamiento", "Eliges qué chats o tipos de archivo vaciar. Siguen en Telegram."],
  ["Chrome", "Menú → Eliminar datos de navegación → Datos de navegación", "Deja marcado solo «Archivos e imágenes en caché» para no cerrar sesiones ni pestañas."],
];
const MARCA = '<circle cx="12" cy="12" r="8.500"/><path d="M8.300 12.200l2.500 2.500 4.900-5.200"/>';
const HUECO = '<circle cx="12" cy="12" r="8.500"/>';

/** El iPhone escribe "hoy", "ayer" o "23/12/26". Devuelve segundos, o null si no lo dice. */
function cuando(t: string | null): number | null {
  if (!t) return null;
  const dias = ["hoy", "ayer", "anteayer"].indexOf(t.toLowerCase());
  const d = new Date();
  d.setHours(12, 0, 0, 0);
  if (dias >= 0) return d.setDate(d.getDate() - dias) / 1000;
  const m = /^(\d{1,2})\/(\d{1,2})\/(\d{2}|\d{4})$/.exec(t);
  return m ? new Date(Number(m[3]) + (m[3]!.length === 2 ? 2000 : 0), Number(m[2]) - 1, Number(m[1]), 12).getTime() / 1000 : null;
}
const sinAbrir = (a: AppMovil, dias: number): boolean => { const t = cuando(a.uso); return t !== null && Date.now() / 1000 - t > dias * 86400; };
const suma = (xs: AppMovil[]): number => xs.reduce((n, a) => n + a.bytes, 0);
const usoDe = (a: AppMovil): string => (!a.uso ? "Último uso: sin fecha" : /^\d/.test(a.uso) ? `Último uso: ${u.dia(cuando(a.uso) ?? 0)}` : `Último uso: ${a.uso}`);

function dibujo(trazos: string): SVGSVGElement {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 24 24");
  s.setAttribute("aria-hidden", "true");
  s.innerHTML = trazos;
  return s;
}

/** Los pasos para conectarlo, con el que toca ahora destacado. */
function pintarPasos(): void {
  const fases: Fase[] = ["sin_cable", "confiar", "desarrollador", "pieza"];
  const va = estado.paso === "bloqueado" ? 1 : fases.indexOf(estado.paso);
  const pide = (texto: string, nombre: string, orden: string): HTMLElement => u.boton(texto, "excluir", nombre, () => void u.intentar(async () => {
    if (bajando) return;
    bajando = orden === "iphone_pieza";
    pintar();
    try { await u.invoke(orden); } finally { bajando = false; pintar(); }
    await mirar();
  }));
  const paso = (n: number, titulo: string, texto: string, ...b: HTMLElement[]): HTMLElement => {
    const f = u.dato(titulo, texto, ...(n === va ? b : []));
    f.prepend(dibujo(n < va ? MARCA : HUECO));
    f.classList.toggle("hecho", n < va);
    f.classList.toggle("ahora", n === va);
    if (n === va) f.setAttribute("aria-current", "step");
    return f;
  };
  const listo = estado.paso === "listo" || estado.paso === "antiguo";
  u.$("i-pasos").replaceChildren(...(listo ? [] : [u.caja([
    paso(0, "Conecta el iPhone por cable", "Déjalo desbloqueado y con la pantalla encendida."),
    paso(1, estado.paso === "bloqueado" ? "Desbloquea el iPhone" : "Pulsa «Confiar» en el iPhone", "Te pedirá tu código. Lo escribes tú, en el iPhone.", ...(estado.paso === "confiar" ? [pide("Volver a preguntar", "Hacer que el iPhone vuelva a preguntar", "iphone_confiar")] : [])),
    paso(2, "Activa el Modo desarrollador", "En el iPhone: Ajustes → Privacidad y seguridad, abajo del todo. Se reinicia. Permite que CleanBOX maneje la pantalla y reduce un poco la protección: puedes apagarlo al terminar.",
      pide("No me aparece", "Hacer que aparezca el Modo desarrollador en Ajustes", "iphone_modo")),
    paso(3, "Descarga la pieza de Apple", "Son unos 40 MB y solo hace falta una vez, porque este Mac no tiene Xcode. Es de Apple, pero se descarga de una copia pública en GitHub. El iPhone comprueba su firma antes de usarla.",
      pide(bajando ? "Descargando…" : "Descargar", "Descargar la pieza de Apple", "iphone_pieza")),
  ], "")]));
}

function pintar(): void {
  const listo = estado.paso === "listo";
  const texto = analizando ? (datos?.apps.length ? `Leyendo tu iPhone: ${datos.apps.length} apps.` : "Abriendo Almacenamiento en tu iPhone.")
    : fallo ? fallo
    : datos ? `${datos.apps.length} apps${datos.entera ? "" : ", pero la lista no se ha leído entera"}. Leído hoy a las ${hora}.${listo ? "" : " El iPhone ya no está conectado."}`
    : estado.paso === "antiguo" ? `Tu iPhone tiene iOS ${estado.ios}. Para manejarlo desde aquí hace falta iOS 27 o posterior.`
    : listo ? `Conectado, con iOS ${estado.ios}. Al analizar se abrirá Ajustes en el iPhone. Analizar no borra nada.`
    : "Unos pocos pasos y podrás ver qué ocupa espacio en tu iPhone.";
  for (const p of ["i", "j"]) {
    u.$(`${p}-estado`).textContent = texto;
    const b = u.$<HTMLButtonElement>(`${p}-analizar`);
    b.hidden = !listo && !analizando;
    b.disabled = !!midiendo;
    b.textContent = analizando ? "Parar" : datos ? "Actualizar" : "Analizar";
    b.classList.toggle("principal", !datos && !analizando);
  }
  if (datos || analizando) u.$("i-pasos").replaceChildren(); else pintarPasos();
  u.$("i-datos").hidden = !datos?.total;
  if (datos?.total) pintarDatos(datos);
  pintarApps();
  pintarCaches();
  pintarArchivos();
}

function pintarDatos(d: Almacen): void {
  const gb = (n: number): string => `${Math.round(n / 1e9)} GB`;
  u.$("i-libre").textContent = gb(d.libre);
  u.$("i-total").textContent = `de ${gb(d.total)}`;
  u.$("i-uso").style.transform = `scaleX(${1 - d.libre / d.total})`;
  const partes: [string, number][] = [["Apps", d.apps_bytes], [FOTOS, d.fotos], ["iOS", d.ios], ["Datos del sistema", d.sistema], ["Libre", d.libre]];
  u.$("i-reparto").replaceChildren(...partes.map(([, n]) => { const i = u.nodo("i"); i.style.flexGrow = String(n / d.total); return i; }));
  u.$("i-leyenda").replaceChildren(...partes.map(([t, n]) => { const s = u.nodo("span"); s.append(u.nodo("i"), `${t} `, u.nodo("b", "", u.tam(n))); return s; }));
  const cifra = (n: number): HTMLElement => u.nodo("span", "tam", u.tam(n));
  const todas = d.apps.filter((a) => a.nombre !== FOTOS);
  const viejas = todas.filter((a) => sinAbrir(a, 90));
  const mayores = [...todas].sort((a, b) => b.bytes - a.bytes).slice(0, 4);
  const cache = (a: AppMovil): Cache | undefined => (caches ?? []).find((c) => c.nombre === a.nombre && c.bytes !== 0);
  const botones = (a: AppMovil): HTMLElement[] => {
    const c = cache(a);
    return [...(c ? [u.boton("Vaciar caché", "excluir", `Vaciar la caché de ${a.nombre}`, () => irCache(c.id))] : []), u.boton("Quitar app", "excluir", `Ir a quitar ${a.nombre}`, () => irApp(a.nombre))];
  };
  u.$("i-atajos").replaceChildren(u.boton("Vaciar cachés", "", "Ir a vaciar cachés", () => u.ver("ilimpiar")), u.boton("Archivos pesados", "", "Ir a los archivos que más ocupan", () => u.ver("iarchivos")), u.boton("Quitar apps", "", "Ir a quitar apps", () => u.ver("iapps")));
  const irA = (f: string, o: string, que: string): HTMLElement => u.boton("Ver", "excluir", `Ver ${que}`, () => { uso = f; orden = o; pintarApps(); u.ver("iapps"); });
  u.$("i-lista").replaceChildren(u.caja([
    ...(d.fotos ? [u.dato("Fotos y vídeos", "Todo lo que guarda la app Fotos.", cifra(d.fotos), u.boton("Ver las que más ocupan", "excluir", "Ver las fotos y vídeos que más ocupan", () => u.ver("iarchivos")))] : []),
    ...mayores.map((a) => u.dato(a.nombre, usoDe(a), cifra(a.bytes), ...botones(a))),
    u.dato("Apps que llevas más de 3 meses sin abrir", viejas.length ? `${viejas.length} ${viejas.length === 1 ? "app" : "apps"} con fecha conocida.` : "Ninguna de las que tienen fecha.", cifra(suma(viejas)), ...(viejas.length ? [irA("90", "bytes", "las apps sin abrir")] : [])),
    u.dato("Todas las apps", "Ordenadas por lo que ocupan, con sus datos.", cifra(suma(todas)), irA("todas", "bytes", "todas las apps")),
    u.dato("Datos del sistema", "Los gestiona iOS y no se pueden borrar a mano. A veces bajan al reiniciar el iPhone.", cifra(d.sistema)),
  ], ""));
}

function pintarApps(): void {
  for (const b of document.querySelectorAll<HTMLElement>("[data-iuso]")) b.setAttribute("aria-pressed", String(b.dataset.iuso === uso));
  for (const b of document.querySelectorAll<HTMLElement>("[data-iorden]")) b.setAttribute("aria-pressed", String(b.dataset.iorden === orden));
  const xs = (datos?.apps ?? []).filter((a) => a.nombre !== FOTOS && (uso === "todas" || (uso === "nada" ? cuando(a.uso) === null : sinAbrir(a, Number(uso)))));
  xs.sort((a, b) => (orden === "bytes" ? b.bytes - a.bytes : orden === "uso" ? (cuando(a.uso) ?? Infinity) - (cuando(b.uso) ?? Infinity) || 0 : 0) || a.nombre.localeCompare(b.nombre, "es"));
  // Lo que deja de verse se desmarca: nunca se quita algo que no está a la vista.
  const vistas = new Set(xs.map((a) => a.nombre));
  for (const n of apps.keys()) if (!vistas.has(n)) apps.delete(n);
  const l = u.$("j-lista");
  const alto = l.scrollTop;
  l.replaceChildren(u.caja(xs.map(filaApp),
    datos ? "Ninguna app cumple ese filtro." : estado.paso === "listo" ? "Pulsa Analizar para ver tus apps." : "Conecta tu iPhone para ver sus apps. Los pasos están en Resumen."));
  l.scrollTop = alto;
  u.$("j-aviso").hidden = !datos;
  sumar();
}

function casilla(id: string, nombre: string, texto: string, ojo: string, marcada: boolean, cambia: (si: boolean) => void): HTMLElement {
  const f = u.nodo("div", "cache");
  const l = document.createElement("label");
  const i = document.createElement("input");
  i.type = "checkbox";
  i.id = l.htmlFor = id;
  i.checked = marcada;
  i.onchange = () => cambia(i.checked);
  l.append(u.nodo("b", "", nombre), u.nodo("span", "", texto), ...(ojo ? [u.nodo("span", "ojo", ojo)] : []));
  f.append(i, l);
  return f;
}

function filaApp(a: AppMovil, n: number): HTMLElement {
  const tamano = u.nodo("span", "tam", u.tam(a.bytes));
  if (analizando || !datos?.entera) return u.dato(a.nombre, usoDe(a), tamano);
  if (datos.apps.filter((x) => x.nombre === a.nombre).length > 1) return u.dato(a.nombre, `${usoDe(a)} · Hay dos apps con este nombre: quítala desde el iPhone.`, tamano);
  const va = apps.get(a.nombre);
  const pon = (x: Accion | null): void => { if (x) apps.set(a.nombre, x); else apps.delete(a.nombre); pintarApps(); };
  const f = casilla(`j-${n}`, a.nombre, usoDe(a), va === "eliminar" ? "Para siempre: desaparecen la app y todo lo que guarda. No se puede recuperar." : "", !!va, (si) => { pon(si ? "quitar" : null); u.$(`j-${n}`).focus(); });
  f.classList.toggle("siempre", va === "eliminar");
  f.dataset.app = a.nombre;
  if (va) {
    const g = u.nodo("div", "opciones");
    g.setAttribute("role", "group");
    g.setAttribute("aria-label", `Qué hacer con ${a.nombre}`);
    for (const [x, t] of [["quitar", "Quitar y guardar datos"], ["eliminar", "Eliminar para siempre"]] as [Accion, string][]) {
      const b = u.boton(t, "", `${a.nombre}: ${t}`, () => { pon(x); document.querySelector<HTMLElement>(`#j-lista [data-de="${n}${x}"]`)?.focus(); });
      b.dataset.de = `${n}${x}`;
      b.classList.toggle("siempre-si", x === "eliminar");
      b.setAttribute("aria-pressed", String(va === x));
      g.append(b);
    }
    f.append(g);
  }
  f.append(tamano);
  return f;
}

function pintarCaches(): void {
  const listo = estado.paso === "listo";
  const b = u.$<HTMLButtonElement>("k-medir");
  const elegidas = deCaches().length;
  b.hidden = !listo || !caches?.length;
  b.disabled = analizando || !!midiendo;
  b.textContent = elegidas ? (elegidas === 1 ? "Medir la marcada" : `Medir las ${elegidas} marcadas`) : "Medir todas";
  b.classList.remove("principal");
  u.$("k-estado").textContent = falloCache || "Marca las apps que quieras vaciar. Medirlas antes es opcional: tarda unos 15 segundos por app.";
  const xs = [...(caches ?? [])].sort((a, c) => (c.bytes ?? -1) - (a.bytes ?? -1));
  const filas = xs.map((c, n) => {
    if (c.bytes === 0) return u.dato(c.nombre, "Ya está vacía.", u.nodo("span", "tam", u.tam(0)));
    const f = casilla(`k-${n}`, c.nombre, c.explica, c.motivo ? `No se ha podido medir. ${c.motivo}` : "", vacias.has(c.id), (si) => { if (si) vacias.add(c.id); else vacias.delete(c.id); pintarCaches(); u.$(`k-${n}`).focus(); });
    f.append(u.nodo("span", "tam", c.bytes === null ? "Sin medir" : u.tam(c.bytes)));
    return f;
  });
  const partes = [u.caja(filas, caches ? "No tienes ninguna de las apps que CleanBOX sabe vaciar." : listo ? "Mirando qué apps tienes…" : "Conecta tu iPhone. Los pasos están en Resumen.")];
  const nombres = new Set(xs.map((c) => c.nombre));
  const otras = (datos?.apps ?? []).filter((a) => a.nombre !== FOTOS && !nombres.has(a.nombre)).sort((a, c) => c.bytes - a.bytes).slice(0, 6);
  if (caches) partes.push(u.nodo("h2", "", "Las demás apps"), u.caja([
    u.dato("CleanBOX no puede vaciar solo su caché", "Muchas no traen un botón para hacerlo, y otras aún no las conoce. Queda eliminar la app y volver a instalarla: se pierde todo lo que solo esté en ella.", u.boton("Elegir apps", "excluir", "Elegir qué apps quitar", () => u.ver("iapps"))),
    ...otras.map((a) => u.dato(a.nombre, usoDe(a), u.nodo("span", "tam", u.tam(a.bytes)), u.boton("Ver", "excluir", `Ver ${a.nombre} en Apps`, () => irApp(a.nombre)))),
  ], ""));
  u.$("k-lista").replaceChildren(...partes);
  sumar();
}

/** La miniatura se dibuja aquí: así la app no necesita permiso para cargar imágenes de fuera. */
function miniatura(a: Archivo): HTMLElement {
  const c = document.createElement("canvas");
  c.className = "mini";
  c.width = c.height = 108;
  c.setAttribute("aria-hidden", "true");
  if (a.mini) void createImageBitmap(new Blob([Uint8Array.from(atob(a.mini), (x) => x.charCodeAt(0))], { type: "image/jpeg" })).then((i) => {
    const l = Math.min(i.width, i.height);
    c.getContext("2d")?.drawImage(i, (i.width - l) / 2, (i.height - l) / 2, l, l, 0, 0, 108, 108);
    i.close();
  }).catch(() => undefined);
  return c;
}

function pintarArchivos(): void {
  const listo = estado.paso === "listo";
  const b = u.$<HTMLButtonElement>("ia-leer");
  b.hidden = !listo;
  b.disabled = analizando || !!midiendo || ocupado;
  b.textContent = carrete ? "Actualizar" : "Buscar";
  b.classList.toggle("principal", !carrete);
  u.$("ia-estado").textContent = falloFotos || (carrete ? `En el iPhone hay ${carrete.videos} ${carrete.videos === 1 ? "vídeo" : "vídeos"} (${u.tam(carrete.videos_bytes)}) y ${carrete.fotos} ${carrete.fotos === 1 ? "foto" : "fotos"} (${u.tam(carrete.fotos_bytes)}).`
    : listo ? "Busca las fotos y vídeos que más ocupan. Tarda unos segundos y no abre nada en el iPhone." : "Conecta tu iPhone. Los pasos están en Resumen.");
  const w = u.dato("WhatsApp", "Abre en tu iPhone su lista de archivos grandes, con fotos, vídeos y documentos de los chats. Allí ves cada uno y eliges cuáles borrar.",
    ...(grandes ? [u.nodo("span", "tam", u.tam(grandes))] : []), u.boton("Abrir en el iPhone", "excluir", "Abrir los archivos grandes de WhatsApp en el iPhone", () => void u.intentar(whatsapp)));
  u.$("ia-whatsapp").replaceChildren(...(listo ? [u.caja([w], "")] : []));
  const hay = new Map((datos?.apps ?? []).map((a) => [a.nombre, a.bytes]));
  // Sin analizar no se sabe qué apps hay: se enseñan todas.
  const rutas = RUTAS.filter(([n]) => !hay.size || hay.has(n));
  u.$("ia-rutas").replaceChildren(...(rutas.length ? [u.nodo("h2", "", "Dónde borrar a mano en cada app"), u.caja(rutas.map(([n, r, t]) => {
    const f = u.dato(n, r, ...(hay.has(n) ? [u.nodo("span", "tam", u.tam(hay.get(n)!))] : []));
    f.firstElementChild!.append(u.nodo("br"), u.nodo("span", "", t));
    return f;
  }), "")] : []));
  u.$("ia-carrete").hidden = !carrete;
  if (!carrete) return;
  for (const x of document.querySelectorAll<HTMLElement>("[data-itipo]")) x.setAttribute("aria-pressed", String(x.dataset.itipo === tipo));
  u.$("ia-nota").textContent = "Para borrarlos, búscalos por su fecha en la app Fotos del iPhone. Con Fotos en iCloud, se borran también de tus otros dispositivos. Pasan 30 días en Eliminado: hasta vaciarlo no se libera el espacio.";
  const xs = carrete.mayores.filter((a) => tipo === "todo" || a.video === (tipo === "video"));
  u.$("ia-lista").replaceChildren(u.caja(xs.map((a) => {
    const cuando = new Date(a.fecha * 1000).toLocaleString("es-ES", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });
    const f = u.dato(`${a.video ? "Vídeo" : "Foto"} del ${cuando}`, a.nombre, u.nodo("span", "tam", u.tam(a.bytes)),
      u.boton("Ver", "excluir", `Ver ${a.nombre} en el ordenador`, () => void u.intentar(() => traer(a, "iphone_ver"))),
      u.boton("Guardar copia", "excluir", `Guardar una copia de ${a.nombre} en Descargas`, () => void u.intentar(() => traer(a, "iphone_guardar"))));
    f.prepend(miniatura(a));
    return f;
  }), "Ninguno entre los que más ocupan."));
}

/** Un trabajo con el iPhone, con la rueda delante. Uno a la vez. */
async function conRueda(titulo: string, texto: string, f: (di: (t: string) => void) => Promise<void>): Promise<void> {
  if (ocupado || analizando || midiendo) return;
  ocupado = true;
  const espera = u.esperar(titulo, texto, () => void u.invoke("iphone_parar"));
  try { await f(espera.di); } finally { ocupado = false; espera.fin(); pintarArchivos(); }
}

const leerCarrete = (): Promise<void> => conRueda("Buscando lo que más ocupa", "Leyendo tus fotos y vídeos. No desconectes el iPhone.", async (di) => {
  const marcha = new u.Channel<number>();
  marcha.onmessage = (n) => di(`Van ${n} fotos y vídeos. No desconectes el iPhone.`);
  falloFotos = "";
  try { carrete = (await u.invoke<Carrete | null>("iphone_archivos", { marcha })) ?? carrete; } catch (e) { falloFotos = String(e); }
});

const traer = (a: Archivo, orden: string): Promise<void> => conRueda("Copiando del iPhone", "No desconectes el iPhone.", async (di) => {
  const marcha = new u.Channel<number>();
  marcha.onmessage = (n) => di(`${Math.min(100, Math.round((n / a.bytes) * 100))} % de ${u.tam(a.bytes)}. No desconectes el iPhone.`);
  await u.invoke(orden, { ruta: a.ruta, marcha });
});

async function whatsapp(): Promise<void> {
  let abierto = false;
  await conRueda("No toques el iPhone", "Abriendo los archivos grandes de WhatsApp. No se borra nada.", async () => {
    const r = await u.invoke<{ bytes: number | null } | null>("iphone_whatsapp");
    if (r) { grandes = r.bytes; abierto = true; }
  });
  if (abierto) u.abrir("Ya puedes elegir en el iPhone", `${grandes ? `Tus archivos de más de 5 MB ocupan ${u.tam(grandes)}. ` : ""}Pulsa «De más de 5 MB» y marca los que quieras borrar. Lo que borres ahí no se puede recuperar.`, [], "", null, "Entendido");
}

/** Lleva a esa app en la lista de Apps y la señala. No la marca. */
function irApp(nombre: string): void {
  uso = "todas";
  orden = "bytes";
  pintarApps();
  u.ver("iapps");
  const f = [...document.querySelectorAll<HTMLElement>("#j-lista [data-app]")].find((x) => x.dataset.app === nombre);
  f?.classList.add("senalada");
  f?.scrollIntoView({ block: "center" });
  f?.querySelector("input")?.focus();
}

/** Lleva a Limpiar con esa caché ya marcada. */
function irCache(id: string): void {
  vacias.add(id);
  pintarCaches();
  u.ver("ilimpiar");
}

const deCaches = (): Cache[] => (caches ?? []).filter((c) => vacias.has(c.id));
const deApps = (): AppMovil[] => (datos?.apps ?? []).filter((a) => apps.has(a.nombre)).sort((a, b) => b.bytes - a.bytes);

/** Las dos pestañas enseñan la misma suma, porque se confirma todo junto. */
function sumar(): void {
  const partes = [[deCaches().length, "caché", "cachés"], [deApps().length, "app", "apps"]].filter(([n]) => n).map(([n, uno, varios]) => `${n} ${n === 1 ? uno : varios}`);
  const sinMedir = deCaches().some((c) => c.bytes === null);
  const bytes = deCaches().reduce((n, c) => n + (c.bytes ?? 0), 0) + suma(deApps());
  for (const s of document.querySelectorAll<HTMLElement>("[data-isuma]")) s.textContent = partes.length ? `${partes.join(" y ")} ${bytes ? ` · hasta ${u.tam(bytes)}` : ""}${sinMedir ? " · más lo que no se ha medido" : ""}` : "Nada marcado";
  for (const b of document.querySelectorAll<HTMLButtonElement>("[data-irevisar]")) b.disabled = !partes.length || analizando || !!midiendo || estado.paso !== "listo";
}

function revisar(): void {
  const cs = deCaches();
  const as = deApps();
  const n = cs.length + as.length;
  const cifra = (b: number): HTMLElement => u.nodo("span", "tam", u.tam(b));
  const pierde = as.some((a) => apps.get(a.nombre) === "eliminar");
  const conserva = as.some((a) => apps.get(a.nombre) === "quitar");
  // Primero lo que no pierde nada.
  const tareas = [...cs.map((c) => ({ accion: "cache", nombre: c.id })), ...as.map((a) => ({ accion: apps.get(a.nombre)!, nombre: a.nombre }))];
  u.abrir(n === 1 ? "¿Limpiar esto del iPhone?" : `¿Limpiar estas ${n} cosas del iPhone?`,
    "CleanBOX lo hará seguido en la pantalla del iPhone. En el iPhone no hay Papelera: no se puede deshacer. Déjalo desbloqueado y no lo toques.",
    [...cs.map((c) => u.dato(`Caché de ${c.nombre}`, c.explica, u.nodo("span", "tam", c.bytes === null ? "Sin medir" : u.tam(c.bytes)))),
      ...as.map((a) => {
        const siempre = apps.get(a.nombre) === "eliminar";
        const f = u.dato(a.nombre, siempre ? "" : "Se quita la app y sus datos se quedan. Vuelven al reinstalarla, si sigue en la App Store.", cifra(a.bytes));
        if (siempre) f.firstElementChild!.append(u.nodo("span", "ojo", "Se elimina para siempre, con sus chats, documentos o partidas."));
        f.classList.toggle("siempre", siempre);
        return f;
      })],
    conserva ? "Las que conservan sus datos liberan menos de lo que pone." : "", "Limpiar", "Cancelar", pierde ? "Entiendo que esas apps y sus datos se eliminan para siempre" : "");
  const b = u.$("d-si");
  b.classList.add("peligro");
  b.onclick = () => {
    if (!u.aceptado()) return;
    void u.intentar(() => {
      const marcha = new u.Channel<string>();
      const sigue = { va: true };
      marcha.onmessage = (t) => { if (sigue.va) u.$("d-texto").textContent = `${t}…`; };
      return u.ejecutar("iphone_limpiar", { tareas, marcha }, n, () => {
        sigue.va = false;
        apps.clear();
        vacias.clear();
        // Lo leído antes ya no vale.
        if (cs.length) caches = null;
        void conocer();
        if (as.length) datos = null;
        pintar();
      }, () => void u.invoke("iphone_parar"));
    });
  };
}

/** Qué apps se saben vaciar de las instaladas. Es inmediato: no abre nada en el iPhone. */
async function conocer(): Promise<void> {
  if (caches || estado.paso !== "listo") return;
  try {
    caches = await u.invoke<Cache[]>("iphone_caches");
    falloCache = "";
  } catch (e) {
    falloCache = String(e);
  }
  pintar();
}

async function medir(): Promise<void> {
  if (midiendo || analizando || !caches) return;
  const ids = (vacias.size ? deCaches() : caches).map((c) => c.id);
  midiendo = "las apps";
  falloCache = "";
  pintar();
  const espera = u.esperar("No toques el iPhone", "Abriendo la primera app…", () => void u.invoke("iphone_parar"));
  const marcha = new u.Channel<string>();
  let n = 0;
  marcha.onmessage = (t) => { n += 1; espera.di(`Mirando ${t}${ids.length > 1 ? ` (${n} de ${ids.length})` : ""}. No se borra nada.`); };
  try {
    const r = await u.invoke<Cache[] | null>("iphone_medir", { ids, marcha });
    if (r) caches = caches.map((c) => r.find((x) => x.id === c.id) ?? c);
    for (const c of caches) if (c.bytes === 0) vacias.delete(c.id);
  } catch (e) {
    falloCache = String(e);
  } finally {
    midiendo = "";
    espera.fin();
    pintar();
  }
}

async function mirar(): Promise<void> {
  if (analizando || midiendo || ocupado) return;
  const e = await u.invoke<Estado>("iphone_estado");
  // Mientras se preguntaba ha podido empezar un análisis.
  if (analizando || midiendo || ocupado || (e.paso === estado.paso && e.ios === estado.ios)) return;
  estado = e;
  fallo = "";
  if (e.paso !== "listo") caches = null;
  pintar();
  await conocer();
}

async function analizar(): Promise<void> {
  if (analizando) { await u.invoke("iphone_parar"); return; }
  if (midiendo) return;
  const antes = datos;
  apps.clear();
  analizando = true;
  datos = null;
  fallo = "";
  pintar();
  const espera = u.esperar("No toques el iPhone", "Abriendo Almacenamiento en tu iPhone…", () => void u.invoke("iphone_parar"));
  const canal = new u.Channel<Almacen>();
  canal.onmessage = (a) => { if (analizando) { datos = a; espera.di(`Leyendo lo que ocupa cada app: van ${a.apps.length}. Tarda menos de un minuto.`); pintar(); } };
  try {
    datos = (await u.invoke<Almacen | null>("iphone_analizar", { canal })) ?? antes;
    if (datos !== antes) hora = new Date().toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit" });
  } catch (e) {
    datos = antes;
    fallo = String(e);
  } finally {
    analizando = false;
    espera.fin();
    pintar();
  }
}

/** Solo pregunta por el iPhone mientras se ve este apartado. */
export function abrirIphone(id: string): void {
  clearInterval(reloj);
  if (!["iphone", "ilimpiar", "iarchivos", "iapps"].includes(id)) return;
  const una = (): void => void mirar().catch(() => undefined);
  una();
  void conocer();
  reloj = setInterval(una, 2500);
}

export function prepararIphone(util: Util): void {
  u = util;
  u.$("ia-leer").onclick = () => void u.intentar(leerCarrete);
  for (const b of document.querySelectorAll<HTMLElement>("[data-itipo]")) b.onclick = () => { tipo = b.dataset.itipo!; pintarArchivos(); };
  u.$("k-medir").onclick = () => void u.intentar(medir);
  for (const b of document.querySelectorAll<HTMLElement>("[data-irevisar]")) b.onclick = revisar;
  for (const p of ["i", "j"]) u.$(`${p}-analizar`).onclick = () => void u.intentar(analizar);
  for (const b of document.querySelectorAll<HTMLElement>("[data-iuso]")) b.onclick = () => { uso = b.dataset.iuso!; pintarApps(); u.$("j-lista").scrollTop = 0; };
  for (const b of document.querySelectorAll<HTMLElement>("[data-iorden]")) b.onclick = () => { orden = b.dataset.iorden!; pintarApps(); u.$("j-lista").scrollTop = 0; };
  pintar();
}
