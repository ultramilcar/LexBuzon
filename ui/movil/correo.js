// Correo abierto en el teléfono.
import { $, $$, aviso, con, cuenta, esc, fecha, fechaLarga, nodo, nombreDe, olvidarFoto, orden, peso, ponerFoto, preguntar, sistema } from "../nucleo.js";
import { icono } from "../iconos.js";
import { dudoso, fotoChica, limpiar, marco, respuestas } from "../correo.js";
import { carpetaId, ir, nombreCarpeta, volver } from "./app.js";
import { borrar, eliminar } from "./lista.js";

const persona = (p) => `<b>${esc(nombreDe(p))}</b>${p.nombre ? `<small>${esc(p.correo)}</small>` : ""}`;

export async function verCorreo(p, d) {
  const arriba = (ruta, botones = "") => `<header class="cabecera"><button class="redondo" data-atras aria-label="Volver">${icono("atras")}</button><span class="ruta">${esc(ruta)}</span>${botones}</header>`;
  let m;
  try { m = await orden("abrir", { id: d.id }); } catch (e) {
    p.innerHTML = `${arriba("")}<div class="vacio">${icono("sin_red")}<h2>No se pudo abrir</h2><p>${esc(e)}</p></div>`;
    $("[data-atras]", p).onclick = () => volver();
    return {};
  }
  const definitivo = m.papel === "papelera" || m.papel === "spam";
  const otro = m.propio ? m.para[0] || m.de : m.de;
  let remotas = false, detalle = false;
  const r = () => respuestas(m, cuenta.actual, remotas);
  p.append(...nodo(`<div>${arriba(nombreCarpeta(carpetaId(m.carpeta)) || m.carpeta_nombre, `<button class="redondo rojo" id="borrar" aria-label="${definitivo ? "Eliminar definitivamente" : "Borrar"}">${icono("papelera")}</button>`)}
    <div class="rollo lectura">
      <div class="encabezado">
        <h1>${esc(m.asunto || "(sin asunto)")}</h1>
        <div class="quien"><button class="foto" aria-label="Cambiar la foto"></button><button class="ver-datos" aria-expanded="false"><span>${m.propio ? `<b>Para ${esc(m.para.map(nombreDe).join(", ") || "—")}</b>` : persona(m.de)}</span><time>${esc(fecha(m.fecha))}</time>${icono("flecha")}</button></div>
        <dl hidden><dt>De</dt><dd>${persona(m.de)}</dd><dt>Para</dt><dd>${m.para.map(persona).join("") || "—"}</dd>${m.cc.length ? `<dt>Copia</dt><dd>${m.cc.map(persona).join("")}</dd>` : ""}${m.cco.length ? `<dt>Copia oculta</dt><dd>${m.cco.map(persona).join("")}</dd>` : ""}<dt>${m.propio ? "Enviado" : "Recibido"}</dt><dd>${esc(fechaLarga(m.fecha))}</dd></dl>
      </div>
      <div class="opciones-correo">${definitivo ? `<button id="devolver">${icono("devolver")}<span>${m.papel === "spam" ? "No es spam" : "Recuperar"}</span></button>` : `
        <button id="pendiente" aria-pressed="${m.pendiente}" class="${m.pendiente ? "puesto" : ""}">${icono("pendiente")}<span>${m.pendiente ? "Pendiente" : "Marcar pendiente"}</span></button>
        <button id="trasladar">${icono("trasladar")}<span>Trasladar</span></button><button id="no-abierto">${icono("no_abierto")}<span>Dejar sin abrir</span></button>`}</div>
      <div class="cuerpo">
        ${dudoso(m) ? `<div class="franja alerta">${icono("alerta")}<span>No se pudo comprobar que este correo venga de verdad de <b>${esc(m.de.correo.split("@")[1])}</b>. No abra enlaces ni adjuntos si no lo esperaba.</span></div>` : ""}
        <div class="franja" id="remotas" hidden>${icono("imagen")}<span></span><button class="boton chico">Mostrar</button></div>
        <div class="franja" id="ampliar" hidden>${icono("buscar")}<span>Este diseño es para pantalla grande</span><button class="boton chico">Ampliar</button></div>
        <div id="contenido"></div>
        ${m.adjuntos.length ? `<div class="adjuntos"><h2>${m.adjuntos.length === 1 ? "1 adjunto" : `${m.adjuntos.length} adjuntos`}</h2><div class="cuadricula">${m.adjuntos.map((a) => `<button class="adjunto ${a.peligroso ? "peligroso" : ""}" data-i="${a.indice}"><span class="tipo">${icono(a.tipo.startsWith("image/") ? "imagen" : a.peligroso ? "alerta" : "archivo")}</span><b>${esc(a.nombre)}</b><small>${peso(a.tam)}${a.peligroso ? " · puede ser dañino" : ""}</small></button>`).join("")}</div></div>` : ""}
      </div>
    </div>
    <footer class="herramientas">${m.papel === "spam" ? "" : `<button id="contestar">${icono("contestar")}<span>Contestar</span></button>${r().hayTodos ? `<button id="todos">${icono("todos")}<span>A todos</span></button>` : ""}<button id="reenviar">${icono("reenviar")}<span>Reenviar</span></button>`}<button id="imprimir">${icono("imprimir")}<span>Imprimir</span></button><button id="exportar">${icono("pdf")}<span>PDF</span></button></footer></div>`).children);

  const limpio = () => limpiar(m, remotas);
  function pintarCuerpo() {
    const l = limpio(), f = $("#remotas", p), a = $("#ampliar", p), c = $("#contenido", p);
    f.hidden = !l.bloqueadas;
    $("span", f).textContent = l.bloqueadas === 1 ? "Una imagen de internet está bloqueada" : `${l.bloqueadas} imágenes de internet están bloqueadas`;
    a.hidden = true;
    c.className = "";
    const x = marco(l, { remotas, escribir: (y) => ir("redactar", y), alMedir: (ancho, escala) => {
      if (escala > 0.82) return;
      a.hidden = false;
      let grande = false;
      $("button", a).onclick = () => {
        grande = !grande;
        c.classList.toggle("ampliado", grande);
        x.style.width = grande ? `${ancho}px` : "";
        x.contentDocument.body.style.zoom = grande ? 1 : Math.max(escala, 0.45);
        x.medir();
        $("button", a).textContent = grande ? "Reducir" : "Ampliar";
      };
    } });
    c.replaceChildren(x);
  }
  pintarCuerpo();
  $("#remotas button", p).onclick = () => { remotas = true; pintarCuerpo(); };
  ponerFoto($(".foto", p), otro);
  $(".foto", p).onclick = () => cambiarFoto(otro, () => ponerFoto($(".foto", p), otro));
  $(".ver-datos", p).onclick = (e) => { detalle = !detalle; $("dl", p).hidden = !detalle; e.currentTarget.setAttribute("aria-expanded", detalle); };
  $("[data-atras]", p).onclick = () => volver();

  const b = (id, f) => { const x = $(`#${id}`, p); if (x) x.onclick = () => f(x); };
  b("pendiente", (x) => con(x, async () => {
    await orden("marcar", { ids: [m.id], marca: "pendiente", valor: !m.pendiente });
    m.pendiente = !m.pendiente;
    x.classList.toggle("puesto", m.pendiente);
    x.setAttribute("aria-pressed", m.pendiente);
    $("span", x).textContent = m.pendiente ? "Pendiente" : "Marcar pendiente";
    aviso(m.pendiente ? "Quedó pendiente de contestar." : "Ya no está pendiente.");
  }));
  b("trasladar", () => ir("destino", { ids: [m.id], listo: () => volver() }));
  b("no-abierto", (x) => con(x, async () => { await orden("marcar", { ids: [m.id], marca: "visto", valor: false }); volver(); }));
  b("borrar", async (x) => { if (await (definitivo ? eliminar : borrar)([m.id], x)) volver(); });
  b("devolver", (x) => con(x, async () => { await orden("devolver", { ids: [m.id] }); aviso(m.propio ? "Devuelto a Enviados." : "Devuelto a Recibidos."); volver(); }));
  b("contestar", () => ir("redactar", r().contestar()));
  b("todos", () => ir("redactar", r().todos()));
  b("reenviar", () => ir("redactar", r().reenviar()));
  const papel = () => ({ id: m.id, cuerpo: limpio().html });
  b("imprimir", (x) => con(x, () => sistema("imprimir", papel())));
  b("exportar", async (x) => {
    let respaldo = true;
    const v = await preguntar({
      titulo: "Exportar en PDF",
      html: `<label class="linea"><span><b>Con respaldo</b><small>Agrega el correo original (.eml), que es lo que un perito puede examinar</small></span><input type="checkbox" role="switch" id="con-respaldo" checked><i class="interruptor"></i></label>`,
      botones: [{ valor: "guardar", texto: "Guardar en Descargas", clase: "" }, { valor: "compartir", texto: "Compartir" }],
      alAbrir: (q) => { $("#con-respaldo", q).onchange = (e) => { respaldo = e.target.checked; }; },
    });
    if (v) con(x, async () => { await sistema("exportar", { ...papel(), respaldo, modo: v }); if (v === "guardar") aviso(respaldo ? "PDF y correo original en Descargas/LexBuzon." : "PDF en Descargas/LexBuzon."); });
  });
  $$(".adjunto", p).forEach((a) => (a.onclick = async () => {
    const mal = a.classList.contains("peligroso"), x = { id: m.id, indice: +a.dataset.i };
    const v = await preguntar({
      titulo: $("b", a).textContent, texto: mal ? "Es de un tipo que puede instalar o ejecutar programas. Guárdelo solo si lo esperaba y confía en quien lo envió." : "",
      botones: mal ? [{ valor: "guardar", texto: "Guardar en Descargas", clase: "rojo" }] : [{ valor: "guardar", texto: "Guardar en Descargas", clase: "" }, { valor: "compartir", texto: "Compartir", clase: "" }, { valor: "abrir", texto: "Abrir" }],
    });
    if (v) con(a, async () => { await sistema(`${v}_adjunto`, x); if (v === "guardar") aviso("Guardado en Descargas/LexBuzon."); });
  }));

  if (!m.visto) orden("marcar", { ids: [m.id], marca: "visto", valor: true }).catch(() => {});
  return { alCambiarTema: pintarCuerpo };
}

async function cambiarFoto(x, listo) {
  const v = await preguntar({ titulo: nombreDe(x), texto: `Foto que verá para ${x.correo}. Solo se guarda en este teléfono.`, botones: [{ valor: "quitar", texto: "Quitar foto", clase: "" }, { valor: "elegir", texto: "Elegir foto" }] });
  const guardar = async (datos) => { await orden("poner_foto", { correo: x.correo, datos }); olvidarFoto(x.correo); listo(); };
  if (v === "quitar") return con(null, () => guardar(""));
  if (v !== "elegir") return;
  const i = nodo(`<input type="file" accept="image/*">`);
  i.onchange = () => con(null, async () => { let f; try { f = await fotoChica(i.files[0]); } catch { throw "Esa imagen no se pudo usar."; } await guardar(f); });
  i.click();
}
