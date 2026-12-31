// Correo abierto.
import { $, $$, aviso, con, cuenta, esc, fechaLarga, mal, nodo, nombreDe, olvidarFoto, orden, peso, ponerFoto, preguntar, sistema } from "./nucleo.js";
import { dudoso, fotoChica, limpiar, marco, politica, respuestas } from "./correo.js";
import { icono } from "./iconos.js";
import { carpetaId, estado, ir, nombreCarpeta, volver } from "./app.js";
import { borrar, eliminar } from "./lista.js";
import { trasladar } from "./archivos.js";

const gente = (l) => l.map((p) => `<span title="${esc(p.correo)}">${esc(nombreDe(p))}${p.nombre ? ` <small>&lt;${esc(p.correo)}&gt;</small>` : ""}</span>`).join(", ");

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
  const persona = m.propio ? m.para[0] || m.de : m.de;
  const r = () => respuestas(m, cuenta.actual, datos.remotas);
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
      ${dudoso(m) ? `<div class="franja alerta">${icono("alerta")}<span>El servidor no pudo comprobar que este correo venga de verdad de <b>${esc(m.de.correo.split("@")[1])}</b>. No abra enlaces ni adjuntos si no lo esperaba.</span></div>` : ""}
      <div class="franja" id="remotas" hidden>${icono("imagen")}<span></span><button class="boton chico">Mostrar</button></div>
      <div id="contenido"></div>
      ${m.adjuntos.length ? `<div class="adjuntos"><h2>${m.adjuntos.length === 1 ? "1 adjunto" : `${m.adjuntos.length} adjuntos`}</h2><div>${m.adjuntos.map((a) => `<div class="adjunto ${a.peligroso ? "peligroso" : ""}" data-i="${a.indice}">${icono(a.tipo.startsWith("image/") ? "imagen" : "archivo")}<span><b title="${esc(a.nombre)}">${esc(a.nombre)}</b><small>${peso(a.tam)}${a.peligroso ? " · puede ser dañino" : ""}</small></span>${a.peligroso ? "" : `<button class="abrir" title="Abrir">${icono("ver")}</button>`}<button class="guardar" title="Guardar en…">${icono("descargar")}</button></div>`).join("")}</div></div>` : ""}
    </div>
    <footer class="herramientas">
      ${m.papel === "spam" ? "" : `<button id="contestar">${icono("contestar")}Contestar</button>${r().hayTodos ? `<button id="todos">${icono("todos")}Contestar a todos</button>` : ""}<button id="reenviar">${icono("reenviar")}Reenviar</button>`}
      <button id="imprimir">${icono("imprimir")}Imprimir</button>
      <button id="exportar" class="resalta">${icono("pdf")}Exportar PDF</button>
    </footer>
  </section>`));

  const limpio = () => limpiar(m, datos.remotas);
  function pintarCuerpo() {
    const l = limpio(), f = $("#remotas", p);
    f.hidden = !l.bloqueadas;
    $("span", f).textContent = `${l.bloqueadas === 1 ? "Una imagen de internet está bloqueada" : `${l.bloqueadas} imágenes de internet están bloqueadas`} para que el remitente no sepa cuándo lo leyó.`;
    $("#contenido", p).replaceChildren(marco(l, { remotas: datos.remotas, alTeclear: true, escribir: (x) => ir("redactar", x) }));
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

  b("contestar", () => ir("redactar", r().contestar()));
  b("todos", () => ir("redactar", r().todos()));
  b("reenviar", () => ir("redactar", r().reenviar()));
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
      await guardar(await fotoChica(i.files[0]));
    } catch { mal("Esa imagen no se pudo usar."); }
  };
  i.click();
}
