import { abrirIphone, prepararIphone } from "./iphone.js";

type Grupo = "segura" | "decide" | "riesgo" | "desconocida";
type Modo = "papelera" | "definitivo";
type Aspecto = "automatico" | "titanio" | "gris";
interface Cache {
  id: string; nombre: string; grupo: Grupo; explicacion: string; etiqueta: string;
  bytes: number; sin_leer: number; carpetas: string[]; protegida: string | null; aviso: string | null;
}
interface Previsto { nombre: string; bytes: number; explicacion: string; riesgo: boolean; impedimento: string | null }
interface Hecho { nombre: string; bytes: number; estado: "hecho" | "parcial" | "omitido"; motivo: string | null; idas?: unknown[]; devuelto: boolean }
type Tipo = "caches" | "archivos" | "apps" | "copias" | "proyectos" | "duplicados" | "papelera" | "restos" | "virus";
interface Huerfano { id: string; nombre: string; bytes: number; datos: boolean; tocado: number; donde: string[]; protegida: string | null }
interface Crece { desde: number | null; trozos: { id: string; nombre: string; donde: string; mas: number; explica: string; seccion: string }[] }
interface Amenaza { id: string; nombre: string; donde: string; bytes: number; conocido: boolean; motivos: string[]; se_abre_solo: boolean; con_finder: boolean; protegida: string | null }
interface Revision { reglas: number; fecha: number; mirados: number; sin_leer: number; no: string[]; lista: Amenaza[] }
/** Lo que dice Windows de su antivirus. Las fechas van en segundos desde 1970. */
interface Defensa { activo: boolean | null; tiempo_real: boolean | null; nombre: string | null; ultima: number | null; actualizado: number | null }
interface Limpieza { tipo: Tipo; momento: number; modo: Modo; terminada: boolean; hechos: Hecho[]; libre_antes: number; libre_despues: number; iphone?: boolean }
type Recuerdo = "siempre" | "sesion";
interface Preferencias { excluidas: string[]; protegidas: string[]; aspecto: Aspecto; modo: Modo; permisos: Recuerdo | null; sin_buscar_version: boolean }
type Acceso = "permitido" | "denegado" | "sin_pedir" | "desconocido";
interface Permisos { total: Acceso; carpetas: { id: string; nombre: string; estado: Acceso }[] }
interface Protegido { preferencias: Preferencias; nombre: string; cubre: string[] }
interface Inicio { preferencias: Preferencias; historial: Limpieza[]; nombres: Record<string, string>; version: string; medir: boolean; equipo?: "mac" | "windows" }
interface Archivo { id: string; nombre: string; donde: string; carpeta: string; bytes: number; modificado: number; abierto: number | null; ultimo: number; biblioteca: boolean; nube: boolean; protegida: string | null }
interface Instalada { id: string; ultimo_uso: number | null; nombre: string; con_finder: boolean; avisos: string[]; para: string | null; protegida: string | null; bytes?: number; pide_admin?: boolean; de_tienda?: boolean }
interface Detalle { tipo: string | null; fabricante: string | null; version: string | null; ultimo_uso: number | null; donde: string }
interface Preparada { nombre: string; bytes: number; existe: boolean; con_finder: boolean; avisos: string[]; impedimento: string | null; restos: { id: string; donde: string; bytes: number; datos: boolean }[]; otra_copia: boolean }
interface Proyecto { id: string; nombre: string; donde: string; bytes: number; carpetas: string[]; explica: string[]; tocado: number; avisos: string[]; protegida: string | null }
interface Copia { id: string; nombre: string; donde: string; modificado: number; comparte: boolean; nube: boolean; protegida: string | null }
interface Repetido { bytes: number; sobra: number; copias: Copia[] }
interface Trozo { id: string; nombre: string; bytes: number; dentro: boolean; sin_medir: boolean; explica: string; seccion: string }
interface Vista { nombre: string; donde: string; bytes: number; camino: [string, string][]; trozos: Trozo[] }
interface Abierto { id: string; nombre: string; donde: string; es_app: boolean; memoria: number; al_cerrar: string; protegida: string | null }
interface Equipo { total: number; usada: number; archivos: number; presion: number; encendido: number }
interface EstadoCopias { automaticas: boolean | null; discos: string[]; en_uso: string[]; ultima: number | null; base: string[]; leido: boolean }
interface EnPapelera { id: string; nombre: string; bytes: number; protegida: string | null }
interface Disco { nombre: string; total: number; libre: number }
interface Espacio { total: number; libre: number; segun_sistema: number | null }
interface Canal<T> { onmessage: (m: T) => void }
interface Tauri { core: { invoke<T>(orden: string, datos?: object): Promise<T>; Channel: new <T>() => Canal<T> } }

const { invoke, Channel } = (window as unknown as { __TAURI__: Tauri }).__TAURI__.core;
const $ = <E extends HTMLElement>(id: string): E => document.getElementById(id) as E;
const numero = new Intl.NumberFormat("es-ES", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const tam = (b: number): string => (b >= 1e8 || b === 0 ? `${numero.format(b / 1e9)} GB` : `${Math.max(1, Math.round(b / 1e6))} MB`);

/** Se pide antes de pintar nada: los textos y los apartados dependen del equipo. Si falla, se repite al final y ahí se avisa. */
const primero = await invoke<Inicio>("inicio").catch(() => null);
/** Los demás discos del PC en los que también se busca. */
let otros: Disco[] = [];
const enWindows = primero?.equipo === "windows";
const segun = (mac: string, win: string): string => (enWindows ? win : mac);
const PAPELERA = segun("Papelera", "Papelera de reciclaje");
const SISTEMA = segun("macOS", "Windows");
const FINDER = segun("Finder", "el Explorador");
document.documentElement.dataset.equipo = segun("mac", "windows");
if (enWindows) for (const e of document.querySelectorAll<HTMLElement>("[data-win]")) e.textContent = e.dataset.win!;

/** Trazos de cada símbolo. `t` es el relleno suave y `m`, la parte que se mueve. */
const MENU: [string, string, string][] = [
  ["resumen", "Resumen", '<path class="t" d="M4.600 18a9 9 0 1 1 14.800 0z"/><path d="M4.600 18a9 9 0 1 1 14.800 0z"/><path class="m gira" d="M12 13.500 15.500 9"/><circle cx="12" cy="13.500" r="1.200"/>'],
  ["limpiar", "Limpiar", '<g class="m barre"><path d="M20 4l-6.500 6.500"/><path class="t" d="M10 9l5 5-3.500 6.500C8 20.500 4.500 18.500 3.500 15.500 6.500 14.500 8.500 12.500 10 9z"/><path d="M10 9l5 5-3.500 6.500C8 20.500 4.500 18.500 3.500 15.500 6.500 14.500 8.500 12.500 10 9zM7.200 18.900l2.300-2.700"/></g>'],
  ["archivos", "Archivos", '<path class="t" d="M7 3h7l5 5v11a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M7 3h7l5 5v11a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM14 3v5h5"/><path class="m crece" d="M9 17v-1.500M12 17v-3M15 17v-5"/>'],
  ["apps", "Apps", '<rect class="t" x="3.500" y="3.500" width="7" height="7" rx="2.200"/><rect x="3.500" y="3.500" width="7" height="7" rx="2.200"/><rect x="3.500" y="13.500" width="7" height="7" rx="2.200"/><rect x="13.500" y="13.500" width="7" height="7" rx="2.200"/><rect class="m vuelta" x="13.500" y="3.500" width="7" height="7" rx="3.500"/>'],
  ["virus", "Virus", '<path class="t" d="M12 3l7.500 2.800v5.700c0 4.600-3.100 7.900-7.500 9.500-4.400-1.600-7.500-4.900-7.500-9.500V5.800z"/><path d="M12 3l7.500 2.800v5.700c0 4.600-3.100 7.900-7.500 9.500-4.400-1.600-7.500-4.900-7.500-9.500V5.800z"/><path class="m escribe" d="M8.800 12l2.300 2.300 4.200-4.500"/>'],
  ["fondo", "Memoria", '<path d="M8 6.500V6a2.500 2.500 0 0 1 2.500-2.500h8A2.500 2.500 0 0 1 21 6v6a2.500 2.500 0 0 1-2.500 2.500H18"/><g class="m asoma"><rect class="t" x="3" y="9" width="12.500" height="11" rx="2.500"/><rect x="3" y="9" width="12.500" height="11" rx="2.500"/><path d="M3 12.700h12.500"/></g>'],
  ["tm", "Time Machine", '<circle class="t" cx="12" cy="12" r="8.500"/><path d="M4.200 8.600A8.500 8.500 0 1 1 3.500 12M4 4.500v4.300h4.300"/><path class="m atras" d="M12 7.500V12l3 2"/>'],
  ["iphone", "iPhone", '<rect class="t" x="6.500" y="2.800" width="11" height="18.400" rx="2.800"/><rect x="6.500" y="2.800" width="11" height="18.400" rx="2.800"/><path class="m isla" d="M10.500 5.600h3"/><path d="M10.800 18.400h2.400"/>'],
  ["historial", "Historial", '<path d="M4 6.500l1.300 1.300L8 5M4 12.500l1.300 1.300L8 11M4 18.500l1.300 1.300L8 17"/><path class="m escribe" d="M12 6.500h8M12 12.500h8M12 18.500h5"/>'],
  ["ajustes", "Ajustes", '<g class="m rueda"><path class="t" d="M10.3 5.6L10.5 3.1L13.5 3.1L13.7 5.6L15.3 6.3L17.2 4.7L19.3 6.8L17.7 8.7L18.4 10.3L20.9 10.5L20.9 13.5L18.4 13.7L17.7 15.3L19.3 17.2L17.2 19.3L15.3 17.7L13.7 18.4L13.5 20.9L10.5 20.9L10.3 18.4L8.7 17.7L6.8 19.3L4.7 17.2L6.3 15.3L5.6 13.7L3.1 13.5L3.1 10.5L5.6 10.3L6.3 8.7L4.7 6.8L6.8 4.7L8.7 6.3z"/><path d="M10.3 5.6L10.5 3.1L13.5 3.1L13.7 5.6L15.3 6.3L17.2 4.7L19.3 6.8L17.7 8.7L18.4 10.3L20.9 10.5L20.9 13.5L18.4 13.7L17.7 15.3L19.3 17.2L17.2 19.3L15.3 17.7L13.7 18.4L13.5 20.9L10.5 20.9L10.3 18.4L8.7 17.7L6.8 19.3L4.7 17.2L6.3 15.3L5.6 13.7L3.1 13.5L3.1 10.5L5.6 10.3L6.3 8.7L4.7 6.8L6.8 4.7L8.7 6.3z"/><circle cx="12" cy="12" r="2.800"/></g>'],
];
/** Van abajo del panel: no limpian nada. */
const ABAJO = ["historial", "ajustes"];
/** Apartados del menú con varias pantallas, que se eligen con pestañas. */
const PESTANAS: Record<string, [string, string][]> = {
  limpiar: [["caches", "Cachés"], ["proyectos", "Proyectos"], ["papelera", PAPELERA]],
  archivos: [["archivos", "Grandes"], ["duplicados", "Duplicados"], ["mapa", "Mapa del disco"]],
  apps: [["apps", "Instaladas"], ["restos", "Restos de otras"]],
  iphone: [["iphone", "Resumen"], ["ilimpiar", "Limpiar"], ["iarchivos", "Archivos"], ["iapps", "Apps"]],
};
/** La última pestaña que se vio en cada apartado. */
const ultima: Record<string, string> = { limpiar: "caches", archivos: "archivos", apps: "apps", iphone: "iphone" };
const apartado = (id: string): string => Object.keys(PESTANAS).find((g) => PESTANAS[g]!.some(([p]) => p === id)) ?? id;
const GRUPOS: [Grupo, string][] = [["segura", "Se crean de nuevo solas"], ["decide", "Decide tú"], ["riesgo", "Con más riesgo"], ["desconocida", "No las conozco"]];

const CANDADO = '<rect class="t" x="5" y="11" width="14" height="9.500" rx="2.500"/><rect x="5" y="11" width="14" height="9.500" rx="2.500"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>';
const FLECHA = '<path d="M7 10l5 5 5-5"/>';
const TIPOS: Record<Tipo, string> = { caches: "Cachés", archivos: "Archivos", apps: "App", copias: "Copias de Time Machine", proyectos: "Proyectos", duplicados: "Duplicados", papelera: PAPELERA, restos: "Restos de apps", virus: "Virus" };

let caches: Cache[] = [];
const marcadas = new Set<string>();
/** Lo que has marcado o desmarcado a mano, para respetarlo al volver a analizar. */
const elegido = new Map<string, boolean>();
let modo: Modo = "papelera";
let prefs: Preferencias = { excluidas: [], protegidas: [], aspecto: "automatico", modo: "papelera", permisos: null, sin_buscar_version: false };
let historial: Limpieza[] = [];
let nombres: Record<string, string> = {};


/** `trazos` son siempre textos fijos de este archivo, nunca datos. */
function icono(trazos: string): SVGSVGElement {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 24 24");
  s.setAttribute("aria-hidden", "true");
  s.innerHTML = trazos;
  return s;
}

function nodo(etiqueta: string, clase = "", texto = ""): HTMLElement {
  const n = document.createElement(etiqueta);
  if (clase) n.className = clase;
  n.textContent = texto;
  return n;
}

function ver(id: string): void {
  const propias = ["resumen", "caches", "proyectos", "archivos", "duplicados", "mapa", "apps", "restos", "papelera", "virus", "fondo", "tm", "iphone", "ilimpiar", "iarchivos", "iapps", "historial", "ajustes"];
  for (const p of propias) $(`v-${p}`).hidden = id !== p;
  const grupo = apartado(id);
  if (grupo in ultima) ultima[grupo] = id;
  for (const b of document.querySelectorAll<HTMLElement>("aside nav button")) {
    if (b.dataset.id === grupo) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  }
  if (id === "resumen") { pintarResumen(); void mirarAtasco().catch(() => undefined); }
  if (id === "apps" && !apps.length) void intentar(listarApps);
  if (id === "papelera") void intentar(verPapelera);
  if (id === "fondo") void intentar(listarProgramas);
  if (id === "tm") void intentar(listarCopias);
  abrirIphone(id);
  if (id === "ajustes" && !enWindows) void intentar(verPermisos);
  if (id === "virus" && enWindows) void intentar(verDefensa);
}

const elegidas = (): Cache[] => caches.filter((c) => marcadas.has(c.id));
const total = (xs: { bytes: number }[]): number => xs.reduce((a, c) => a + c.bytes, 0);

function sumar(): void {
  const xs = elegidas();
  $("suma").textContent = tam(total(xs));
  $<HTMLButtonElement>("revisar").disabled = !xs.length;
  for (const d of document.querySelectorAll(".destino")) d.textContent = modo === "papelera" ? "Podrás recuperarlo hasta que la vacíes." : "No se puede deshacer.";
  for (const b of document.querySelectorAll<HTMLElement>("[data-modo]")) b.setAttribute("aria-pressed", String(b.dataset.modo === modo));
}

function boton(texto: string, clase: string, nombre: string, accion: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.className = clase;
  b.textContent = texto;
  b.setAttribute("aria-label", nombre);
  b.onclick = accion;
  return b;
}

/** Muestra el fallo en vez de callarlo. */
async function intentar(f: () => Promise<void>): Promise<void> {
  try { await f(); } catch (e) { avisar("No se ha podido hacer", String(e)); }
}

/** Protege o deja libre una caché desde la lista. */
function guardar(id: string, fuera: boolean): void {
  void intentar(async () => {
    prefs = await invoke<Preferencias>("excluir", { id, fuera });
    pintarAjustes();
    await analizar();
  });
}

function fila(c: Cache): HTMLElement {
  const f = nodo("div", `cache ${c.grupo}${c.protegida ? " guardada" : ""}`);
  const l = document.createElement("label");
  l.append(nodo("b", "", c.nombre), nodo("span", "", c.protegida ?? c.explicacion));
  if (c.aviso) l.append(nodo("span", "ojo", c.aviso));
  if (c.sin_leer) l.append(nodo("span", "ojo", `Hay ${c.sin_leer} elementos que no se pueden leer: puede ocupar más.`));
  l.title = c.carpetas.join("\n");
  if (c.protegida) {
    f.append(icono(CANDADO));
  } else {
    const i = document.createElement("input");
    i.type = "checkbox";
    i.id = l.htmlFor = `c-${c.id}`;
    i.checked = marcadas.has(c.id);
    i.onchange = () => { if (i.checked) marcadas.add(c.id); else marcadas.delete(c.id); elegido.set(c.id, i.checked); sumar(); };
    f.append(i);
  }
  f.append(l, nodo("span", "etiqueta", c.protegida ? "Protegida" : c.etiqueta), nodo("span", "tam", tam(c.bytes)));
  const enLista = prefs.excluidas.includes(c.id);
  if (c.protegida && !enLista) f.append(boton("Ajustes", "excluir", `Ver en Ajustes quién protege ${c.nombre}`, () => ver("ajustes")));
  else f.append(boton(enLista ? "Liberar" : "Proteger", "excluir", `${enLista ? "Dejar de proteger" : "Proteger"} ${c.nombre}`, () => guardar(c.id, !enLista)));
  return f;
}

function dato(titulo: string, texto: string, ...resto: HTMLElement[]): HTMLElement {
  const d = nodo("div", "dato");
  const t = nodo("div");
  t.append(nodo("b", "", titulo));
  if (texto) t.append(nodo("span", "", texto));
  d.append(t, ...resto);
  return d;
}

function caja(filas: HTMLElement[], vacio: string): HTMLElement {
  if (!filas.length) return nodo("p", "vacio", vacio);
  const c = nodo("div", "grupo");
  c.append(...filas);
  return c;
}

/** Saca de la Papelera lo de una limpieza y lo deja donde estaba. */
async function devolver(momento: number, cual: number | null): Promise<void> {
  const r = await invoke<{ historial: Limpieza[]; bien: number; fallos: [string, string][] }>("devolver", { momento, cual });
  historial = r.historial;
  pintarAjustes();
  abrir(r.bien && !r.fallos.length ? "Devuelto a su sitio" : r.bien ? "Devuelto en parte" : "No se ha podido devolver",
    r.bien ? "Vuelve a estar donde estaba." : "No se ha movido nada.", r.fallos.map(([n, m]) => dato(n, m)), "", null, "Cerrar");
  void intentar(repetir);
}

function pintarAjustes(): void {
  $<HTMLInputElement>("n-avisar").checked = !prefs.sin_buscar_version;
  $("historial").replaceChildren(...(historial.length ? historial.map((h) => {
    const cuando = new Date(h.momento * 1000).toLocaleString("es-ES", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });
    const g = nodo("div", "grupo");
    const d = dato(cuando, `${h.iphone ? "iPhone" : TIPOS[h.tipo]} · ${h.iphone ? "Quitado del iPhone" : enWindows && h.tipo === "apps" ? "Desinstalada" : h.modo === "papelera" ? `A la ${PAPELERA}` : "Eliminado del todo"}`, nodo("span", "tam", h.tipo === "copias" && !total(h.hechos) ? "–" : tam(total(h.hechos))));
    if (!h.terminada) d.firstElementChild!.append(nodo("span", "ojo", " · Se interrumpió"));
    const vuelven = h.hechos.filter((x) => x.idas?.length).length;
    if (vuelven > 1) d.append(boton("Devolver todo", "excluir", `Devolver a su sitio lo del ${cuando}`, () => void intentar(() => devolver(h.momento, null))));
    g.append(d, ...h.hechos.map((x, n) => {
      const e = dato(h.tipo === "copias" ? fecha(x.nombre) : x.nombre, "", nodo("span", "tam", x.bytes ? tam(x.bytes) : "–"));
      if (x.motivo) e.firstElementChild!.append(nodo("span", "ojo", x.motivo));
      if (x.idas?.length) e.append(boton("Devolver", "excluir", `Devolver ${x.nombre} a su sitio`, () => void intentar(() => devolver(h.momento, n))));
      else if (x.devuelto) e.append(nodo("span", "etiqueta", "Devuelto"));
      return e;
    }));
    return g;
  }) : [nodo("p", "vacio", "Aún no has hecho ninguna limpieza.")]));
  $("vaciar").hidden = !historial.length;
  const quitar = (nombre: string, orden: string, datos: object): HTMLElement => boton("Quitar", "excluir", `Dejar de proteger ${nombre}`, () => void intentar(async () => {
    prefs = await invoke<Preferencias>(orden, datos);
    pintarAjustes();
    await repetir();
  }));
  const nombreDe = (r: string): string => (r.split(enWindows ? /[\\/]/ : "/").pop() ?? r).replace(enWindows ? /\.(exe|lnk)$/i : /\.app$/, "");
  $("protegidas").replaceChildren(caja([
    ...prefs.protegidas.map((r) => dato(nombreDe(r), r, quitar(nombreDe(r), "desproteger", { ruta: r }))),
    ...prefs.excluidas.map((id) => { const n = nombres[id] ?? id.replace(/^\?/, ""); return dato(n, "Caché", quitar(n, "excluir", { id, fuera: false })); }),
  ], "Todavía no has protegido nada."));
  for (const b of document.querySelectorAll<HTMLElement>("[data-aspecto]")) b.setAttribute("aria-pressed", String(b.dataset.aspecto === prefs.aspecto));
  for (const b of document.querySelectorAll<HTMLElement>("[data-inicial]")) b.setAttribute("aria-pressed", String(b.dataset.inicial === prefs.modo));
}

// ---------- Permisos
const ACCESO: Record<Acceso, string> = { permitido: "Permitido", denegado: "Sin permiso", sin_pedir: "Sin pedir", desconocido: "No se sabe" };
const recuerdo = (): Recuerdo => prefs.permisos ?? "siempre";

function pintarPermisos(p: Permisos): void {
  const etiqueta = (a: Acceso): HTMLElement => nodo("span", a === "permitido" ? "etiqueta dado" : "etiqueta", ACCESO[a]);
  const panel = (nombre: string, id: string): HTMLElement => boton("Cambiar", "excluir", `Cambiar en macOS el permiso de ${nombre}`, () => void intentar(() => invoke("abrir_ajustes", { panel: id })));
  $("s-texto").textContent = recuerdo() === "siempre"
    ? "Los guarda macOS y no te los vuelve a pedir."
    : "Al cerrar CleanBOX se quitan los de carpetas. macOS te los pedirá la próxima vez.";
  const filas = p.carpetas.map((c) => dato(c.nombre, "", etiqueta(c.estado), c.estado === "sin_pedir"
    ? boton("Permitir", "excluir", `Permitir ${c.nombre}`, () => void intentar(async () => pintarPermisos(await invoke<Permisos>("pedir_permisos", { ids: [c.id] }))))
    : panel(c.nombre, c.id === "musica" ? "musica" : "carpetas")));
  const total = dato("Acceso total al disco", p.total === "permitido"
    ? "Incluye todas las carpetas. No se olvida al cerrar: se quita en Ajustes del Sistema."
    : "Opcional. Con este ya no hacen falta los demás. Se activa en Ajustes del Sistema.", etiqueta(p.total === "permitido" ? "permitido" : "sin_pedir"), panel("acceso total", "disco"));
  if (p.total !== "permitido") total.querySelector(".etiqueta")!.textContent = "Desactivado";
  $("permisos").replaceChildren(caja([...filas, total], ""));
  for (const b of document.querySelectorAll<HTMLElement>("[data-recuerdo]")) b.setAttribute("aria-pressed", String(b.dataset.recuerdo === recuerdo()));
}

async function verPermisos(): Promise<void> {
  pintarPermisos(await invoke<Permisos>("permisos"));
}

/** Al abrir una versión nueva: qué se conserva y qué permisos hay que volver a dar. */
async function verNovedades(version: string): Promise<void> {
  const faltan = await invoke<{ id: string; nombre: string }[] | null>("novedades");
  if (!faltan) return;
  if (enWindows) return abrir(`CleanBOX se ha actualizado a la ${version}`, "Tus ajustes, protecciones e historial siguen igual.", [], "", null, "Entendido");
  const disco = faltan.some((f) => f.id === "disco");
  const carpetas = faltan.filter((f) => f.id !== "disco").map((f) => f.id);
  abrir(`CleanBOX se ha actualizado a la ${version}`,
    faltan.length ? "Tus ajustes, protecciones e historial siguen igual. macOS ha dejado de dar estos permisos:" : "Tus ajustes, protecciones, historial y permisos siguen igual.",
    faltan.map((f) => dato(f.nombre, f.id === "disco" ? "Se activa en Ajustes del Sistema. He quitado de la lista el de la versión anterior, que ya no valía." : "")),
    "", faltan.length ? "Volver a darlos" : "Ver permisos", faltan.length ? "Ahora no" : "Entendido");
  $("d-si").onclick = () => void intentar(async () => {
    dialogo.close();
    ver("ajustes");
    if (carpetas.length) pintarPermisos(await invoke<Permisos>("pedir_permisos", { ids: carpetas }));
    if (disco) await invoke("abrir_ajustes", { panel: "disco" });
  });
}

interface VersionNueva { version: string; novedades: string[] }

/** Mira en GitHub si hay una versión nueva. Al abrir la app, si no hay conexión no molesta. */
async function buscarVersion(alAbrir: boolean): Promise<void> {
  const b = $<HTMLButtonElement>("n-buscar");
  if (b.disabled) return;
  b.disabled = true;
  b.textContent = "Buscando…";
  try {
    const v = await invoke<VersionNueva | null>("buscar_version");
    $("n-estado").textContent = v ? `Hay una versión nueva: la ${v.version}.` : "Tienes la última versión.";
    if (!v) return;
    // El aviso de «se ha actualizado» u otro que esté abierto va antes.
    if (dialogo.open && alAbrir) dialogo.addEventListener("close", () => setTimeout(() => { if (!dialogo.open) ofrecerVersion(v); }), { once: true });
    else ofrecerVersion(v);
  } catch (e) {
    if (!alAbrir) $("n-estado").textContent = String(e);
  } finally {
    b.disabled = false;
    b.textContent = "Buscar versión nueva";
  }
}

function ofrecerVersion(v: VersionNueva): void {
  abrir(`CleanBOX ${v.version} está disponible`, `Tienes la ${$("version").textContent}. Se descarga de GitHub, se instala y CleanBOX se vuelve a abrir. Tus ajustes y el historial se conservan.`,
    v.novedades.map((n) => dato(n, "")), "", "Actualizar", "Ahora no");
  $("d-si").onclick = () => void actualizarApp();
}

async function actualizarApp(): Promise<void> {
  if (limpiando) return;
  limpiando = true;
  $("d-no").hidden = true;
  $<HTMLButtonElement>("d-si").disabled = true;
  $("d-nota").textContent = "Descargando y comprobando la versión nueva. CleanBOX se cerrará sola.";
  try {
    await invoke("actualizar_app");
  } catch (e) {
    limpiando = false;
    $<HTMLButtonElement>("d-si").disabled = false;
    abrir("No se ha podido actualizar", String(e), [], "Sigues con la versión que tenías.", "Abrir la página", "Cerrar");
    $("d-si").onclick = () => void intentar(async () => { await invoke("abrir_descargas"); dialogo.close(); });
  }
}

/** Explica los avisos de macOS antes de que salgan y deja elegir si se recuerdan. */
async function conPermiso(para: string, ids: string[], accion: () => Promise<void>): Promise<void> {
  if (enWindows) return accion();
  const p = await invoke<Permisos>("permisos");
  const faltan = p.carpetas.filter((c) => c.estado === "sin_pedir" && ids.includes(c.id));
  // Con el permiso ya elegido, macOS pregunta directamente por lo que falte.
  if (faltan.length && prefs.permisos) await invoke("pedir_permisos", { ids: faltan.map((c) => c.id) });
  if (!faltan.length || prefs.permisos) return accion();
  let elige: Recuerdo = "siempre";
  const grupo = nodo("div", "opciones ancha");
  grupo.setAttribute("role", "group");
  grupo.setAttribute("aria-label", "Qué hacer con los permisos al cerrar");
  const pinta = (): void => { for (const b of grupo.children) b.setAttribute("aria-pressed", String((b as HTMLElement).dataset.elige === elige)); };
  for (const [v, t] of [["siempre", "Recordar"], ["sesion", "Olvidar al cerrar"]] as [Recuerdo, string][]) {
    const b = boton(t, "", t, () => { elige = v; pinta(); });
    b.dataset.elige = v;
    grupo.append(b);
  }
  pinta();
  abrir("macOS te va a pedir permiso", `Para ${para}, CleanBOX necesita mirar en ${new Intl.ListFormat("es").format(faltan.map((c) => c.nombre))}. Nada sale de tu Mac.`,
    [grupo], "Puedes cambiarlo cuando quieras en Ajustes.", "Continuar", "Ahora no");
  $("d-si").onclick = () => void intentar(async () => {
    prefs = await invoke<Preferencias>("recordar_permisos", { valor: elige });
    dialogo.close();
    await invoke("pedir_permisos", { ids: faltan.map((c) => c.id) });
    await accion();
  });
}
const PERSONALES = ["escritorio", "documentos", "descargas"];

/** Vuelve a analizar solo si ya había una lista: nada se analiza sin pedirlo. */
async function repetir(): Promise<void> {
  if (apps.length) void intentar(listarApps);
  if (buscado) void intentar(buscarArchivos);
  if (yBuscado) void intentar(buscarProyectos);
  if (uBuscado) void intentar(buscarDuplicados);
  if (oBuscado) void intentar(buscarRestos);
  if (caches.length) await analizar();
}

function contarProteccion(p: Protegido): void {
  prefs = p.preferencias;
  pintarAjustes();
  abrir(`«${p.nombre}» está protegida`,
    p.cubre.length ? "CleanBOX tampoco tocará lo suyo en estas cachés:" : "Ahora mismo ninguna caché de la lista es suya. Si aparece alguna con ese nombre, tampoco se tocará.",
    p.cubre.map((n) => dato(n, "")), "", null, "Entendido");
  void intentar(repetir);
}

const dialogo = $<HTMLDialogElement>("dialogo");
/** Lo que hay que rehacer en el diálogo abierto si cambias entre Papelera y definitivo. */
let alCambiar: (() => void) | null = null;

function abrir(titulo: string, texto: string, filas: HTMLElement[], nota: string, si: string | null, no: string, casilla = ""): void {
  $("d-titulo").textContent = titulo;
  $("d-texto").textContent = texto;
  $("d-lista").replaceChildren(...filas);
  $("d-nota").textContent = nota;
  $("d-no").textContent = no;
  $("d-no").hidden = false;
  $("d-casilla").hidden = !casilla;
  $("d-oktxt").textContent = casilla;
  $<HTMLInputElement>("d-ok").checked = false;
  const b = $<HTMLButtonElement>("d-si");
  b.hidden = !si;
  b.textContent = si ?? "";
  b.className = "principal";
  $("d-modo").hidden = true;
  $("d-rueda").hidden = true;
  alCambiar = null;
  if (!dialogo.open) dialogo.showModal();
  $("d-no").focus();
}

/** Aviso con rueda mientras se maneja el iPhone. No se cierra con Escape: solo con Parar o al terminar. */
function esperar(titulo: string, texto: string, parar: () => void): { di(t: string): void; fin(): void } {
  abrir(titulo, texto, [], "", "Parar", "");
  $("d-rueda").hidden = false;
  $("d-no").hidden = true;
  const b = $("d-si");
  b.className = "";
  b.onclick = () => { b.textContent = "Parando…"; b.onclick = null; parar(); };
  b.focus();
  limpiando = true;
  return {
    di: (t) => { if (limpiando) $("d-texto").textContent = t; },
    fin: () => { limpiando = false; $("d-rueda").hidden = true; dialogo.close(); },
  };
}

/** Falso si hay casilla y no está marcada; en ese caso lo dice. */
function aceptado(): boolean {
  if ($("d-casilla").hidden || $<HTMLInputElement>("d-ok").checked) return true;
  $("d-nota").textContent = "Marca la casilla para continuar.";
  return false;
}

function avisar(titulo: string, texto: string): void {
  abrir(titulo, texto, [], "", null, "Cerrar");
}

async function revisar(): Promise<void> {
  const ids = elegidas().map((c) => c.id);
  const xs = await invoke<Previsto[]>("preparar", { ids });
  const van = xs.filter((x) => !x.impedimento);
  const filas = xs.map((x) => {
    const d = dato(x.nombre, x.impedimento ? "" : x.explicacion, nodo("span", "tam", x.impedimento ? "–" : tam(x.bytes)));
    if (x.impedimento) d.firstElementChild!.append(nodo("span", "ojo", x.impedimento));
    return d;
  });
  const b = $<HTMLButtonElement>("d-si");
  if (!van.length) {
    abrir("Ahora no se puede limpiar nada", "Resuelve lo que indica cada una y vuelve a comprobarlo.", filas, "", "Volver a comprobar", "Cancelar");
    b.onclick = () => void intentar(revisar);
    return;
  }
  const borra = modo === "definitivo";
  abrir(
    borra ? `¿Eliminar ${tam(total(van))} del todo?` : `¿Mover ${tam(total(van))} a la ${PAPELERA}?`,
    borra ? `No pasará por la ${PAPELERA} y no se puede deshacer.` : `Seguirán ocupando hasta que vacíes la ${PAPELERA}. Las cachés se crean de nuevo solas: para ganar espacio ya, elige «Eliminar del todo».`,
    filas, van.length < xs.length ? "Lo que no se puede limpiar ahora se queda como está." : "",
    borra ? "Eliminar del todo" : `Mover a la ${PAPELERA}`, "Cancelar",
    borra && van.some((x) => x.riesgo) ? "Entiendo que puedo perder datos y que no los podré recuperar" : "");
  b.classList.toggle("peligro", borra);
  const como = modo;
  b.onclick = () => { if (aceptado()) void intentar(() => limpiar(ids, como, xs.length)); };
}

let limpiando = false;

function limpiar(ids: string[], como: Modo, cuantas: number): Promise<void> {
  return ejecutar("limpiar_caches", { ids, modo: como }, cuantas, () => void analizar());
}

/** Lanza un borrado ya confirmado, enseña cómo va y su resultado. */
async function ejecutar(orden: string, datos: object, cuantas: number, despues: () => void, parar?: () => void): Promise<void> {
  if (limpiando) return;
  limpiando = true;
  const desinstala = enWindows && orden === "desinstalar_app";
  $("d-titulo").textContent = desinstala ? "Desinstalando…" : "Limpiando…";
  $("d-texto").textContent = desinstala ? "Sigue los pasos del desinstalador, que se abre en otra ventana. No cierres CleanBOX." : "No cierres CleanBOX.";
  $("d-nota").textContent = `0 de ${cuantas}`;
  $("d-lista").replaceChildren();
  const entiendo = $<HTMLInputElement>("d-ok").checked;
  $("d-si").hidden = $("d-no").hidden = $("d-casilla").hidden = $("d-modo").hidden = true;
  if (parar) {
    $("d-titulo").textContent = "No toques el iPhone";
    $("d-texto").textContent = "Empezando a limpiar…";
    $("d-rueda").hidden = false;
    const b = $<HTMLButtonElement>("d-si");
    b.hidden = false;
    b.textContent = "Parar";
    b.className = "";
    b.onclick = () => { b.textContent = "Parando…"; b.onclick = null; parar(); };
  }
  let n = 0;
  const canal = new Channel<Hecho>();
  canal.onmessage = () => { n += 1; if (limpiando) $("d-nota").textContent = `${n} de ${cuantas}`; };
  try {
    const l = await invoke<Limpieza>(orden, { ...datos, entiendo, canal });
    limpiando = false;
    resultado(l);
  } finally {
    limpiando = false;
    // También si falla: lo que ya se quitó tiene que verse.
    historial = (await invoke<Inicio>("inicio")).historial;
    pintarAjustes();
    void leerEspacio().catch(() => undefined);
    despues();
  }
}

function resultadoIphone(l: Limpieza): void {
  const bien = l.hechos.filter((h) => h.estado === "hecho");
  const suma = total(bien);
  const gb = (n: number): string => `${numero.format(n / 1e9)} GB`;
  abrir(bien.length ? `${tam(suma)} eliminados del iPhone` : "No se ha quitado nada",
    !l.libre_antes ? (l.libre_despues ? `Espacio libre en el iPhone: ${gb(l.libre_despues)}.` : "") : `Espacio libre en el iPhone: antes ${gb(l.libre_antes)}, ahora ${gb(l.libre_despues)}.`,
    l.hechos.map((h) => {
      const d = dato(h.nombre, h.estado === "hecho" ? "Hecho" : "Sin quitar. ", nodo("span", "tam", h.bytes ? tam(h.bytes) : "–"));
      if (h.motivo) d.firstElementChild!.append(nodo("span", "ojo", h.motivo));
      return d;
    }),
    bien.length && l.libre_antes && l.libre_despues - l.libre_antes < suma / 2 ? "El espacio libre ha subido menos de lo esperado. El iPhone puede tardar un rato en contarlo." : "", null, "Cerrar");
}

function resultado(l: Limpieza): void {
  if (l.iphone) return resultadoIphone(l);
  if (enWindows && l.tipo === "apps") return resultadoApp(l);
  const suma = total(l.hechos);
  const papelera = l.modo === "papelera";
  const copias = l.tipo === "copias";
  const idas = l.hechos.filter((h) => h.estado !== "omitido").length;
  const filas = l.hechos.map((h) => {
    const d = dato(copias ? fecha(h.nombre) : h.nombre, h.estado === "hecho" ? (papelera ? `En la ${PAPELERA}` : copias ? "Borrada" : "Eliminado") : h.estado === "parcial" ? "Solo una parte. " : "Sin tocar. ", nodo("span", "tam", h.bytes ? tam(h.bytes) : "–"));
    if (h.motivo) d.firstElementChild!.append(nodo("span", "ojo", h.motivo));
    return d;
  });
  const falla = l.hechos.find((h) => h.estado === "omitido");
  const nota = l.tipo === "virus" ? (papelera && idas ? `Vacía la ${PAPELERA} para eliminarlo del todo. Ahora vuelvo a buscar.` : "Ahora vuelvo a buscar.") : copias && falla?.motivo?.includes("en uso")
    ? "No necesitas permisos ni Terminal: basta con reiniciar."
    : copias && falla
    ? `Si macOS pide permisos de administrador, puedes borrarla tú desde Terminal con: sudo tmutil deletelocalsnapshots ${falla.nombre}`
    : l.tipo === "apps" && falla
      ? enWindows ? "" : "Si macOS no te deja, abre Ajustes del Sistema → Privacidad y seguridad → Gestión de apps y activa CleanBOX."
      : !suma || copias ? "" : papelera
        ? `El espacio libre no cambia hasta que vacíes la ${PAPELERA}.${l.hechos.some((h) => h.idas?.length) ? " Mientras tanto, puedes devolverlo desde Historial." : enWindows ? " Mientras tanto, puedes restaurarlo desde ella." : ""}`
        : l.libre_despues - l.libre_antes < suma / 2 ? `El espacio libre ha subido menos de lo esperado. ${segun("Pueden retenerlo las copias de Time Machine.", "Puede que algún programa siga usando esos archivos.")}` : "";
  const vaciada = l.tipo === "papelera" && l.hechos.some((h) => h.nombre === "Papelera" || h.nombre === PAPELERA);
  const titulo = vaciada && idas ? `${PAPELERA} vaciada` : !idas ? "No se ha quitado nada" : copias ? `${idas} ${idas === 1 ? "copia borrada" : "copias borradas"}${suma ? ` · ${tam(suma)}` : ""}` : l.tipo === "virus" ? `${idas} ${idas === 1 ? "elemento quitado" : "elementos quitados"}` : `${tam(suma)} ${papelera ? `en la ${PAPELERA}` : "eliminados"}`;
  abrir(titulo, `Espacio libre ${otros.length ? "entre todos los discos" : "real"}: antes ${numero.format(l.libre_antes / 1e9)} GB, ahora ${numero.format(l.libre_despues / 1e9)} GB.`, filas, nota, papelera && idas ? `Ver ${PAPELERA}` : null, "Cerrar");
  $("d-si").onclick = () => { dialogo.close(); ver("papelera"); };
}

function pintar(): void {
  const partes: HTMLElement[] = [];
  for (const [g, titulo] of GRUPOS) {
    const xs = caches.filter((c) => c.grupo === g).sort((a, b) => b.bytes - a.bytes);
    if (!xs.length) continue;
    const caja = nodo("div", "grupo");
    caja.append(...xs.map(fila));
    partes.push(nodo("h2", "", titulo), caja);
  }
  $("lista").replaceChildren(...partes);
  $("seguro").textContent = tam(total(caches.filter((c) => c.grupo === "segura" && !c.protegida)));
  sumar();
}

// ---------- Papelera

let enPapelera: EnPapelera[] | null = null;
const bMarcados = new Set<string>();
const bElegidos = (): EnPapelera[] => (enPapelera ?? []).filter((x) => bMarcados.has(x.id));
let bCuantos = 200;

async function verPapelera(): Promise<void> {
  enPapelera = await invoke<EnPapelera[] | null>("ver_papelera");
  pintarPapelera();
}

function pintarPapelera(): void {
  const xs = enPapelera;
  // Solo queda marcado lo que sigue dentro y a la vista.
  const visibles = new Set((xs ?? []).slice(0, bCuantos).map((x) => x.id));
  for (const id of bMarcados) if (!visibles.has(id)) bMarcados.delete(id);
  $("b-titulo").textContent = xs ? (xs.length ? `${tam(total(xs))} en ${xs.length} ${xs.length === 1 ? "elemento" : "elementos"}` : "Está vacía") : "No sé cuánto ocupa";
  $("b-texto").textContent = xs
    ? (xs.length ? `Marca lo que quieras eliminar o vacíala entera. Para recuperar algo, ábrela en ${FINDER}.` : segun("No hay nada que vaciar en este Mac.", "No hay nada que vaciar en este equipo."))
    : segun("Para verla y elegir qué eliminar, macOS exige «Acceso total al disco». Sin él, solo puedes vaciarla entera.", "Windows no me ha dejado ver lo que hay dentro. Puedes abrirla en el Explorador o vaciarla entera.");
  $("b-acceso").hidden = !!xs;
  $<HTMLButtonElement>("b-vaciar").disabled = !!xs && !xs.length;
  $("b-pie").hidden = !xs?.length;
  $("b-lista").replaceChildren(...(xs?.length ? [nodo("h2", "", "Lo que hay dentro"), caja(xs.slice(0, bCuantos).map((x, n) => {
    const f = marcable(`b-${n}`, x, "", [], x.bytes, bMarcados, sumarPapelera);
    f.querySelector("button")!.remove();
    return f;
  }), "")] : []));
  if (xs && xs.length > bCuantos) $("b-lista").append(boton(`Ver más (${xs.length - bCuantos})`, "mas", "Ver más elementos", () => { bCuantos += 200; pintarPapelera(); }));
  sumarPapelera();
}

function sumarPapelera(): void {
  $("b-suma").textContent = tam(total(bElegidos()));
  $<HTMLButtonElement>("b-quitar").disabled = !bMarcados.size;
}

function quitarDePapelera(): void {
  const xs = bElegidos();
  abrir(`¿Eliminar ${xs.length === 1 ? `«${xs[0]!.nombre}»` : `${xs.length} elementos`} para siempre?`, `Se liberan unos ${tam(total(xs))}. Lo demás se queda en la ${PAPELERA}.`,
    xs.map((x) => dato(x.nombre, "", nodo("span", "tam", tam(x.bytes)))), "", "Eliminar", "Cancelar", "Entiendo que no lo podré recuperar");
  const b = $("d-si");
  b.classList.add("peligro");
  b.onclick = () => { if (aceptado()) void intentar(() => ejecutar("quitar_de_papelera", { ids: xs.map((x) => x.id) }, xs.length, () => void intentar(verPapelera))); };
}

function pedirVaciar(): void {
  const xs = enPapelera;
  abrir(xs ? `¿Vaciar la ${PAPELERA} y borrar ${tam(total(xs))}?` : `¿Vaciar la ${PAPELERA}?`,
    `Se borra todo lo que hay dentro, también lo que no ha puesto CleanBOX${xs?.some((x) => x.protegida) ? " y lo que tienes protegido" : ""}. Después no se puede recuperar.`,
    (xs ?? []).slice(0, 100).map((x) => dato(x.nombre, "", nodo("span", "tam", tam(x.bytes)))),
    segun("Lo hace Finder, así que también vacía la de los discos conectados. La primera vez, macOS te preguntará si CleanBOX puede controlarlo.", "Lo hace Windows, así que también vacía la de los demás discos conectados."),
    `Vaciar ${PAPELERA}`, "Cancelar", "Entiendo que no podré recuperar nada");
  const b = $("d-si");
  b.classList.add("peligro");
  b.onclick = () => { if (aceptado()) void intentar(() => ejecutar("vaciar_papelera", {}, 1, () => void intentar(verPapelera))); };
}

// ---------- Archivos grandes

let archivos: Archivo[] = [];
let buscado = false;
let minimo = 100;
let cuantos = 200;
/** Días sin usar que se piden, y por qué se ordenan. */
let diasSin = 0;
let porFila = "bytes";
const aMarcados = new Set<string>();

const NUBE = segun("Está en iCloud: también se quitará de tus otros dispositivos.", "Está en la nube: también se quitará de tus otros dispositivos.");
const dia = (t: number): string => new Date(t * 1000).toLocaleDateString("es-ES", { day: "numeric", month: "short", year: "numeric" });

/** Una fila con casilla, o con candado si está protegida, y su botón de Finder. */
function marcable(id: string, x: { id: string; nombre: string; protegida: string | null }, texto: string, ojos: string[], bytes: number | null, marcados: Set<string>, cambia: (i: HTMLInputElement) => void): HTMLElement {
  const f = nodo("div", `cache${x.protegida ? " guardada" : ""}`);
  const l = document.createElement("label");
  l.append(nodo("b", "", x.nombre), nodo("span", "", texto), ...[x.protegida ?? "", ...ojos].filter(Boolean).map((o) => nodo("span", "ojo", o)));
  if (x.protegida) f.append(icono(CANDADO));
  else {
    const i = document.createElement("input");
    i.type = "checkbox";
    i.id = l.htmlFor = id;
    i.checked = marcados.has(x.id);
    i.onchange = () => { if (i.checked) marcados.add(x.id); else marcados.delete(x.id); cambia(i); };
    f.append(i);
  }
  f.append(l);
  if (bytes !== null) f.append(nodo("span", "tam", tam(bytes)));
  f.append(boton(`Ver en ${FINDER}`, "excluir", `Ver ${x.nombre} en ${FINDER}`, () => void intentar(() => invoke("ver_en_finder", { id: x.id }))));
  return f;
}

/** Carpetas que macOS no dejó mirar en cada búsqueda, por su botón. */
const sinMirar: Record<string, string[]> = {};

/** Desactiva el botón mientras busca y cuenta lo que macOS no deja mirar. */
async function buscando(id: string, estado: string, normal: string, f: () => Promise<string[]>, pinta: () => void): Promise<void> {
  const b = $<HTMLButtonElement>(id);
  if (b.disabled) return;
  const antes = b.textContent;
  b.disabled = true;
  b.textContent = "Buscando…";
  pintarResumen();
  try {
    const no = await f();
    sinMirar[id] = no;
    $(estado).textContent = no.length ? `${SISTEMA} no deja mirar en ${no.join(", ")}.${segun(" Puedes cambiarlo en Ajustes.", "")}` : normal;
    if (no.length && !enWindows) $(estado).append(" ", boton("Ver permisos", "excluir", "Ver los permisos en Ajustes", () => ver("ajustes")));
  } finally {
    b.disabled = false;
    b.textContent = antes;
    pintarResumen();
    pinta();
  }
}

/** Pide confirmar lo marcado y lo quita. */
function confirmar(orden: string, ids: string[], cuantas: number, bytes: number, filas: HTMLElement[], texto: string, entiende: string, despues: () => void): void {
  const borra = modo === "definitivo";
  const como = modo;
  abrir(borra ? `¿Eliminar ${tam(bytes)} del todo?` : `¿Mover ${tam(bytes)} a la ${PAPELERA}?`,
    `${texto} ${borra ? `No pasarán por la ${PAPELERA} y no se puede deshacer.` : `El espacio se libera cuando vacíes la ${PAPELERA}.`}`.trim(),
    filas, "", borra ? "Eliminar del todo" : `Mover a la ${PAPELERA}`, "Cancelar", borra ? entiende : "");
  const b = $("d-si");
  b.classList.toggle("peligro", borra);
  b.onclick = () => { if (aceptado()) void intentar(() => ejecutar(orden, { ids, modo: como }, cuantas, despues)); };
}

function pintarArchivos(): void {
  const xs = archivos.filter((a) => a.bytes >= minimo * 1e6 && (!diasSin || Date.now() / 1000 - a.ultimo > diasSin * 86400)).sort((a, b) => (porFila === "uso" ? a.ultimo - b.ultimo : 0) || b.bytes - a.bytes);
  // Lo que deja de verse se desmarca: nunca se quita algo que no está a la vista.
  const visibles = new Set(xs.slice(0, cuantos).map((a) => a.id));
  for (const id of aMarcados) if (!visibles.has(id)) aMarcados.delete(id);
  const filas = xs.slice(0, cuantos).map((a, n) => marcable(`a-${n}`, a, `${a.donde} · ${a.abierto ? `Último uso: ${dia(Math.max(a.abierto, a.modificado))}` : `Sin fecha de uso, guardado el ${dia(a.ultimo)}`}`, [
    a.biblioteca ? "Es una biblioteca entera: dentro están todas sus fotos, canciones o vídeos." : "", a.nube ? NUBE : ""], a.bytes, aMarcados, sumarArchivos));
  const lista = caja(filas, buscado ? (diasSin ? "Ningún archivo cumple esos filtros." : "No hay archivos de este tamaño.") : segun("Pulsa Buscar. macOS puede pedirte permiso para mirar en cada carpeta.", "Pulsa Buscar. Solo mira y no cambia nada."));
  $("a-lista").replaceChildren(lista);
  if (xs.length > cuantos) $("a-lista").append(boton(`Ver más (${xs.length - cuantos})`, "mas", "Ver más archivos", () => { cuantos += 200; pintarArchivos(); }));
  for (const b of document.querySelectorAll<HTMLElement>("[data-min]")) b.setAttribute("aria-pressed", String(Number(b.dataset.min) === minimo));
  for (const b of document.querySelectorAll<HTMLElement>("[data-hace]")) b.setAttribute("aria-pressed", String(Number(b.dataset.hace) === diasSin));
  for (const b of document.querySelectorAll<HTMLElement>("[data-fila]")) b.setAttribute("aria-pressed", String(b.dataset.fila === porFila));
  sumarArchivos();
}

const aElegidos = (): Archivo[] => archivos.filter((a) => aMarcados.has(a.id));

function sumarArchivos(): void {
  $("a-suma").textContent = tam(total(aElegidos()));
  $<HTMLButtonElement>("a-quitar").disabled = !aMarcados.size;
}

function buscarArchivos(): Promise<void> {
  aMarcados.clear();
  return buscando("a-buscar", "a-estado", "Nada sale marcado: son tus archivos. Elige solo lo que ya no necesites.", async () => {
    const r = await invoke<{ archivos: Archivo[]; sin_permiso: string[] }>("buscar_archivos");
    archivos = r.archivos;
    buscado = true;
    return r.sin_permiso;
  }, pintarArchivos);
}

function revisarArchivos(): void {
  const xs = aElegidos();
  confirmar("quitar_archivos", xs.map((a) => a.id), xs.length, total(xs),
    xs.map((a) => dato(a.nombre, a.nube ? `${a.donde} · También se quita de ${segun("iCloud", "la nube")}` : a.donde, nodo("span", "tam", tam(a.bytes)))),
    "Son archivos tuyos.", "Entiendo que no podré recuperar estos archivos", () => void intentar(buscarArchivos));
}

// ---------- Proyectos

let proyectos: Proyecto[] = [];
let yBuscado = false;
const yMarcados = new Set<string>();
const yElegidos = (): Proyecto[] => proyectos.filter((p) => yMarcados.has(p.id));

function sumarProyectos(): void {
  $("y-suma").textContent = tam(total(yElegidos()));
  $<HTMLButtonElement>("y-quitar").disabled = !yMarcados.size;
}

function pintarProyectos(): void {
  $("y-lista").replaceChildren(caja(proyectos.map((p, n) => marcable(`y-${n}`, p,
    `${p.donde} · Último cambio tuyo: ${dia(p.tocado)}`, p.avisos, p.bytes, yMarcados, sumarProyectos)).map((f, n) => {
    const que = nodo("span", "que", `${new Intl.ListFormat("es").format(proyectos[n].carpetas)}: ${proyectos[n].explica.join(" ").replace(/^./, (c) => c.toLowerCase())}`);
    f.querySelector("label b")!.after(que);
    return f;
  }), yBuscado ? "No hay carpetas de este tipo que ocupen algo." : "Pulsa Buscar. Solo salen carpetas que tienen al lado lo necesario para crearlas de nuevo."));
  sumarProyectos();
}

function buscarProyectos(): Promise<void> {
  yMarcados.clear();
  return buscando("y-buscar", "y-estado", "Nada sale marcado. Empieza por los proyectos que hace tiempo que no tocas.", async () => {
    const r = await invoke<{ proyectos: Proyecto[]; sin_permiso: string[] }>("buscar_proyectos");
    proyectos = r.proyectos;
    yBuscado = true;
    return r.sin_permiso;
  }, pintarProyectos);
}

function revisarProyectos(): void {
  const xs = yElegidos();
  confirmar("quitar_proyectos", xs.map((p) => p.id), xs.reduce((a, p) => a + p.carpetas.length, 0), total(xs), xs.map((p) => {
    const d = dato(p.nombre, `Se quita: ${p.carpetas.join(", ")}`, nodo("span", "tam", tam(p.bytes)));
    d.firstElementChild!.append(...p.avisos.map((a) => nodo("span", "ojo", ` ${a}`)));
    return d;
  }), "Tu código se queda. Tendrás que instalar o compilar de nuevo para usar estos proyectos.", "Entiendo que tendré que volver a crear estas carpetas", () => void intentar(buscarProyectos));
}

// ---------- Duplicados

let repetidos: Repetido[] = [];
let uBuscado = false;
let uCuantos = 100;
const uMarcados = new Set<string>();

/** Las que comparten disco no liberan nada, salvo que se vayan todas las de ese sitio. */
const libera = (g: Repetido): number => {
  const fuera = g.copias.filter((c) => uMarcados.has(c.id));
  const juntas = g.copias.filter((c) => c.comparte);
  const solas = fuera.filter((c) => !c.comparte).length;
  return g.bytes * (solas + (juntas.length > 0 && juntas.every((c) => uMarcados.has(c.id)) ? 1 : 0));
};

function sumarDuplicados(): void {
  $("u-suma").textContent = tam(repetidos.reduce((a, g) => a + libera(g), 0));
  $<HTMLButtonElement>("u-quitar").disabled = !uMarcados.size;
}

function pintarDuplicados(): void {
  const cajas = repetidos.slice(0, uCuantos).map((g, n) => {
    const c = nodo("div", "grupo");
    const sobran = g.copias.slice(1).filter((x) => !x.protegida);
    const todas = sobran.length > 0 && sobran.every((x) => uMarcados.has(x.id));
    const cabeza = dato(`${g.copias.length} copias de ${tam(g.bytes)}`, g.sobra ? `Dejando una se liberan ${tam(g.sobra)}.` : `${SISTEMA} solo las guarda una vez: quitar copias no libera espacio.`);
    cabeza.classList.add("titulo");
    if (sobran.length) cabeza.append(boton(todas ? "Desmarcar" : "Dejar una", "excluir", `${todas ? "Desmarcar las copias" : "Marcar todas menos una"} de ${g.copias[0].nombre}`, () => {
      uMarcados.delete(g.copias[0].id);
      for (const x of sobran) if (todas) uMarcados.delete(x.id); else uMarcados.add(x.id);
      pintarDuplicados();
    }));
    c.append(cabeza, ...g.copias.map((x, k) => marcable(`u-${n}-${k}`, x, `${x.donde} · Cambiado el ${dia(x.modificado)}`, [x.nube ? NUBE : ""], null, uMarcados, (i) => {
      if (g.copias.every((y) => uMarcados.has(y.id))) {
        uMarcados.delete(x.id);
        i.checked = false;
        $("u-estado").textContent = `Tiene que quedar al menos una copia de «${x.nombre}».`;
      }
      sumarDuplicados();
    })));
    return c;
  });
  $("u-lista").replaceChildren(...(cajas.length ? cajas : [caja([], uBuscado ? "No tienes archivos repetidos de más de 1 MB." : "Pulsa Buscar. Lo de dentro de tus proyectos y apps no cuenta: ahí se repite a propósito.")]));
  if (repetidos.length > uCuantos) $("u-lista").append(boton(`Ver más (${repetidos.length - uCuantos})`, "mas", "Ver más duplicados", () => { uCuantos += 100; pintarDuplicados(); }));
  sumarDuplicados();
}

function buscarDuplicados(): Promise<void> {
  uMarcados.clear();
  return buscando("u-buscar", "u-estado", "Son idénticos de principio a fin. Mira dónde está cada uno antes de elegir.", async () => {
    const r = await invoke<{ grupos: Repetido[]; sin_permiso: string[] }>("buscar_duplicados");
    repetidos = r.grupos;
    uBuscado = true;
    return r.sin_permiso;
  }, pintarDuplicados);
}

function revisarDuplicados(): void {
  const xs = repetidos.flatMap((g) => g.copias.filter((c) => uMarcados.has(c.id)).map((c) => ({ c, queda: g.copias.find((o) => !uMarcados.has(o.id))! })));
  confirmar("quitar_duplicados", xs.map((x) => x.c.id), xs.length, repetidos.reduce((a, g) => a + libera(g), 0),
    xs.map((x) => dato(x.c.nombre, `${x.c.donde} · Se queda la de ${x.queda.donde}`)),
    "De cada archivo queda al menos una copia.", "Entiendo que estas copias no se pueden recuperar", () => void intentar(buscarDuplicados));
}

// ---------- Mapa del disco

let vista: Vista | null = null;
let crece: Crece | null = null;

/** Solo en "Este Mac": qué carpetas han engordado desde otro día. */
function pintarCrece(): void {
  const c = crece;
  if (!c || !vista || vista.camino.length > 1) { $("m-crece").replaceChildren(); return; }
  const titulo = c.desde ? `Lo que ha crecido desde el ${new Date(c.desde * 1000).toLocaleString("es-ES", { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" })}` : "Lo que ha crecido";
  $("m-crece").replaceChildren(nodo("h2", "", titulo), caja(c.trozos.map((t) => {
    const d = dato(t.nombre, [t.donde, t.explica].filter(Boolean).join(" · "), nodo("span", "tam", `+${tam(t.mas)}`));
    if (t.seccion) d.append(boton("Limpiar", "excluir", `Ir a la sección que limpia ${t.nombre}`, () => ver(t.seccion)));
    d.append(boton(`Ver en ${FINDER}`, "excluir", `Ver ${t.nombre} en ${FINDER}`, () => void intentar(() => invoke("ver_en_finder", { id: t.id }))));
    return d;
  }), c.desde ? "Ninguna carpeta ha crecido más de 200 MB." : "Ya he apuntado cómo está hoy. La próxima vez que mires te diré qué ha engordado."), nodo("h2", "", "Todo lo que ocupa"));
}

/** Reparte el rectángulo en trozos lo más cuadrados posible, de mayor a menor. */
function repartir(ns: number[], w: number, h: number): [number, number, number, number][] {
  const suma = ns.reduce((a, b) => a + b, 0);
  const area = ns.map((n) => (n / suma) * w * h);
  const sale: [number, number, number, number][] = [];
  let [x, y, i] = [0, 0, 0];
  while (i < area.length) {
    const lado = Math.min(w - x, h - y);
    let j = i;
    let fila = 0;
    let peor = Infinity;
    while (j < area.length) {
      const s = fila + area[j];
      const p = Math.max((lado * lado * area[i]) / (s * s), (s * s) / (lado * lado * area[j]));
      if (p > peor) break;
      [peor, fila, j] = [p, s, j + 1];
    }
    const ancho = fila / lado;
    const alto = h - y <= w - x;
    let d = 0;
    for (; i < j; i++) {
      const l = area[i] / ancho;
      sale.push(alto ? [x, y + d, ancho, l] : [x + d, y, l, ancho]);
      d += l;
    }
    if (alto) x += ancho; else y += ancho;
  }
  return sale;
}

function pintarMapa(): void {
  const m = $("m-mapa");
  $("m-camino").hidden = m.hidden = !vista;
  if (!vista) { $("m-lista").replaceChildren(caja([], "Pulsa Mirar. Tarda unos segundos y solo lee tamaños.")); return; }
  const v = vista;
  $("m-camino").replaceChildren(...v.camino.map(([id, n], k) => {
    const b = boton(n, "excluir", `Ir a ${n}`, () => void intentar(() => entrar(id)));
    if (k === v.camino.length - 1) b.setAttribute("aria-current", "page");
    return b;
  }));
  const xs = v.trozos.filter((t) => t.bytes > v.bytes / 250).sort((a, b) => b.bytes - a.bytes);
  const [w, h] = [m.clientWidth, m.clientHeight];
  m.replaceChildren(...(xs.length && w ? repartir(xs.map((t) => t.bytes), w, h) : []).map(([x, y, a, b], k) => {
    const t = xs[k];
    const e = boton("", "trozo", `${t.nombre}, ${tam(t.bytes)}`, () => void intentar(() => entrar(t.id)));
    e.disabled = !t.dentro;
    e.title = `${t.nombre} · ${tam(t.bytes)}`;
    e.style.left = `${x + 2}px`;
    e.style.top = `${y + 2}px`;
    e.style.width = `${Math.max(2, a - 4)}px`;
    e.style.height = `${Math.max(2, b - 4)}px`;
    if (a > 76 && b > 46) e.append(nodo("b", "", t.nombre), nodo("span", "", tam(t.bytes)));
    return e;
  }));
  pintarCrece();
  $("m-lista").replaceChildren(caja(v.trozos.map((t) => {
    const d = dato(t.nombre, t.sin_medir ? `Sin medir: ${segun("macOS pide permiso para mirar aquí", "Windows no deja mirar aquí")}. ${t.explica}` : t.explica, nodo("span", "tam", t.sin_medir ? "–" : tam(t.bytes)));
    if (t.sin_medir && !enWindows) d.append(boton("Permisos", "excluir", `Ver los permisos para ${t.nombre}`, () => ver("ajustes")));
    if (t.seccion) d.append(boton("Limpiar", "excluir", `Ir a la sección que limpia ${t.nombre}`, () => ver(t.seccion)));
    if (t.id) d.append(boton(`Ver en ${FINDER}`, "excluir", `Ver ${t.nombre} en ${FINDER}`, () => void intentar(() => invoke("ver_en_finder", { id: t.id }))));
    if (t.dentro) d.append(boton("Entrar", "excluir", `Entrar en ${t.nombre}`, () => void intentar(() => entrar(t.id))));
    return d;
  }), "Aquí no hay nada que ocupe más de 20 MB."));
}

async function entrar(id: string): Promise<void> {
  vista = await invoke<Vista>("ver_disco", { id });
  pintarMapa();
  document.querySelector("#v-mapa .desliza")!.scrollTop = 0;
}

async function mirarDisco(): Promise<void> {
  const b = $<HTMLButtonElement>("m-mirar");
  if (b.disabled) return;
  b.disabled = true;
  b.textContent = "Mirando…";
  const canal = new Channel<number>();
  canal.onmessage = (n) => { if (b.disabled) $("m-estado").textContent = `Llevo ${tam(n)}…`; };
  try {
    crece = await invoke<Crece>("mirar_disco", { canal });
    b.disabled = false;
    $("m-estado").textContent = "Pulsa una carpeta para ver qué hay dentro. Aquí no se borra nada.";
    await entrar("");
  } finally {
    b.disabled = false;
    b.textContent = "Mirar otra vez";
  }
}
new ResizeObserver(() => { if (vista && $("m-mapa").clientWidth) pintarMapa(); }).observe($("m-mapa"));

// ---------- Apps

let apps: Instalada[] = [];
/** Apps desplegadas y lo que se sabe de ellas. */
const detalles = new Map<string, Detalle>();
const abiertas = new Set<string>();

function detalle(a: Instalada, d: Detalle, id: string): HTMLElement {
  const c = nodo("div", "detalle");
  c.id = id;
  const l = document.createElement("dl");
  const pon = (t: string, v: string): void => { l.append(nodo("dt", "", t), nodo("dd", "", v)); };
  pon("Para qué sirve", a.para ?? "No tengo una explicación segura de esta app. Búscala antes de quitarla.");
  if (!a.para && d.tipo) pon("Se presenta como", d.tipo);
  pon("Último uso", d.ultimo_uso ? new Date(d.ultimo_uso * 1000).toLocaleDateString("es-ES", { day: "numeric", month: "long", year: "numeric" }) : `${SISTEMA} no lo tiene apuntado`);
  if (d.fabricante) pon("Fabricante", d.fabricante);
  if (d.version) pon("Versión", d.version);
  pon("Dónde está", d.donde);
  if (a.de_tienda) pon("De dónde viene", "Microsoft Store");
  if (a.avisos.length) pon("Antes de quitarla", a.avisos.join(" "));
  const b = nodo("div", "acciones");
  b.append(boton(`Ver en ${FINDER}`, "excluir", `Ver ${a.nombre} en ${FINDER}`, () => void intentar(() => invoke("ver_en_finder", { id: a.id }))),
    boton("Buscar en internet", "excluir", `Buscar ${a.nombre} en internet con tu navegador`, () => void intentar(() => invoke("buscar_app", { id: a.id }))));
  c.append(l, b);
  return c;
}

async function desplegar(a: Instalada): Promise<void> {
  if (abiertas.has(a.id)) abiertas.delete(a.id);
  else {
    if (!detalles.has(a.id)) detalles.set(a.id, await invoke<Detalle>("detalle_app", { id: a.id }));
    abiertas.add(a.id);
  }
  pintarApps();
  // La lista se vuelve a pintar: se devuelve el foco al mismo botón.
  [...document.querySelectorAll<HTMLElement>("#p-lista [aria-expanded]")].find((b) => b.dataset.app === a.id)?.focus();
}

let orden = "bytes";
let uso = "todas";

/** Las apps sin fecha tienen su propio filtro: no saberlo no significa que no se usen. */
function appsVisibles(): Instalada[] {
  const xs = apps.filter((a) => uso === "todas" || (uso === "nada" ? !a.ultimo_uso : !!a.ultimo_uso && Date.now() / 1000 - a.ultimo_uso > Number(uso) * 86400));
  const porNombre = (a: Instalada, b: Instalada): number => a.nombre.localeCompare(b.nombre, "es");
  return xs.sort((a, b) => (orden === "bytes" ? (b.bytes ?? 0) - (a.bytes ?? 0) : orden === "uso" ? (a.ultimo_uso ?? Infinity) - (b.ultimo_uso ?? Infinity) || 0 : 0) || porNombre(a, b));
}

function pintarApps(): void {
  for (const b of document.querySelectorAll<HTMLElement>("[data-uso]")) b.setAttribute("aria-pressed", String(b.dataset.uso === uso));
  for (const b of document.querySelectorAll<HTMLElement>("[data-orden]")) b.setAttribute("aria-pressed", String(b.dataset.orden === orden));
  const xs = appsVisibles();
  // Al medir se repinta varias veces: así no se mueve lo que estás leyendo.
  const alto = $("p-lista").scrollTop;
  $("p-lista").replaceChildren(caja(xs.flatMap((a, n) => {
    const f = nodo("div", `cache${a.protegida ? " guardada" : ""}`);
    const l = document.createElement("label");
    l.append(nodo("b", "", a.nombre), nodo("span", "", a.para ?? "No sé con seguridad para qué sirve"));
    l.append(nodo("span", "", `${a.ultimo_uso ? `Último uso: ${dia(a.ultimo_uso)}` : "Último uso: sin fecha"}${a.pide_admin ? " · Windows pedirá permiso para quitarla" : ""}`));
    if (a.protegida) l.append(nodo("span", "ojo", a.protegida));
    const d = abiertas.has(a.id) ? detalles.get(a.id) : undefined;
    const b = boton("Detalles", "excluir despliega", `Detalles de ${a.nombre}`, () => void intentar(() => desplegar(a)));
    b.append(icono(FLECHA));
    b.dataset.app = a.id;
    b.setAttribute("aria-expanded", String(!!d));
    b.setAttribute("aria-controls", `p-${n}`);
    f.append(l, nodo("span", "tam", a.bytes === undefined ? "…" : enWindows && !a.bytes ? "–" : tam(a.bytes)), b);
    if (a.protegida) f.append(boton("Ajustes", "excluir", `Ver en Ajustes quién protege ${a.nombre}`, () => ver("ajustes")));
    else f.append(boton("Desinstalar", "excluir quita", `Desinstalar ${a.nombre}`, () => void intentar(() => prepararApp(a.id))));
    return d ? [f, detalle(a, d, `p-${n}`)] : [f];
  }), apps.length ? "Ninguna app cumple ese filtro." : "No hay apps que se puedan quitar."));
  $("p-lista").scrollTop = alto;
}

async function listarApps(): Promise<void> {
  const b = $<HTMLButtonElement>("p-actualizar");
  if (b.disabled) return;
  b.disabled = true;
  try {
    const antes = new Map(apps.map((a) => [a.id, a.bytes]));
    apps = (await invoke<Instalada[]>("listar_apps")).map((a) => ({ ...a, bytes: antes.get(a.id) }));
    pintarApps();
    $("p-estado").textContent = "Midiendo lo que ocupa cada una…";
    const canal = new Channel<{ id: string; bytes: number }>();
    let pendiente = false;
    canal.onmessage = (t) => {
      const a = apps.find((x) => x.id === t.id);
      if (a) a.bytes = t.bytes;
      if (!pendiente) { pendiente = true; setTimeout(() => { pendiente = false; pintarApps(); }, 250); }
    };
    await invoke("medir_apps", { canal });
    // Windows no da el tamaño de todas: que no parezca que se siguen midiendo.
    if (enWindows) for (const a of apps) a.bytes ??= 0;
    pintarApps();
    $("p-estado").textContent = `${apps.length} apps. ${segun("Las que trae macOS no aparecen porque no se pueden quitar.", "Lo que es parte de Windows no aparece.")}`;
  } finally {
    b.disabled = false;
  }
}

async function prepararApp(id: string): Promise<void> {
  const p = await invoke<Preparada>("preparar_app", { id });
  if (p.impedimento) return avisar(`Ahora no se puede quitar ${p.nombre}`, p.impedimento);
  if (enWindows) return desinstalarEnWindows(id, p);
  if (p.existe && p.con_finder) {
    abrir(`Quita ${p.nombre} desde Finder`, "macOS pide tu contraseña para esta app, y CleanBOX nunca la usa. Arrástrala a la Papelera en Finder y vuelve aquí para quitar lo que deje.",
      p.avisos.map((a) => dato(a, "")), "", "Ver en Finder", "Cancelar");
    $("d-si").onclick = () => void intentar(async () => {
      await invoke("ver_en_finder", { id });
      $("d-nota").textContent = "Cuando la hayas quitado, pulsa el botón.";
      $("d-si").textContent = "Ya la he quitado";
      $("d-si").onclick = () => void intentar(async () => {
        const q = await invoke<Preparada>("preparar_app", { id });
        if (q.existe) $("d-nota").textContent = `${p.nombre} sigue en su sitio.`;
        else mostrarApp(id, q);
      });
    });
    return;
  }
  mostrarApp(id, p);
}

/** En Windows cada programa trae su desinstalador: CleanBOX solo lo abre. */
function desinstalarEnWindows(id: string, p: Preparada): void {
  if (!p.existe) {
    avisar(`${p.nombre} ya no está`, "No hay nada que desinstalar.");
    return void intentar(listarApps);
  }
  const a = apps.find((x) => x.id === id);
  abrir(`¿Desinstalar ${p.nombre}?`,
    a?.de_tienda ? "La quita Windows, como desde el menú Inicio. CleanBOX no borra su carpeta."
      : `Se abre el desinstalador del propio programa: sigue sus pasos. ${a?.pide_admin ? "Windows te pedirá permiso." : "Windows puede pedirte permiso."} Si deja algo guardado, podrás verlo en Restos de otras.`,
    [dato(p.nombre, "La app", nodo("span", "tam", p.bytes ? tam(p.bytes) : "–"))], p.avisos.join(" "), "Desinstalar", "Cancelar", "Entiendo que no se puede deshacer");
  const b = $("d-si");
  b.classList.add("peligro");
  b.onclick = () => { if (aceptado()) void intentar(() => ejecutar("desinstalar_app", { id }, 1, () => void intentar(listarApps))); };
}

function resultadoApp(l: Limpieza): void {
  const bien = l.hechos.length > 0 && l.hechos.every((h) => h.estado === "hecho");
  abrir(bien ? "App desinstalada" : "No se ha terminado de desinstalar",
    bien ? "Puede haber dejado carpetas con sus ajustes. Si quieres, las busco." : "Si su desinstalador sigue abierto, termínalo y pulsa Actualizar en Apps.",
    l.hechos.map((h) => dato(h.nombre, h.motivo ?? (h.estado === "hecho" ? "Desinstalada" : "Sigue instalada"))), "", bien ? "Buscar restos" : null, "Cerrar");
  $("d-si").onclick = () => { dialogo.close(); ver("restos"); void intentar(buscarRestos); };
}

function mostrarApp(id: string, p: Preparada): void {
  if (!p.existe && !p.restos.length) {
    avisar(`${p.nombre} ya no está`, "No ha dejado nada guardado con su nombre.");
    return void intentar(listarApps);
  }
  // Los datos salen sin marcar: pueden ser tuyos.
  const marcados = new Set(p.restos.filter((r) => !r.datos).map((r) => r.id));
  const filas = p.existe ? [dato(p.nombre, "La app", nodo("span", "tam", tam(p.bytes)))] : [];
  for (const r of p.restos) {
    const l = dato(r.donde, r.datos ? "" : "Se puede quitar sin perder datos.", nodo("span", "tam", tam(r.bytes)));
    if (r.datos) l.firstElementChild!.append(nodo("span", "ojo", "Puede tener datos o ajustes tuyos."));
    const fila = document.createElement("label");
    fila.className = "dato";
    const i = document.createElement("input");
    i.type = "checkbox";
    i.checked = marcados.has(r.id);
    i.onchange = () => { if (i.checked) marcados.add(r.id); else marcados.delete(r.id); };
    fila.append(i, ...l.childNodes);
    filas.push(fila);
  }
  const nota = [...p.avisos, ...(p.otra_copia ? ["Tienes otra copia de esta app: lo que guarda no se toca."] : [])].join(" ");
  const poner = (): void => {
    const borra = modo === "definitivo";
    abrir(p.existe ? `¿Desinstalar ${p.nombre}?` : `¿Quitar lo que ha dejado ${p.nombre}?`,
      p.restos.length ? "Marca lo que también quieres quitar." : "No he encontrado nada más guardado con su nombre.",
      filas, nota, borra ? "Eliminar del todo" : `Mover a la ${PAPELERA}`, "Cancelar", borra ? "Entiendo que no se puede deshacer" : "");
    $("d-modo").hidden = false;
    alCambiar = poner;
    const como = modo;
    const b = $("d-si");
    b.classList.toggle("peligro", borra);
    b.onclick = () => {
      if (!p.existe && !marcados.size) { $("d-nota").textContent = "No has marcado nada."; return; }
      if (aceptado()) void intentar(() => ejecutar("desinstalar_app", { id, restos: [...marcados], modo: como }, marcados.size + (p.existe ? 1 : 0), () => void intentar(listarApps)));
    };
  };
  poner();
}

// ---------- Restos de apps que ya no están

let huerfanos: Huerfano[] = [];
let oBuscado = false;
const oMarcados = new Set<string>();
const oElegidos = (): Huerfano[] => huerfanos.filter((h) => oMarcados.has(h.id));

function sumarRestos(): void {
  $("o-suma").textContent = tam(total(oElegidos()));
  $<HTMLButtonElement>("o-quitar").disabled = !oMarcados.size;
}

function pintarRestos(): void {
  $("o-lista").replaceChildren(caja(huerfanos.map((h, n) => {
    const reciente = Date.now() / 1000 - h.tocado < 30 * 86400;
    const f = marcable(`o-${n}`, h, `${enWindows ? "" : `${h.id} · `}${h.donde.length === 1 ? "1 carpeta o archivo" : `${h.donde.length} carpetas o archivos`} · Último cambio: ${dia(h.tocado)}`,
      [h.datos ? "Puede tener ajustes o datos tuyos de esa app." : "", reciente ? "Ha cambiado hace poco: quizá algo lo siga usando." : ""], h.bytes, oMarcados, sumarRestos);
    f.querySelector("label")!.title = h.donde.join("\n");
    f.querySelector("button")!.remove();
    return f;
  }), oBuscado ? segun("No he encontrado restos de apps borradas.", "No he encontrado restos. Solo reconozco los de programas que he visto instalados: lo que quitaste antes de tener CleanBOX no sale.") : segun("Pulsa Buscar. Solo salen los que no encajan con ninguna app instalada.", "Pulsa Buscar. Solo salen carpetas con el nombre exacto de un programa que ya no está.")));
  sumarRestos();
}

function buscarRestos(): Promise<void> {
  oMarcados.clear();
  return buscando("o-buscar", "o-estado", segun("Nada sale marcado. Si usas una app desde un disco externo, conéctalo antes de buscar.", "Nada sale marcado. En un juego, ahí pueden estar tus partidas guardadas."), async () => {
    huerfanos = await invoke<Huerfano[]>("buscar_restos");
    oBuscado = true;
    return [];
  }, pintarRestos);
}

function revisarRestos(): void {
  const xs = oElegidos();
  confirmar("quitar_restos", xs.map((h) => h.id), xs.reduce((a, h) => a + h.donde.length, 0), total(xs),
    xs.map((h) => dato(h.nombre, h.donde.join(", "), nodo("span", "tam", tam(h.bytes)))),
    "Si vuelves a instalar esas apps, empezarán de cero.", "Entiendo que no podré recuperar esos datos", () => void intentar(buscarRestos));
}

// ---------- Virus

let revision: Revision | null = null;
const xMarcados = new Set<string>();
const xElegidos = (): Amenaza[] => (revision?.lista ?? []).filter((a) => xMarcados.has(a.id));

function sumarVirus(): void {
  $("x-suma").textContent = `${xMarcados.size} ${xMarcados.size === 1 ? "marcado" : "marcados"}`;
  $<HTMLButtonElement>("x-quitar").disabled = !xMarcados.size;
}

/** En Windows busca Microsoft Defender: se enseña cómo está y se le pide el análisis. Con otro antivirus, se lleva a su ventana. */
function pintarDefensa(d: Defensa | null): void {
  const otro = d?.nombre && !/defender/i.test(d.nombre) ? d.nombre : null;
  const [titulo, texto] = otro
    ? [`Tu antivirus es ${otro}`, "Microsoft Defender suele quedarse en reposo cuando hay otro. Comprueba en Seguridad de Windows que esté al día."]
    : !d || d.activo === null
      ? ["No sé si Microsoft Defender está activo", "Windows no me lo ha dicho. Compruébalo en Seguridad de Windows."]
      : !d.activo
        ? ["Microsoft Defender está desactivado", "Este equipo puede estar sin protección. Actívalo en Seguridad de Windows."]
        : d.tiempo_real === false
          ? ["Microsoft Defender no vigila ahora mismo", "Está activo, pero su protección en tiempo real está apagada. Enciéndela en Seguridad de Windows."]
          : ["Microsoft Defender está activo", d.tiempo_real ? "Vigila los archivos en tiempo real. Pulsa Buscar para analizar ahora las zonas donde suelen estar los virus." : "No sé si su protección en tiempo real está encendida. Compruébalo en Seguridad de Windows."];
  $("x-buscar").hidden = !!otro || d?.activo === false;
  const t = nodo("article", "tarjeta consejo");
  const que = nodo("div");
  que.append(nodo("h2", "", titulo), nodo("p", "", texto));
  t.append(que, boton("Abrir Seguridad de Windows", "", "Abrir Seguridad de Windows", () => void intentar(() => invoke("abrir_seguridad"))));
  const fechaDe = (n: number | null): string => (n ? dia(n) : "No se sabe");
  $("x-lista").replaceChildren(t,
    ...(d && !otro && d.activo !== null ? [caja([dato("Último análisis", fechaDe(d.ultima)), dato("Última actualización", fechaDe(d.actualizado))], "")] : []),
    nodo("p", "pie", otro ? `De buscar virus se encarga ${otro}: ábrelo para analizar el equipo.` : "La búsqueda la hace Microsoft Defender, que también aparta lo que encuentra. CleanBOX solo se lo pide y te cuenta el resultado."));
}

async function verDefensa(): Promise<void> {
  pintarDefensa(await invoke<Defensa>("estado_defensa").catch(() => null));
}

/** Un análisis rápido de Microsoft Defender. Sigue aunque cambies de apartado. */
async function buscarConDefender(): Promise<void> {
  const b = $<HTMLButtonElement>("x-buscar");
  if (b.disabled) return;
  b.disabled = true;
  b.textContent = "Buscando…";
  $("x-estado").textContent = "Microsoft Defender está analizando el equipo. Suele tardar unos minutos y puedes seguir usando la app.";
  try {
    const n = await invoke<number>("analizar_defensa");
    $("x-estado").textContent = n ? `Microsoft Defender ha encontrado ${n} ${n === 1 ? "amenaza" : "amenazas"}. Mira qué ha hecho con ${n === 1 ? "ella" : "ellas"} en Seguridad de Windows.` : "Microsoft Defender ha terminado y no ha encontrado amenazas.";
  } catch (e) {
    $("x-estado").textContent = String(e);
  } finally {
    b.disabled = false;
    b.textContent = "Buscar";
    void verDefensa();
  }
}

function pintarVirus(): void {
  if (enWindows) { $("x-lista").replaceChildren(caja([], "Mirando cómo está tu antivirus…")); return; }
  const r = revision;
  if (!r) { $("x-lista").replaceChildren(caja([], "Pulsa Buscar. Suele tardar menos de un minuto y solo lee. Mientras busca, el Mac puede ir algo más lento.")); sumarVirus(); return; }
  const filas = (conocido: boolean): HTMLElement[] => r.lista.filter((a) => a.conocido === conocido).map((a, n) => {
    const f = marcable(`x-${conocido ? "si" : "raro"}-${n}`, a, `${a.donde}${a.conocido && a.se_abre_solo ? " · Se abre solo" : ""}`,
      [...a.motivos, a.con_finder ? "macOS pide la contraseña para quitarlo: hazlo desde Finder." : ""], null, xMarcados, sumarVirus);
    if (a.con_finder) f.querySelector("input")?.setAttribute("disabled", "");
    return f;
  });
  const [malos, raros] = [filas(true), filas(false)];
  const vistos = `${r.mirados.toLocaleString("es-ES", { useGrouping: "always" } as object)} ${r.mirados === 1 ? "archivo" : "archivos"}`;
  $("x-lista").replaceChildren(
    nodo("h2", "", malos.length ? "Virus conocidos" : "No he encontrado virus conocidos"),
    malos.length ? caja(malos, "") : caja([dato(`He mirado ${vistos}`, `Con ${r.reglas} reglas de Apple, del ${dia(r.fecha)}. Un virus nuevo puede no estar en ellas: no sustituye a un antivirus.`)], ""),
    ...(raros.length ? [nodo("h2", "", "Se abren solos y son raros"), nodo("p", "pie", "No quiere decir que sean malos. Márcalos solo si no sabes qué son: se quita que se abran solos y el programa se queda."), caja(raros, "")] : []),
    ...(r.sin_leer ? [nodo("p", "pie", `No he podido leer ${r.sin_leer} ${r.sin_leer === 1 ? "elemento" : "elementos"}, así que de eso no puedo decir nada.`)] : []));
  sumarVirus();
}

function buscarVirus(): Promise<void> {
  xMarcados.clear();
  return buscando("x-buscar", "x-estado", "Compara tus apps, tus descargas y lo que se abre solo con las reglas de virus de Apple.", async () => {
    const canal = new Channel<number>();
    canal.onmessage = (n) => { if ($<HTMLButtonElement>("x-buscar").disabled) $("x-estado").textContent = `Llevo ${n} archivos…`; };
    revision = null;
    revision = await invoke<Revision>("buscar_virus", { canal });
    // Lo que coincide con una regla sale marcado; lo raro, nunca.
    for (const a of revision.lista) if (a.conocido && !a.protegida && !a.con_finder) xMarcados.add(a.id);
    return revision.no;
  }, pintarVirus);
}

function revisarVirus(): void {
  const xs = xElegidos();
  confirmar("quitar_virus", xs.map((a) => a.id), xs.length, total(xs),
    xs.map((a) => dato(a.nombre, a.conocido ? `${a.donde}. ${a.se_abre_solo ? "Quito lo que lo abre solo, lo cierro y lo quito." : "Si está abierto lo cierro, y lo quito."}` : "Deja de abrirse solo. El programa se queda.")),
    "Después vuelvo a buscar para comprobar que ya no están.", "Entiendo que no podré recuperarlo si es una falsa alarma", () => void intentar(buscarVirus));
  $("d-titulo").textContent = `¿Quitar ${xs.length === 1 ? `«${xs[0]!.nombre}»` : `${xs.length} elementos`}?`;
}

// ---------- Segundo plano

/** La memoria se cuenta de 1024 en 1024, como en Monitor de Actividad. */
const ram = (b: number): string => (b >= 2 ** 30 ? `${numero.format(b / 2 ** 30)} GB` : `${Math.round(b / 2 ** 20)} MB`);

function pintarMemoria(m: Equipo | null, tuyos: number): void {
  $("f-memoria").hidden = !m;
  if (!m) { $("f-estado").textContent = `Tus programas usan ${ram(tuyos)} de memoria.`; return; }
  $("f-estado").textContent = segun("Lo que usa la memoria del Mac y qué puedes cerrar.", "Lo que usa la memoria del equipo y qué puedes cerrar.");
  $("f-usada").textContent = ram(m.usada);
  $("f-total").textContent = `en uso de ${Math.round(m.total / 2 ** 30)} GB`;
  const mios = Math.min(tuyos, m.usada);
  // Windows puede no dar este dato: entonces no se nombra.
  const recientes = !enWindows || m.archivos > 0;
  const partes: [string, string, number][] = [["mios", "Tus programas", mios], ["mac", SISTEMA, m.usada - mios], ...(recientes ? [["soltable", "Archivos recientes", m.archivos] as [string, string, number]] : []), ["nada", "Libre", Math.max(0, m.total - m.usada - (m.archivos || 0))]];
  $("f-barra").replaceChildren(...partes.map(([c, , n]) => { const s = nodo("i", c); s.style.flexGrow = String(n / m.total); return s; }));
  $("f-leyenda").replaceChildren(...partes.map(([c, t, n]) => { const s = nodo("span"); s.append(nodo("i", c), t, nodo("b", "", ram(n))); return s; }));
  $("f-presion").textContent = enWindows && !m.presion ? "" : m.presion >= 4 ? "Falta memoria: cierra algo de la lista." : m.presion === 2 ? "Va justa: cerrar algo de la lista ayudará." : "Va bien: no hace falta cerrar nada.";
  const dias = Math.floor(m.encendido / 86400);
  $("f-mac").textContent = `Lo de ${SISTEMA} es aproximado: son cientos de procesos pequeños que el sistema necesita y que CleanBOX no cierra. ${dias >= 3 ? `${segun("Tu Mac", "Tu equipo")} lleva ${dias} días encendido: si esa parte crece, reiniciar la reduce.` : segun("Si crece mucho, reiniciar el Mac la reduce.", "Si crece mucho, reiniciar el equipo la reduce.")}${recientes ? " Los archivos recientes se sueltan solos cuando hace falta." : ""}`;
}

async function listarProgramas(): Promise<void> {
  const r = await invoke<{ equipo: Equipo | null; programas: Abierto[] }>("programas");
  pintarMemoria(r.equipo, r.programas.reduce((a, p) => a + p.memoria, 0));
  const grupo = (xs: Abierto[], vacio: string): HTMLElement => caja(xs.map((p) => {
    const d = dato(p.nombre, p.protegida ?? `${p.es_app ? "" : `${p.donde} · `}Al cerrarlo: ${p.al_cerrar.charAt(0).toLowerCase()}${p.al_cerrar.slice(1)}`, nodo("span", "tam", ram(p.memoria)));
    if (!p.protegida) d.append(boton("Cerrar", "excluir quita", `Cerrar ${p.nombre}`, () => pedirCierre(p)));
    return d;
  }), vacio);
  $("f-lista").replaceChildren(nodo("h2", "", "Apps abiertas"), grupo(r.programas.filter((p) => p.es_app), "No hay apps abiertas."));
  const otros = r.programas.filter((p) => !p.es_app);
  if (otros.length) $("f-lista").append(nodo("h2", "", "Programas sin ventana"), grupo(otros, ""));
}

function pedirCierre(p: Abierto): void {
  abrir(`¿Cerrar ${p.nombre}?`, `${p.al_cerrar} ${p.es_app ? "Se cierra como desde su menú, sin forzarla." : "Guarda primero lo que tengas abierto."}`,
  [], "", "Cerrar programa", "Cancelar");
  $("d-si").onclick = () => void intentar(async () => {
    $("d-nota").textContent = "Cerrando…";
    $("d-si").hidden = true;
    const r = await invoke<"cerrado" | "sigue" | "reabierto">("cerrar_programa", { id: p.id });
    if (r === "cerrado") dialogo.close();
    else if (r === "sigue") avisar(`${p.nombre} sigue abierto`, "Puede que te esté preguntando si quieres guardar. CleanBOX no lo fuerza.");
    else avisar(`${p.nombre} se ha vuelto a abrir`, !enWindows && /opencode/i.test(p.nombre)
      ? "macOS lo mantiene en marcha. Para pararlo, escribe en Terminal: opencode service stop"
      : segun("Algo lo abre solo. Puedes quitarlo en Ajustes, en Ítems de inicio.", "Algo lo abre solo. Mira en Configuración, en Apps de inicio."));
    await listarProgramas();
  });
}

// ---------- Time Machine

const tMarcadas = new Set<string>();

/** `2026-12-26-012023` en palabras. */
function fecha(t: string): string {
  const d = /^\d{4}(-\d\d){2}-\d{6}$/.test(t) ? cuando(t) : null;
  return d ? d.toLocaleString("es-ES", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" }) : t;
}

function cuando(t: string): Date {
  const [a, m, d, h] = t.split("-") as [string, string, string, string];
  return new Date(Number(a), Number(m) - 1, Number(d), Number(h.slice(0, 2)), Number(h.slice(2, 4)));
}

const horas = (t: string): number => (Date.now() - cuando(t).getTime()) / 36e5;
/** macOS las guarda unas 24 horas. Con dos días de margen, algo la está reteniendo. */
const antigua = (t: string): boolean => horas(t) > 48;

function hace(t: string): string {
  const h = Math.max(0, Math.round(horas(t)));
  return h < 1 ? "Hace un momento" : h < 48 ? `Hace ${h} ${h === 1 ? "hora" : "horas"}` : `Hace ${Math.round(h / 24)} días`;
}

/** Dice si ahora merece la pena borrarlas, con los datos de este equipo. */
async function aconsejar(xs: string[], c: EstadoCopias): Promise<void> {
  const e = await invoke<Espacio>("espacio_libre");
  const viejas = xs.filter((t) => antigua(t) && !c.en_uso.includes(t) && !c.base.includes(t));
  const presas = xs.filter((t) => antigua(t) && c.en_uso.includes(t));
  const falta = e.libre < 25e9 || e.libre < e.total * 0.08;
  const [titulo, texto] = !xs.length
    ? ["No hay nada que borrar", "Ahora mismo no hay copias en este disco."]
    : falta
      ? ["Borrarlas puede ayudarte", `Te quedan ${tam(e.libre)} libres. Estas copias pueden retener el espacio de archivos que ya borraste.`]
      : presas.length && !viejas.length
        ? ["Reinicia el Mac para soltar la antigua", `macOS la dejó abierta y no permite borrarla. Después de reiniciar podrás quitarla, o se irá sola. Tienes ${tam(e.libre)} libres, así que no hay prisa.`]
      : viejas.length
        ? [`Solo ${viejas.length === 1 ? "hay una que sobra" : `sobran ${viejas.length}`}`, `Tienes ${tam(e.libre)} libres, así que no hay prisa. Las recientes se borran solas; ${viejas.length === 1 ? "la antigua puede" : "las antiguas pueden"} estar reteniendo espacio.`]
        : ["No te hace falta borrarlas", `Tienes ${tam(e.libre)} libres y macOS las borra sin que hagas nada, normalmente en un día.`];
  $("t-titulo").textContent = titulo!;
  $("t-texto").textContent = texto!;
  $("t-viejas").hidden = !viejas.length;
  $("t-viejas").onclick = () => {
    [...document.querySelectorAll<HTMLInputElement>("#t-lista input")].forEach((i, n) => { if (i.checked !== viejas.includes(xs[n]!)) i.click(); });
  };
  $("t-externa").textContent = c.discos.length
    ? `Discos configurados: ${c.discos.join(" y ")}.${c.automaticas === false ? " Las copias automáticas están desactivadas." : c.automaticas ? " Las copias automáticas están activadas." : ""} Conéctalos de vez en cuando.`
    : "No tienes ningún disco configurado. Si se estropea este Mac, estas copias se pierden con él.";
  if (c.discos.length && c.leido) {
    const dias = c.ultima ? Math.round((Date.now() / 1000 - c.ultima) / 86400) : 0;
    $("t-externa").textContent = c.ultima
      ? `La última es del ${dia(c.ultima)}${dias > 30 ? `, hace ${dias < 60 ? `${dias} días` : dias < 730 ? `${Math.round(dias / 30.4)} meses` : `${Math.floor(dias / 365)} años`}. Conecta el disco para tener una reciente` : ""}. Discos: ${c.discos.join(" y ")}.`
      : `Todavía no hay ninguna. Conecta uno de tus discos: ${c.discos.join(" y ")}.`;
  }
}

function pedirPunto(): void {
  abrir("¿Crear un punto de restauración?", "Guarda cómo está tu Mac ahora. Si luego borras algo por error, podrás recuperarlo desde Time Machine, normalmente durante un día.", [],
    "Mientras exista, lo que borres puede seguir ocupando espacio. Al crearlo, macOS puede quitar las copias de más de un día.", "Crear punto", "Cancelar");
  $("d-si").onclick = () => void intentar(async () => {
    $("d-nota").textContent = "Creando…";
    $("d-si").hidden = true;
    const t = await invoke<string>("crear_copia");
    avisar("Punto creado", `${fecha(t)}. Ya puedes limpiar con más tranquilidad.`);
    await listarCopias();
  });
}

/** Lo que se libera con estas copias juntas, o nada si macOS no lo dice. */
const medirCopias = (fechas: string[]): Promise<number | null> => invoke<number | null>("medir_copias", { fechas });
/** Cambia con cada lista y cada marca: lo que se midió para la anterior ya no vale. */
let tLista = 0;
let tSuma = 0;
let tBytes: number | null = null;
/** Lo que ocupa cada copia, tal como se enseña. */
const tCifras = new Map<string, string>();

function sumarCopias(): void {
  const n = tMarcadas.size;
  const turno = ++tSuma;
  const texto = `${n} ${n === 1 ? "copia" : "copias"}`;
  tBytes = null;
  $("t-suma").textContent = n ? `${texto} · …` : texto;
  $<HTMLButtonElement>("t-borrar").disabled = !n;
  if (!n) return;
  void medirCopias([...tMarcadas]).catch(() => null).then((b) => {
    if (turno !== tSuma) return;
    tBytes = b;
    $("t-suma").textContent = b === null ? texto : `${texto} · ${tam(b)}`;
  });
}

/** Para qué sirve cada copia y qué se pierde al borrarla. */
function valor(t: string, xs: string[], c: EstadoCopias): [string, string, string] {
  if (c.en_uso.includes(t)) return ["decide", "En uso", "macOS la tiene abierta. Reinicia el Mac para poder borrarla."];
  if (c.base.includes(t)) return ["riesgo", "Es la base", "macOS la compara para hacer la próxima copia en tu disco externo. Si la borras no pierdes nada guardado, pero esa copia tardará bastante más."];
  if (xs.length === 1) return ["decide", "La única", "Sin ella no podrás recuperar desde este disco lo que borres hoy."];
  if (t === xs[xs.length - 1]) return ["decide", "La más útil", "Es la más reciente: la mejor para recuperar algo que acabas de borrar."];
  return ["segura", "Prescindible", `${antigua(t) ? "Debería haberse borrado sola. " : ""}No es la base de ninguna otra. Solo pierdes poder volver a ese momento.`];
}

async function listarCopias(): Promise<void> {
  const turno = ++tLista;
  tMarcadas.clear();
  const xs = await invoke<string[]>("listar_copias");
  const c = await invoke<EstadoCopias>("estado_copias");
  await aconsejar(xs, c);
  if (turno !== tLista) return;
  const cifras = new Map<string, HTMLElement>();
  $("t-cuantas").textContent = "Copias en este disco";
  $("t-lista").replaceChildren(caja(xs.map((t, n) => {
    const [clase, etiqueta, texto] = valor(t, xs, c);
    const f = nodo("div", `cache ${clase}`);
    const l = document.createElement("label");
    l.append(nodo("b", "", fecha(t)), nodo("span", "", `${hace(t)} · ${texto}`));
    const i = document.createElement("input");
    i.type = "checkbox";
    i.id = l.htmlFor = `t-${n}`;
    i.disabled = c.en_uso.includes(t);
    i.onchange = () => { if (i.checked) tMarcadas.add(t); else tMarcadas.delete(t); sumarCopias(); };
    const cifra = nodo("span", "tam", "…");
    cifras.set(t, cifra);
    f.append(i, l, nodo("span", "etiqueta", etiqueta), cifra);
    return f;
  }), "No hay copias en este disco."));
  sumarCopias();
  // Preguntar por cada una tarda un poco: la lista ya se puede usar mientras tanto.
  for (const [t, cifra] of cifras) {
    const b = await medirCopias([t]).catch(() => null);
    if (turno !== tLista) return;
    cifra.textContent = b === null ? "–" : tam(b);
    tCifras.set(t, cifra.textContent);
  }
  const todas = xs.length ? await medirCopias(xs).catch(() => null) : null;
  if (turno === tLista && todas !== null) $("t-cuantas").textContent = `Copias en este disco · ${tam(todas)} en total`;
}

function revisarCopias(): void {
  const xs = [...tMarcadas].sort();
  abrir(`¿Borrar ${xs.length === 1 ? "esta copia" : `estas ${xs.length} copias`}${tBytes ? ` y liberar ${tam(tBytes)}` : ""}?`, "No se puede deshacer. Las demás copias siguen completas y las de un disco externo no cambian.",
    xs.map((t) => dato(fecha(t), "", nodo("span", "tam", tCifras.get(t) ?? "–"))), "", "Borrar", "Cancelar", "Entiendo que no podré volver a esas fechas desde este disco");
  $("d-si").classList.add("peligro");
  $("d-si").onclick = () => { if (aceptado()) void intentar(() => ejecutar("borrar_copias", { fechas: xs }, xs.length, () => void intentar(listarCopias))); };
}

// ---------- Resumen

/** Copias de Time Machine y lo que ocupan, según el último análisis. */
let rCopias: { cuantas: number; bytes: number | null } | null = null;
let rPapelera = false;

function pintarResumen(): void {
  const ir = (texto: string, nombre: string, id: string): HTMLElement => boton(texto, "excluir", nombre, () => ver(id));
  /** Busca sin salir del Resumen; cuando hay resultado, el botón lleva a su apartado. */
  const busca = (hecho: boolean, que: string, id: string, b: string): HTMLElement => {
    const en = $<HTMLButtonElement>(b);
    const e = en.disabled || !hecho ? boton(en.disabled ? "Buscando…" : "Buscar", "excluir", `Buscar ${que}`, () => en.click()) : ir("Ver", `Ver ${que}`, id);
    e.toggleAttribute("disabled", en.disabled);
    return e;
  };
  const falta = (b: string): string => sinMirar[b]?.length ? ` Sin contar ${new Intl.ListFormat("es").format(sinMirar[b]!)}: ${SISTEMA} no deja mirar ahí.` : "";
  const cifra = (b: number | null): HTMLElement => nodo("span", "tam", b === null ? "–" : tam(b));
  const sitios = otros.length ? `tus carpetas y en ${enOtros()}` : "tus carpetas";
  const p = rPapelera ? enPapelera : [];
  const grandes = buscado ? archivos.filter((a) => a.bytes >= minimo * 1e6) : null;
  // Al repintar se pierde el botón pulsado: con teclado habría que empezar de nuevo.
  const foco = [...$("r-lista").querySelectorAll(".dato")].findIndex((d) => d.contains(document.activeElement));
  $("r-lista").replaceChildren(caja([
    dato(PAPELERA, !rPapelera ? "Lo que tiraste sigue ocupando hasta que lo eliminas." : !p ? segun("macOS no deja ver cuánto ocupa sin «Acceso total al disco».", "Windows no me ha dejado ver cuánto ocupa.") : p.length ? `${p.length} ${p.length === 1 ? "elemento sigue" : "elementos siguen"} ocupando hasta que los elimines.` : "Está vacía.",
      cifra(rPapelera && p ? total(p) : null), ir("Ver", `Ver la ${PAPELERA}`, "papelera")),
    ...(enWindows ? [] : [dato("Copias de Time Machine", !rCopias ? "Copias que macOS guarda en este disco." : rCopias.cuantas ? `${rCopias.cuantas} en este disco. macOS suele borrarlas en un día.` : "No hay ninguna en este disco.",
      cifra(rCopias?.bytes ?? null), ir("Ver", "Ver las copias de Time Machine", "tm"))]),
    dato("Proyectos", yBuscado && !proyectos.length ? `No hay nada que limpiar.${falta("y-buscar")}` : `Dependencias y compilaciones que se vuelven a crear.${falta("y-buscar")}`,
      cifra(yBuscado ? total(proyectos) : null), busca(yBuscado, "en tus proyectos", "proyectos", "y-buscar")),
    dato("Archivos grandes", `${grandes ? `${grandes.length} de más de ${minimo} MB en ${sitios}.` : `Los que más ocupan en ${sitios}.`}${falta("a-buscar")}`,
      cifra(grandes && total(grandes)), busca(buscado, "archivos grandes", "archivos", "a-buscar")),
    dato("Apps", segun("Las que ya no usas y lo que dejan guardado.", "Los programas que puedes desinstalar."), ir("Ver", "Ver las apps", "apps")),
  ], ""));
  if (foco >= 0) $("r-lista").querySelectorAll<HTMLElement>(".dato")[foco]?.querySelector("button")?.focus();
}

/** Avisa si una copia vieja de Time Machine esconde espacio. Es rápido y no pide permisos. */
async function mirarAtasco(): Promise<void> {
  if (enWindows) return;
  const xs = await invoke<string[]>("listar_copias");
  const viejas = xs.filter(antigua);
  const c = viejas.length ? await invoke<EstadoCopias>("estado_copias") : null;
  const presas = viejas.filter((t) => c!.en_uso.includes(t));
  const cuales = presas.length ? presas : viejas.filter((t) => !c!.base.includes(t));
  const b = cuales.length ? await medirCopias(cuales) : null;
  $("r-atasco").hidden = !b || b < 1e9;
  if (!b) return;
  const una = cuales.length === 1;
  $("r-titulo").textContent = presas.length ? `Reinicia el Mac para recuperar ${tam(b)}` : `${una ? "Una copia antigua retiene" : "Unas copias antiguas retienen"} ${tam(b)}`;
  $("r-texto").textContent = presas.length
    ? `macOS dejó abierta ${una ? "una copia de Time Machine" : "varias copias de Time Machine"} de hace días y no la suelta. Guarda tu trabajo, reinicia y vuelve a mirar aquí.`
    : `${una ? "Es" : "Son"} de Time Machine y macOS ya ${una ? "debería haberla quitado" : "debería haberlas quitado"}. Puedes ${una ? "borrarla" : "borrarlas"} tú.`;
}

/** Completa el Resumen con lo que se puede medir sin pedir permisos. */
async function mirarResto(): Promise<void> {
  enPapelera = await invoke<EnPapelera[] | null>("ver_papelera");
  rPapelera = true;
  pintarResumen();
  if (enWindows) return;
  await mirarAtasco();
  const xs = await invoke<string[]>("listar_copias");
  rCopias = { cuantas: xs.length, bytes: xs.length ? await medirCopias(xs) : 0 };
  pintarResumen();
}

/** "el disco D:" o "los discos D: y E:". */
const enOtros = (): string => {
  const letras = new Intl.ListFormat("es").format(otros.map((d) => d.nombre.replace("Disco ", "")));
  return otros.length === 1 ? `el disco ${letras}` : `los discos ${letras}`;
};

async function leerEspacio(): Promise<void> {
  const e = await invoke<Espacio>("espacio_libre");
  const gb = (n: number): string => `${Math.round(n / 1e9)} GB`;
  $("libre").textContent = gb(e.libre);
  $("total").textContent = `de ${gb(e.total)}`;
  $("pie").textContent = `${gb(e.libre)} libres de ${gb(e.total)}`;
  $("sistema").textContent = e.segun_sistema && e.segun_sistema > e.libre + 1e9
    ? `${SISTEMA} dice que hay ${gb(e.segun_sistema)} disponibles, porque suma ${gb(e.segun_sistema - e.libre)} que puede recuperar cuando haga falta.`
    : enWindows && e.segun_sistema === null ? "" : `Coincide con lo que dice ${SISTEMA}.`;
  $("uso").style.transform = `scaleX(${1 - e.libre / e.total})`;
  if (!enWindows) return;
  otros = await invoke<Disco[]>("otros_discos");
  $("discos").hidden = !otros.length;
  $("discos").replaceChildren(...otros.map((d) => {
    const caja = nodo("div", "");
    const barra = nodo("div", "barra");
    const uso = nodo("i", "");
    uso.style.transform = `scaleX(${1 - d.libre / d.total})`;
    barra.append(uso);
    caja.append(nodo("p", "", `${d.nombre} · ${gb(d.libre)} libres de ${gb(d.total)}`), barra);
    return caja;
  }));
  if (otros.length) pintarResumen();
  if (otros.length && !buscado) $("a-estado").textContent = `Busca en Descargas, Escritorio, Documentos, Vídeos, Música y ${enOtros()}. Los programas y juegos no salen.`;
}

async function analizar(): Promise<void> {
  const b = $<HTMLButtonElement>("analizar");
  if (b.disabled) return;
  b.disabled = true;
  b.textContent = "Analizando…";
  caches = [];
  marcadas.clear();
  sumar();
  let pendiente = false;
  const canal = new Channel<Cache>();
  canal.onmessage = (c) => {
    if (!caches.length) void invoke("marca", { texto: "primera caché recibida" });
    caches.push(c);
    if (!c.protegida && (elegido.get(c.id) ?? c.grupo === "segura")) marcadas.add(c.id);
    if (!pendiente) { pendiente = true; setTimeout(() => { pendiente = false; pintar(); }, 50); }
  };
  try {
    await Promise.all([invoke("analizar", { canal }), mirarResto().catch(() => undefined)]);
    await leerEspacio();
    pintar();
    $("cuando").textContent = `Último análisis: hoy a las ${new Date().toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit" })}`;
  } catch (e) {
    $("cuando").textContent = `No se pudo terminar el análisis: ${String(e)}`;
  } finally {
    b.disabled = false;
    b.textContent = "Analizar";
  }
}

for (const [id, texto, d] of MENU) {
  // El iPhone, de momento, solo se maneja desde el Mac.
  if (enWindows && (id === "tm" || id === "iphone")) continue;
  const b = document.createElement("button");
  b.dataset.id = id;
  b.append(icono(d), nodo("span", "", texto));
  b.onclick = () => {
    const entra = b.getAttribute("aria-current") !== "page";
    ver(ultima[id] ?? id);
    if (id === "iphone" && entra) abrir("Esta opción está en desarrollo", "", [], "", null, "Entendido");
  };
  $(ABAJO.includes(id) ? "menu-abajo" : "menu").append(b);
}
for (const p of document.querySelectorAll<HTMLElement>("[data-grupo]")) {
  const seccion = p.closest("section")!.id.slice(2);
  const g = nodo("div", "opciones");
  g.setAttribute("role", "group");
  g.setAttribute("aria-label", "Qué ver");
  for (const [id, texto] of PESTANAS[p.dataset.grupo!]!) {
    const b = boton(texto, "", texto, () => { ver(id); document.querySelector<HTMLElement>(`#v-${id} [data-ver="${id}"]`)!.focus(); });
    b.dataset.ver = id;
    b.setAttribute("aria-pressed", String(id === seccion));
    g.append(b);
  }
  p.prepend(g);
}
$("analizar").onclick = () => void analizar();
$("ir-caches").onclick = () => { ver("caches"); if (!caches.length) void analizar(); };
$("a-buscar").onclick = () => void intentar(() => conPermiso("buscar archivos grandes", [...PERSONALES, "musica"], buscarArchivos));
$("a-quitar").onclick = revisarArchivos;
$("y-buscar").onclick = () => void intentar(() => conPermiso("buscar en tus proyectos", PERSONALES, buscarProyectos));
$("y-quitar").onclick = revisarProyectos;
$("u-buscar").onclick = () => void intentar(() => conPermiso("buscar copias", [...PERSONALES, "musica"], buscarDuplicados));
$("u-quitar").onclick = revisarDuplicados;
$("o-buscar").onclick = () => void intentar(buscarRestos);
$("o-quitar").onclick = revisarRestos;
$("x-buscar").onclick = () => void (enWindows ? buscarConDefender() : intentar(() => conPermiso("mirar en Descargas", ["descargas"], buscarVirus)));
$("x-quitar").onclick = revisarVirus;
$("r-ver").onclick = () => ver("tm");
$("m-mirar").onclick = () => void intentar(() => conPermiso("medir tu disco", [...PERSONALES, "musica"], mirarDisco));
$("b-vaciar").onclick = pedirVaciar;
$("b-quitar").onclick = quitarDePapelera;
$("b-abrir").onclick = () => void intentar(() => invoke("abrir_papelera"));
$("b-acceso").onclick = () => void intentar(() => invoke("abrir_ajustes", { panel: "disco" }));
for (const b of document.querySelectorAll<HTMLElement>("[data-uso]")) b.onclick = () => { uso = b.dataset.uso!; pintarApps(); $("p-lista").scrollTop = 0; };
for (const b of document.querySelectorAll<HTMLElement>("[data-orden]")) b.onclick = () => { orden = b.dataset.orden!; pintarApps(); $("p-lista").scrollTop = 0; };
for (const b of document.querySelectorAll<HTMLElement>("[data-min]")) b.onclick = () => { minimo = Number(b.dataset.min); cuantos = 200; pintarArchivos(); pintarResumen(); };
for (const b of document.querySelectorAll<HTMLElement>("[data-hace]")) b.onclick = () => { diasSin = Number(b.dataset.hace); cuantos = 200; pintarArchivos(); $("a-lista").scrollTop = 0; };
for (const b of document.querySelectorAll<HTMLElement>("[data-fila]")) b.onclick = () => { porFila = b.dataset.fila!; cuantos = 200; pintarArchivos(); $("a-lista").scrollTop = 0; };
$("p-actualizar").onclick = () => void intentar(listarApps);
$("f-actualizar").onclick = () => void intentar(listarProgramas);
$("f-arranque").onclick = () => void intentar(() => invoke("abrir_ajustes", { panel: "arranque" }));
$("t-actualizar").onclick = () => void intentar(listarCopias);
$("t-borrar").onclick = revisarCopias;
$("t-punto").onclick = pedirPunto;
$("t-ajustes").onclick = () => void intentar(() => invoke("abrir_ajustes", { panel: "copias" }));
$("revisar").onclick = () => void intentar(revisar);
$("d-no").onclick = () => dialogo.close();
// Escape no puede ocultar una limpieza en marcha.
dialogo.oncancel = (e) => { if (limpiando) e.preventDefault(); };
for (const b of document.querySelectorAll<HTMLElement>("[data-modo]")) b.onclick = () => { modo = b.dataset.modo as Modo; sumar(); alCambiar?.(); };
for (const b of document.querySelectorAll<HTMLElement>("[data-aspecto]")) b.onclick = () => void intentar(async () => {
  prefs = await invoke<Preferencias>("aspecto", { valor: b.dataset.aspecto });
  pintarAjustes();
});
for (const b of document.querySelectorAll<HTMLElement>("[data-inicial]")) b.onclick = () => void intentar(async () => {
  prefs = await invoke<Preferencias>("modo_inicial", { valor: b.dataset.inicial });
  modo = prefs.modo;
  sumar();
  pintarAjustes();
});
for (const b of document.querySelectorAll<HTMLElement>("[data-recuerdo]")) b.onclick = () => void intentar(async () => {
  prefs = await invoke<Preferencias>("recordar_permisos", { valor: b.dataset.recuerdo });
  await verPermisos();
});
for (const b of document.querySelectorAll<HTMLElement>("[data-proteger]")) b.onclick = () => void intentar(async () => {
  const p = await invoke<Protegido | null>("proteger", { unaApp: b.dataset.proteger === "app" });
  if (p) contarProteccion(p);
});
$("n-buscar").onclick = () => void buscarVersion(false);
$<HTMLInputElement>("n-avisar").onchange = (e) => void intentar(async () => {
  prefs = await invoke<Preferencias>("avisar_version", { valor: (e.target as HTMLInputElement).checked });
  pintarAjustes();
});
$("vaciar").onclick = () => {
  abrir("¿Vaciar el historial?", "Se borra la lista de limpiezas. Tus archivos no cambian.", [], "", "Vaciar historial", "Cancelar");
  $("d-si").onclick = () => void intentar(async () => {
    await invoke("vaciar_historial");
    historial = [];
    pintarAjustes();
    dialogo.close();
  });
};
$("borrar").onclick = () => {
  abrir("¿Borrar CleanBOX de este equipo?", `La app se cerrará y no se puede deshacer. Tendrás que volver a ${segun("copiarla", "instalarla")} para usarla.`,
    [dato("La app", ""), dato("Tus ajustes y protecciones", ""), dato("El historial", ""), dato(segun("Los permisos que le hayas dado y sus archivos temporales", "Sus archivos temporales"), "")],
    enWindows ? `Lo que ya moviste a la ${PAPELERA} se queda allí.` : `Lo que ya moviste a la ${PAPELERA} se queda en la ${PAPELERA}.`, "Borrar CleanBOX", "Cancelar", "Entiendo que se borra CleanBOX entera");
  $("d-si").classList.add("peligro");
  $("d-si").onclick = () => { if (aceptado()) void intentar(() => invoke("borrar_cleanbox", { entiendo: true })); };
};
// Al volver a la app, el espacio puede haber cambiado: por ejemplo, tras vaciar la Papelera.
window.addEventListener("focus", () => {
  void leerEspacio().catch(() => undefined);
  if (!$("v-papelera").hidden && !dialogo.open) void verPapelera().catch(() => undefined);
  if (enWindows && !$("v-virus").hidden) void verDefensa().catch(() => undefined);
  if (!enWindows && !$("v-ajustes").hidden) void verPermisos().catch(() => undefined);
});
prepararIphone({ invoke, Channel, $, nodo, dato, caja, boton, tam, dia, ver, intentar, abrir, aceptado, ejecutar, esperar });
ver("resumen");
sumar();
pintarArchivos();
pintarProyectos();
pintarDuplicados();
pintarRestos();
pintarVirus();
pintarMapa();
await intentar(async () => {
  const i = primero ?? await invoke<Inicio>("inicio");
  ({ preferencias: prefs, historial, nombres } = i);
  modo = prefs.modo;
  $("version").textContent = i.version;
  sumar();
  pintarAjustes();
  await leerEspacio();
  await invoke("marca", { texto: "ventana lista" });
  await verNovedades(i.version);
  if (!prefs.sin_buscar_version) void buscarVersion(true);
  if (!i.medir) return;
  ver("caches");
  await analizar();
  await invoke("marca", { texto: `análisis pintado: ${document.querySelectorAll(".cache").length} cachés, ${$("suma").textContent} marcados` });
});
// Solo la usa pruebas/recorrido.js, que no puede pulsar el selector de carpetas del sistema.
Object.assign(window, { contarProteccion });
