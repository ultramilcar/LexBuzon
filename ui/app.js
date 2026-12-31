// Arranque, secciones y navegación.
import { $, $$, aviso, con, cuenta, esc, escuchar, mal, nodo, orden, preguntar, sistema, espera } from "./nucleo.js";
import { icono } from "./iconos.js";
import { verLista } from "./lista.js";
import { verLector } from "./lector.js";
import { verRedactar, hayPendiente, recuperar } from "./redactar.js";
import { verBloque, verArchivos } from "./archivos.js";
import { verAjustes, verEntrada, revisarVersion } from "./ajustes.js";

export const estado = { cuentas: [], resumen: null, ajustes: {}, vista: null, nueva: null };
export const BLOQUES = ["Clientes", "Casos", "Varios"];
const NOMBRES = { recibidos: "Recibidos", enviados: "Enviados", borradores: "Borradores", spam: "Spam", papelera: "Papelera" };

export const carpeta = (papel) => estado.resumen?.carpetas.find((c) => c.papel === papel);
export const carpetaId = (id) => estado.resumen?.carpetas.find((c) => c.id === id);
export const nombreCarpeta = (c) => (c ? NOMBRES[c.papel] || c.nombre : "");
export const deBloque = (b) => (estado.resumen?.carpetas || []).filter((c) => c.papel === `en:${b}`);

// ── Navegación: cada vista devuelve { refrescar?, salir?, tecla? } ──
const VISTAS = { lista: verLista, correo: verLector, redactar: verRedactar, bloque: verBloque, archivos: verArchivos, ajustes: verAjustes };
let historia = [];
export async function ir(nombre, datos = {}, { reemplazar = false, volver = false } = {}) {
  const v = estado.vista;
  if (v?.salir && !(await v.salir())) return false;
  if (v && !reemplazar && !volver) historia.push({ nombre: v.nombre, datos: v.datos, alto: $(".rollo", $("#principal"))?.scrollTop || 0 });
  if (historia.length > 40) historia.shift();
  // Cada pantalla tiene su propia caja: lo que termine tarde en la anterior ya no toca la nueva.
  const p = nodo(`<div class="vista"></div>`);
  $("#principal").replaceChildren(p);
  estado.vista = { nombre, datos };
  const yo = estado.vista;
  Object.assign(yo, (await VISTAS[nombre](p, datos)) || {});
  p.classList.add("entra");
  dibujarLateral();
  return true;
}
/** Desde el lateral se empieza de nuevo: "volver" no recorre secciones viejas. */
export async function seccion(nombre, datos) {
  const antes = historia;
  historia = [];
  if (!(await ir(nombre, datos, { reemplazar: true }))) historia = antes;
}
export async function volver() {
  const h = historia.pop();
  if (!h) return seccion("lista", { papel: "recibidos" });
  if (!(await ir(h.nombre, h.datos, { volver: true }))) return void historia.push(h);
  const r = $(".rollo", $("#principal"));
  if (r && h.alto) for (let i = 0; i < 12 && r.scrollTop < h.alto - 2; i++) { r.scrollTop = h.alto; await espera(40); }
}

// ── Lateral ──
function boton({ vista, datos, dibujo, texto, n = 0, activo, clase = "" }) {
  const b = nodo(`<button class="item ${activo ? "activo" : ""} ${clase}" title="${esc(texto)}">${icono(dibujo)}<span class="rotulo">${esc(texto)}</span>${n ? `<span class="cuenta">${n > 999 ? "999+" : n}</span>` : ""}</button>`);
  b.onclick = () => (typeof vista === "function" ? vista(b) : seccion(vista, datos));
  if (activo) b.setAttribute("aria-current", "page");
  return b;
}
export function dibujarLateral() {
  const l = $("#lateral"), v = estado.vista, r = estado.resumen;
  if (!r) return;
  const alto = $(".secciones", l)?.scrollTop || 0;
  const donde = v?.nombre === "correo" ? carpetaId(v.datos.carpeta)?.papel : v?.nombre === "lista" ? v.datos.papel || carpetaId(v.datos.carpeta)?.papel : "";
  const bloque = v?.nombre === "bloque" ? v.datos.bloque : /^(en|bloque):/.test(donde || "") ? donde.split(":")[1] : "";
  l.replaceChildren(
    nodo(`<button class="logo" title="Ir a Recibidos"><img src="img/monograma.png" alt="Bernardo Funes"></button>`),
    nodo(`<button class="redactar" title="Redactar (Ctrl+N)">${icono("redactar")}<span class="rotulo">Redactar</span></button>`),
    nodo(`<nav class="secciones"></nav>`),
    nodo(`<div class="base"></div>`),
  );
  $(".logo", l).onclick = () => seccion("lista", { papel: "recibidos" });
  $(".redactar", l).onclick = () => ir("redactar", {});
  const s = $(".secciones", l);
  for (const p of Object.keys(NOMBRES)) {
    const c = carpeta(p);
    const n = p === "recibidos" || p === "spam" ? c?.sin_abrir : p === "borradores" ? c?.total : 0;
    s.append(boton({ vista: "lista", datos: { papel: p }, dibujo: p, texto: NOMBRES[p], n, activo: donde === p }));
  }
  s.append(boton({ vista: "archivos", datos: {}, dibujo: "archivos", texto: "Archivos", activo: v?.nombre === "archivos", clase: "titulo" }));
  for (const b of BLOQUES) {
    const n = [...deBloque(b), carpeta(`bloque:${b}`)].reduce((t, c) => t + (c?.pendientes || 0), 0);
    s.append(boton({ vista: "bloque", datos: { bloque: b }, dibujo: b.toLowerCase(), texto: b, n, activo: bloque === b }));
  }
  const otras = r.carpetas.filter((c) => c.papel === "otra" && c.elegible);
  if (otras.length) {
    s.append(nodo(`<div class="corte"><span class="rotulo">Otras carpetas del buzón</span></div>`));
    otras.forEach((c) => s.append(boton({ vista: "lista", datos: { carpeta: c.id }, dibujo: "otra", texto: c.nombre, n: c.sin_abrir, activo: v?.nombre === "lista" && v.datos.carpeta === c.id })));
  }
  s.scrollTop = alto;
  const base = $(".base", l), oscuro = document.documentElement.dataset.tema !== "claro", angosto = document.documentElement.dataset.lateral === "angosto";
  const con = { bien: ["", "Al día"], conectando: ["espera", "Conectando…"], sin_red: ["mal", "Sin conexión"], clave: ["mal", "Revise la contraseña"] }[r.conexion] || ["", ""];
  base.append(
    boton({ vista: "ajustes", datos: {}, dibujo: "ajustes", texto: "Ajustes", activo: v?.nombre === "ajustes", clase: estado.nueva ? "novedad" : "" }),
    nodo(`<div class="mandos"><button class="mando" id="cambiar-tema" title="${oscuro ? "Modo claro" : "Modo oscuro"}">${icono(oscuro ? "sol" : "luna")}</button><button class="mando" id="cambiar-ancho" title="${angosto ? "Mostrar los nombres" : "Mostrar solo iconos"}">${icono(angosto ? "ancho" : "angosto")}</button></div>`),
    nodo(`<button class="quien-soy" title="${esc(r.cuenta.correo)} · ${con[1]}${r.detalle ? ` · ${esc(r.detalle)}` : ""}"><i class="punto ${con[0]}"></i><span class="rotulo"><b>${esc(r.cuenta.correo)}</b><small>${r.primera_vez ? "Bajando sus correos…" : con[1]}</small></span></button>`),
  );
  $("#cambiar-tema").onclick = () => tema(oscuro ? "claro" : "oscuro");
  $("#cambiar-ancho").onclick = () => { const x = angosto ? "ancho" : "angosto"; document.documentElement.dataset.lateral = x; try { localStorage.setItem("lateral", x); } catch {} dibujarLateral(); };
  $(".quien-soy", base).onclick = elegirCuenta;
  document.title = carpeta("recibidos")?.sin_abrir ? `(${carpeta("recibidos").sin_abrir}) LexBuzon` : "LexBuzon";
}
export function tema(t) {
  document.documentElement.dataset.tema = t;
  try { localStorage.setItem("tema", t); } catch {}
  sistema("tema", { oscuro: t !== "claro" }).catch(() => {});
  dibujarLateral();
  const i = $("#a-oscuro");
  if (i) i.checked = t !== "claro";
  estado.vista?.alCambiarTema?.();
}

async function elegirCuenta() {
  if (estado.resumen.conexion === "clave") return pedirClave();
  if (estado.cuentas.length < 2) return seccion("ajustes", {});
  const v = await preguntar({ titulo: "Cuentas", html: `<div class="opciones">${estado.cuentas.map((c) => `<button value="${esc(c.correo)}" class="opcion ${c.correo === cuenta.actual ? "elegida" : ""}">${icono("usuario")}<span><b>${esc(c.nombre)}</b><small>${esc(c.correo)}</small></span></button>`).join("")}</div>`, botones: [] });
  if (v) usarCuenta(v);
}
export async function usarCuenta(correo) {
  cuenta.actual = correo;
  try { localStorage.setItem("cuenta", correo); } catch {}
  estado.resumen = await orden("resumen");
  await seccion("lista", { papel: "recibidos" });
}
async function pedirClave() {
  const c = estado.resumen.cuenta;
  let clave = "";
  const v = await preguntar({
    titulo: "Contraseña del correo", texto: `El servidor ya no acepta la contraseña guardada de ${c.correo}. Si la cambió en Spaceship, escriba la nueva.`,
    html: `<label class="campo"><span>Contraseña</span><input type="password" id="clave-nueva" autocomplete="off"></label>`, botones: [{ valor: "si", texto: "Conectar" }],
    alAbrir: (d) => { const i = $("#clave-nueva", d); i.oninput = () => { clave = i.value; }; i.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); d.close("si"); } }; i.focus(); },
  });
  if (v && clave) try { await orden("conectar", { ...c, clave }); aviso("Cuenta conectada."); } catch (e) { mal(e); }
}

// ── Avisos del motor ──
let turno = 0;
async function refrescar() {
  const yo = ++turno;
  await espera(120);
  if (yo !== turno || !cuenta.actual) return;
  try {
    const r = await orden("resumen");
    if (r.cuenta.correo !== cuenta.actual) return;
    estado.resumen = r;
    dibujarLateral();
    await estado.vista?.refrescar?.();
  } catch { /* la cuenta se quitó mientras tanto */ }
}
escuchar((a) => {
  if (a.tipo === "cambio" && a.cuenta === cuenta.actual) refrescar();
  if (a.tipo === "escribir" && cuenta.actual) ir("redactar", {});
  if (a.tipo === "soltados") estado.vista?.soltados?.(a.archivos);
  if (a.tipo === "arrastre") document.body.classList.toggle("arrastrando", a.encima && !!estado.vista?.soltados);
});
export const recargarResumen = async () => { estado.resumen = await orden("resumen"); dibujarLateral(); };

document.addEventListener("keydown", (e) => {
  if ($("#dialogo").open || $("#programa").hidden) return;
  const escribe = /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName) || e.target.isContentEditable;
  if (e.ctrlKey && e.key.toLowerCase() === "n") { e.preventDefault(); if (estado.vista?.nombre !== "redactar") ir("redactar", {}); return; }
  if (e.ctrlKey && e.key.toLowerCase() === "f") { const b = $("#buscar"); if (b) { e.preventDefault(); b.focus(); b.select(); } return; }
  if (e.key === "F5" || (e.ctrlKey && e.key.toLowerCase() === "r")) { e.preventDefault(); orden("revisar").catch(() => {}); return; }
  if (estado.vista?.tecla?.(e, escribe)) return;
  if (e.key === "Escape" && !escribe && historia.length) volver();
});
// El menú del navegador no tiene sentido aquí, salvo para copiar y pegar.
document.addEventListener("contextmenu", (e) => { if (!/^(INPUT|TEXTAREA)$/.test(e.target.tagName) && !e.target.isContentEditable && !String(getSelection())) e.preventDefault(); });
for (const t of ["dragover", "drop"]) document.addEventListener(t, (e) => e.preventDefault());

export async function arrancar(correo) {
  estado.cuentas = await orden("cuentas");
  estado.ajustes = await orden("ajustes");
  if (!estado.cuentas.length) {
    $("#programa").hidden = true;
    $("#entrada").hidden = false;
    return verEntrada($("#entrada"), arrancar);
  }
  let previa = correo;
  try { previa ||= localStorage.getItem("cuenta"); } catch {}
  cuenta.actual = estado.cuentas.some((c) => c.correo === previa) ? previa : estado.cuentas[0].correo;
  $("#entrada").hidden = true;
  $("#programa").hidden = false;
  estado.resumen = await orden("resumen");
  historia = [];
  estado.vista = null;
  await ir("lista", { papel: "recibidos" }, { reemplazar: true });
  if (hayPendiente()) recuperar();
}
sistema("tema", { oscuro: document.documentElement.dataset.tema !== "claro" }).catch(() => {});
arrancar().catch(mal);
setTimeout(() => revisarVersion(false), 4000);
setInterval(() => revisarVersion(false), 6 * 3600e3);
export { con };
