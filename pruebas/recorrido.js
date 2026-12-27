// Recorre la app como lo haría una persona. Lo lanza pruebas/recorrido.sh con un usuario falso.
(async () => {
  const di = (t) => window.__TAURI__.core.invoke("marca", { texto: t });
  const q = (s) => document.querySelector(s);
  const espera = async (f, que) => {
    for (let i = 0; i < 200; i++) { if (f()) return; await new Promise((r) => setTimeout(r, 50)); }
    throw new Error(`no llega: ${que}`);
  };
  const ok = (v, que) => { if (!v) throw new Error(que); return di(`bien: ${que}`); };
  const dialogo = () => q("#dialogo").innerText.replace(/\n+/g, " | ");
  const fila = (lista, t) => [...document.querySelectorAll(`${lista} .cache, ${lista} .dato`)].find((f) => f.innerText.includes(t));
  const listo = () => espera(() => !q("#analizar").disabled && q(".cache"), "análisis");
  try {
    await espera(() => q("#dialogo").open, "aviso de versión nueva"); await di(dialogo());
    await ok(/actualizado/.test(dialogo()) && /Música/.test(q("#d-lista").innerText) && /siguen igual/.test(dialogo()), "al actualizar dice qué permisos faltan");
    q("#d-no").click();
    // Hay una versión nueva, pero su descarga está cambiada: no se puede instalar.
    await espera(() => /9\.9\.9 está disponible/.test(dialogo()), "versión nueva"); await di(dialogo()); q("#d-si").click();
    await espera(() => /No se ha podido actualizar/.test(dialogo()), "rechazo"); await di(dialogo()); await ok(/firma/.test(dialogo()), "no instala una versión sin la firma de CleanBOX"); q("#d-no").click();
    await espera(() => q(".cache"), "primera caché"); await listo();
    await di(q("#lista").innerText.replace(/\n+/g, " | "));
    const invoca = window.__TAURI__.core.invoke;
    await ok([...q("#menu-abajo").children].map((b) => b.dataset.id).join() === "historial,ajustes" && [...q("#menu").children].map((b) => b.dataset.id).join() === "resumen,limpiar,archivos,apps,virus,fondo,tm,iphone", "el menú tiene ocho apartados, con Historial y Ajustes abajo");
    await ok(!q(".guardada") && q(".desconocida input") && q(".riesgo input"), "nada protegido de fábrica: todo se puede marcar");
    await ok(!q(".desconocida input:checked") && !q(".riesgo input:checked") && !q(".decide input:checked"), "lo que tiene riesgo sale sin marcar");
    window.contarProteccion(await invoca("proteger_prueba", { ruta: "Applications/SmowlCM.app" }));
    await di(dialogo()); await ok(/Actualizaciones/.test(dialogo()), "proteger SMOWL dice qué cubre");
    q("#d-no").click(); await new Promise((r) => setTimeout(r, 100)); await listo();
    window.contarProteccion(await invoca("proteger_prueba", { ruta: "Documentos/Codex" }));
    await ok(/Codex/.test(q("#d-lista").innerText), "proteger Documentos/Codex cubre su caché");
    q("#d-no").click(); await new Promise((r) => setTimeout(r, 100)); await listo();
    await ok(!q("#c-codex") && /La protege «Codex»/.test(q("#lista").innerText), "Codex sale protegida en la lista");
    await invoca("proteger_prueba", { ruta: "." }).then(() => { throw new Error("deja proteger todo el usuario"); }, (e) => di(`bien: ${e}`));
    await ok(q("#c-npm").checked && !q("#c-nuget").checked, "marcadas solo las seguras");
    q("[data-id=resumen]").click(); await espera(() => /2,5 GB/.test(fila("#r-lista", "Time Machine").innerText), "resumen");
    await di(q("#v-resumen").innerText.replace(/\n+/g, " | "));
    await ok(/2 elementos/.test(fila("#r-lista", "Papelera").innerText) && /Buscar/.test(fila("#r-lista", "Proyectos").innerText), "el resumen reúne lo que ocupa cada apartado");
    await espera(() => !q("#r-atasco").hidden, "aviso de copia retenida"); await ok(/Una copia antigua retiene 1,0 GB/.test(q("#r-atasco").innerText), "el resumen avisa de una copia que retiene espacio");
    const pulsa = (n) => fila("#r-lista", n).querySelector("button").click();
    pulsa("Papelera"); await espera(() => fila("#b-lista", "carpeta vieja"), "Papelera desde el resumen");
    await ok(q("aside [aria-current]").dataset.id === "limpiar" && q("#b-quitar").disabled && !q("#b-lista input:checked"), "Papelera: está en Limpiar y sin nada marcado");
    fila("#b-lista", "carpeta vieja").querySelector("input").click(); q("#b-quitar").click(); await espera(() => q("#dialogo").open, "confirmar"); await di(dialogo());
    q("#d-si").click(); await ok(/Marca la casilla/.test(dialogo()), "eliminar de la Papelera pide la casilla");
    q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados$/.test(q("#d-titulo").textContent), "eliminado de la Papelera"); await di(dialogo()); q("#d-no").click();
    await espera(() => !fila("#b-lista", "carpeta vieja"), "sin la carpeta"); await ok(fila("#b-lista", "se queda"), "Papelera: quita solo lo marcado");
    await invoca("quitar_de_papelera", { ids: ["/etc/hosts"], entiendo: true, canal: new window.__TAURI__.core.Channel() }).then(() => { throw new Error("acepta algo de fuera de la Papelera"); }, (e) => di(`bien: ${e}`));
    // El iPhone es inventado: sale de pruebas/iphone.json.
    q("[data-id=iphone]").click(); await ok(/Conecta el iPhone por cable/.test(q("#i-pasos").innerText) && q("#i-analizar").hidden, "sin iPhone enseña los pasos y no deja analizar"); await ok(q("#dialogo").open && /en desarrollo/.test(dialogo()), "iPhone: avisa de que está en desarrollo"); q("#d-no").click();
    await espera(() => !q("#i-analizar").hidden, "iPhone conectado"); await ok(!q("#i-pasos").children.length, "al conectarlo desaparecen los pasos");
    q("#i-analizar").click(); await espera(() => /10 apps/.test(q("#i-estado").textContent), "iPhone leído"); await di(q("#v-iphone").innerText.replace(/\n+/g, " | "));
    await ok(/47 GB/.test(q("#i-libre").textContent) && /11,\d GB/.test(fila("#i-lista", "Fotos y vídeos").innerText) && fila("#i-lista", "Vídeos cortos"), "el resumen del iPhone dice en qué se va el espacio");
    fila("#i-lista", "sin abrir").querySelector("button").click(); await ok(!q("#v-iapps").hidden && fila("#j-lista", "Juego viejo") && !fila("#j-lista", "Navegador") && !fila("#j-lista", "Banco"), "iPhone: las que llevan meses sin abrir, sin contar las que no tienen fecha");
    q("[data-iuso=nada]").click(); await ok(fila("#j-lista", "Banco") && !fila("#j-lista", "Juego viejo"), "iPhone: las que no tienen fecha van aparte");
    q("[data-iuso=todas]").click(); q("[data-iorden=nombre]").click(); await ok(/^Banco/.test(q("#j-lista").innerText.trim()) && !fila("#j-lista", "Fotos y"), "iPhone: se ordena por nombre");
    // Limpieza del iPhone inventado: nada marcado, se confirma junto y se puede parar.
    const pesta = (t) => [...document.querySelectorAll(".pestanas button")].find((b) => b.offsetParent && b.textContent === t).click();
    pesta("Limpiar"); await espera(() => fila("#k-lista", "Telegram"), "apps que se saben vaciar"); await ok(/Sin medir/.test(fila("#k-lista", "Telegram").innerText) && /Medir todas/.test(q("#k-medir").textContent), "iPhone: enseña qué apps se vacían sin tener que medir");
    fila("#k-lista", "Telegram").querySelector("input").click(); await ok(/Medir la marcada/.test(q("#k-medir").textContent), "iPhone: se miden solo las marcadas");
    q("#k-medir").click(); await ok(/No toques el iPhone/.test(dialogo()) && !q("#d-rueda").hidden, "iPhone: aviso con rueda mientras trabaja"); await espera(() => !q("#dialogo").open, "iPhone medido");
    await ok(!/Sin medir/.test(fila("#k-lista", "Telegram").innerText) && /Sin medir/.test(fila("#k-lista", "Vídeos cortos").innerText), "iPhone: la no marcada sigue sin medir"); fila("#k-lista", "Telegram").querySelector("input").click();
    pesta("Resumen"); fila("#i-lista", "Vídeos cortos").querySelector("button").click(); await ok(!q("#v-ilimpiar").hidden && fila("#k-lista", "Vídeos cortos").querySelector("input").checked, "iPhone: de Resumen a vaciar esa caché"); fila("#k-lista", "Vídeos cortos").querySelector("input").click();
    pesta("Archivos"); q("#ia-leer").click(); await espera(() => q("#ia-lista .dato") && !q("#dialogo").open, "carrete leído");
    await ok(/^Vídeo del/.test(q("#ia-lista .dato").innerText.trim()) && /0,3 GB/.test(q("#ia-lista .dato").innerText) && /2 vídeos/.test(q("#ia-estado").textContent), "iPhone: enseña primero lo que más ocupa");
    await ok(!q("#ia-rutas").children.length, "iPhone: sin rutas de apps que no tienes"); q("[data-itipo=foto]").click(); await ok(document.querySelectorAll("#ia-lista .dato").length === 1, "iPhone: separa fotos y vídeos"); q("[data-itipo=todo]").click();
    q("#ia-lista .dato").querySelectorAll("button")[1].click(); await espera(() => !q("#dialogo").open, "copia guardada");
    q("#ia-whatsapp button").click(); await espera(() => /Ya puedes elegir/.test(dialogo()), "WhatsApp abierto"); await ok(/3,1 GB/.test(dialogo()), "iPhone: WhatsApp dice lo que ocupan sus archivos grandes"); q("#d-no").click();
    pesta("Resumen"); q("#i-atajos").querySelectorAll("button")[2].click(); await ok(!q("#v-iapps").hidden, "iPhone: de Resumen a quitar apps"); pesta("Limpiar");
    await ok(!q("#k-lista input:checked") && !q("#j-lista input:checked") && q("#v-ilimpiar [data-irevisar]").disabled, "iPhone: nada sale marcado");
    fila("#k-lista", "Telegram").querySelector("input").click(); pesta("Apps"); q("[data-iorden=bytes]").click();
    for (const n of ["Vídeos cortos", "Juego viejo", "Linterna"]) fila("#j-lista", n).querySelector("input").click();
    await ok(fila("#j-lista", "Vídeos cortos").querySelector("[aria-pressed=true]").textContent === "Quitar y guardar datos", "iPhone: al marcar una app se conservan sus datos");
    fila("#j-lista", "Juego viejo").querySelectorAll(".opciones button")[1].click(); await ok(/Para siempre/.test(fila("#j-lista", "Juego viejo").innerText) && fila("#j-lista", "Juego viejo").classList.contains("siempre"), "iPhone: eliminar avisa de que es para siempre"); q("#v-iapps [data-irevisar]").click(); await di(dialogo());
    await ok(/4 cosas/.test(dialogo()) && /no hay Papelera/.test(dialogo()) && !q("#d-casilla").hidden, "iPhone: confirma cachés y apps juntas");
    q("#d-si").click(); await ok(/Marca la casilla/.test(q("#d-nota").textContent), "iPhone: perder datos pide marcar la casilla");
    q("#d-ok").click(); q("#d-si").click(); await espera(() => /eliminados del iPhone/.test(dialogo()), "iPhone limpiado"); await di(dialogo());
    await ok(/no deja eliminarla/.test(dialogo()) && /Juego viejo, con sus datos/.test(dialogo()) && /Vídeos cortos, conservando/.test(dialogo()), "iPhone: dice qué ha quitado y qué no"); q("#d-no").click();
    q("[data-id=historial]").click(); await ok(/iPhone · Quitado del iPhone/.test(q("#historial").innerText), "el Historial distingue lo del iPhone");
    q("[data-id=iphone]").click(); q("#d-no").click(); pesta("Resumen"); q("#i-analizar").click(); await espera(() => /8 apps/.test(q("#i-estado").textContent), "iPhone leído otra vez");
    pesta("Apps"); for (const n of ["Navegador", "Editor de fotos", "Música"]) fila("#j-lista", n).querySelector("input").click();
    q("#v-iapps [data-irevisar]").click(); q("#d-si").click(); await espera(() => q("#d-si").textContent === "Parar", "botón Parar"); q("#d-si").click();
    await espera(() => /Parado antes de tocarla/.test(dialogo()), "iPhone parado"); await di(dialogo()); await ok(fila("#d-lista", "Música").innerText.includes("Sin quitar"), "iPhone: Parar deja lo demás sin tocar"); q("#d-no").click();
    q("[data-id=apps]").click(); q("[data-id=limpiar]").click(); await ok(!q("#v-papelera").hidden, "cada apartado recuerda su última pestaña");
    q("#v-papelera [data-ver=caches]").click();

    q("#revisar").click(); await espera(() => q("#dialogo").open, "confirmación");
    await di(dialogo());
    await ok(/a la Papelera\?/.test(dialogo()) && document.activeElement.id === "d-no", "pide confirmar y el foco está en Cancelar");
    q("#d-no").click();
    await ok(!q("#dialogo").open && q("#c-npm"), "Cancelar no toca nada");

    q("#revisar").click(); await espera(() => q("#dialogo").open, "confirmación");
    q("#d-si").click(); q("#d-si").click();
    await espera(() => /en la Papelera$/.test(q("#d-titulo").textContent), "resultado de Papelera");
    await di(dialogo()); q("#d-no").click(); await listo();
    await ok(!q("#c-npm") && q("#c-nuget"), "lo limpiado desaparece y lo demás sigue");

    q("#c-ide-antiguos ~ .excluir").click();
    await espera(() => !q("#c-ide-antiguos") && q("#c-nuget"), "protección desde la lista"); await listo();
    await ok(/JetBrains/.test(q("#protegidas").textContent), "la protección sale en Ajustes");

    q("[data-modo=definitivo]").click(); q("#c-nuget").click(); q(".desconocida input").click(); q("#revisar").click();
    await espera(() => q("#dialogo").open, "confirmación definitiva");
    await di(dialogo());
    await ok(/no se puede deshacer/.test(dialogo()) && q("#d-si").classList.contains("peligro"), "lo definitivo avisa");
    await invoca("limpiar_caches", { ids: ["?rara"], modo: "definitivo", entiendo: false, canal: new window.__TAURI__.core.Channel() })
      .then(() => { throw new Error("borra sin la casilla"); }, (e) => di(`bien: ${e}`));
    q("#d-si").click();
    await ok(/Marca la casilla/.test(dialogo()) && q("#dialogo").open, "con riesgo pide marcar la casilla");
    q("#d-ok").click(); q("#d-si").click();
    await espera(() => /eliminados$/.test(q("#d-titulo").textContent), "resultado definitivo");
    await di(dialogo()); q("#d-no").click(); await listo();

    await di(q("#historial").innerText.replace(/\n+/g, " | "));
    await ok(q("#historial").querySelectorAll(".grupo").length === 5, "el historial tiene las limpiezas hechas");

    const abierto = (que) => espera(() => q("#dialogo").open, que);
    const cierra = async () => { q("#d-no").click(); await new Promise((r) => setTimeout(r, 100)); };
    q("[data-modo=papelera]").click();

    const vuelve = [...q("#historial").querySelectorAll("button")].filter((b) => b.textContent === "Devolver");
    await ok(vuelve.length === 4 && /Devolver todo/.test(q("#historial").innerText), "el historial ofrece devolver lo que sigue en la Papelera");
    vuelve.find((b) => /Chrome/.test(b.getAttribute("aria-label"))).click(); await abierto("devuelto"); await di(dialogo());
    await ok(/Devuelto a su sitio/.test(dialogo()) && /Devuelto/.test(q("#historial").innerText), "devuelve una caché"); await cierra(); await listo();
    await ok(q("#c-chrome") || /Chrome/.test(q("#lista").innerText), "lo devuelto vuelve a salir en la lista");
    await invoca("devolver", { momento: 1, cual: null }).then(() => { throw new Error("devuelve algo inventado"); }, (e) => di(`bien: ${e}`));

    q("[data-id=ajustes]").click(); await espera(() => document.querySelectorAll("#permisos .dato").length === 5, "permisos en Ajustes");
    q("#permisos button").click(); await espera(() => document.querySelectorAll("#permisos .dado").length === 1, "permiso dado"); await di("bien: se puede permitir una carpeta desde Ajustes");

    q("[data-id=resumen]").click(); pulsa("Archivos grandes"); await abierto("aviso de permisos");
    await ok(/Documentos, Descargas y Música/.test(dialogo()) && q("[data-elige=siempre]").getAttribute("aria-pressed") === "true", "antes de buscar explica los permisos y propone recordarlos");
    q("[data-elige=sesion]").click(); q("#d-si").click();
    const enResumen = async (n, cifra) => {
      await espera(() => /Ver$/.test(fila("#r-lista", n).innerText.trim()), `resultado de ${n}`); await di(fila("#r-lista", n).innerText.replace(/\n+/g, " | "));
      await ok(!q("#v-resumen").hidden && !q("dialog").open && cifra.test(fila("#r-lista", n).innerText), `${n}: busca y enseña el tamaño sin salir del Resumen`);
      pulsa(n);
    };
    await enResumen("Archivos grandes", /de más de 100 MB[^]*0,2 GB/); await espera(() => !q("#v-archivos").hidden && !q("#a-buscar").disabled && q("#a-lista .cache"), "Ver lleva a los archivos");
    await di(q("#a-lista").innerText.replace(/\n+/g, " | "));
    await ok(!q("#a-lista input:checked") && !fila("#a-lista", "peli.mov") && !fila("#a-lista", "Codex").querySelector("input"), "archivos: nada marcado, filtra por tamaño y respeta Codex");
    q("[data-min='50']").click(); await ok(/Guardado el|guardado el|Último uso/.test(fila("#a-lista", "vieja.bin").innerText), "archivos: dice cuándo se usó");
    q("[data-hace='365']").click(); await ok(fila("#a-lista", "vieja.bin") && document.querySelectorAll("#a-lista .cache").length === 1, "archivos: filtra los que llevan más de un año sin usar"); q("[data-hace='0']").click();
    q("[data-fila=uso]").click(); await ok(/vieja\.bin/.test(q("#a-lista .cache").innerText), "archivos: ordena por último uso"); q("[data-fila=bytes]").click(); await ok(!/vieja\.bin/.test(q("#a-lista .cache").innerText), "archivos: vuelve a ordenar por tamaño");
    q("[data-min='50']").click(); fila("#a-lista", "peli.mov").querySelector("input").click();
    q("[data-min='100']").click(); await ok(q("#a-quitar").disabled, "lo que deja de verse se desmarca");
    q("[data-min='50']").click(); fila("#a-lista", "peli.mov").querySelector("input").click(); q("#a-quitar").click();
    await abierto("confirmar archivo"); await di(dialogo()); q("#d-si").click();
    await espera(() => /en la Papelera$/.test(q("#d-titulo").textContent), "archivo en la Papelera"); await cierra();
    await espera(() => !q("#a-buscar").disabled && !fila("#a-lista", "peli.mov"), "lista sin la película");
    fila("#a-lista", "tesis.bin").querySelector("input").click(); q("#a-quitar").click(); await abierto("confirmar tesis"); q("#d-si").click();
    await espera(() => /en la Papelera$/.test(q("#d-titulo").textContent), "tesis en la Papelera"); await ok(/desde Historial/.test(dialogo()), "el resultado dice que se puede devolver"); await cierra();
    q("#historial button[aria-label^='Devolver tesis']").click(); await abierto("tesis devuelta"); await cierra();
    await espera(() => !q("#a-buscar").disabled && fila("#a-lista", "tesis.bin"), "tesis en la lista otra vez"); await di("bien: devuelve un archivo personal");
    await invoca("quitar_archivos", { ids: [], modo: "definitivo", entiendo: false, canal: new window.__TAURI__.core.Channel() })
      .then(() => { throw new Error("archivos sin casilla"); }, (e) => di(`bien: ${e}`));
    q("#v-archivos [data-modo=definitivo]").click(); fila("#a-lista", "disco.iso").querySelector("input").click(); q("#a-quitar").click();
    await abierto("confirmar definitivo"); q("#d-si").click(); await ok(/Marca la casilla/.test(dialogo()), "archivos: lo definitivo pide la casilla");
    q("#d-ok").click(); q("#d-si").click();
    await espera(() => /eliminados$/.test(q("#d-titulo").textContent), "archivo eliminado"); await cierra();

    q("[data-ver=duplicados]").click(); q("#u-buscar").click(); await espera(() => fila("#u-lista", "tema (1).bin") && !q("#u-buscar").disabled, "duplicados");
    await di(q("#u-lista").innerText.replace(/\n+/g, " | "));
    await ok(!q("#u-lista input:checked") && q("aside [aria-current]").dataset.id === "archivos", "duplicados: nada marcado");
    q("#u-0-0").click(); q("#u-0-1").click(); await ok(q("#u-0-0").checked && !q("#u-0-1").checked && /al menos una/.test(q("#u-estado").textContent), "no deja marcar la última copia");
    q("#u-0-0").click(); q("#u-lista .titulo button").click(); await ok(!q("#u-0-0").checked && q("#u-0-1").checked, "«Dejar una» propone quitar la de Descargas");
    q("#u-quitar").click(); await abierto("confirmar copia"); await di(dialogo()); q("#d-ok").click(); q("#d-si").click();
    await espera(() => /eliminados$/.test(q("#d-titulo").textContent), "copia eliminada"); await cierra();
    await espera(() => !q("#u-buscar").disabled && !fila("#u-lista", "tema"), "sin duplicados"); await di("bien: quita la copia y deja el original");

    q("#v-archivos [data-modo=papelera]").click(); q("[data-id=resumen]").click(); pulsa("Proyectos"); await espera(() => /Buscando|Ver$/.test(fila("#r-lista", "Proyectos").innerText.trim()), "buscando proyectos"); await enResumen("Proyectos", /8 MB/); await espera(() => !q("#v-proyectos").hidden, "Ver lleva a los proyectos");
    await espera(() => fila("#y-lista", "node_modules") && !q("#y-buscar").disabled, "proyectos"); await di(q("#y-lista").innerText.replace(/\n+/g, " | "));
    await ok(document.querySelectorAll("#y-lista input").length === 1 && !q("#y-lista input:checked"), "proyectos: solo sale lo que se puede recrear, sin marcar");
    q("#y-0").click(); q("#y-quitar").click(); await abierto("confirmar proyecto"); await di(dialogo()); q("#d-si").click();
    await espera(() => /en la Papelera$/.test(q("#d-titulo").textContent), "proyecto en la Papelera"); await cierra(); await di("bien: limpia un proyecto");

    q("[data-id=archivos]").click(); q("#v-duplicados [data-ver=mapa]").click(); q("#m-mirar").click(); await espera(() => q("#m-lista .dato") && q(".trozo"), "mapa");
    fila("#m-lista", "Tu usuario").querySelector("button:last-child").click(); await espera(() => q("#m-camino").children.length === 2, "entrar en el mapa");
    await di(q("#m-lista").innerText.replace(/\n+/g, " | "));
    await ok(q("#m-lista .dato") && !q("#v-mapa .quita, #v-mapa input"), "el mapa entra en carpetas y no puede borrar");
    q("#m-camino button").click(); await espera(() => q("#m-camino").children.length === 1, "volver atrás");
    await ok(/La próxima vez/.test(q("#m-crece").innerText), "la primera vez apunta cómo está el disco");
    await invoca("engorda"); q("#m-mirar").click(); await espera(() => /\+31 MB/.test(q("#m-crece").innerText), "crecimiento"); await di(q("#m-crece").innerText.replace(/\n+/g, " | "));
    await ok(/nuevo\.bin/.test(q("#m-crece").innerText) && q("#m-crece").querySelectorAll(".dato").length === 1, "señala justo lo que ha crecido");

    q("[data-id=apps]").click();
    await espera(() => fila("#p-lista", "Vieja") && !q("#p-actualizar").disabled, "apps");
    await di(q("#p-lista").innerText.replace(/\n+/g, " | "));
    await ok(!fila("#p-lista", "CleanBOX") && !/Desinstalar/.test(fila("#p-lista", "SmowlCM").innerText), "apps: no sale CleanBOX y SMOWL está protegida");
    q("[data-orden=nombre]").click(); const nombres = [...document.querySelectorAll("#p-lista .cache b")].map((b) => b.textContent);
    await ok(nombres.join() === [...nombres].sort((a, b) => a.localeCompare(b, "es")).join(), "apps: ordena por nombre");
    q("[data-uso='30']").click(); await ok(!fila("#p-lista", "Vieja"), "apps: una recién instalada no sale como sin usar");
    q("[data-uso=nada]").click(); await ok([...document.querySelectorAll("#p-lista .cache")].every((f) => /sin fecha/.test(f.innerText)), "apps: «Sin fecha» solo enseña las que no la tienen");
    q("[data-uso=todas]").click(); q("[data-orden=bytes]").click();
    fila("#p-lista", "Vieja").querySelector("[aria-expanded]").click(); await espera(() => q(".detalle"), "detalles");
    await di(q(".detalle").innerText.replace(/\n+/g, " | "));
    await ok(/No tengo una explicación/.test(q(".detalle").innerText) && document.activeElement.getAttribute("aria-expanded") === "true", "una app desconocida lo dice y el foco sigue en su botón");
    fila("#p-lista", "Vieja").querySelector("[aria-expanded]").click(); await espera(() => !q(".detalle"), "detalles cerrados");
    fila("#p-lista", "Falsa").querySelector(".quita").click(); await abierto("app abierta");
    await ok(/está abierta/.test(dialogo()), "una app abierta no se puede quitar"); await cierra();
    fila("#p-lista", "Ajena").querySelector(".quita").click(); await abierto("app de Finder");
    await ok(/desde Finder/.test(dialogo()), "la que pide contraseña va por Finder");
    q("#d-si").click(); await espera(() => /Ya la he quitado/.test(q("#d-si").textContent), "paso de Finder");
    q("#d-si").click(); await espera(() => /sigue en su sitio/.test(dialogo()), "aviso de que sigue"); await cierra();
    fila("#p-lista", "Vieja").querySelector(".quita").click(); await abierto("desinstalar"); await di(dialogo());
    await ok(document.querySelectorAll("#d-lista input").length === 2 && document.querySelectorAll("#d-lista input:checked").length === 1, "los datos de la app salen sin marcar");
    q("#d-modo [data-modo=definitivo]").click(); await ok(!q("#d-casilla").hidden && /del todo/.test(q("#d-si").textContent), "cambiar a definitivo pide la casilla");
    q("#d-modo [data-modo=papelera]").click(); q("#d-si").click();
    await espera(() => /en la Papelera$/.test(q("#d-titulo").textContent), "app quitada"); await di(dialogo()); await cierra();
    await espera(() => !q("#p-actualizar").disabled && !fila("#p-lista", "Vieja"), "lista sin Vieja");

    q("#v-apps [data-ver=restos]").click(); q("#o-buscar").click(); await espera(() => fila("#o-lista", "Antigua") && !q("#o-buscar").disabled, "restos");
    await di(q("#o-lista").innerText.replace(/\n+/g, " | "));
    await ok(!q("#o-lista input:checked") && !/smowl/i.test(q("#o-lista").innerText) && !/com\.prueba/.test(q("#o-lista").innerText), "restos: nada marcado, y no sale nada de SMOWL ni de apps instaladas");
    fila("#o-lista", "Antigua").querySelector("input").click(); q("#o-quitar").click(); await abierto("confirmar restos"); await di(dialogo()); q("#d-si").click();
    await espera(() => /en la Papelera$/.test(q("#d-titulo").textContent), "restos en la Papelera"); await cierra(); await espera(() => !q("#o-buscar").disabled && !fila("#o-lista", "Antigua"), "sin restos"); await di("bien: quita los restos de una app borrada");

    q("[data-id=virus]").click(); q("#x-buscar").click(); await Promise.race([espera(() => !q("#x-buscar").disabled && /PRUEBA/.test(q("#x-lista").innerText), "virus"), abierto("permiso de Descargas")]).catch(() => 0);
    if (q("dialog").open) { await di(dialogo()); q("#d-si").click(); }
    await espera(() => !q("#x-buscar").disabled && fila("#x-lista", "factura"), "virus en Descargas"); await di(q("#x-lista").innerText.replace(/\n+/g, " | "));
    await ok(fila("#x-lista", "Mala").querySelector("input").checked && fila("#x-lista", "factura").querySelector("input").checked && !fila("#x-lista", "com.inventada.raro").querySelector("input").checked, "virus: lo conocido sale marcado y lo raro no");
    await ok(!/com\.inventada\.normal|Falsa|SmowlCM/.test(q("#x-lista").innerText) && /Se abre solo/.test(fila("#x-lista", "Mala").innerText), "no señala lo normal y dice que se abre solo");
    await invoca("quitar_virus", { ids: ["/bin/ls"], modo: "papelera", entiendo: true, canal: new window.__TAURI__.core.Channel() }).then(() => { throw new Error("quita algo que no se vio"); }, (e) => di(`bien: ${e}`));
    fila("#x-lista", "com.inventada.raro").querySelector("input").click(); q("#x-quitar").click(); await abierto("confirmar virus"); await di(dialogo()); q("#d-si").click();
    await espera(() => /quitados$/.test(q("#d-titulo").textContent), "virus quitados"); await di(dialogo()); await cierra();
    await espera(() => !q("#x-buscar").disabled && /No he encontrado virus/.test(q("#x-lista").innerText), "vuelve a buscar solo"); await ok(!q("#x-lista input"), "al volver a buscar ya no hay nada");

    q("[data-id=fondo]").click(); await espera(() => fila("#f-lista", "Falsa"), "programas"); await ok(q("#f-arranque").getBoundingClientRect().top < fila("#f-lista", "Falsa").getBoundingClientRect().top, "el consejo de los ítems de inicio va antes de la lista");
    await di(q("#v-fondo").innerText.replace(/\n+/g, " | "));
    await ok(!q("#f-memoria").hidden && /macOS/.test(q("#f-leyenda").textContent) && /Al cerrarlo: no la conozco/.test(fila("#f-lista", "Falsa").innerText) && !fila("#f-lista", "CleanBOX")?.querySelector("button"), "enseña la memoria de todo el equipo y no se cierra a sí misma");
    fila("#f-lista", "Falsa").querySelector("button").click(); await abierto("cerrar programa"); q("#d-si").click();
    await espera(() => !q("#dialogo").open && !fila("#f-lista", "Falsa"), "programa cerrado"); await di("bien: cierra un programa");

    q("[data-id=tm]").click(); await espera(() => q("#t-lista .cache"), "copias");
    await ok(document.querySelectorAll("#t-lista input").length === 2 && !q("#t-lista input:checked") && q("#t-borrar").disabled, "copias: salen dos y sin marcar");
    await di(q("#v-tm").innerText.replace(/\n+/g, " | "));
    await ok(/T7/.test(q("#t-externa").textContent) && q("#t-titulo").textContent, "Time Machine aconseja y dice qué disco hay");
    await espera(() => /2,5 GB en total/.test(q("#t-cuantas").textContent), "tamaños de las copias");
    await ok(/1,0 GB/.test(fila("#t-lista", "20 de diciembre").innerText) && /Prescindible/.test(fila("#t-lista", "20 de diciembre").innerText) && /Es la base/.test(fila("#t-lista", "26 de diciembre").innerText) && /10 sept 2024/.test(q("#t-externa").textContent), "cada copia dice cuánto ocupa y para qué sirve");
    if (!q("#t-viejas").hidden) { q("#t-viejas").click(); await ok(q("#t-0").checked && !q("#t-1").checked, "marca solo las antiguas"); q("#t-0").click(); }
    q("#t-punto").click(); await abierto("punto"); q("#d-si").click(); await espera(() => /Punto creado/.test(dialogo()), "punto creado"); await cierra();
    await espera(() => document.querySelectorAll("#t-lista input").length === 3, "tres copias"); await di("bien: crea un punto de restauración");
    q("#t-0").click(); q("#t-1").click(); await espera(() => /2 copias · 2,5 GB/.test(q("#t-suma").textContent), "suma de copias"); q("#t-borrar").click(); await abierto("confirmar copias"); await di(dialogo());
    q("#d-si").click(); await ok(/Marca la casilla/.test(dialogo()), "las copias piden la casilla");
    q("#d-ok").click(); q("#d-si").click(); await espera(() => /1 copia borrada/.test(q("#d-titulo").textContent), "copia borrada");
    await di(dialogo()); await ok(/sudo tmutil deletelocalsnapshots 2026-12-20-171917/.test(dialogo()), "si macOS no deja, explica cómo"); await cierra();
    await espera(() => document.querySelectorAll("#t-lista input").length === 2, "quedan dos copias");
    await di(q("#historial").innerText.replace(/\n+/g, " | "));
    await ok(q("#historial").querySelectorAll(".grupo").length === 14, "el historial apunta todas las secciones");
    q("[data-id=limpiar]").click(); q("#v-proyectos [data-ver=papelera]").click(); await espera(() => fila("#b-lista", "peli.mov"), "papelera"); await di(q("#v-papelera").innerText.replace(/\n+/g, " | "));
    await invoca("vaciar_papelera", { entiendo: false, canal: new window.__TAURI__.core.Channel() }).then(() => { throw new Error("papelera sin casilla"); }, (e) => di(`bien: ${e}`));
    q("#b-vaciar").click(); await abierto("vaciar"); await di(dialogo()); q("#d-si").click(); await ok(/Marca la casilla/.test(dialogo()), "vaciar la Papelera pide la casilla");
    q("#d-ok").click(); q("#d-si").click(); await espera(() => /Papelera vaciada/.test(q("#d-titulo").textContent), "papelera vaciada"); await di(dialogo()); await cierra();
    await espera(() => q("#b-vaciar").disabled && /vacía/.test(q("#b-titulo").textContent), "papelera vacía"); await di("bien: después de vaciarla no deja repetir");
    await ok(![...q("#historial").querySelectorAll("button")].length, "vaciada la Papelera, ya no ofrece devolver");
    q("[data-id=ajustes]").click(); await espera(() => document.querySelectorAll("#permisos .dado").length === 4, "permisos dados");
    await ok(q("[data-recuerdo=sesion]").getAttribute("aria-pressed") === "true", "Ajustes enseña los permisos y lo elegido");
    for (const [a, claro] of [["gris", true], ["titanio", false]]) {
      q(`[data-aspecto=${a}]`).click();
      await espera(() => matchMedia("(prefers-color-scheme: light)").matches === claro, `aspecto ${a}`);
      await di(`bien: aspecto ${a}`);
    }
    await di(q("#sistema").textContent);
    q("#vaciar").click(); q("#d-si").click();
    await espera(() => /Aún no/.test(q("#historial").textContent) && !q("#dialogo").open, "historial vacío");
    q("#borrar").click(); q("#d-si").click();
    await ok(/Marca la casilla/.test(dialogo()), "borrar CleanBOX pide marcar la casilla");
    await di("FIN correcto");
    q("#d-ok").click(); q("#d-si").click();
  } catch (e) { await di(`FALLO: ${e.message} — ${dialogo()}`); }
})();
