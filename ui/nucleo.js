// Comunicación con el programa en Rust y utilidades comunes.
const T = window.__TAURI__;
const A = window.Puente;

// En Android cada pedido lleva un número y la respuesta llega después con ese mismo número.
let numero = 0;
const esperan = new Map();
let alAvisar = () => {};
if (A) {
  window.__listo = async (n, bien, valor) => {
    const x = esperan.get(n);
    esperan.delete(n);
    // Las respuestas grandes (un correo con imágenes) se recogen aparte.
    if (valor === undefined) valor = await (await fetch(`/respuesta/${n}`)).json();
    bien ? x?.[0](valor) : x?.[1](valor);
  };
  window.__aviso = (a) => alAvisar(a);
}

async function pedir(canal, que, datos) {
  if (T) return T.core.invoke(canal, { que, datos });
  if (A) return new Promise((r, e) => { esperan.set(++numero, [r, e]); A.pedir(numero, canal, que, JSON.stringify(datos)); });
  // Fuera de Windows solo existe el puente de pruebas (nucleo/examples/puente.rs).
  const r = await fetch(`/${canal}/${que}`, { method: "POST", body: JSON.stringify(datos) });
  const v = await r.json();
  if (!r.ok) throw v;
  return v;
}
/** Órdenes de correo; se agrega la cuenta que se está usando. */
export const cuenta = { actual: "" };
export const orden = (que, datos = {}) => pedir("orden", que, { cuenta: cuenta.actual, ...datos });
/** Lo que depende de Windows: ventanas de archivos, PDF, actualizaciones. */
export const sistema = (que, datos = {}) => pedir("sistema", que, { cuenta: cuenta.actual, ...datos });

export function escuchar(f) {
  if (T) return void T.event.listen("aviso", (e) => f(e.payload));
  if (A) { alAvisar = f; return; }
  let n = 0;
  (async () => {
    for (;;) {
      try {
        const v = await (await fetch(`/avisos/${n}`)).json();
        n = v.n;
        v.avisos.forEach(f);
      } catch { await espera(1000); }
    }
  })();
}

export const espera = (ms) => new Promise((r) => setTimeout(r, ms));
export const $ = (s, d = document) => d.querySelector(s);
export const $$ = (s, d = document) => [...d.querySelectorAll(s)];
export const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
export function nodo(html) {
  const t = document.createElement("template");
  t.innerHTML = html.trim();
  return t.content.firstElementChild;
}
export const plural = (n, uno, varios) => `${n.toLocaleString("es-SV")} ${n === 1 ? uno : varios}`;
export const peso = (n) => (n < 1024 ? `${n} B` : n < 1048576 ? `${Math.round(n / 1024)} KB` : `${(n / 1048576).toFixed(1)} MB`);

const ZONA = "America/El_Salvador";
const f = (o) => new Intl.DateTimeFormat("es", { timeZone: ZONA, ...o });
const DIA = f({ year: "numeric", month: "2-digit", day: "2-digit" }), HORA = f({ hour: "numeric", minute: "2-digit", hour12: true });
const CORTA = f({ day: "numeric", month: "short" }), CON_ANO = f({ day: "numeric", month: "short", year: "numeric" });
const LARGA = f({ weekday: "long", day: "numeric", month: "long", year: "numeric" });
const limpia = (s) => s.replace(/\u202f|\u00a0/g, " ").replace(/\.(?=\s|$)/g, (p, i, t) => (/[ap]\. ?m$/.test(t.slice(0, i)) || /[ap]$/.test(t.slice(0, i)) ? "." : ""));
/** "Hoy, 3:04 p. m." · "Ayer, …" · "12 nov, …" */
export function fecha(t) {
  const d = new Date(t * 1000), hoy = new Date();
  const hora = limpia(HORA.format(d));
  if (DIA.format(d) === DIA.format(hoy)) return `Hoy, ${hora}`;
  if (DIA.format(d) === DIA.format(new Date(hoy - 864e5))) return `Ayer, ${hora}`;
  const mismo = f({ year: "numeric" }).format(d) === f({ year: "numeric" }).format(hoy);
  return `${limpia((mismo ? CORTA : CON_ANO).format(d))}, ${hora}`;
}
export const fechaLarga = (t) => { const d = new Date(t * 1000), s = LARGA.format(d); return `${s[0].toUpperCase()}${s.slice(1)}, ${limpia(HORA.format(d))}`; };

export const nombreDe = (p) => p?.nombre || p?.correo || "Sin remitente";
export const inicial = (p) => (nombreDe(p).match(/[\p{L}\p{N}]/u)?.[0] || "?").toLocaleUpperCase("es");

// Fotos: se piden una vez por persona.
const fotos = new Map();
export function ponerFoto(el, p) {
  el.textContent = inicial(p);
  if (!p?.correo) return;
  if (!fotos.has(p.correo)) fotos.set(p.correo, orden("foto", { correo: p.correo }).catch(() => null));
  fotos.get(p.correo).then((u) => {
    if (!u) return;
    const i = new Image();
    i.alt = "";
    i.onload = () => { el.textContent = ""; el.append(i); };
    i.src = u;
  });
}
export const olvidarFoto = (c) => fotos.delete(c);

export function aviso(texto, tipo = "") {
  const n = nodo(`<div class="aviso ${tipo}">${esc(texto)}</div>`);
  $("#avisos").append(n);
  setTimeout(() => { n.classList.add("sale"); setTimeout(() => n.remove(), 300); }, tipo === "mal" ? 7000 : 3500);
}
export const mal = (e) => aviso(typeof e === "string" ? e : e?.message || "Algo falló. Intente de nuevo.", "mal");

let pendiente = null;
/** Pregunta con botones; devuelve el valor del elegido o null. */
export function preguntar({ titulo, texto = "", html = "", botones, alAbrir }) {
  const d = $("#dialogo");
  pendiente?.(null);
  if (d.open) d.close();
  d.innerHTML = `<form method="dialog"><h2>${esc(titulo)}</h2>${texto ? `<p>${esc(texto)}</p>` : ""}${html}
    <div class="botones"><button value="" class="boton">Cancelar</button>${botones.map((b) => `<button value="${b.valor}" class="boton ${b.clase ?? "fuerte"}">${esc(b.texto)}</button>`).join("")}</div></form>`;
  return new Promise((r) => {
    const yo = pendiente = (v) => { if (pendiente === yo) pendiente = null; r(v); };
    d.returnValue = "";
    // El aviso de cierre llega un instante después: si es de la pregunta anterior, no debe contestar esta.
    d.onclose = () => { if (!d.open) yo(d.returnValue || null); };
    d.onclick = (e) => { if (e.target === d) d.close(); };
    d.showModal();
    alAbrir ? alAbrir(d) : $(".botones .boton:last-child", d).focus();
  });
}
/** Ejecuta una acción con el botón ocupado y muestra el error si falla. */
export async function con(boton, hacer) {
  if (boton?.classList.contains("ocupado")) return;
  boton?.classList.add("ocupado");
  try { return await hacer(); } catch (e) { mal(e); } finally { boton?.classList.remove("ocupado"); }
}

/** Llama a `mas` al acercarse al final, mientras devuelva una promesa (null: ya no hay más). */
export function alFinal(rollo, mas) {
  let va = false;
  const ver = async () => {
    if (va || rollo.scrollHeight - rollo.scrollTop - rollo.clientHeight > 900) return;
    const p = mas();
    if (!p) return;
    va = true;
    try { await p; } catch (e) { mal(e); }
    va = false;
    requestAnimationFrame(ver);
  };
  rollo.addEventListener("scroll", ver, { passive: true });
}
