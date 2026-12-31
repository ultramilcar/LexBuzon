// Arranque, pantallas y barra inferior del teléfono.
import { $, $$, aviso, cuenta, esc, escuchar, espera, mal, nodo, orden, preguntar, sistema } from "../nucleo.js";
import { icono } from "../iconos.js";
import { verLista, verBusqueda } from "./lista.js";
import { verCorreo } from "./correo.js";
import { verRedactar, hayPendiente, recuperar } from "./redactar.js";
import { verArchivos, verBloque, verDestino } from "./archivos.js";
import { verDrive } from "./drive.js";
import { verAjustes, verEntrada, verMas, verAvisos, revisarVersion } from "./mas.js";

export const estado = { cuentas: [], resumen: null, ajustes: {}, nueva: null };
export const BLOQUES = ["Clientes", "Casos", "Varios"];
export const NOMBRES = { recibidos: "Recibidos", enviados: "Enviados", borradores: "Borradores", spam: "Spam", papelera: "Papelera" };
export const carpeta = (papel) => estado.resumen?.carpetas.find((c) => c.papel === papel);
export const carpetaId = (id) => estado.resumen?.carpetas.find((c) => c.id === id);
export const nombreCarpeta = (c) => (c ? NOMBRES[c.papel] || c.nombre : "");
export const deBloque = (b) => (estado.resumen?.carpetas || []).filter((c) => c.papel === `en:${b}`);
export const vibrar = () => sistema("vibrar").catch(() => {});

// ── Pantallas: cada sección guarda su propia pila, así "atrás" vuelve justo a donde se estaba ──
const VISTAS = { lista: verLista, busqueda: verBusqueda, correo: verCorreo, redactar: verRedactar, archivos: verArchivos, bloque: verBloque, destino: verDestino, drive: verDrive, mas: verMas, ajustes: verAjustes };
const RAICES = { recibidos: ["lista", { papel: "recibidos" }], enviados: ["lista", { papel: "enviados" }], archivos: ["archivos", {}], mas: ["mas", {}] };
let pilas = {}, seccion = "recibidos", ocupado = false;
const pila = () => (pilas[seccion] ||= []);
export const actual = () => pila().at(-1);

async function crear(nombre, datos) {
  const n = nodo(`<section class="pantalla" data-vista="${nombre}"></section>`);
  const v = { nombre, datos, n };
  Object.assign(v, (await VISTAS[nombre](n, datos, v)) || {});
  return v;
}
/** Abre una pantalla encima de la actual. */
export async function ir(nombre, datos = {}) {
  if (ocupado) return;
  ocupado = true;
  try {
    const antes = actual(), v = await crear(nombre, datos);
    v.n.classList.add("llega");
    $("#pantallas").append(v.n);
    pila().push(v);
    v.n.addEventListener("animationend", () => { v.n.classList.remove("llega"); if (antes && actual() !== antes) antes.n.hidden = true; }, { once: true });
    dibujarBarra();
  } catch (e) { mal(e); } finally { ocupado = false; }
}
/** Cierra la pantalla de arriba. Devuelve false si ya no hay a dónde volver. */
export async function volver(sinPreguntar) {
  const p = pila(), v = p.at(-1);
  if (p.length < 2) {
    if (seccion === "recibidos") return false;
    await mostrarSeccion("recibidos");
    return true;
  }
  if (!sinPreguntar && v.salir && !(await v.salir())) return true;
  if (p.at(-1) !== v) return true;
  p.pop();
  const abajo = p.at(-1);
  abajo.n.hidden = false;
  v.n.classList.add("se-va");
  setTimeout(() => v.n.remove(), 230);
  dibujarBarra();
  refrescarActual();
  return true;
}
export async function mostrarSeccion(s) {
  const v = actual();
  if (s === seccion && pila().length) {
    // Tocar la sección en la que ya se está regresa a su inicio.
    while (pila().length > 1) { const x = actual(); if (x.salir && !(await x.salir())) return; pila().pop().n.remove(); }
    actual().n.hidden = false;
    $(".rollo", actual().n)?.scrollTo({ top: 0, behavior: "smooth" });
    dibujarBarra();
    return refrescarActual();
  }
  if (v?.nombre === "redactar" && !(await v.salir())) return;
  if (v?.nombre === "redactar") pila().pop().n.remove();
  if (v) v.n.hidden = true;
  seccion = s;
  if (!pila().length) {
    const n = await crear(...RAICES[s]);
    $("#pantallas").append(n.n);
    pila().push(n);
  }
  const x = actual();
  x.n.hidden = false;
  x.n.classList.remove("funde"); void x.n.offsetWidth; x.n.classList.add("funde");
  dibujarBarra();
  refrescarActual();
}
const refrescarActual = () => actual()?.refrescar?.();

// ── Barra inferior ──
export function dibujarBarra() {
  const b = $("#barra"), v = actual();
  const ver = !!v && ["lista", "archivos", "bloque", "mas", "busqueda"].includes(v.nombre) && !v.eligiendo;
  document.body.classList.toggle("sin-barra", !ver);
  b.hidden = !ver;
  if (!ver) return;
  const r = carpeta("recibidos")?.sin_abrir || 0, sp = carpeta("spam")?.sin_abrir || 0;
  const items = [["recibidos", "Recibidos", r], ["enviados", "Enviados", 0], ["redactar", "Escribir", 0], ["archivos", "Archivos", 0], ["mas", "Más", sp || estado.nueva ? "·" : 0]];
  if (!b.children.length) items.forEach(([k, t]) => {
    const x = nodo(`<button data-k="${k}" class="${k === "redactar" ? "escribir" : ""}">${icono(k === "mas" ? "mas_opciones" : k)}<span>${t}</span><i hidden></i></button>`);
    x.onclick = () => (k === "redactar" ? ir("redactar", {}) : mostrarSeccion(k));
    b.append(x);
  });
  items.forEach(([k, , n]) => {
    const x = $(`[data-k="${k}"]`, b), i = $("i", x);
    x.classList.toggle("activo", k === seccion);
    k === seccion ? x.setAttribute("aria-current", "page") : x.removeAttribute("aria-current");
    i.hidden = !n;
    i.textContent = n === "·" ? "" : n > 99 ? "99+" : n;
    i.classList.toggle("solo", n === "·");
  });
}

export function tema(t) {
  document.documentElement.dataset.tema = t;
  try { localStorage.setItem("tema", t); } catch {}
  sistema("tema", { oscuro: t !== "claro" }).catch(() => {});
  Object.values(pilas).flat().forEach((v) => v.alCambiarTema?.());
}

// ── Avisos del motor ──
let turno = 0;
export async function refrescar() {
  const yo = ++turno;
  await espera(120);
  if (yo !== turno || !cuenta.actual) return;
  try {
    const r = await orden("resumen");
    if (r.cuenta.correo !== cuenta.actual) return;
    estado.resumen = r;
    dibujarBarra();
    await refrescarActual();
  } catch { /* la cuenta se quitó mientras tanto */ }
}
export const recargarResumen = async () => { estado.resumen = await orden("resumen"); dibujarBarra(); };

let guardado = null;
/** Lo que llega de fuera: tocar un aviso, compartir un archivo hacia LexBuzon o pulsar una dirección de correo. */
async function deFuera(a) {
  if (!cuenta.actual || !actual()) return void (guardado = a);
  if ($("#dialogo").open) $("#dialogo").close();
  if (a.tipo === "abrir") {
    if (a.cuenta && a.cuenta !== cuenta.actual && estado.cuentas.some((c) => c.correo === a.cuenta)) await usarCuenta(a.cuenta);
    await mostrarSeccion("recibidos");
    if (a.id) ir("correo", { id: a.id });
  } else if (a.tipo === "escribir") ir("redactar", { para: a.para || [], asunto: a.asunto || "", cuerpo: a.cuerpo || "", anexos: a.archivos || [] });
}
escuchar((a) => {
  if (a.tipo === "cambio" && a.cuenta === cuenta.actual) refrescar();
  if (a.tipo === "nuevo" && a.cuenta === cuenta.actual && a.visible) aviso(a.correos.length === 1 ? `Correo nuevo de ${a.correos[0].de}` : `${a.correos.length} correos nuevos`);
  if (a.tipo === "abrir" || a.tipo === "escribir") deFuera(a);
  if (a.tipo === "mensaje") mal(a.texto);
});

/** Botón o gesto de atrás. Devuelve true si la aplicación lo resolvió. */
window.__atras = () => {
  const d = $("#dialogo");
  if (d.open) { d.close(); return true; }
  if (!$("#entrada").hidden) { const x = $("#entrada .boton.plano"); x?.click(); return !!x; }
  if (!actual()) return false;
  if (actual().atras?.()) return true;
  if (pila().length < 2 && seccion === "recibidos") return false;
  volver();
  return true;
};

export async function usarCuenta(correo) {
  cuenta.actual = correo;
  try { localStorage.setItem("cuenta", correo); } catch {}
  pilas = {}; seccion = "recibidos";
  $("#pantallas").replaceChildren();
  estado.resumen = await orden("resumen");
  await mostrarSeccion("recibidos");
}
export async function pedirClave() {
  const c = estado.resumen.cuenta;
  let clave = "";
  const v = await preguntar({
    titulo: "Contraseña del correo", texto: `El servidor ya no acepta la contraseña guardada de ${c.correo}. Si la cambió en Spaceship, escriba la nueva.`,
    html: `<label class="campo"><span>Contraseña</span><input type="password" id="clave-nueva" autocomplete="off"></label>`, botones: [{ valor: "si", texto: "Conectar" }],
    alAbrir: (d) => { const i = $("#clave-nueva", d); i.oninput = () => { clave = i.value; }; i.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); d.close("si"); } }; i.focus(); },
  });
  if (v && clave) try { await orden("conectar", { ...c, clave }); aviso("Cuenta conectada."); } catch (e) { mal(e); }
}

export async function arrancar(correo, reciente) {
  estado.cuentas = await orden("cuentas");
  estado.ajustes = await orden("ajustes");
  const hay = !!estado.cuentas.length;
  $("#pantallas").hidden = !hay;
  $("#entrada").hidden = hay && !reciente;
  if (!hay) { cuenta.actual = ""; $("#barra").hidden = true; return verEntrada($("#entrada"), (c) => arrancar(c, true)); }
  let previa = correo;
  try { previa ||= localStorage.getItem("cuenta"); } catch {}
  await usarCuenta(estado.cuentas.some((c) => c.correo === previa) ? previa : estado.cuentas[0].correo);
  if (reciente) {
    await verAvisos($("#entrada"));
    $("#entrada").hidden = true;
  }
  if (guardado) { const g = guardado; guardado = null; deFuera(g); } else if (hayPendiente()) recuperar();
}
sistema("tema", { oscuro: document.documentElement.dataset.tema !== "claro" }).catch(() => {});
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input,textarea,[contenteditable]") && !String(getSelection())) e.preventDefault(); });
arrancar().catch(mal).finally(() => sistema("listo").catch(() => {}));
setTimeout(() => revisarVersion(false), 5000);
