// Correo abierto.
import { $, $$, aviso, con, cuenta, esc, fechaLarga, mal, nodo, nombreDe, olvidarFoto, orden, peso, ponerFoto, preguntar, sistema } from "./nucleo.js";
import { icono } from "./iconos.js";
import { depurar, deTexto } from "./depurar.js";
import { carpetaId, estado, ir, nombreCarpeta, volver } from "./app.js";
import { borrar, eliminar } from "./lista.js";
import { trasladar } from "./archivos.js";

const gente = (l) => l.map((p) => `<span title="${esc(p.correo)}">${esc(nombreDe(p))}${p.nombre ? ` <small>&lt;${esc(p.correo)}&gt;</small>` : ""}</span>`).join(", ");

/** Abre un enlace en el navegador; si el texto muestra una dirección y lleva a otra, lo advierte. */
export async function abrirEnlace(a) {
  const u = a.getAttribute("href") || "";
  if (/^mailto:/i.test(u)) {
    const m = new URL(u), q = m.searchParams;
    return ir("redactar", { para: decodeURIComponent(m.pathname).split(",").filter(Boolean).map((correo) => ({ nombre: "", correo })), asunto: q.get("subject") || "", cuerpo: q.get("body") || "" });
  }
  let real;
  try { real = new URL(u); } catch { return; }
  const visto = a.textContent.trim().match(/^(?:https?:\/\/)?((?:[\w-]+\.)+[a-z]{2,})(?:[/?#]|$)/i)?.[1]?.toLowerCase().replace(/^www\./, "");
  const va = real.hostname.toLowerCase().replace(/^www\./, "");
  if (visto && va !== visto && !va.endsWith(`.${visto}`)) {
    const v = await preguntar({ titulo: "Este enlace no lleva a donde dice", html: `<p>El texto muestra <b>${esc(visto)}</b>, pero abre <b>${esc(va)}</b>. Es una táctica común de engaño.</p>`, botones: [{ valor: "si", texto: "Abrir de todos modos", clase: "rojo" }] });
    if (!v) return;
  }
  sistema("abrir_enlace", { enlace: real.href }).catch(mal);
}

const politica = (remotas) => `<meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:${remotas ? " https: http:" : ""}; style-src 'unsafe-inline'; font-src data:"><meta name="referrer" content="no-referrer">`;

/** Marco sin permiso para ejecutar programas, que crece con el contenido. */
export function marco(limpio, { remotas = false, alTeclear } = {}) {
  const claro = document.documentElement.dataset.tema === "claro";
  const s = getComputedStyle(document.documentElement), v = (n) => s.getPropertyValue(n).trim();
  const papel = !limpio.sencillo;
  const f = nodo(`<iframe class="marco ${papel ? "papel" : ""}" sandbox="allow-same-origin" title="Contenido del correo"></iframe>`);
  const texto = papel ? "#06141B" : v("--texto"), enlace = papel ? "#1F4E70" : v("--enlace");
  f.srcdoc = `<!DOCTYPE html><html><head>${politica(remotas)}<style>
    html{color-scheme:${papel || claro ? "light" : "dark"};overflow:hidden}
    body{margin:0;${papel ? "padding:22px 24px;" : ""}color:${texto};font:15px/1.65 Poppins,"Segoe UI",sans-serif;overflow-wrap:anywhere;background:transparent;display:flow-root}
    a{color:${enlace}} img{max-width:100%;height:auto} img.sin-imagen{display:none} table{max-width:100%} pre{white-space:pre-wrap;font:inherit}
    .texto{white-space:pre-wrap} .cita,blockquote{opacity:.72} blockquote{margin:12px 0 0 2px;padding-left:14px;border-left:2px solid ${v("--linea")}} body>:first-child{margin-top:0}
    ${papel ? "" : `body *{color:inherit!important;background:transparent!important;font-family:inherit!important} body a{color:${enlace}!important}`}
    </style></head><body>${limpio.html}</body></html>`;
  f.onload = () => {
    const d = f.contentDocument;
    // Las letras del programa, también dentro del marco.
    document.fonts.forEach((x) => d.fonts?.add(x));
    const medir = () => {
      const ancho = d.documentElement.scrollWidth;
      // Un diseño más ancho que la pantalla se reduce para verse completo.
      if (!d.body.style.zoom && ancho > f.clientWidth + 2) d.body.style.zoom = Math.max(f.clientWidth / ancho, 0.45);
      f.style.height = `${Math.ceil(d.body.getBoundingClientRect().height) + 2}px`;
    };
    medir();
    new ResizeObserver(medir).observe(d.body);
    $$("img", d).forEach((i) => i.addEventListener("load", medir));
    const cual = (e) => e.target.closest?.("a[href]");
    const pulsa = (e) => { const a = cual(e); if (e.type === "auxclick" && e.button !== 1) return; e.preventDefault(); if (a) abrirEnlace(a); };
    d.addEventListener("click", pulsa);
    d.addEventListener("auxclick", pulsa);
    d.addEventListener("mouseover", (e) => { const a = cual(e), t = $("#destino"); t.textContent = a ? a.getAttribute("href") : ""; t.classList.toggle("ve", !!a); });
    d.addEventListener("mouseleave", () => $("#destino").classList.remove("ve"));
    if (alTeclear) d.addEventListener("keydown", (e) => { if (e.key === "Escape" || e.key === "Delete" || e.ctrlKey && /^[fnp]$/i.test(e.key)) { if (e.ctrlKey) e.preventDefault(); document.dispatchEvent(new KeyboardEvent("keydown", { key: e.key, ctrlKey: e.ctrlKey, bubbles: true })); } });
  };
  return f;
}

export async function verLector(p, d) {
  p.append(nodo(`<section class="hoja lectura"><div class="cargando">${icono("actualizar")}</div></section>`));
  let m;
  try { m = await orden("abrir", { id: d.id }); } catch (e) {
    p.replaceChildren(nodo(`<section class="hoja lectura"><header class="cabecera"><button class="redondo" id="volver" title="Volver">${icono("atras")}</button></header><div class="vacio">${icono("sin_red")}<h2>No se pudo abrir</h2><p>${esc(e)}</p></div></section>`));
    $("#volver", p).onclick = volver;
    return {};
  }
  d.carpeta = m.carpeta;
  const definitivo = m.papel === "papelera" || m.papel === "spam";
  const datos = { remotas: false };
  const todos = [...m.para, ...m.cc].filter((x) => x.correo !== cuenta.actual && x.correo !== m.de.correo);
  const persona = m.propio ? m.para[0] || m.de : m.de;
  const v = m.verificacion || {};
  const dudoso = !m.propio && (v.dmarc === "fail" || (!v.dmarc && v.spf === "fail" && v.dkim !== "pass"));
  p.replaceChildren(nodo(`<section class="hoja lectura">
    <header class="cabecera">
      <button class="redondo" id="volver" title="Volver (Esc)">${icono("atras")}</button>
      <span class="ruta">${esc(nombreCarpeta(carpetaId(m.carpeta)) || m.carpeta_nombre)}</span>
      <div class="opciones-correo">
        ${definitivo ? `<button id="devolver">${icono("devolver")}<span>${m.papel === "spam" ? "No es spam" : "Recuperar"}</span></button>` : `
        <button id="pendiente" aria-pressed="${m.pendiente}" class="${m.pendiente ? "puesto" : ""}">${icono("pendiente")}<span>${m.pendiente ? "Pendiente" : "Marcar pendiente"}</span></button>
        <button id="trasladar">${icono("trasladar")}<span>Trasladar</span></button>
        <button id="no-abierto" title="Dejar como sin abrir">${icono("no_abierto")}</button>`}
        <button id="borrar" class="rojo" title="${definitivo ? "Eliminar definitivamente" : "Borrar"}">${icono("papelera")}</button>
      </div>
    </header>
    <div class="encabezado">
      <button class="foto grande" title="Cambiar la foto de ${esc(nombreDe(persona))}"></button>
      <div class="ficha">
        <h1>${esc(m.asunto || "(sin asunto)")}</h1>
        <dl>
          <dt>De</dt><dd>${gente([m.de])}</dd>
          <dt>Para</dt><dd>${gente(m.para) || "—"}</dd>
          ${m.cc.length ? `<dt>Copia</dt><dd>${gente(m.cc)}</dd>` : ""}
          ${m.cco.length ? `<dt>Copia oculta</dt><dd>${gente(m.cco)}</dd>` : ""}
          <dt>${m.propio ? "Enviado" : "Recibido"}</dt><dd>${esc(fechaLarga(m.fecha))}</dd>
        </dl>
      </div>
    </div>
    <div class="cuerpo rollo">
      ${dudoso ? `<div class="franja alerta">${icono("alerta")}<span>El servidor no pudo comprobar que este correo venga de verdad de <b>${esc(m.de.correo.split("@")[1])}</b>. No abra enlaces ni adjuntos si no lo esperaba.</span></div>` : ""}
      <div class="franja" id="remotas" hidden>${icono("imagen")}<span></span><button class="boton chico">Mostrar</button></div>
      <div id="contenido"></div>
      ${m.adjuntos.length ? `<div class="adjuntos"><h2>${m.adjuntos.length === 1 ? "1 adjunto" : `${m.adjuntos.length} adjuntos`}</h2><div>${m.adjuntos.map((a) => `<div class="adjunto ${a.peligroso ? "peligroso" : ""}" data-i="${a.indice}">${icono(a.tipo.startsWith("image/") ? "imagen" : "archivo")}<span><b title="${esc(a.nombre)}">${esc(a.nombre)}</b><small>${peso(a.tam)}${a.peligroso ? " · puede ser dañino" : ""}</small></span>${a.peligroso ? "" : `<button class="abrir" title="Abrir">${icono("ver")}</button>`}<button class="guardar" title="Guardar en…">${icono("descargar")}</button></div>`).join("")}</div></div>` : ""}
    </div>
    <footer class="herramientas">
      ${m.papel === "spam" ? "" : `<button id="contestar">${icono("contestar")}Contestar</button>${todos.length ? `<button id="todos">${icono("todos")}Contestar a todos</button>` : ""}<button id="reenviar">${icono("reenviar")}Reenviar</button>`}
      <button id="imprimir">${icono("imprimir")}Imprimir</button>
      <button id="exportar" class="resalta">${icono("pdf")}Exportar PDF</button>
    </footer>
  </section>`));

  const limpio = () => (m.html ? depurar(m.html, { incrustadas: m.incrustadas, remotas: datos.remotas }) : { html: deTexto(m.texto || ""), bloqueadas: 0, sencillo: true });
  function pintarCuerpo() {
    const l = limpio(), r = $("#remotas", p);
    r.hidden = !l.bloqueadas;
    $("span", r).textContent = `${l.bloqueadas === 1 ? "Una imagen de internet está bloqueada" : `${l.bloqueadas} imágenes de internet están bloqueadas`} para que el remitente no sepa cuándo lo leyó.`;
    $("#contenido", p).replaceChildren(marco(l, { remotas: datos.remotas, alTeclear: true }));
  }
  pintarCuerpo();
  $("#remotas button", p).onclick = () => { datos.remotas = true; pintarCuerpo(); };
  ponerFoto($(".foto", p), persona);
  $(".foto", p).onclick = () => cambiarFoto(persona, () => ponerFoto($(".foto", p), persona));
  $("#volver", p).onclick = volver;

  const b = (id, f) => { const x = $(`#${id}`, p); if (x) x.onclick = () => f(x); };
  b("pendiente", (x) => con(x, async () => {
    await orden("marcar", { ids: [m.id], marca: "pendiente", valor: !m.pendiente });
    m.pendiente = !m.pendiente;
    x.classList.toggle("puesto", m.pendiente);
    x.setAttribute("aria-pressed", m.pendiente);
    $("span", x).textContent = m.pendiente ? "Pendiente" : "Marcar pendiente";
    aviso(m.pendiente ? "Quedó pendiente de contestar." : "Ya no está pendiente.");
  }));
  b("trasladar", async (x) => { if (await trasladar([m.id], x)) volver(); });
  b("no-abierto", (x) => con(x, async () => { await orden("marcar", { ids: [m.id], marca: "visto", valor: false }); volver(); }));
  b("borrar", async (x) => { if (await (definitivo ? eliminar : borrar)([m.id], x)) volver(); });
  b("devolver", (x) => con(x, async () => { await orden("devolver", { ids: [m.id] }); aviso(m.propio ? "Devuelto a Enviados." : "Devuelto a Recibidos."); volver(); }));

  // La cita usa el correo ya depurado; las imágenes de internet no se arrastran si no se mostraron.
  const cita = () => { const l = limpio(); return l.html; };
  const linea = `El ${fechaLarga(m.fecha).toLowerCase()}, ${nombreDe(m.de)}${m.de.nombre ? ` &lt;${esc(m.de.correo)}&gt;` : ""} escribió:`;
  const re = (pre) => (new RegExp(`^\\s*${pre}\\s*:`, "i").test(m.asunto) ? m.asunto : `${pre}: ${m.asunto}`);
  const quienes = m.propio ? m.para : m.responder_a.length ? m.responder_a : [m.de];
  const contestar = (cc) => ir("redactar", { para: quienes, cc, asunto: re("Re"), responde_a: m.id, cita: { linea, html: cita() } });
  b("contestar", () => contestar([]));
  b("todos", () => contestar(todos.filter((x) => !quienes.some((q) => q.correo === x.correo))));
  b("reenviar", () => ir("redactar", {
    asunto: re("Rv"), responde_a: m.id, reenvia: true, de_original: { id: m.id, adjuntos: m.adjuntos },
    cita: { linea: `———— Correo reenviado ————<br>De: ${esc(nombreDe(m.de))} &lt;${esc(m.de.correo)}&gt;<br>Fecha: ${esc(fechaLarga(m.fecha))}<br>Asunto: ${esc(m.asunto)}<br>Para: ${m.para.map((x) => esc(nombreDe(x))).join(", ")}`, html: cita() },
  }));
  const paraPapel = () => ({ id: m.id, cuerpo: limpio().html });
  b("imprimir", (x) => con(x, () => imprimir(paraPapel())));
  b("exportar", async (x) => {
    const e = await preguntar({
      titulo: "Exportar en PDF", html: `<div class="opciones">
        <button value="respaldo" class="opcion">${icono("respaldo")}<span><b>PDF con respaldo</b><small>El PDF y, junto a él, el correo original (.eml), que es lo que un perito puede examinar.</small></span></button>
        <button value="solo" class="opcion">${icono("pdf")}<span><b>Solo PDF</b><small>El correo con sus datos de envío y recepción.</small></span></button></div>`, botones: [], alAbrir: (q) => $(".opcion", q).focus(),
    });
    if (e) con(x, async () => { const n = await sistema("exportar", { ...paraPapel(), respaldo: e === "respaldo" }); if (n) aviso(e === "respaldo" ? "Se guardaron el PDF y el correo original." : "PDF guardado."); });
  });
  $$(".adjunto", p).forEach((a) => {
    const indice = +a.dataset.i, x = { id: m.id, indice };
    $(".abrir", a)?.addEventListener("click", (e) => con(e.currentTarget, () => sistema("abrir_adjunto", x)));
    a.ondblclick = () => $(".abrir", a)?.click();
    $(".guardar", a).onclick = (e) => con(e.currentTarget, async () => {
      if (a.classList.contains("peligroso") && !(await preguntar({ titulo: "Este archivo puede ser dañino", texto: "Es de un tipo que puede ejecutar programas en su computadora. Guárdelo solo si lo esperaba y confía en quien lo envió.", botones: [{ valor: "si", texto: "Guardar", clase: "rojo" }] }))) return;
      if (await sistema("guardar_adjunto", x)) aviso("Adjunto guardado.");
    });
  });

  if (!m.visto) orden("marcar", { ids: [m.id], marca: "visto", valor: true }).then(() => { m.visto = true; }).catch(() => {});
  return {
    alCambiarTema: pintarCuerpo,
    tecla: (e, escribe) => {
      if (escribe) return false;
      if (e.key === "Delete") { $("#borrar", p).click(); return true; }
      if (e.ctrlKey && e.key.toLowerCase() === "p") { e.preventDefault(); $("#imprimir", p).click(); return true; }
    },
  };
}

async function imprimir(datos) {
  const html = await sistema("documento", datos);
  $("#papel")?.remove();
  const f = nodo(`<iframe id="papel" sandbox="allow-same-origin allow-modals" aria-hidden="true"></iframe>`);
  f.srcdoc = html.replace("<head>", `<head>${politica(true)}`);
  document.body.append(f);
  await new Promise((r) => (f.onload = r));
  await f.contentDocument.fonts.ready;
  f.contentWindow.print();
}

async function cambiarFoto(persona, listo) {
  const v = await preguntar({ titulo: nombreDe(persona), texto: `Foto que verá para ${persona.correo}. Solo se guarda en esta computadora.`, botones: [{ valor: "quitar", texto: "Quitar foto", clase: "" }, { valor: "elegir", texto: "Elegir foto…" }] });
  const guardar = async (datos) => { await orden("poner_foto", { correo: persona.correo, datos }); olvidarFoto(persona.correo); listo(); };
  if (v === "quitar") return guardar("").catch(mal);
  if (v !== "elegir") return;
  const i = nodo(`<input type="file" accept="image/png,image/jpeg,image/webp">`);
  i.onchange = async () => {
    try {
      const b = await createImageBitmap(i.files[0]), l = Math.min(b.width, b.height), c = Object.assign(document.createElement("canvas"), { width: 192, height: 192 });
      c.getContext("2d").drawImage(b, (b.width - l) / 2, (b.height - l) / 3, l, l, 0, 0, 192, 192);
      await guardar(c.toDataURL("image/jpeg", 0.88));
    } catch { mal("Esa imagen no se pudo usar."); }
  };
  i.click();
}
