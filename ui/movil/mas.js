// Primera pantalla, "Más" y ajustes del teléfono.
import { $, $$, aviso, con, cuenta, esc, inicial, mal, nodo, orden, plural, preguntar, sistema } from "../nucleo.js";
import { icono } from "../iconos.js";
import { sencillo } from "../depurar.js";
import { panelDrive } from "../drive.js";
import { arrancar, carpeta, estado, ir, pedirClave, tema, usarCuenta, dibujarBarra, volver } from "./app.js";
import { encabezado } from "./lista.js";

const formulario = () => `
  <label class="campo"><span>Su nombre</span><input name="nombre" autocomplete="off" spellcheck="false" autocapitalize="words" enterkeyhint="next" placeholder="Como lo verán quienes reciban sus correos"></label>
  <label class="campo"><span>Correo electrónico</span><input name="correo" type="email" inputmode="email" autocomplete="off" autocapitalize="none" spellcheck="false" enterkeyhint="next" placeholder="nombre@sudominio.com"></label>
  <div class="campo"><label for="clave-correo">Contraseña del correo</label><span class="clave"><input id="clave-correo" name="clave" type="password" autocomplete="off" autocapitalize="none" enterkeyhint="go"><button type="button" class="ojo" aria-label="Mostrar la contraseña">${icono("ver")}</button></span></div>
  <details><summary>${icono("servidor")}Configuración avanzada${icono("flecha")}</summary><div class="avanzada">
    <p class="nota">Ya viene lista para Spaceship. Cámbiela solo si usa otro proveedor.</p>
    <label class="campo"><span>Servidor para recibir (IMAP)</span><input name="imap" value="mail.spacemail.com" spellcheck="false" autocapitalize="none"></label><label class="campo"><span>Puerto</span><input name="puerto_imap" value="993" inputmode="numeric"></label>
    <label class="campo"><span>Servidor para enviar (SMTP)</span><input name="smtp" value="mail.spacemail.com" spellcheck="false" autocapitalize="none"></label><label class="campo"><span>Puerto</span><input name="puerto_smtp" value="465" inputmode="numeric"></label></div></details>
  <p class="error" role="alert" hidden></p>
  <button class="boton fuerte ancho">${icono("escudo")}<span>Conectar</span></button>`;

function prepararFormulario(f, listo) {
  $(".ojo", f).onclick = (e) => { const i = f.clave, ver = i.type === "password"; i.type = ver ? "text" : "password"; e.currentTarget.innerHTML = icono(ver ? "ocultar" : "ver"); };
  const orden_ = [f.nombre, f.correo, f.clave];
  orden_.forEach((i, n) => (i.onkeydown = (e) => { if (e.key === "Enter" && n < 2) { e.preventDefault(); orden_[n + 1].focus(); } }));
  f.onsubmit = async (e) => {
    e.preventDefault();
    const b = $(".ancho", f), er = $(".error", f);
    if (b.classList.contains("ocupado")) return;
    document.activeElement?.blur();
    er.hidden = true;
    b.classList.add("ocupado");
    $("span", b).textContent = "Comprobando con el servidor…";
    try {
      await listo(await orden("conectar", { nombre: f.nombre.value, correo: f.correo.value, clave: f.clave.value, imap: f.imap.value, smtp: f.smtp.value, puerto_imap: +f.puerto_imap.value || 0, puerto_smtp: +f.puerto_smtp.value || 0 }));
    } catch (x) { er.textContent = typeof x === "string" ? x : "No se pudo conectar. Revise los datos."; er.hidden = false; er.scrollIntoView({ block: "center", behavior: "smooth" }); }
    b.classList.remove("ocupado");
    $("span", b).textContent = "Conectar";
  };
}
export function verEntrada(p, listo) {
  p.innerHTML = `<div class="portada"><img class="icono-grande" src="../img/icono.svg" alt=""><h1>LexBuzon</h1><p>Vincule su correo una sola vez y empiece</p></div><form class="tarjeta-entrada" novalidate>${formulario()}</form><img class="sello" src="../img/monograma.png" alt="Bernardo Funes">`;
  prepararFormulario($("form", p), listo);
}

const MODOS = [
  ["instante", "Al instante", "Mantiene una notificación fija y usa un poco más de batería"],
  ["rato", "Cada cierto tiempo", "Revisa más o menos cada 15 minutos; con el teléfono en reposo puede tardar más"],
  ["no", "No avisarme", "Los verá al abrir LexBuzon"],
];
const opciones = (puesto) => MODOS.map(([v, t, s]) => `<button class="opcion ${v === puesto ? "elegida" : ""}" data-modo="${v}"><span class="punta"></span><span><b>${t}</b><small>${s}</small></span></button>`).join("");
/** Después de vincular el correo se elige cómo enterarse de los nuevos. */
export const verAvisos = (p) => new Promise((r) => {
  p.innerHTML = `<div class="portada"><span class="redondel">${icono("campana")}</span><h1>¿Cómo quiere enterarse de un correo nuevo?</h1><p>Puede cambiarlo después en Ajustes</p></div><div class="tarjeta-entrada opciones">${opciones("")}</div>`;
  $$("[data-modo]", p).forEach((b) => (b.onclick = () => con(b, async () => { $$(".opcion", p).forEach((x) => x.classList.toggle("elegida", x === b)); await sistema("poner_avisos", { modo: b.dataset.modo }); r(); })));
});

export async function verMas(p) {
  p.append(...nodo(`<div>${encabezado("Más", { sub: false })}<div class="rollo"></div></div>`).children);
  const pintar = () => {
    const r = estado.resumen, e = { bien: ["", "Al día"], conectando: ["espera", "Conectando…"], sin_red: ["mal", "Sin conexión"], clave: ["mal", "Revise la contraseña"] }[r.conexion] || ["", ""];
    const kb = (n) => (n >= 1048576 ? `${(n / 1048576).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1024))} MB`);
    const t = r.espacio?.total, u = r.espacio?.usado ?? r.peso, parte = t ? Math.min(100, (u / t) * 100) : 0;
    const c = $(".rollo", p), alto = c.scrollTop;
    c.innerHTML = `<button class="tarjeta-cuenta"><span class="foto">${esc(inicial(r.cuenta))}</span><span><b>${esc(r.cuenta.nombre)}</b><small>${esc(r.cuenta.correo)}</small><small><i class="punto ${e[0]}"></i>${r.primera_vez ? "Bajando sus correos…" : e[1]}</small></span></button>
      <div class="espacio"><div><b>Espacio del buzón</b><span>${t ? `${kb(u)} de ${kb(t)}` : `${kb(u)} en correos`}</span></div>${t ? `<div class="medidor ${parte > 85 ? "lleno" : ""}"><i style="width:${Math.max(parte, 1)}%"></i></div>` : ""}<small>Lo aloja Spaceship. No ocupa su Drive.</small></div>
      <div class="cuadricula losas"></div>`;
    const l = $(".losas", c);
    const losa = (dib, titulo, sub, f, clase = "") => { const x = nodo(`<button class="losa ${clase}">${icono(dib)}<b>${esc(titulo)}</b><small>${esc(sub)}</small></button>`); x.onclick = f; l.append(x); };
    const cu = (k) => carpeta(k)?.total || 0, oscuro = document.documentElement.dataset.tema !== "claro";
    losa("borradores", "Borradores", plural(cu("borradores"), "correo", "correos"), () => ir("lista", { papel: "borradores" }));
    losa("spam", "Spam", carpeta("spam")?.sin_abrir ? `${carpeta("spam").sin_abrir} sin abrir` : plural(cu("spam"), "correo", "correos"), () => ir("lista", { papel: "spam" }), carpeta("spam")?.sin_abrir ? "con-aviso" : "");
    losa("papelera", "Papelera", plural(cu("papelera"), "correo", "correos"), () => ir("lista", { papel: "papelera" }));
    losa(oscuro ? "sol" : "luna", oscuro ? "Modo claro" : "Modo oscuro", "Cambiar apariencia", () => { tema(oscuro ? "claro" : "oscuro"); pintar(); });
    r.carpetas.filter((x) => x.papel === "otra" && x.elegible).forEach((x) => losa("otra", x.nombre, plural(x.total, "correo", "correos"), () => ir("lista", { carpeta: x.id })));
    losa("ajustes", "Ajustes", estado.nueva ? "Hay una versión nueva" : "Firma, avisos y cuentas", () => ir("ajustes", {}), estado.nueva ? "con-aviso" : "");
    c.scrollTop = alto;
    $(".tarjeta-cuenta", c).onclick = async () => {
      if (r.conexion === "clave") return pedirClave();
      if (estado.cuentas.length < 2) return ir("ajustes", {});
      const v = await preguntar({ titulo: "Cuentas", html: `<div class="opciones">${estado.cuentas.map((x) => `<button value="${esc(x.correo)}" class="opcion ${x.correo === cuenta.actual ? "elegida" : ""}"><span class="punta"></span><span><b>${esc(x.nombre)}</b><small>${esc(x.correo)}</small></span></button>`).join("")}</div>`, botones: [] });
      if (v) usarCuenta(v);
    };
  };
  pintar();
  return { refrescar: pintar };
}

const interruptor = (id, titulo, sub, si) => `<label class="linea"><span><b>${titulo}</b>${sub ? `<small>${sub}</small>` : ""}</span><input type="checkbox" role="switch" id="${id}" ${si ? "checked" : ""}><i class="interruptor"></i></label>`;
export async function verAjustes(p) {
  const a = estado.ajustes, c = estado.resumen.cuenta;
  const [version, modo] = await Promise.all([sistema("version").catch(() => ""), sistema("modo_avisos").catch(() => "rato")]);
  p.append(...nodo(`<div>${encabezado("Ajustes", { atras: true, sub: false })}<div class="rollo paneles">
    <section class="panel"><h2>Avisarme de correos nuevos</h2><div class="opciones" id="modos">${opciones(modo)}</div></section>
    <section class="panel"><h2>Al enviar</h2><label class="campo"><span>Nombre que verán en sus correos</span><input id="mi-nombre" value="${esc(c.nombre)}" spellcheck="false" autocapitalize="words"></label><div class="campo"><span>Firma al pie de los correos</span><div id="firma" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Firma"></div></div><button class="boton fuerte ancho" id="guardar-firma">Guardar</button></section>
    <section class="panel"><h2>Cuentas</h2><div class="opciones">${estado.cuentas.map((x) => `<div class="opcion ${x.correo === c.correo ? "elegida" : ""}"><span><b>${esc(x.nombre)}</b><small>${esc(x.correo)}</small></span>${x.correo === c.correo ? "" : `<button class="boton chico" data-usar="${esc(x.correo)}">Usar</button>`}<button class="redondo chico" data-quitar="${esc(x.correo)}" aria-label="Desvincular">${icono("salir")}</button></div>`).join("")}</div><button class="boton ancho" id="otra">${icono("mas")}Agregar otra cuenta</button></section>
    <section class="panel"><h2>Tarjetas por línea</h2><div class="pareja" id="por-linea" role="radiogroup">${["2", "3"].map((n) => `<button role="radio" data-n="${n}"><span class="muestra">${"<i></i>".repeat(+n)}</span>${n === "2" ? "Dos" : "Tres"}</button>`).join("")}</div></section>
    <section class="panel">${interruptor("a-fotos", "Buscar fotos de las personas", "Consulta Gravatar con un código del correo, no con la dirección", a.buscar_fotos !== false)}</section>
    <section class="panel"><h2>LexBuzon ${esc(version)}</h2><p class="nota" id="version-nueva"></p><button class="boton ancho" id="revisar-version">${icono("actualizar")}<span>Buscar actualización</span></button></section></div></div>`).children);
  $("[data-atras]", p).onclick = () => volver();
  const firma = $("#firma", p);
  firma.innerHTML = sencillo(a.firmas?.[cuenta.actual] || "");
  firma.onpaste = (e) => { e.preventDefault(); const h = e.clipboardData.getData("text/html"); document.execCommand(h ? "insertHTML" : "insertText", false, h ? sencillo(h) : e.clipboardData.getData("text/plain")); };
  const ajustar = async (d) => { Object.assign(estado.ajustes, d); await orden("ajustar", { ajustes: d }); };
  $$("[data-modo]", p).forEach((b) => (b.onclick = () => con(b, async () => { const m = await sistema("poner_avisos", { modo: b.dataset.modo }); $$("[data-modo]", p).forEach((x) => x.classList.toggle("elegida", x.dataset.modo === (m || b.dataset.modo))); })));
  $("#guardar-firma", p).onclick = (e) => con(e.currentTarget, async () => {
    const n = $("#mi-nombre", p).value.trim();
    if (!n) throw "Escriba su nombre.";
    await ajustar({ firmas: { ...a.firmas, [cuenta.actual]: firma.innerText.trim() ? sencillo(firma.innerHTML) : "" } });
    await orden("nombre_cuenta", { nombre: n });
    estado.cuentas = await orden("cuentas");
    aviso("Guardado.");
  });
  const linea = (n) => { document.documentElement.dataset.tarjetas = n; $$("[data-n]", p).forEach((b) => { b.classList.toggle("activo", b.dataset.n === n); b.ariaChecked = b.dataset.n === n; }); };
  linea(document.documentElement.dataset.tarjetas);
  $$("[data-n]", p).forEach((b) => (b.onclick = () => { linea(b.dataset.n); try { localStorage.setItem("tarjetas", b.dataset.n); } catch {} }));
  $("#a-fotos", p).onchange = (e) => ajustar({ buscar_fotos: e.target.checked }).catch(mal);
  $$("[data-usar]", p).forEach((b) => (b.onclick = () => usarCuenta(b.dataset.usar)));
  $$("[data-quitar]", p).forEach((b) => (b.onclick = async () => {
    const x = b.dataset.quitar;
    if (await preguntar({ titulo: "¿Desvincular esta cuenta?", texto: `Se quitarán de este teléfono la contraseña y la copia de ${x}. En Spaceship no se borra nada.`, botones: [{ valor: "si", texto: "Desvincular", clase: "rojo" }] })) con(b, async () => { await orden("quitar_cuenta", { cuenta: x }); await arrancar(); });
  }));
  $("#otra", p).onclick = () => {
    const e = $("#entrada");
    e.hidden = false;
    verEntrada(e, async (correo) => { e.hidden = true; await arrancar(correo); aviso("Cuenta agregada."); });
    $(".portada p", e).textContent = "Agregue otra cuenta";
    const x = nodo(`<button class="boton plano">Cancelar</button>`);
    x.onclick = () => { e.hidden = true; };
    $(".sello", e).replaceWith(x);
  };
  panelDrive().then((x) => x && $("#revisar-version", p).closest(".panel").before(x));
  pintarVersion();
  $("#revisar-version", p).onclick = (e) => con(e.currentTarget, async () => {
    if (!estado.nueva) return revisarVersion(true);
    $("#revisar-version span", p).textContent = "Descargando…";
    try { await sistema("actualizar"); } finally { pintarVersion(); }
  });
  return {};
}
function pintarVersion() {
  $$("#version-nueva").forEach((t) => {
    const b = $("#revisar-version span", t.parentElement);
    t.textContent = estado.nueva ? `Hay una versión nueva: ${estado.nueva.version}` : "";
    b.textContent = estado.nueva ? "Actualizar ahora" : "Buscar actualización";
    b.parentElement.classList.toggle("fuerte", !!estado.nueva);
  });
}
export async function revisarVersion(avisar) {
  try {
    estado.nueva = await sistema("buscar_version");
    pintarVersion();
    dibujarBarra();
    if (avisar && !estado.nueva) aviso(`Ya tiene la última versión, la ${await sistema("version")}.`);
  } catch (e) { if (avisar) mal(e); }
}
