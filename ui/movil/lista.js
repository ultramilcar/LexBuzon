// Correos en tarjetas: grandes las que faltan atender, en dos columnas las ya abiertas.
import { $, $$, alFinal, aviso, con, esc, espera, fecha, mal, nodo, nombreDe, orden, plural, ponerFoto, preguntar } from "../nucleo.js";
import { icono } from "../iconos.js";
import { actual, carpeta, carpetaId, dibujarBarra, estado, ir, nombreCarpeta, NOMBRES, pedirClave, recargarResumen, vibrar, volver } from "./app.js";

const PAGINA = 40;
const filtros = [["", "Todos"], ["sin_abrir", "Sin abrir"], ["pendientes", "Pendientes"], ["adjuntos", "Con adjuntos"]];
export const estadoDe = (m) => (!m.visto ? "sin-abrir" : m.pendiente ? "pendiente" : "abierto");
const ROTULO = { "sin-abrir": "Sin abrir", pendiente: "Pendiente", abierto: "" };
const DEFINITIVO = ["papelera", "spam", "borradores"];

export async function borrar(ids, boton) {
  const uno = ids.length === 1;
  if (!(await preguntar({ titulo: uno ? "¿Borrar este correo?" : `¿Borrar ${ids.length} correos?`, texto: uno ? "Pasará a la Papelera, también en Spaceship. Podrá recuperarlo desde ahí." : "Pasarán a la Papelera, también en Spaceship. Podrá recuperarlos desde ahí.", botones: [{ valor: "si", texto: "Borrar", clase: "rojo" }] }))) return false;
  return !!(await con(boton, async () => { await orden("borrar", { ids }); aviso(uno ? "Correo en la Papelera." : `${ids.length} correos en la Papelera.`); return true; }));
}
export async function eliminar(ids, boton) {
  const uno = ids.length === 1;
  if (!(await preguntar({ titulo: uno ? "¿Eliminar definitivamente este correo?" : `¿Eliminar definitivamente ${ids.length} correos?`, texto: "Se borrará también de Spaceship y no se podrá recuperar.", botones: [{ valor: "si", texto: "Eliminar definitivamente", clase: "rojo" }] }))) return false;
  return !!(await con(boton, async () => { await orden("eliminar", { ids }); aviso(uno ? "Correo eliminado." : `${ids.length} correos eliminados.`); return true; }));
}

export const encabezado = (titulo, { atras, extra = "", sub = true } = {}) => `<header class="cabecera">${atras ? `<button class="redondo" data-atras aria-label="Volver">${icono("atras")}</button>` : `<span class="logo"><img src="../img/monograma.png" alt=""></span>`}<div class="titulo"><h1>${esc(titulo)}</h1>${sub ? `<p></p>` : ""}</div>${extra}</header>`;

/** Tarjeta de un correo. `chica`: para la cuadrícula de dos columnas. */
export function tarjeta(m, { chica, abrir, quitar, donde }) {
  const suyo = m.papel === "enviados" || m.papel === "borradores" || m.de.correo === estado.resumen.cuenta.correo;
  const persona = suyo ? m.para[0] || { nombre: "", correo: "" } : m.de;
  const quien = suyo ? `Para ${m.para.length ? nombreDe(m.para[0]) : "—"}${m.para.length > 1 ? ` y ${m.para.length - 1} más` : ""}` : nombreDe(m.de);
  const e = estadoDe(m), signos = `${m.respondido ? icono("contestar") : ""}${m.adjuntos ? icono("adjunto") : ""}`;
  const t = nodo(`<div class="riel ${chica ? "chica" : ""}" data-id="${m.id}">
    ${chica ? "" : `<div class="debajo derecha">${icono("pendiente")}<b>${m.pendiente ? "Quitar pendiente" : "Pendiente"}</b></div><div class="debajo izquierda"><b>Borrar</b>${icono("papelera")}</div>`}
    <article class="tarjeta ${e}" role="button" tabindex="0" aria-label="${esc(`${quien}, ${m.asunto || "sin asunto"}, ${ROTULO[e] || "abierto"}`)}"><div class="cara">
      <span class="foto"></span>
      <div class="datos"><h3>${esc(quien)}</h3><time>${esc(fecha(m.fecha))}</time></div>
      <p class="asunto">${esc(m.asunto || "(sin asunto)")}</p>
      ${chica ? "" : `<p class="extracto">${esc(m.extracto)}</p>`}
      <div class="pie">${ROTULO[e] ? `<span class="estado">${ROTULO[e]}</span>` : ""}${donde ? `<span class="estado neutro">${esc(donde)}</span>` : ""}<span class="signos">${signos}</span></div>
      <button class="quitar" aria-label="Borrar">${icono("papelera")}</button>
      <span class="marca">${icono("bien")}</span>
    </div></article></div>`);
  ponerFoto($(".foto", t), persona);
  $(".quitar", t).onclick = (ev) => { ev.stopPropagation(); quitar(ev.currentTarget); };
  $(".tarjeta", t).onclick = abrir;
  $(".tarjeta", t).onkeydown = (ev) => { if (ev.key === "Enter" && ev.target === ev.currentTarget) abrir(); };
  return t;
}

/** Deslizar una tarjeta grande: a la derecha, pendiente; a la izquierda, borrar. */
function deslizable(t, derecha, izquierda, puede) {
  const c = $(".tarjeta", t);
  let x0, y0, dx = 0, va = null, listo = false;
  t.addEventListener("touchstart", (e) => { if (e.touches.length > 1 || !puede()) return void (va = false); x0 = e.touches[0].clientX; y0 = e.touches[0].clientY; dx = 0; va = null; c.style.transition = "none"; }, { passive: true });
  t.addEventListener("touchmove", (e) => {
    if (va === false) return;
    const x = e.touches[0].clientX - x0, y = e.touches[0].clientY - y0;
    if (va === null) { if (Math.abs(x) < 10 && Math.abs(y) < 10) return; va = Math.abs(x) > Math.abs(y) * 1.4; if (!va) return; t.dispatchEvent(new Event("desliza")); }
    e.preventDefault();
    dx = x;
    const w = t.clientWidth, tope = w * 0.3, ya = Math.abs(dx) > tope;
    if (ya !== listo) { listo = ya; if (ya) vibrar(); }
    t.classList.toggle("a-derecha", dx > 0); t.classList.toggle("a-izquierda", dx < 0); t.classList.toggle("decidido", ya);
    c.style.transform = `translateX(${Math.sign(dx) * Math.min(Math.abs(dx), tope + (Math.abs(dx) - tope) * 0.3)}px)`;
  }, { passive: false });
  const fin = () => {
    c.style.transition = ""; c.style.transform = "";
    setTimeout(() => t.classList.remove("a-derecha", "a-izquierda", "decidido"), 220);
    if (va && listo) (dx > 0 ? derecha : izquierda)();
    va = null; listo = false;
  };
  t.addEventListener("touchend", fin);
  t.addEventListener("touchcancel", () => { listo = false; fin(); });
}
function mantener(t, f) {
  let r;
  const no = () => clearTimeout(r);
  t.addEventListener("touchstart", () => { r = setTimeout(() => { vibrar(); f(); t.dataset.largo = "1"; }, 430); }, { passive: true });
  ["touchend", "touchcancel", "desliza"].forEach((e) => t.addEventListener(e, no));
  t.addEventListener("touchmove", (e) => { const o = e.touches[0]; if (!t.origen) t.origen = [o.clientX, o.clientY]; if (Math.hypot(o.clientX - t.origen[0], o.clientY - t.origen[1]) > 9) no(); }, { passive: true });
  t.addEventListener("touchend", () => { t.origen = null; });
  // El toque que sigue a mantener presionado no debe abrir el correo.
  t.addEventListener("click", (e) => { if (t.dataset.largo) { delete t.dataset.largo; e.stopPropagation(); e.preventDefault(); } }, true);
}

/** Jalar hacia abajo para buscar correos nuevos. */
export function jalar(rollo, hacer) {
  const s = nodo(`<div class="jalar">${icono("actualizar")}</div>`);
  rollo.before(s);
  let y0 = null, d = 0, va = false;
  rollo.addEventListener("touchstart", (e) => { y0 = rollo.scrollTop <= 0 && !va ? e.touches[0].clientY : null; d = 0; }, { passive: true });
  rollo.addEventListener("touchmove", (e) => {
    if (y0 === null || rollo.scrollTop > 0) return;
    d = Math.max(0, Math.min(90, (e.touches[0].clientY - y0) * 0.42));
    s.style.setProperty("--d", d);
    s.classList.toggle("lista", d > 52);
  }, { passive: true });
  const fin = async () => {
    if (y0 === null) return;
    y0 = null;
    if (d > 52) { va = true; s.classList.add("gira"); vibrar(); try { await hacer(); } catch (e) { mal(e); } va = false; s.classList.remove("gira"); }
    s.classList.remove("lista"); s.style.setProperty("--d", 0);
  };
  rollo.addEventListener("touchend", fin); rollo.addEventListener("touchcancel", fin);
}

export async function verLista(p, d, yo) {
  const c = () => (d.papel ? carpeta(d.papel) : carpetaId(d.carpeta));
  const papel = d.papel || c()?.papel || "", raiz = papel === "recibidos" || papel === "enviados";
  const enArchivo = /^(en|bloque):/.test(papel), definitivo = papel === "papelera" || papel === "spam";
  d.filtro ||= "";
  let elegidos = new Set(), mostrados = [], total = 0, cuantos = PAGINA, vez = 0;
  p.append(...nodo(`<div>${encabezado(nombreCarpeta(c()) || NOMBRES[papel] || "", { atras: !raiz, extra: `<button class="redondo" id="lupa" aria-label="Buscar">${icono("buscar")}</button>` })}
    <div class="franja-estado" hidden></div>
    <div class="rollo"><div class="arriba">${definitivo ? `<div class="limpieza"><button class="boton" id="todos">${icono("seleccionar")}Seleccionar todos</button><button class="boton rojo" id="vaciar">${icono("papelera")}Vaciar ${papel === "spam" ? "Spam" : "Papelera"}</button></div>` : papel === "borradores" ? "" : `<div class="filtros" role="tablist">${filtros.map(([v, t]) => `<button role="tab" data-f="${v}" class="${v === d.filtro ? "activo" : ""}">${t}</button>`).join("")}</div>`}</div>
    <div class="tarjetas"></div><div class="vacio" hidden></div><div class="fin"></div></div>
    <footer class="eleccion" hidden></footer></div>`).children);
  const caja = $(".tarjetas", p), rollo = $(".rollo", p), pie = $(".eleccion", p);

  // ── Selección ──
  const quitarDe = (ids) => { ids.forEach((i) => elegidos.delete(i)); terminar(); };
  function terminar() { yo.eligiendo = false; elegidos.clear(); marcar(); }
  function elegir(id) { if (!yo.eligiendo) { yo.eligiendo = true; elegidos.clear(); } elegidos.has(id) ? elegidos.delete(id) : elegidos.add(id); if (!elegidos.size) yo.eligiendo = false; marcar(); }
  function marcar() {
    p.classList.toggle("eligiendo", !!yo.eligiendo);
    $$(".riel", caja).forEach((t) => t.classList.toggle("elegida", elegidos.has(+t.dataset.id)));
    pie.hidden = !yo.eligiendo;
    if (yo.eligiendo) {
      const ids = () => [...elegidos], n = elegidos.size;
      const b = [];
      const ac = (id, dib, t, clase, f) => { const x = nodo(`<button id="${id}" class="${clase}">${icono(dib)}<span>${t}</span></button>`); x.onclick = () => f(x); b.push(x); };
      ac("cancelar", "cerrar", "Cancelar", "", terminar);
      ac("elegir-todos", "seleccionar", n >= total ? "Ninguno" : "Todos", "", async () => { if (n >= total) return terminar(); cuantos = Math.max(total, PAGINA); await cargar(); elegidos = new Set(mostrados.map((m) => m.id)); marcar(); });
      if (definitivo) ac("devolver", "devolver", papel === "spam" ? "No es spam" : "Recuperar", "", (x) => con(x, async () => { const l = ids(); await orden("devolver", { ids: l }); aviso(l.length === 1 ? "Correo recuperado." : `${l.length} correos recuperados.`); quitarDe(l); }));
      else if (papel !== "borradores") ac("mover", "trasladar", "Trasladar", "", () => { const l = ids(); ir("destino", { ids: l, listo: () => quitarDe(l) }); });
      ac("borrar", "papelera", definitivo || papel === "borradores" ? "Eliminar" : "Borrar", "rojo", async (x) => { const l = ids(); if (await (definitivo || papel === "borradores" ? eliminar : borrar)(l, x)) quitarDe(l); });
      pie.replaceChildren(...b);
    }
    $(".titulo h1", p).textContent = yo.eligiendo ? plural(elegidos.size, "elegido", "elegidos") : nombreCarpeta(c()) || NOMBRES[papel];
    if (actual() === yo) dibujarBarra();
  }

  function hacer(m) {
    const chica = !(papel === "recibidos" || enArchivo) || !(!m.visto || m.pendiente);
    const t = tarjeta(m, {
      chica,
      abrir: () => (yo.eligiendo ? elegir(m.id) : m.papel === "borradores" ? ir("redactar", { borrador: m.id }) : ir("correo", { id: m.id })),
      quitar: async (x) => { if (await (DEFINITIVO.includes(m.papel) ? eliminar : borrar)([m.id], x)) t.classList.add("sale"); },
    });
    t.chica = chica;
    mantener(t, () => elegir(m.id));
    if (!chica) deslizable(t, async () => { try { await orden("marcar", { ids: [m.id], marca: "pendiente", valor: !m.pendiente }); if (!m.visto && !m.pendiente) await orden("marcar", { ids: [m.id], marca: "visto", valor: true }); aviso(m.pendiente ? "Ya no está pendiente." : "Quedó pendiente de contestar."); } catch (e) { mal(e); } }, async () => { if (await borrar([m.id])) t.classList.add("sale"); }, () => !yo.eligiendo);
    return t;
  }

  const firma = (m) => JSON.stringify([m.visto, m.pendiente, m.respondido, m.adjuntos, m.extracto, fecha(m.fecha), m.papel]);
  async function cargar() {
    const v = ++vez, k = c();
    if (!k) { mostrados = []; total = 0; return pintar(); }
    const r = await orden("lista", { carpeta: k.id, filtro: d.filtro, busca: "", desde: 0, cuantos });
    if (v !== vez) return;
    mostrados = r.mensajes; total = r.total;
    const siguen = new Set(mostrados.map((m) => m.id));
    elegidos.forEach((i) => siguen.has(i) || elegidos.delete(i));
    if (yo.eligiendo && !elegidos.size) yo.eligiendo = false;
    pintar();
  }
  function pintar() {
    const hay = new Map($$(".riel:not(.sale)", caja).map((t) => [+t.dataset.id, t])), primera = !hay.size;
    let previo = null;
    $$(".grupo", caja).forEach((g) => g.remove());
    mostrados.forEach((m, i) => {
      let t = hay.get(m.id);
      hay.delete(m.id);
      const f = firma(m);
      if (!t || t.firma !== f) {
        const n = hacer(m);
        n.firma = f;
        if (t) t.replaceWith(n);
        else { n.classList.add("nace"); n.style.setProperty("--i", primera ? Math.min(i, 9) : 0); n.addEventListener("animationend", (e) => e.target === n && n.classList.remove("nace")); }
        t = n;
      }
      const sitio = previo ? previo.nextElementSibling : caja.firstElementChild;
      if (sitio !== t) caja.insertBefore(t, sitio);
      previo = t;
    });
    hay.forEach((t) => t.remove());
    $$(".riel.sale", caja).forEach((t) => setTimeout(() => t.remove(), 220));
    const grandes = mostrados.filter((m) => !m.visto || m.pendiente).length;
    if ((papel === "recibidos" || enArchivo) && !d.filtro && grandes) {
      caja.prepend(nodo(`<h2 class="grupo">Por atender</h2>`));
      if (grandes < mostrados.length) $(`[data-id="${mostrados[grandes].id}"]`, caja).before(nodo(`<h2 class="grupo">Abiertos</h2>`));
    }
    const k = c(), r = estado.resumen, v = $(".vacio", p);
    $(".titulo p", p).textContent = k ? [papel === "recibidos" || enArchivo ? [k.sin_abrir && `${k.sin_abrir} sin abrir`, k.pendientes && plural(k.pendientes, "pendiente", "pendientes")].filter(Boolean).join(" · ") : "", plural(k.total, "correo", "correos")].filter(Boolean).join(" · ") : "";
    $$(".limpieza button", p).forEach((b) => (b.disabled = !total));
    v.hidden = !!total;
    if (!total) {
      const [x, t, s] = r.primera_vez || r.conexion === "conectando" || !k ? ["actualizar", "Bajando sus correos…", "La primera vez puede tardar un poco."]
        : d.filtro ? ["bien", "Nada por aquí", "Ningún correo de esta carpeta cumple ese filtro."]
        : papel === "papelera" ? ["papelera", "La Papelera está vacía", ""] : papel === "spam" ? ["escudo", "No hay spam", ""] : papel === "borradores" ? ["borradores", "No hay borradores", ""]
        : enArchivo ? ["carpeta", "Carpeta vacía", "Desde cualquier correo, use Trasladar para guardarlo aquí."] : [papel === "enviados" ? "enviados" : "recibidos", "No hay correos", ""];
      v.innerHTML = `${icono(x)}<h2>${esc(t)}</h2><p>${esc(s)}</p>`;
      v.classList.toggle("girando", x === "actualizar");
    }
    franja($(".franja-estado", p));
    marcar();
  }

  $("[data-atras]", p)?.addEventListener("click", () => volver());
  $("#lupa", p).onclick = () => ir("busqueda", {});
  $$("[data-f]", p).forEach((b) => (b.onclick = () => { d.filtro = b.dataset.f; $$("[data-f]", p).forEach((x) => x.classList.toggle("activo", x === b)); cuantos = PAGINA; b.scrollIntoView({ inline: "center", block: "nearest", behavior: "smooth" }); cargar().catch(mal); }));
  if (definitivo) {
    $("#todos", p).onclick = async () => { cuantos = Math.max(total, PAGINA); await cargar(); yo.eligiendo = true; elegidos = new Set(mostrados.map((m) => m.id)); marcar(); };
    $("#vaciar", p).onclick = async (e) => {
      const x = e.currentTarget, t = c().total;
      if (await preguntar({ titulo: `¿Vaciar ${papel === "spam" ? "Spam" : "la Papelera"}?`, texto: `Se ${t === 1 ? "eliminará 1 correo" : `eliminarán ${t} correos`}, también de Spaceship. No se podrá${t === 1 ? "" : "n"} recuperar.`, botones: [{ valor: "si", texto: "Vaciar", clase: "rojo" }] })) con(x, async () => { const n = await orden("vaciar", { carpeta: c().id }); aviso(`${plural(n, "correo eliminado", "correos eliminados")}.`); });
    };
  }
  jalar(rollo, async () => { await orden("revisar"); await espera(1000); await recargarResumen(); await cargar(); });
  alFinal(rollo, () => (mostrados.length < total ? ((cuantos += PAGINA), cargar()) : null));
  await cargar();
  return { refrescar: () => { if (!d.papel && !c()) return volver(true); return cargar(); }, atras: () => { if (yo.eligiendo) { terminar(); return true; } } };
}

/** Franja de "sin conexión" o contraseña rechazada. */
function franja(f) {
  const r = estado.resumen;
  f.hidden = !["sin_red", "clave"].includes(r.conexion);
  if (f.hidden) return;
  f.innerHTML = r.conexion === "clave" ? `${icono("alerta")}<span>El servidor rechazó la contraseña</span><button class="boton chico">Corregir</button>` : `${icono("sin_red")}<span>Sin conexión. Puede leer lo que ya se bajó.</span>`;
  $("button", f)?.addEventListener("click", pedirClave);
}

export async function verBusqueda(p, d) {
  d.busca ||= "";
  let cuantos = PAGINA, vez = 0, total = 0;
  p.append(...nodo(`<div><header class="cabecera"><button class="redondo" data-atras aria-label="Volver">${icono("atras")}</button><label class="buscador">${icono("buscar")}<input id="buscar" type="search" enterkeyhint="search" placeholder="Persona, asunto o texto" value="${esc(d.busca)}" autocomplete="off" spellcheck="false"></label></header>
    <div class="rollo"><p class="cuenta"></p><div class="tarjetas"></div><div class="vacio">${icono("buscar")}<h2>Busque en todo el correo</h2><p>También dentro de los mensajes, los nombres de los adjuntos y sus carpetas de Archivos.</p></div><div class="fin"></div></div></div>`).children);
  const i = $("#buscar", p), caja = $(".tarjetas", p), rollo = $(".rollo", p), v = $(".vacio", p);
  async function cargar() {
    const yo = ++vez, b = i.value.trim();
    d.busca = b;
    if (!b) { caja.replaceChildren(); $(".cuenta", p).textContent = ""; v.hidden = false; return; }
    const r = await orden("lista", { carpeta: null, filtro: "", busca: b, desde: 0, cuantos });
    if (yo !== vez) return;
    total = r.total;
    caja.replaceChildren(...r.mensajes.map((m) => {
      const t = tarjeta(m, { chica: true, donde: m.papel === "recibidos" ? "" : NOMBRES[m.papel] || m.carpeta_nombre, abrir: () => (m.papel === "borradores" ? ir("redactar", { borrador: m.id }) : ir("correo", { id: m.id })), quitar: async (x) => { if (await (DEFINITIVO.includes(m.papel) ? eliminar : borrar)([m.id], x)) cargar(); } });
      return t;
    }));
    $(".cuenta", p).textContent = plural(total, "resultado", "resultados");
    v.hidden = !!total;
    if (!total) v.innerHTML = `${icono("buscar")}<h2>Sin resultados</h2><p>Pruebe con menos palabras, o con el nombre o el correo de la persona.</p>`;
  }
  let reloj;
  i.oninput = () => { clearTimeout(reloj); cuantos = PAGINA; reloj = setTimeout(() => cargar().catch(mal), 200); };
  i.onkeydown = (e) => { if (e.key === "Enter") i.blur(); };
  $("[data-atras]", p).onclick = () => volver();
  alFinal(rollo, () => (caja.children.length < total ? ((cuantos += PAGINA), cargar()) : null));
  setTimeout(() => i.focus(), 260);
  return { refrescar: () => d.busca && cargar() };
}
