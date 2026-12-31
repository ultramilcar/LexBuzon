// Correos en tarjetas.
import { $, $$, aviso, con, esc, fecha, mal, nodo, nombreDe, orden, plural, ponerFoto, preguntar } from "./nucleo.js";
import { icono } from "./iconos.js";
import { carpeta, carpetaId, estado, ir, nombreCarpeta, recargarResumen, volver } from "./app.js";
import { trasladar } from "./archivos.js";

const PAGINA = 60;
const filtros = [["", "Todos"], ["sin_abrir", "Sin abrir"], ["pendientes", "Pendientes"], ["adjuntos", "Con adjuntos"]];

export const estadoDe = (m) => (!m.visto ? "sin-abrir" : m.pendiente ? "pendiente" : "abierto");
const ROTULO = { "sin-abrir": "Sin abrir", pendiente: "Pendiente", abierto: "" };

/** Confirma y manda a la papelera. Devuelve si se hizo. */
export async function borrar(ids, boton) {
  const v = await preguntar({ titulo: ids.length === 1 ? "¿Borrar este correo?" : `¿Borrar ${ids.length} correos?`, texto: "Pasará a la Papelera, también en Spaceship. Podrá recuperarlo desde ahí.".replace(/Pasará|recuperarlo/g, (t) => (ids.length === 1 ? t : { Pasará: "Pasarán", recuperarlo: "recuperarlos" }[t])), botones: [{ valor: "si", texto: "Borrar", clase: "rojo" }] });
  if (!v) return false;
  return !!(await con(boton, async () => { await orden("borrar", { ids }); aviso(ids.length === 1 ? "Correo en la Papelera." : `${ids.length} correos en la Papelera.`); return true; }));
}
export async function eliminar(ids, boton) {
  const v = await preguntar({ titulo: ids.length === 1 ? "¿Eliminar definitivamente este correo?" : `¿Eliminar definitivamente ${ids.length} correos?`, texto: "Se borrará también de Spaceship y no se podrá recuperar.", botones: [{ valor: "si", texto: "Eliminar definitivamente", clase: "rojo" }] });
  if (!v) return false;
  return !!(await con(boton, async () => { await orden("eliminar", { ids }); aviso(ids.length === 1 ? "Correo eliminado." : `${ids.length} correos eliminados.`); return true; }));
}

export async function verLista(p, d) {
  const c = () => (d.papel ? carpeta(d.papel) : carpetaId(d.carpeta));
  d.filtro ||= ""; d.busca ||= "";
  const papel = d.papel || c()?.papel || "";
  const enArchivo = /^(en|bloque):/.test(papel);
  const definitivo = papel === "papelera" || papel === "spam";
  let elegidos = new Set(), eligiendo = false, mostrados = [], total = 0, cuantos = PAGINA, vez = 0;

  p.append(nodo(`<section class="hoja">
    <header class="cabecera">
      ${enArchivo ? `<button class="redondo" id="volver" title="Volver">${icono("atras")}</button>` : ""}
      <div class="titulo"><h1>${esc(nombreCarpeta(c()) || "Recibidos")}</h1><p id="cuantos"></p></div>
      <label class="buscador">${icono("buscar")}<input id="buscar" type="search" placeholder="Buscar en todo el correo" value="${esc(d.busca)}" spellcheck="false"></label>
      <button class="redondo" id="refrescar" title="Buscar correos nuevos (F5)">${icono("actualizar")}</button>
    </header>
    <div class="barra">
      <div class="filtros" role="tablist">${filtros.map(([v, t]) => `<button role="tab" data-f="${v}" class="${v === d.filtro ? "activo" : ""}">${t}</button>`).join("")}</div>
      <div class="acciones"></div>
    </div>
    <div class="rollo"><div class="tarjetas"></div><div class="vacio" hidden></div><div class="fin"></div></div>
  </section>`));
  const caja = $(".tarjetas", p), rollo = $(".rollo", p), acciones = $(".acciones", p);

  function pintarAcciones() {
    const n = elegidos.size, b = [];
    const ac = (id, dibujo, texto, clase, f) => { const x = nodo(`<button class="boton ${clase}" id="${id}">${icono(dibujo)}${esc(texto)}</button>`); x.onclick = () => f(x); b.push(x); };
    const quitar = (ids) => { ids.forEach((i) => elegidos.delete(i)); terminar(); };
    const ids = () => [...elegidos];
    if (eligiendo) {
      ac("todos", "seleccionar", n && n >= mostrados.length ? "Quitar selección" : "Seleccionar todos", "", async () => {
        if (n && n >= mostrados.length) elegidos.clear();
        else { cuantos = Math.max(total, PAGINA); await cargar(); elegidos = new Set(mostrados.map((m) => m.id)); }
        marcar();
      });
      if (n) {
        if (definitivo) {
          if (papel === "spam") ac("no-spam", "devolver", "No es spam", "", (x) => con(x, async () => { const l = ids(); await orden("devolver", { ids: l }); aviso(l.length === 1 ? "Devuelto a Recibidos." : `${l.length} devueltos a Recibidos.`); quitar(l); }));
          else ac("recuperar", "devolver", "Recuperar", "", (x) => con(x, async () => { const l = ids(); await orden("devolver", { ids: l }); aviso(l.length === 1 ? "Correo recuperado." : `${l.length} correos recuperados.`); quitar(l); }));
          ac("eliminar", "papelera", `Eliminar definitivamente (${n})`, "rojo", async (x) => { const l = ids(); if (await eliminar(l, x)) quitar(l); });
        } else {
          if (papel !== "borradores") {
            ac("trasladar", "trasladar", `Trasladar (${n})`, "", async (x) => { const l = ids(); if (await trasladar(l, x)) quitar(l); });
            ac("leidos", "abierto", "Marcar abiertos", "", (x) => con(x, async () => { const l = ids(); await orden("marcar", { ids: l, marca: "visto", valor: true }); quitar(l); }));
          }
          ac("borrar", "papelera", `Borrar (${n})`, "rojo", async (x) => { const l = ids(); if (await (papel === "borradores" ? eliminar : borrar)(l, x)) quitar(l); });
        }
      }
      ac("listo", "cerrar", "Cancelar", "plano", terminar);
    } else if (total) {
      if (definitivo) {
        ac("todos", "seleccionar", "Seleccionar todos", "", async () => { eligiendo = true; cuantos = Math.max(total, PAGINA); await cargar(); elegidos = new Set(mostrados.map((m) => m.id)); marcar(); });
        const nom = papel === "spam" ? "Spam" : "la Papelera";
        ac("vaciar", "papelera", papel === "spam" ? "Vaciar Spam" : "Vaciar Papelera", "rojo", async (x) => {
          const t = c().total;
          const v = await preguntar({ titulo: `¿Vaciar ${nom}?`, texto: `Se ${t === 1 ? "eliminará 1 correo" : `eliminarán ${t} correos`}, también de Spaceship. No se podrá${t === 1 ? "" : "n"} recuperar.`, botones: [{ valor: "si", texto: "Vaciar", clase: "rojo" }] });
          if (v) con(x, async () => { const n = await orden("vaciar", { carpeta: c().id }); aviso(`${plural(n, "correo eliminado", "correos eliminados")}.`); });
        });
      } else ac("elegir", "seleccionar", "Seleccionar", "", () => { eligiendo = true; marcar(); });
    }
    acciones.replaceChildren(...b);
  }
  function terminar() { eligiendo = false; elegidos.clear(); marcar(); }
  function marcar() {
    caja.classList.toggle("eligiendo", eligiendo);
    $$(".tarjeta", caja).forEach((t) => { const si = elegidos.has(+t.dataset.id); t.classList.toggle("elegida", si); $(".marca", t).setAttribute("aria-checked", si); });
    pintarAcciones();
  }

  function tarjeta(m) {
    const suyo = m.papel === "enviados" || m.papel === "borradores" || m.de.correo === estado.resumen.cuenta.correo;
    const persona = suyo ? m.para[0] || { nombre: "", correo: "Sin destinatario" } : m.de;
    const quien = suyo ? `Para ${m.para.length ? nombreDe(m.para[0]) : "—"}${m.para.length > 1 ? ` y ${m.para.length - 1} más` : ""}` : nombreDe(m.de);
    const e = estadoDe(m);
    const donde = d.busca && m.papel !== "recibidos" ? { enviados: "Enviados", borradores: "Borradores", spam: "Spam", papelera: "Papelera" }[m.papel] || m.carpeta_nombre : "";
    const t = nodo(`<article class="tarjeta ${e}" data-id="${m.id}" tabindex="0">
      <div class="cara">
        <span class="foto"></span>
        <div class="datos"><h3>${esc(quien)}</h3><time>${esc(fecha(m.fecha))}</time><p class="asunto">${esc(m.asunto || "(sin asunto)")}</p></div>
        <div class="pie">${ROTULO[e] ? `<span class="estado">${ROTULO[e]}</span>` : ""}${donde ? `<span class="estado neutro">${esc(donde)}</span>` : ""}<span class="extracto">${esc(m.extracto)}</span>${m.respondido ? `<i title="Ya lo contestó">${icono("contestar")}</i>` : ""}${m.adjuntos ? `<i title="${plural(m.adjuntos, "adjunto", "adjuntos")}">${icono("adjunto")}</i>` : ""}</div>
        <button class="quitar" title="${m.papel === "papelera" || m.papel === "spam" || m.papel === "borradores" ? "Eliminar definitivamente" : "Borrar"}" tabindex="-1">${icono("papelera")}</button>
        <span class="marca" role="checkbox" aria-checked="false">${icono("bien")}</span>
      </div></article>`);
    ponerFoto($(".foto", t), persona);
    const abrir = () => {
      if (eligiendo) { elegidos.has(m.id) ? elegidos.delete(m.id) : elegidos.add(m.id); return marcar(); }
      m.papel === "borradores" ? ir("redactar", { borrador: m.id }) : ir("correo", { id: m.id, carpeta: m.carpeta });
    };
    t.onclick = abrir;
    t.onkeydown = (ev) => {
      if (ev.target !== t) return;
      if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); abrir(); }
      if (ev.key === "Delete") $(".quitar", t).click();
      const l = $$(".tarjeta", caja), i = l.indexOf(t), col = Math.max(1, l.findIndex((x) => x.offsetTop > l[0].offsetTop));
      const paso = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: col, ArrowUp: -col }[ev.key];
      if (paso) { ev.preventDefault(); l[i + paso]?.focus(); }
    };
    $(".quitar", t).onclick = async (ev) => {
      ev.stopPropagation();
      if (await (["papelera", "spam", "borradores"].includes(m.papel) ? eliminar : borrar)([m.id], ev.currentTarget)) { t.classList.add("sale"); elegidos.delete(m.id); }
    };
    return t;
  }

  const firma = (m) => JSON.stringify([m.visto, m.pendiente, m.respondido, m.adjuntos, m.extracto, fecha(m.fecha), m.papel]);
  async function cargar() {
    const yo = ++vez, buscando = !!d.busca.trim();
    const k = c();
    if (!k && !buscando) { mostrados = []; total = 0; return pintar(); }
    const r = await orden("lista", { carpeta: buscando ? null : k.id, filtro: d.filtro, busca: d.busca, desde: 0, cuantos });
    if (yo !== vez) return;
    mostrados = r.mensajes; total = r.total;
    const siguen = new Set(mostrados.map((m) => m.id));
    elegidos.forEach((i) => siguen.has(i) || elegidos.delete(i));
    pintar();
  }
  function pintar() {
    // Solo se tocan las tarjetas que cambiaron, para que nada parpadee.
    const hay = new Map($$(".tarjeta:not(.sale)", caja).map((t) => [+t.dataset.id, t]));
    const primera = !hay.size;
    let previo = null;
    mostrados.forEach((m, i) => {
      let t = hay.get(m.id);
      hay.delete(m.id);
      const f = firma(m);
      if (!t || t.firma !== f) {
        const n = tarjeta(m);
        n.firma = f;
        if (t) { const foco = document.activeElement === t; t.replaceWith(n); if (foco) n.focus(); }
        else { n.classList.add("nace"); n.style.setProperty("--i", primera ? Math.min(i, 14) : 0); n.addEventListener("animationend", () => n.classList.remove("nace"), { once: true }); }
        t = n;
      }
      const sitio = previo ? previo.nextElementSibling : caja.firstElementChild;
      if (sitio !== t) caja.insertBefore(t, sitio);
      previo = t;
    });
    hay.forEach((t) => t.remove());
    $$(".tarjeta.sale", caja).forEach((t) => setTimeout(() => t.remove(), 220));
    // Separación entre lo que falta atender y lo ya abierto.
    $$(".grupo", caja).forEach((g) => g.remove());
    if (!d.busca && !d.filtro) {
      const n = mostrados.filter((m) => !m.visto || m.pendiente).length;
      if (n && n < mostrados.length) {
        caja.prepend(nodo(`<h2 class="grupo">Por atender</h2>`));
        $(`[data-id="${mostrados[n].id}"]`, caja).before(nodo(`<h2 class="grupo">Abiertos</h2>`));
      }
    }
    const k = c(), v = $(".vacio", p);
    $("#cuantos", p).textContent = d.busca ? plural(total, "resultado", "resultados") + " en todas las carpetas" : k ? [papel === "recibidos" || enArchivo ? [k.sin_abrir && `${k.sin_abrir} sin abrir`, k.pendientes && plural(k.pendientes, "pendiente", "pendientes")].filter(Boolean).join(" · ") : "", plural(k.total, "correo", "correos")].filter(Boolean).join(" · ") : "";
    v.hidden = !!total;
    if (!total) {
      const r = estado.resumen;
      const [x, t, s] = d.busca ? ["buscar", "Sin resultados", "Pruebe con menos palabras, o con el nombre o el correo de la persona."]
        : r.primera_vez || r.conexion === "conectando" || !k ? ["actualizar", "Bajando sus correos…", "La primera vez puede tardar un poco."]
        : r.conexion === "sin_red" && !k.total ? ["sin_red", "Sin conexión", r.detalle]
        : d.filtro ? ["bien", "Nada por aquí", "Ningún correo de esta carpeta cumple ese filtro."]
        : papel === "papelera" ? ["papelera", "La Papelera está vacía", ""] : papel === "spam" ? ["escudo", "No hay spam", ""]
        : enArchivo ? ["carpeta", "Carpeta vacía", "Desde cualquier correo, use Trasladar para guardarlo aquí."] : [papel === "enviados" ? "enviados" : "recibidos", "No hay correos", ""];
      v.innerHTML = `${icono(x)}<h2>${esc(t)}</h2><p>${esc(s || "")}</p>`;
      v.classList.toggle("girando", x === "actualizar");
    }
    marcar();
  }

  $("#volver", p)?.addEventListener("click", volver);
  $("#refrescar", p).onclick = (e) => con(e.currentTarget, async () => { await orden("revisar"); await new Promise((r) => setTimeout(r, 900)); await recargarResumen(); await cargar(); if (estado.resumen.conexion === "sin_red") throw estado.resumen.detalle; });
  $$("[data-f]", p).forEach((b) => (b.onclick = () => { d.filtro = b.dataset.f; $$("[data-f]", p).forEach((x) => x.classList.toggle("activo", x === b)); cuantos = PAGINA; rollo.scrollTop = 0; cargar().catch(mal); }));
  let reloj;
  $("#buscar", p).oninput = (e) => { clearTimeout(reloj); reloj = setTimeout(() => { d.busca = e.target.value; cuantos = PAGINA; rollo.scrollTop = 0; cargar().catch(mal); }, 180); };
  $("#buscar", p).onkeydown = (e) => { if (e.key === "Escape") { e.target.value = ""; e.target.dispatchEvent(new Event("input")); e.target.blur(); } if (e.key === "ArrowDown") { e.preventDefault(); $(".tarjeta", caja)?.focus(); } };
  new IntersectionObserver((x) => { if (x[0].isIntersecting && mostrados.length < total) { cuantos += PAGINA; cargar().catch(mal); } }, { root: rollo, rootMargin: "600px" }).observe($(".fin", p));
  try { await cargar(); } catch (e) { mal(e); }
  return {
    refrescar: () => { if (!d.papel && !c() && !d.busca) return volver(); $("h1", p).textContent = nombreCarpeta(c()) || $("h1", p).textContent; return cargar(); },
    tecla: (e, escribe) => { if (e.key === "Escape" && eligiendo && !escribe) { terminar(); return true; } },
  };
}
