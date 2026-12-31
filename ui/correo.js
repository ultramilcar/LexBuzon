// Piezas de lectura y escritura que comparten Windows y Android.
import { $, $$, esc, fechaLarga, mal, nodo, nombreDe, preguntar, sistema } from "./nucleo.js";
import { depurar, deTexto } from "./depurar.js";

/** Abre un enlace en el navegador; si el texto muestra una dirección y lleva a otra, lo advierte. */
export async function abrirEnlace(a, escribir) {
  const u = a.getAttribute("href") || "";
  if (/^mailto:/i.test(u)) {
    const m = new URL(u), q = m.searchParams;
    return escribir({ para: decodeURIComponent(m.pathname).split(",").filter(Boolean).map((correo) => ({ nombre: "", correo })), asunto: q.get("subject") || "", cuerpo: q.get("body") || "" });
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

export const politica = (remotas) => `<meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:${remotas ? " https: http:" : ""}; style-src 'unsafe-inline'; font-src data:"><meta name="referrer" content="no-referrer">`;

/** Marco sin permiso para ejecutar programas, que crece con el contenido. */
export function marco(limpio, { remotas = false, alTeclear, escribir = () => {}, alMedir } = {}) {
  const claro = document.documentElement.dataset.tema === "claro";
  const s = getComputedStyle(document.documentElement), v = (n) => s.getPropertyValue(n).trim();
  const papel = !limpio.sencillo;
  const f = nodo(`<iframe class="marco ${papel ? "papel" : ""}" sandbox="allow-same-origin" title="Contenido del correo"></iframe>`);
  const texto = papel ? "#1D1C1C" : v("--texto"), enlace = papel ? "#1F4E70" : v("--enlace");
  f.srcdoc = `<!DOCTYPE html><html><head>${politica(remotas)}<style>
    html{color-scheme:${papel || claro ? "light" : "dark"};overflow:hidden}
    body{margin:0;${papel ? "padding:22px 24px;" : ""}color:${texto};font:15px/1.65 Poppins,"Segoe UI",sans-serif;overflow-wrap:anywhere;background:transparent;display:flow-root}
    a{color:${enlace};text-underline-offset:2px} img{max-width:100%;height:auto} img.sin-imagen{display:none} table{max-width:100%} pre{white-space:pre-wrap;font:inherit}
    .texto{white-space:pre-wrap} .cita,blockquote{opacity:.72} blockquote{margin:12px 0 0 2px;padding-left:14px;border-left:2px solid ${v("--linea")}} body>:first-child{margin-top:0}
    ${papel ? "" : `body *{color:inherit!important;background:transparent!important;font-family:inherit!important} body a{color:${enlace}!important;text-decoration:underline!important}`}
    </style></head><body>${limpio.html}</body></html>`;
  f.onload = () => {
    const d = f.contentDocument;
    // Las letras del programa, también dentro del marco.
    document.fonts.forEach((x) => d.fonts?.add(x));
    const medir = () => {
      // Oculto detrás de otra pantalla no tiene ancho: se mide al volver.
      if (!f.clientWidth) return;
      const ancho = d.documentElement.scrollWidth;
      // Un diseño más ancho que la pantalla se reduce para verse completo.
      if (!d.body.style.zoom && ancho > f.clientWidth + 2) { d.body.style.zoom = Math.max(f.clientWidth / ancho, 0.45); alMedir?.(ancho, f.clientWidth / ancho); }
      f.style.height = `${Math.ceil(d.body.getBoundingClientRect().height) + 2}px`;
    };
    f.medir = medir;
    medir();
    new ResizeObserver(medir).observe(d.body);
    new ResizeObserver(medir).observe(f);
    $$("img", d).forEach((i) => i.addEventListener("load", medir));
    const cual = (e) => e.target.closest?.("a[href]");
    const pulsa = (e) => { const a = cual(e); if (e.type === "auxclick" && e.button !== 1) return; e.preventDefault(); if (a) abrirEnlace(a, escribir); };
    d.addEventListener("click", pulsa);
    d.addEventListener("auxclick", pulsa);
    d.addEventListener("mouseover", (e) => { const a = cual(e), t = $("#destino"); t.textContent = a ? a.getAttribute("href") : ""; t.classList.toggle("ve", !!a); });
    d.addEventListener("mouseleave", () => $("#destino").classList.remove("ve"));
    if (alTeclear) d.addEventListener("keydown", (e) => { if (e.key === "Escape" || e.key === "Delete" || e.ctrlKey && /^[fnp]$/i.test(e.key)) { if (e.ctrlKey) e.preventDefault(); document.dispatchEvent(new KeyboardEvent("keydown", { key: e.key, ctrlKey: e.ctrlKey, bubbles: true })); } });
  };
  return f;
}

export const CORREO = /^[^\s@<>,;"]+@[^\s@<>,;"]+\.[^\s@<>,;".]+$/;
/** "Ana Pérez <ana@x.com>; luis@y.com" → personas */
export function personas(t) {
  return t.split(/[;,\n]+(?![^<"]*[>"])/).map((x) => x.trim()).filter(Boolean).map((x) => {
    const m = x.match(/^(.*?)<\s*([^<>\s]+)\s*>$/);
    return m ? { nombre: m[1].replace(/^["'\s]+|["'\s]+$/g, ""), correo: m[2] } : { nombre: "", correo: x };
  });
}

/** Cuerpo del correo listo para mostrar, citar o exportar. */
export const limpiar = (m, remotas) => (m.html ? depurar(m.html, { incrustadas: m.incrustadas, remotas }) : { html: deTexto(m.texto || ""), bloqueadas: 0, sencillo: true });
export const dudoso = (m) => { const v = m.verificacion || {}; return !m.propio && (v.dmarc === "fail" || (!v.dmarc && v.spf === "fail" && v.dkim !== "pass")); };

/** Datos para contestar, contestar a todos o reenviar. */
export function respuestas(m, yo, remotas) {
  const cita = () => limpiar(m, remotas).html;
  const linea = `El ${fechaLarga(m.fecha).toLowerCase()}, ${esc(nombreDe(m.de))}${m.de.nombre ? ` &lt;${esc(m.de.correo)}&gt;` : ""} escribió:`;
  const re = (pre) => (new RegExp(`^\\s*${pre}\\s*:`, "i").test(m.asunto) ? m.asunto : `${pre}: ${m.asunto}`);
  const quienes = m.propio ? m.para : m.responder_a.length ? m.responder_a : [m.de];
  const todos = [...m.para, ...m.cc].filter((x) => x.correo !== yo && x.correo !== m.de.correo && !quienes.some((q) => q.correo === x.correo));
  const contestar = (cc) => ({ para: quienes, cc, asunto: re("Re"), responde_a: m.id, cita: { linea, html: cita() } });
  return {
    hayTodos: todos.length > 0,
    contestar: () => contestar([]),
    todos: () => contestar(todos),
    reenviar: () => ({
      asunto: re("Rv"), responde_a: m.id, reenvia: true, de_original: { id: m.id, adjuntos: m.adjuntos },
      cita: { linea: `———— Correo reenviado ————<br>De: ${esc(nombreDe(m.de))} &lt;${esc(m.de.correo)}&gt;<br>Fecha: ${esc(fechaLarga(m.fecha))}<br>Asunto: ${esc(m.asunto)}<br>Para: ${m.para.map((x) => esc(nombreDe(x))).join(", ")}`, html: cita() },
    }),
  };
}

/** Une lo escrito, la firma y la cita en un correo listo para enviar. */
export function armar(ed, cita, reenvia) {
  // La cita viaja con su contenido, ya sin rastreadores ni imágenes de internet bloqueadas.
  const h = cita ? depurar(cita.html, {}).html : "", c = nodo("<div></div>");
  c.innerHTML = h;
  const linea = cita?.linea || "";
  let texto = ed.innerText.replace(/\u00a0/g, " ").replace(/\n{3,}/g, "\n\n").trim() + (cita ? `\n\n${nodo(`<div>${linea.replace(/<br>/g, "\n")}</div>`).textContent}\n${(c.innerText || c.textContent).trim().split("\n").map((l) => (reenvia ? l : `> ${l}`)).join("\n")}` : "");
  // En la versión sin formato se ve también a dónde lleva cada enlace.
  ed.querySelectorAll("a[href]").forEach((a) => { const t = a.textContent.trim(), u = a.getAttribute("href"); if (t && !u.includes(t) && !texto.includes(`<${u}>`)) texto = texto.replace(t, () => `${t} <${u}>`); });
  const html = `<div style="font-family:Poppins,'Segoe UI',Arial,sans-serif;font-size:15px;line-height:1.6;color:#1D1C1C">${ed.innerHTML}</div>${cita ? `<div style="margin-top:18px;font-family:Arial,sans-serif;font-size:13px;color:#454444">${linea}</div><blockquote style="margin:8px 0 0;padding-left:12px;border-left:2px solid #CFD0D4">${h}</blockquote>` : ""}`;
  return { html, texto };
}

/** Reduce una foto a un cuadro pequeño. */
export async function fotoChica(archivo) {
  const b = await createImageBitmap(archivo), l = Math.min(b.width, b.height), c = Object.assign(document.createElement("canvas"), { width: 192, height: 192 });
  c.getContext("2d").drawImage(b, (b.width - l) / 2, (b.height - l) / 3, l, l, 0, 0, 192, 192);
  return c.toDataURL("image/jpeg", 0.88);
}
