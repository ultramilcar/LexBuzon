// Vinculación del correo y ajustes.
import { $, $$, aviso, con, cuenta, esc, mal, nodo, orden, preguntar, sistema } from "./nucleo.js";
import { icono } from "./iconos.js";
import { sencillo } from "./depurar.js";
import { panelDrive } from "./drive.js";
import { arrancar, dibujarLateral, estado, tema, usarCuenta } from "./app.js";

const formulario = () => `
  <label class="campo"><span>Su nombre</span><input name="nombre" autocomplete="off" spellcheck="false" placeholder="Como lo verán quienes reciban sus correos" required></label>
  <label class="campo"><span>Correo electrónico</span><input name="correo" type="email" autocomplete="off" spellcheck="false" placeholder="nombre@sudominio.com" required></label>
  <label class="campo"><span>Contraseña del correo</span><span class="clave"><input name="clave" type="password" autocomplete="off" required><button type="button" class="ojo" title="Mostrar la contraseña">${icono("ver")}</button></span></label>
  <details><summary>${icono("servidor")}Configuración avanzada${icono("flecha")}</summary><div class="avanzada">
    <p class="nota">Ya viene lista para Spaceship. Cámbiela solo si usa otro proveedor.</p>
    <label class="campo"><span>Servidor para recibir (IMAP)</span><input name="imap" value="mail.spacemail.com" spellcheck="false"></label><label class="campo corto"><span>Puerto</span><input name="puerto_imap" value="993" inputmode="numeric"></label>
    <label class="campo"><span>Servidor para enviar (SMTP)</span><input name="smtp" value="mail.spacemail.com" spellcheck="false"></label><label class="campo corto"><span>Puerto</span><input name="puerto_smtp" value="465" inputmode="numeric"></label></div></details>
  <p class="error" role="alert" hidden></p>
  <button class="boton fuerte ancho">${icono("escudo")}<span>Conectar</span></button>`;

function prepararFormulario(f, listo) {
  $(".ojo", f).onclick = (e) => { const i = f.clave, ver = i.type === "password"; i.type = ver ? "text" : "password"; e.currentTarget.innerHTML = icono(ver ? "ocultar" : "ver"); e.currentTarget.title = ver ? "Ocultar la contraseña" : "Mostrar la contraseña"; i.focus(); };
  f.onsubmit = async (e) => {
    e.preventDefault();
    const b = $(".ancho", f), er = $(".error", f);
    if (b.classList.contains("ocupado")) return;
    er.hidden = true;
    b.classList.add("ocupado");
    $("span", b).textContent = "Comprobando con el servidor…";
    try {
      const c = await orden("conectar", { nombre: f.nombre.value, correo: f.correo.value, clave: f.clave.value, imap: f.imap.value, smtp: f.smtp.value, puerto_imap: +f.puerto_imap.value || 0, puerto_smtp: +f.puerto_smtp.value || 0 });
      await listo(c);
    } catch (x) { er.textContent = typeof x === "string" ? x : "No se pudo conectar. Revise los datos."; er.hidden = false; }
    b.classList.remove("ocupado");
    $("span", b).textContent = "Conectar";
  };
}

export function verEntrada(p, listo) {
  p.innerHTML = `<div class="portada"><img class="icono-grande" src="img/icono.svg" alt=""><h1>LexBuzon</h1><p>Vincule su correo una sola vez y empiece</p></div><form class="tarjeta-entrada" novalidate>${formulario()}</form><img class="sello" src="img/monograma.png" alt="Bernardo Funes">`;
  prepararFormulario($("form", p), listo);
  $("[name=nombre]", p).focus();
}

const interruptor = (id, titulo, sub, si) => `<label class="linea"><span><b>${titulo}</b><small>${sub}</small></span><input type="checkbox" role="switch" id="${id}" ${si ? "checked" : ""}><i class="interruptor"></i></label>`;

export async function verAjustes(p) {
  const a = estado.ajustes, oscuro = document.documentElement.dataset.tema !== "claro";
  const [version, arranque] = await Promise.all([sistema("version").catch(() => ""), sistema("arranque").catch(() => false)]);
  const c = estado.resumen.cuenta;
  p.append(nodo(`<section class="hoja"><header class="cabecera"><div class="titulo"><h1>Ajustes</h1></div></header><div class="rollo"><div class="paneles">
    <section class="panel"><h2>Cuentas</h2><div class="opciones">${estado.cuentas.map((x) => `<div class="opcion ${x.correo === c.correo ? "elegida" : ""}">${icono("usuario")}<span><b>${esc(x.nombre)}</b><small>${esc(x.correo)}</small></span>${x.correo === c.correo ? "" : `<button class="boton chico" data-usar="${esc(x.correo)}">Usar</button>`}<button class="redondo chico" data-quitar="${esc(x.correo)}" title="Desvincular">${icono("salir")}</button></div>`).join("")}</div><button class="boton" id="otra">${icono("mas")}Agregar otra cuenta</button></section>
    <section class="panel"><h2>Al enviar</h2><label class="campo"><span>Nombre que verán en sus correos</span><input id="mi-nombre" value="${esc(c.nombre)}" spellcheck="false"></label>
      <div class="campo"><span>Firma al pie de los correos</span><div id="firma" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Firma"></div></div><button class="boton fuerte" id="guardar-firma">Guardar</button></section>
    <section class="panel"><h2>Apariencia y avisos</h2>
      ${interruptor("a-oscuro", "Modo oscuro", "", oscuro)}
      ${interruptor("a-avisos", "Avisar cuando entre un correo", "Muestra quién escribe y el asunto", a.avisos !== false)}
      ${interruptor("a-fondo", "Seguir activo al cerrar la ventana", "Queda junto al reloj para avisarle", a.fondo !== false)}
      ${interruptor("a-arranque", "Abrir al encender la computadora", "", arranque)}
      ${interruptor("a-fotos", "Buscar fotos de las personas", "Consulta Gravatar con un código del correo, no con la dirección", a.buscar_fotos !== false)}</section>
    <section class="panel"><h2>Programa</h2><p class="nota">LexBuzon ${esc(version)}</p><p id="version-nueva" class="nota"></p><button class="boton" id="revisar-version">${icono("actualizar")}<span>Buscar actualización</span></button></section>
  </div></div></section>`));
  const firma = $("#firma", p);
  firma.innerHTML = sencillo(a.firmas?.[cuenta.actual] || "");
  firma.onpaste = (e) => { e.preventDefault(); const h = e.clipboardData.getData("text/html"); document.execCommand(h ? "insertHTML" : "insertText", false, h ? sencillo(h) : e.clipboardData.getData("text/plain")); };
  const ajustar = async (d) => { Object.assign(estado.ajustes, d); const { cuenta: _, ...x } = d; await orden("ajustar", { ajustes: x }); };
  $("#guardar-firma", p).onclick = (e) => con(e.currentTarget, async () => {
    const n = $("#mi-nombre", p).value.trim();
    if (!n) throw "Escriba su nombre.";
    await ajustar({ firmas: { ...a.firmas, [cuenta.actual]: firma.innerText.trim() ? sencillo(firma.innerHTML) : "" } });
    await orden("nombre_cuenta", { nombre: n });
    estado.cuentas = await orden("cuentas");
    aviso("Guardado.");
  });
  $("#a-oscuro", p).onchange = (e) => tema(e.target.checked ? "oscuro" : "claro");
  for (const [id, k] of [["a-avisos", "avisos"], ["a-fondo", "fondo"], ["a-fotos", "buscar_fotos"]]) $(`#${id}`, p).onchange = (e) => ajustar({ [k]: e.target.checked }).catch(mal);
  $("#a-arranque", p).onchange = (e) => sistema("poner_arranque", { valor: e.target.checked }).catch((x) => { e.target.checked = !e.target.checked; mal(x); });
  $$("[data-usar]", p).forEach((b) => (b.onclick = () => usarCuenta(b.dataset.usar)));
  $$("[data-quitar]", p).forEach((b) => (b.onclick = async () => {
    const x = b.dataset.quitar;
    if (!(await preguntar({ titulo: "¿Desvincular esta cuenta?", texto: `Se quitarán de esta computadora la contraseña y la copia de ${x}. En Spaceship no se borra nada.`, botones: [{ valor: "si", texto: "Desvincular", clase: "rojo" }] }))) return;
    con(b, async () => { await orden("quitar_cuenta", { cuenta: x }); await arrancar(); });
  }));
  $("#otra", p).onclick = () => preguntar({ titulo: "Agregar otra cuenta", html: `<div id="nueva-cuenta"></div>`, botones: [], alAbrir: (d) => {
    const f = nodo(`<form novalidate>${formulario()}</form>`);
    $(".botones", d).before(f);
    // Un formulario no puede ir dentro de otro: se saca del que cierra la ventana.
    $("form[method]", d)?.after(f);
    prepararFormulario(f, async (correo) => { d.close(); await arrancar(correo); aviso("Cuenta agregada."); });
    f.nombre.value = c.nombre; f.correo.focus();
  } });
  panelDrive().then((x) => x && $("#revisar-version", p).closest(".panel").before(x));
  pintarVersion();
  $("#revisar-version", p).onclick = (e) => con(e.currentTarget, async () => {
    if (estado.nueva) {
      if (!(await preguntar({ titulo: `Instalar LexBuzon ${estado.nueva.version}`, texto: "El programa se cerrará, se actualizará y volverá a abrirse. Sus cuentas y ajustes se conservan.", botones: [{ valor: "si", texto: "Actualizar" }] }))) return;
      $("#revisar-version span", p).textContent = "Descargando…";
      return sistema("actualizar");
    }
    await revisarVersion(true);
  });
}

function pintarVersion() {
  const t = $("#version-nueva"), b = $("#revisar-version span");
  if (!t) return;
  t.textContent = estado.nueva ? `Hay una versión nueva: ${estado.nueva.version}` : "";
  b.textContent = estado.nueva ? "Actualizar ahora" : "Buscar actualización";
  b.parentElement.classList.toggle("fuerte", !!estado.nueva);
}
export async function revisarVersion(avisar) {
  try {
    estado.nueva = await sistema("buscar_version");
    pintarVersion();
    dibujarLateral();
    if (avisar && !estado.nueva) aviso(`Ya tiene la última versión, la ${await sistema("version")}.`);
  } catch (e) { if (avisar) mal(e); }
}
