// Recorre la app en Windows como lo haría una persona. Lo lanza pruebas/recorrido_win.ps1 con un usuario falso.
(async () => {
  const invoca = window.__TAURI__.core.invoke;
  const di = (t) => invoca("marca", { texto: t });
  const q = (s) => document.querySelector(s);
  const pausa = (n) => new Promise((r) => setTimeout(r, n));
  const espera = async (f, que) => { for (let i = 0; i < 400; i++) { if (f()) return; await pausa(50); } throw new Error(`no llega: ${que}`); };
  const ok = (v, que) => { if (!v) throw new Error(que); return di(`bien: ${que}`); };
  const dialogo = () => q("#dialogo").innerText.replace(/\n+/g, " | ");
  const texto = (s) => q(s).innerText.replace(/\n+/g, " | ");
  const fila = (lista, t) => [...document.querySelectorAll(`${lista} .cache, ${lista} .dato`)].find((f) => f.innerText.includes(t));
  const listo = () => espera(() => !q("#analizar").disabled && q("#lista .cache"), "análisis");
  const abierto = (que) => espera(() => q("#dialogo").open, que);
  const cierra = async () => { q("#d-no").click(); await pausa(150); };
  const captura = async (n) => { await pausa(500); await di(`captura: ${n}`); await pausa(900); };
  const pulsa = (n) => fila("#r-lista", n).querySelector("button").click();
  const canal = () => new window.__TAURI__.core.Channel();
  const niega = (orden, datos, que) => invoca(orden, datos).then(() => { throw new Error(que); }, (e) => di(`bien: ${e}`));
  try {
    await espera(() => q("#dialogo").open, "aviso de versión nueva"); await di(dialogo()); await ok(!/macOS|permiso/i.test(dialogo()), "el aviso de versión no habla de permisos"); await cierra();
    await espera(() => /9\.9\.9 está disponible/.test(dialogo()), "versión nueva"); await di(dialogo()); await captura("version"); q("#d-si").click();
    await espera(() => /No se ha podido actualizar/.test(dialogo()), "rechazo"); await di(dialogo()); await ok(/firma/.test(dialogo()), "no instala una versión sin la firma de CleanBOX"); await cierra();
    if (!q("#lista .cache")) q("#analizar").click(); await espera(() => q("#lista .cache"), "primera caché"); await listo(); await di(texto("#lista"));
    const visibles = [...q("#menu").children].filter((b) => b.offsetParent).map((b) => b.dataset.id).join();
    await ok(visibles === "resumen,limpiar,archivos,apps,virus,fondo,iphone", `el menú no lleva Time Machine (${visibles})`);
    await ok(!q(".riesgo input:checked") && !q(".decide input:checked"), "lo que tiene riesgo sale sin marcar");
    window.contarProteccion(await invoca("proteger_prueba", { ruta: "Documents/Codex" })); await cierra(); await listo();
    await niega("proteger_prueba", { ruta: "." }, "deja proteger todo el usuario");
    q("[data-id=resumen]").click(); await espera(() => /2 elementos/.test(fila("#r-lista", "Papelera").innerText), "resumen"); await di(texto("#v-resumen")); await ok(/Disco /.test(q("#discos").innerText), "el resumen enseña el otro disco"); await captura("resumen");
    await ok(!fila("#r-lista", "Time Machine"), "el resumen no lleva Time Machine");
    // El iPhone es inventado: sale de pruebas/iphone.json.
    q("[data-id=iphone]").click(); await ok(/Conecta el iPhone por cable/.test(q("#i-pasos").innerText) && q("#i-analizar").hidden, "sin iPhone enseña los pasos y no deja analizar");
    await espera(() => !q("#i-analizar").hidden, "iPhone conectado"); await ok(!q("#i-pasos").children.length, "al conectarlo desaparecen los pasos");
    q("#i-analizar").click(); await espera(() => /10 apps/.test(q("#i-estado").textContent), "iPhone leído"); await di(q("#v-iphone").innerText.replace(/\n+/g, " | "));
    await ok(/47 GB/.test(q("#i-libre").textContent) && /11,\d GB/.test(fila("#i-lista", "Fotos y vídeos").innerText) && fila("#i-lista", "Vídeos cortos"), "el resumen del iPhone dice en qué se va el espacio");
    fila("#i-lista", "sin abrir").querySelector("button").click(); await ok(!q("#v-iapps").hidden && fila("#j-lista", "Juego viejo") && !fila("#j-lista", "Navegador") && !fila("#j-lista", "Banco"), "iPhone: las que llevan meses sin abrir, sin contar las que no tienen fecha");
    q("[data-iuso=nada]").click(); await ok(fila("#j-lista", "Banco") && !fila("#j-lista", "Juego viejo"), "iPhone: las que no tienen fecha van aparte");
    q("[data-iuso=todas]").click(); q("[data-iorden=nombre]").click(); await ok(/^Banco/.test(q("#j-lista").innerText.trim()) && !fila("#j-lista", "Fotos y"), "iPhone: se ordena por nombre");
    // Limpieza del iPhone inventado: nada marcado, se confirma junto y se puede parar.
    const pesta = (t) => [...document.querySelectorAll(".pestanas button")].find((b) => b.offsetParent && b.textContent === t).click();
    pesta("Limpiar"); q("#k-medir").click(); await espera(() => fila("#k-lista", "Telegram"), "iPhone medido");
    await ok(!q("#k-lista input:checked") && !q("#j-lista input:checked") && q("#v-ilimpiar [data-irevisar]").disabled, "iPhone: nada sale marcado");
    fila("#k-lista", "Telegram").querySelector("input").click(); pesta("Apps"); q("[data-iorden=bytes]").click();
    for (const n of ["Vídeos cortos", "Juego viejo", "Linterna"]) fila("#j-lista", n).querySelector("input").click();
    await ok(fila("#j-lista", "Vídeos cortos").querySelector("[aria-pressed=true]").textContent === "Conservar datos", "iPhone: al marcar una app se conservan sus datos");
    fila("#j-lista", "Juego viejo").querySelectorAll(".opciones button")[1].click(); q("#v-iapps [data-irevisar]").click(); await di(dialogo());
    await ok(/4 cosas/.test(dialogo()) && /no hay Papelera/.test(dialogo()) && !q("#d-casilla").hidden, "iPhone: confirma cachés y apps juntas");
    q("#d-si").click(); await ok(/Marca la casilla/.test(q("#d-nota").textContent), "iPhone: perder datos pide marcar la casilla");
    q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados del iPhone/.test(dialogo()), "iPhone limpiado"); await di(dialogo());
    await ok(/no deja eliminarla/.test(dialogo()) && /Juego viejo, con sus datos/.test(dialogo()) && /Vídeos cortos, conservando/.test(dialogo()), "iPhone: dice qué ha quitado y qué no"); q("#d-no").click();
    q("[data-id=historial]").click(); await ok(/iPhone · Quitado del iPhone/.test(q("#historial").innerText), "el Historial distingue lo del iPhone");
    q("[data-id=iphone]").click(); pesta("Resumen"); q("#i-analizar").click(); await espera(() => /8 apps/.test(q("#i-estado").textContent), "iPhone leído otra vez");
    pesta("Apps"); for (const n of ["Navegador", "Editor de fotos", "Música"]) fila("#j-lista", n).querySelector("input").click();
    q("#v-iapps [data-irevisar]").click(); q("#d-si").click(); await espera(() => q("#d-si").textContent === "Parar", "botón Parar"); q("#d-si").click();
    await espera(() => /Parado antes de tocarla/.test(dialogo()), "iPhone parado"); await di(dialogo()); await ok(fila("#d-lista", "Música").innerText.includes("Sin quitar"), "iPhone: Parar deja lo demás sin tocar"); q("#d-no").click();
    await captura("iphone"); q("[data-id=resumen]").click();
    q("[data-id=limpiar]").click(); await captura("limpiar");
    await ok(q("#c-npm")?.checked && q("#c-nuget") && !q("#c-nuget").checked, "marcadas solo las seguras");
    q("#revisar").click(); await abierto("confirmación"); await di(dialogo()); await captura("confirmar"); q("#d-si").click();
    await espera(() => /Papelera/.test(q("#d-titulo").textContent) && !/\?/.test(q("#d-titulo").textContent), "resultado"); await di(dialogo()); await cierra(); await listo();
    await ok(!q("#c-npm") && q("#c-nuget"), "lo limpiado desaparece y lo demás sigue");
    q("[data-modo=definitivo]").click(); q("#c-nuget").click(); q("#revisar").click(); await abierto("definitivo"); await di(dialogo());
    await ok(/no se puede deshacer/i.test(dialogo()), "lo definitivo avisa"); q("#d-si").click(); if (/Marca la casilla/.test(dialogo())) { q("#d-ok").click(); q("#d-si").click(); }
    await espera(() => /eliminad/.test(q("#d-titulo").textContent), "resultado definitivo"); await cierra(); await espera(() => !q("#analizar").disabled && !q("#c-nuget"), "lista sin NuGet"); q("[data-modo=papelera]").click();
    q("[data-id=historial]").click(); await di(texto("#historial")); await ok(/Devolver/.test(q("#historial").innerText), "el historial ofrece devolver"); await captura("historial");
    q("[data-id=resumen]").click(); pulsa("Archivos grandes"); await espera(() => /Ver$/.test(fila("#r-lista", "Archivos grandes").innerText.trim()), "archivos grandes"); await ok(!q("#dialogo").open, "buscar no pide permisos"); pulsa("Archivos grandes");
    await espera(() => q("#a-lista .cache"), "lista de archivos"); await di(texto("#a-lista"));
    await ok(!q("#a-lista input:checked") && !fila("#a-lista", "Codex").querySelector("input"), "archivos: nada marcado y respeta lo protegido"); await captura("archivos");
    q("[data-min='50']").click(); await ok(/Último uso/.test(fila("#a-lista", "peli.mp4").innerText) && /guardado el/.test(fila("#a-lista", "vieja.bin").innerText), "archivos: dice cuándo se usó");
    q("[data-hace='365']").click(); await ok(fila("#a-lista", "vieja.bin") && document.querySelectorAll("#a-lista .cache").length === 1, "archivos: filtra los que llevan más de un año sin usar"); q("[data-hace='0']").click();
    q("[data-fila=uso]").click(); await ok(/vieja\.bin/.test(q("#a-lista .cache").innerText), "archivos: ordena por último uso"); q("[data-fila=bytes]").click();
    fila("#a-lista", "tesis.bin").querySelector("input").click(); q("#a-quitar").click(); await abierto("confirmar tesis"); q("#d-si").click();
    await espera(() => /en la Papelera/.test(q("#d-titulo").textContent) && !/\?/.test(q("#d-titulo").textContent), "tesis en la Papelera"); await di(dialogo()); await cierra(); await espera(() => !q("#a-buscar").disabled && !fila("#a-lista", "tesis.bin"), "sin la tesis");
    q("[data-id=historial]").click(); fila("#historial", "tesis.bin").querySelector("button").click(); await abierto("devuelto"); await di(dialogo()); await ok(/Devuelto a su sitio/.test(dialogo()), "devuelve un archivo a su sitio"); await cierra();
    q("[data-id=archivos]").click(); await espera(() => !q("#a-buscar").disabled && fila("#a-lista", "tesis.bin"), "tesis de vuelta");
    fila("#a-lista", "peli.mp4").querySelector("input").click(); q("#a-quitar").click(); await abierto("confirmar archivo"); q("#d-si").click();
    await espera(() => /en la Papelera/.test(q("#d-titulo").textContent) && !/\?/.test(q("#d-titulo").textContent), "archivo en la Papelera"); await cierra(); await espera(() => !q("#a-buscar").disabled && !fila("#a-lista", "peli.mp4"), "sin la película");
    await niega("quitar_archivos", { ids: [], modo: "definitivo", entiendo: false, canal: canal() }, "archivos sin casilla");
    q("#v-archivos [data-modo=definitivo]").click(); fila("#a-lista", "disco.iso").querySelector("input").click(); q("#a-quitar").click(); await abierto("definitivo"); q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados?$/.test(q("#d-titulo").textContent), "archivo eliminado"); await cierra(); await espera(() => !q("#a-buscar").disabled && fila("#a-lista", "viaje.mp4"), "vídeo del otro disco");
    await ok(!fila("#a-lista", "datos.pak"), "otro disco: enseña el vídeo y no el juego"); fila("#a-lista", "viaje.mp4").querySelector("input").click(); q("#a-quitar").click(); await abierto("definitivo en otro disco"); q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados?$/.test(q("#d-titulo").textContent), "vídeo eliminado"); await di(dialogo()); await cierra();
    q("[data-ver=duplicados]").click(); q("#u-buscar").click(); await espera(() => fila("#u-lista", "tema (1).bin") && !q("#u-buscar").disabled, "duplicados"); await ok(!q("#u-lista input:checked"), "duplicados: nada marcado");
    q("#u-lista .titulo button").click(); q("#u-quitar").click(); await abierto("confirmar copia"); await di(dialogo()); q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados?$/.test(q("#d-titulo").textContent), "copia eliminada"); await cierra();
    q("#v-archivos [data-modo=papelera]").click(); q("[data-id=resumen]").click(); pulsa("Proyectos"); await espera(() => /Ver$/.test(fila("#r-lista", "Proyectos").innerText.trim()), "proyectos"); pulsa("Proyectos"); await espera(() => fila("#y-lista", "node_modules"), "lista de proyectos"); await di(texto("#y-lista"));
    await ok(document.querySelectorAll("#y-lista input").length === 1, "proyectos: solo sale lo que se puede recrear"); q("#y-0").click(); q("#y-quitar").click(); await abierto("confirmar proyecto"); q("#d-si").click(); await espera(() => /en la Papelera/.test(q("#d-titulo").textContent) && !/\?/.test(q("#d-titulo").textContent), "proyecto en la Papelera"); await cierra();
    q("[data-id=archivos]").click(); q("#v-duplicados [data-ver=mapa]").click(); q("#m-mirar").click(); await espera(() => q("#m-lista .dato"), "mapa"); await di(texto("#m-lista")); await ok(fila("#m-lista", "Disco "), "el mapa enseña el otro disco"); await captura("mapa");
    q("[data-id=apps]").click(); await espera(() => fila("#p-lista", "Vieja") && !q("#p-actualizar").disabled, "apps"); await di(texto("#p-lista")); await captura("apps");
    q("[data-uso='30']").click(); await ok(fila("#p-lista", "Vieja") && !fila("#p-lista", "Otra"), "apps: filtra por último uso"); q("[data-uso=nada]").click(); await ok(fila("#p-lista", "Otra") && !fila("#p-lista", "Vieja"), "apps: las que no tienen fecha van aparte"); q("[data-uso=todas]").click();
    fila("#p-lista", "Vieja").querySelector(".quita").click(); await abierto("desinstalar"); await di(dialogo()); q("#d-si").click(); if (/Marca la casilla/.test(dialogo())) { q("#d-ok").click(); q("#d-si").click(); }
    await espera(() => q("#d-no").offsetParent && !/\?/.test(q("#d-titulo").textContent), "resultado de desinstalar"); await di(dialogo()); await cierra(); await espera(() => !q("#p-actualizar").disabled && !fila("#p-lista", "Vieja") && fila("#p-lista", "Otra"), "lista sin Vieja"); await di("bien: desinstala solo la elegida");
    q("#v-apps [data-ver=restos]").click(); q("#o-buscar").click(); await espera(() => !q("#o-buscar").disabled && q("#o-lista .cache"), "restos"); await di(texto("#o-lista")); await captura("restos");
    await ok(document.querySelectorAll("#o-lista .cache").length === 1 && fila("#o-lista", "Vieja") && !q("#o-lista input:checked"), "restos: solo los de la app quitada, sin marcar"); fila("#o-lista", "Vieja").querySelector("input").click(); q("#o-quitar").click(); await abierto("confirmar restos"); await di(dialogo()); q("#d-si").click();
    await espera(() => /en la Papelera/.test(q("#d-titulo").textContent) && !/\?/.test(q("#d-titulo").textContent), "restos en la Papelera"); await cierra(); await espera(() => !q("#o-buscar").disabled && !q("#o-lista .cache"), "sin restos"); await di("bien: quita los restos");
    q("[data-id=virus]").click(); await pausa(6000); await di(texto("#v-virus")); await ok(/Defender|Seguridad de Windows/.test(q("#v-virus").innerText), "virus: lleva a la seguridad de Windows"); await captura("virus");
    if (q("#x-buscar").offsetParent) { q("#x-buscar").click(); await espera(() => !q("#x-buscar").disabled, "respuesta de Defender"); await ok(/En las pruebas no se analiza/.test(q("#x-estado").innerText), "virus: si Defender no puede, lo dice"); }
    q("[data-id=fondo]").click(); await espera(() => !q("#f-memoria").hidden, "memoria"); await di(texto("#v-fondo")); await ok(!/macOS|Mac\b/.test(q("#v-fondo").innerText), "memoria no habla de Mac"); await captura("memoria");
    await niega("quitar_de_papelera", { ids: ["C:\\Windows\\win.ini"], entiendo: true, canal: canal() }, "acepta algo de fuera de la Papelera");
    q("[data-id=limpiar]").click(); q("#v-proyectos [data-ver=papelera], #v-caches [data-ver=papelera]").click(); await espera(() => fila("#b-lista", "carpeta vieja"), "Papelera"); fila("#b-lista", "carpeta vieja").querySelector("input").click(); q("#b-quitar").click(); await abierto("eliminar de la Papelera"); q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados?$/.test(q("#d-titulo").textContent), "eliminado"); await cierra();
    await espera(() => !fila("#b-lista", "carpeta vieja") && fila("#b-lista", "se queda"), "quita solo lo marcado"); q("#b-vaciar").click(); await abierto("vaciar"); q("#d-ok").click(); q("#d-si").click(); await espera(() => /vaciada/.test(q("#d-titulo").textContent), "vaciada"); await cierra(); await di("bien: Papelera");
    q("[data-id=ajustes]").click(); await captura("ajustes"); await di(texto("#v-ajustes"));
    for (const v of document.querySelectorAll("main section, section[id^=v-]")) { v.hidden = false; }
    const sobra = [...document.body.innerText.matchAll(/[^\n]*(macOS|Finder|Time Machine|\bMac\b|Spotlight)[^\n]*/g)].map((m) => m[0]);
    if (sobra.length) await di(`AVISO, textos de Mac: ${sobra.join(" | ")}`);
    q("#borrar").click(); await abierto("borrar CleanBOX"); await di(dialogo()); q("#d-si").click(); await ok(/Marca la casilla/.test(dialogo()), "borrar CleanBOX pide la casilla");
    await di("FIN correcto"); q("#d-ok").click(); q("#d-si").click();
  } catch (e) { await di(`FALLO: ${e.message} — ${dialogo()}`); }
})();
