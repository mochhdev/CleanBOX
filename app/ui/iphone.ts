/** Apartado iPhone. De momento solo mira: no hay nada que borre. */
type Fase = "sin_cable" | "confiar" | "bloqueado" | "antiguo" | "desarrollador" | "listo";
interface Estado { paso: Fase; ios: string | null }
interface AppMovil { nombre: string; bytes: number; uso: string | null }
interface Almacen { total: number; libre: number; apps_bytes: number; fotos: number; ios: number; sistema: number; apps: AppMovil[]; entera: boolean }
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

const FOTOS = "Fotos";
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
  const fases: Fase[] = ["sin_cable", "confiar", "desarrollador"];
  const va = estado.paso === "bloqueado" ? 1 : fases.indexOf(estado.paso);
  const pide = (texto: string, nombre: string, orden: string): HTMLElement => u.boton(texto, "excluir", nombre, () => void u.intentar(async () => { await u.invoke(orden); await mirar(); }));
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
  ], "")]));
}

function pintar(): void {
  const listo = estado.paso === "listo";
  const texto = analizando ? (datos?.apps.length ? `Leyendo tu iPhone: ${datos.apps.length} apps. No lo toques.` : "Abriendo Almacenamiento en tu iPhone. No lo toques.")
    : fallo ? fallo
    : datos ? `${datos.apps.length} apps${datos.entera ? "" : ", pero la lista no se ha leído entera"}. Leído hoy a las ${hora}.${listo ? "" : " El iPhone ya no está conectado."}`
    : estado.paso === "antiguo" ? `Tu iPhone tiene iOS ${estado.ios}. Para manejarlo desde aquí hace falta iOS 27 o posterior.`
    : listo ? `Conectado, con iOS ${estado.ios}. Al analizar se abrirá Ajustes en el iPhone. No se borra nada.`
    : "Tres pasos y podrás ver qué ocupa espacio en tu iPhone.";
  for (const p of ["i", "j"]) {
    u.$(`${p}-estado`).textContent = texto;
    const b = u.$<HTMLButtonElement>(`${p}-analizar`);
    b.hidden = !listo && !analizando;
    b.textContent = analizando ? "Parar" : datos ? "Actualizar" : "Analizar";
    b.classList.toggle("principal", !datos && !analizando);
  }
  if (datos || analizando) u.$("i-pasos").replaceChildren(); else pintarPasos();
  u.$("i-datos").hidden = !datos?.total;
  if (datos?.total) pintarDatos(datos);
  pintarApps();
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
  const apps = d.apps.filter((a) => a.nombre !== FOTOS);
  const viejas = apps.filter((a) => sinAbrir(a, 90));
  const mayores = [...apps].sort((a, b) => b.bytes - a.bytes).slice(0, 4);
  const irA = (f: string, o: string, que: string): HTMLElement => u.boton("Ver", "excluir", `Ver ${que}`, () => { uso = f; orden = o; pintarApps(); u.ver("iapps"); });
  u.$("i-lista").replaceChildren(u.caja([
    ...(d.fotos ? [u.dato("Fotos y vídeos", "Todo lo que guarda la app Fotos.", cifra(d.fotos))] : []),
    ...mayores.map((a) => u.dato(a.nombre, usoDe(a), cifra(a.bytes))),
    u.dato("Apps que llevas más de 3 meses sin abrir", viejas.length ? `${viejas.length} ${viejas.length === 1 ? "app" : "apps"} con fecha conocida.` : "Ninguna de las que tienen fecha.", cifra(suma(viejas)), ...(viejas.length ? [irA("90", "bytes", "las apps sin abrir")] : [])),
    u.dato("Todas las apps", "Ordenadas por lo que ocupan, con sus datos.", cifra(suma(apps)), irA("todas", "bytes", "todas las apps")),
    u.dato("Datos del sistema", "Los gestiona iOS y no se pueden borrar a mano. A veces bajan al reiniciar el iPhone.", cifra(d.sistema)),
  ], ""));
}

function pintarApps(): void {
  for (const b of document.querySelectorAll<HTMLElement>("[data-iuso]")) b.setAttribute("aria-pressed", String(b.dataset.iuso === uso));
  for (const b of document.querySelectorAll<HTMLElement>("[data-iorden]")) b.setAttribute("aria-pressed", String(b.dataset.iorden === orden));
  const xs = (datos?.apps ?? []).filter((a) => a.nombre !== FOTOS && (uso === "todas" || (uso === "nada" ? cuando(a.uso) === null : sinAbrir(a, Number(uso)))));
  xs.sort((a, b) => (orden === "bytes" ? b.bytes - a.bytes : orden === "uso" ? (cuando(a.uso) ?? Infinity) - (cuando(b.uso) ?? Infinity) || 0 : 0) || a.nombre.localeCompare(b.nombre, "es"));
  const l = u.$("j-lista");
  const alto = l.scrollTop;
  l.replaceChildren(u.caja(xs.map((a) => u.dato(a.nombre, usoDe(a), u.nodo("span", "tam", u.tam(a.bytes)))),
    datos ? "Ninguna app cumple ese filtro." : estado.paso === "listo" ? "Pulsa Analizar para ver tus apps." : "Conecta tu iPhone para ver sus apps. Los pasos están en Resumen."));
  l.scrollTop = alto;
}

async function mirar(): Promise<void> {
  if (analizando) return;
  const e = await u.invoke<Estado>("iphone_estado");
  // Mientras se preguntaba ha podido empezar un análisis.
  if (analizando || (e.paso === estado.paso && e.ios === estado.ios)) return;
  estado = e;
  fallo = "";
  pintar();
}

async function analizar(): Promise<void> {
  if (analizando) { await u.invoke("iphone_parar"); return; }
  const antes = datos;
  analizando = true;
  datos = null;
  fallo = "";
  pintar();
  const canal = new u.Channel<Almacen>();
  canal.onmessage = (a) => { if (analizando) { datos = a; pintar(); } };
  try {
    datos = (await u.invoke<Almacen | null>("iphone_analizar", { canal })) ?? antes;
    if (datos !== antes) hora = new Date().toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit" });
  } catch (e) {
    datos = antes;
    fallo = String(e);
  } finally {
    analizando = false;
    pintar();
  }
}

/** Solo pregunta por el iPhone mientras se ve este apartado. */
export function abrirIphone(id: string): void {
  clearInterval(reloj);
  if (id !== "iphone" && id !== "iapps") return;
  const una = (): void => void mirar().catch(() => undefined);
  una();
  reloj = setInterval(una, 2500);
}

export function prepararIphone(util: Util): void {
  u = util;
  for (const p of ["i", "j"]) u.$(`${p}-analizar`).onclick = () => void u.intentar(analizar);
  for (const b of document.querySelectorAll<HTMLElement>("[data-iuso]")) b.onclick = () => { uso = b.dataset.iuso!; pintarApps(); u.$("j-lista").scrollTop = 0; };
  for (const b of document.querySelectorAll<HTMLElement>("[data-iorden]")) b.onclick = () => { orden = b.dataset.iorden!; pintarApps(); u.$("j-lista").scrollTop = 0; };
  pintar();
}
