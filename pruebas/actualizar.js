// Acepta la versión nueva que se ofrece al abrir. Lo usa la prueba de actualizar, con CLEANBOX_GUION.
(async () => {
  const q = (s) => document.querySelector(s);
  const di = (texto) => window.__TAURI__.core.invoke("marca", { texto });
  for (let i = 0; i < 600; i++) {
    if (q("#dialogo").open && /disponible/.test(q("#d-titulo").textContent)) { await di(q("#dialogo").innerText.replace(/\n+/g, " | ")); q("#d-si").click(); break; }
    if (q("#dialogo").open) q("#d-no").click();
    await new Promise((r) => setTimeout(r, 100));
  }
  for (let i = 0; i < 1200; i++) {
    if (/No se ha podido/.test(q("#d-titulo").textContent)) { await di(`FALLO: ${q("#d-texto").textContent}`); return; }
    await new Promise((r) => setTimeout(r, 100));
  }
})();
