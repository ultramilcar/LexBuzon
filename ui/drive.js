// Google Drive dentro del correo, igual en Windows y en el teléfono: elegir archivos para adjuntar una copia o poner su enlace.
import { $, $$, alFinal, aviso, con, esc, fecha, mal, nodo, orden, peso, plural, preguntar, sistema } from "./nucleo.js";
import { icono } from "./iconos.js";

const TOPE = 36 * 1048576;
export const estadoDrive = () => orden("drive_estado").catch(() => ({ disponible: false }));

/** Pide el permiso en el navegador. Devuelve el estado, o null si se cancela. */
export async function conectarDrive() {
  if (!(await preguntar({ titulo: "Conectar Google Drive", texto: "Se abrirá su navegador para que Google le pida permiso. LexBuzon solo podrá ver y copiar sus archivos: no puede cambiarlos ni borrarlos.", botones: [{ valor: "si", texto: "Abrir el navegador" }] }))) return null;
  const { enlace } = await orden("drive_conectar");
  const llega = orden("drive_esperar").then((v) => ({ v }), (e) => ({ e }));
  await sistema("abrir_enlace", { enlace });
  const cierra = preguntar({ titulo: "Continúe en el navegador", texto: "Elija su cuenta de Google y acepte. Al terminar, vuelva aquí.", botones: [] }).then(() => null);
  const r = await Promise.race([llega, cierra]);
  if (!r) { orden("drive_cancelar").catch(() => {}); return null; }
  $("#dialogo").close();
  await cierra;
  if (r.e) throw r.e;
  aviso("Google Drive conectado.");
  return r.v;
}
/** Deja Drive listo para usarse; si hace falta, lo conecta. */
export async function driveListo() {
  const e = await estadoDrive();
  return e.conectado ? e : conectarDrive();
}

const ACCESO = { nadie: "Solo usted", algunos: "Compartido", todos: "Enlace abierto" };
const DIBUJO = { pdf: "documento", documento: "documento", hoja: "hoja", presentacion: "presentacion", imagen: "imagen", medio: "medio", archivo: "archivo", carpeta: "carpeta" };
const SECCIONES = [["recientes", "recientes", "Recientes"], ["unidad", "unidad", "Mi unidad"], ["compartidos", "compartidos", "Compartidos"]];

/** Pantalla para elegir. `listo` recibe { anexos } o { enlaces }. Devuelve { atras }: true si hubo algo que cerrar adentro. */
export function explorar(p, { quien, listo, cerrar }) {
  let seccion = "recientes", camino = [], archivos = [], sigue = null, vez = 0, reloj;
  const elegidos = new Map();
  p.classList.add("drive");
  p.append(...nodo(`<div><header class="cabecera"><button class="redondo" data-atras aria-label="Volver">${icono("atras")}</button><div class="titulo"><h1>Google Drive</h1><p>${esc(quien || "")}</p></div></header>
    <div class="rollo"><label class="buscador">${icono("buscar")}<input class="buscar-drive" type="search" placeholder="Buscar en todo Drive" autocomplete="off" spellcheck="false" enterkeyhint="search"></label>
      <div class="filtros" role="tablist">${SECCIONES.map(([k, i, t]) => `<button role="tab" data-s="${k}">${icono(i)}${t}</button>`).join("")}</div>
      <div class="camino" hidden></div><div class="piezas"></div><div class="vacio" hidden></div></div>
    <footer class="pie-drive" hidden><span></span><button class="boton" data-enlace>${icono("enlace")}Poner enlace</button><button class="boton fuerte" data-copia>${icono("adjunto")}<span>Adjuntar copia</span></button></footer></div>`).children);
  const caja = $(".piezas", p), rollo = $(".rollo", p), busca = $(".buscar-drive", p), pie = $(".pie-drive", p), vacio = $(".vacio", p);

  const mensaje = (dibujo, titulo, texto = "", boton, hacer) => {
    vacio.hidden = false;
    vacio.classList.toggle("girando", dibujo === "actualizar");
    vacio.innerHTML = `${icono(dibujo)}<h2>${esc(titulo)}</h2><p>${esc(texto)}</p>${boton ? `<button class="boton">${esc(boton)}</button>` : ""}`;
    if (boton) $("button", vacio).onclick = hacer;
  };
  function pintarPie() {
    const l = [...elegidos.values()], t = l.reduce((s, a) => s + (a.tam || 0), 0);
    pie.hidden = !l.length;
    $("span", pie).textContent = `${plural(l.length, "archivo", "archivos")}${t ? ` · ${peso(t)}` : ""}`;
    $("[data-copia]", pie).disabled = l.some((a) => !a.adjuntable) || t > TOPE;
    $("[data-copia] span", pie).textContent = t > TOPE ? "Muy pesado" : "Adjuntar copia";
    $("[data-enlace]", pie).disabled = l.some((a) => !a.enlace);
    $$(".pieza", caja).forEach((x) => x.classList.toggle("elegida", elegidos.has(x.dataset.id)));
  }
  function pieza(a, i) {
    const carpeta = a.tipo === "carpeta";
    const sub = carpeta ? "Carpeta" : [a.fecha && fecha(a.fecha).replace(/,.*/, ""), a.tam ? peso(a.tam) : a.de_google && "De Google"].filter(Boolean).join(" · ");
    const n = nodo(`<button class="pieza ${carpeta ? "es-carpeta" : ""}" data-id="${esc(a.id)}" title="${esc(a.nombre)}" style="--i:${Math.min(i, 11)}"><span class="cara"><span class="dibujo">${icono(DIBUJO[a.tipo] || "archivo")}</span><b>${esc(a.nombre)}</b><small>${esc(sub)}</small>${carpeta ? "" : `<small class="acceso">${esc(ACCESO[a.acceso])}</small>`}<i class="marca">${icono("bien")}</i></span></button>`);
    n.onclick = () => {
      if (carpeta) { camino.push({ id: a.id, nombre: a.nombre }); busca.value = ""; return cargar(); }
      elegidos.has(a.id) ? elegidos.delete(a.id) : elegidos.set(a.id, a);
      pintarPie();
    };
    return n;
  }
  function pintarCamino() {
    const c = $(".camino", p), t = busca.value.trim();
    $$("[data-s]", p).forEach((b) => b.classList.toggle("activo", !t && b.dataset.s === seccion));
    c.hidden = !t && !camino.length;
    if (c.hidden) return;
    if (t) return void (c.innerHTML = `<span>Resultados en todo Drive</span>`);
    c.replaceChildren(...[{ nombre: SECCIONES.find((s) => s[0] === seccion)[2] }, ...camino].map((x, i, l) => {
      const n = nodo(i === l.length - 1 ? `<b>${esc(x.nombre)}</b>` : `<button>${esc(x.nombre)}</button>`);
      n.onclick = () => { if (i < l.length - 1) { camino = camino.slice(0, i); cargar(); } };
      return n;
    }));
    c.lastChild.scrollIntoView({ inline: "end", block: "nearest" });
  }
  const datos = (pagina) => ({ seccion, carpeta: camino.at(-1)?.id || "", busca: busca.value.trim(), pagina });
  async function cargar() {
    const yo = ++vez;
    sigue = null;
    pintarCamino();
    caja.classList.add("espera");
    const lento = setTimeout(() => { if (yo === vez && !caja.children.length) mensaje("actualizar", "Buscando en Drive…"); }, 250);
    try {
      const r = await orden("drive_lista", datos());
      if (yo !== vez) return;
      archivos = r.archivos; sigue = r.sigue;
      vacio.hidden = true;
      caja.replaceChildren(...archivos.map(pieza));
      rollo.scrollTop = 0;
      if (!archivos.length) mensaje("carpeta", busca.value.trim() ? "Nada con ese nombre" : "No hay archivos aquí");
    } catch (e) {
      if (yo !== vez) return;
      caja.replaceChildren();
      const otra = /Conecte Drive/.test(e);
      mensaje("sin_red", "No se pudo abrir Drive", String(e), otra ? "Conectar" : "Intentar de nuevo", () => (otra ? con(null, async () => { if (await conectarDrive()) cargar(); }) : cargar()));
    } finally {
      clearTimeout(lento);
      if (yo === vez) { caja.classList.remove("espera"); pintarPie(); rollo.dispatchEvent(new Event("scroll")); }
    }
  }
  alFinal(rollo, () => {
    if (!sigue) return null;
    const yo = vez, desde = archivos.length;
    return orden("drive_lista", datos(sigue)).then((r) => {
      if (yo !== vez) return;
      sigue = r.sigue; archivos.push(...r.archivos);
      caja.append(...r.archivos.map((a, i) => pieza(a, i + (desde ? 0 : i))));
      pintarPie();
    });
  });

  // ── Usar lo elegido ──
  async function copia(boton) {
    const l = [...elegidos.values()], g = l.filter((a) => a.de_google);
    let como = "pdf";
    if (g.some((a) => a.tipo !== "imagen")) {
      como = await preguntar({ titulo: g.length === 1 ? `“${g[0].nombre}” es un documento de Google` : `${g.length} son documentos de Google`, texto: "Se adjuntará una copia convertida. ¿En qué formato?", botones: [{ valor: "office", texto: "Word, Excel o PowerPoint", clase: "" }, { valor: "pdf", texto: "PDF" }] });
      if (!como) return;
    }
    const t = $("[data-copia] span", pie);
    await con(boton, async () => {
      const r = [];
      for (const a of l) {
        t.textContent = l.length > 1 ? `Trayendo ${r.length + 1} de ${l.length}…` : "Trayendo…";
        r.push(await orden("drive_traer", { id: a.id, nombre: a.nombre, mime: a.mime, como }));
      }
      cerrar();
      listo({ anexos: r });
    });
    if (pie.isConnected) pintarPie();
  }
  async function enlace() {
    const l = [...elegidos.values()], solos = l.filter((a) => a.acceso !== "todos");
    if (solos.length) {
      const quienes = solos.length > 1 ? `${solos.length} de estos archivos no están abiertos para cualquiera` : `“${solos[0].nombre}” ${solos[0].acceso === "nadie" ? "solo lo puede abrir usted" : "solo lo pueden abrir las personas con quienes está compartido"}`;
      const cabe = !$("[data-copia]", pie).disabled;
      const v = await preguntar({ titulo: "¿Quién podrá abrir el enlace?", texto: `${quienes}. A quien no tenga permiso, Google le pedirá solicitarlo.`, botones: [{ valor: "si", texto: "Poner el enlace", clase: cabe ? "" : "fuerte" }, ...(cabe ? [{ valor: "copia", texto: "Mejor adjuntar copia" }] : [])] });
      if (!v) return;
      if (v === "copia") return copia($("[data-copia]", pie));
    }
    cerrar();
    listo({ enlaces: l.map((a) => ({ nombre: a.nombre, enlace: a.enlace })) });
  }
  $("[data-copia]", pie).onclick = (e) => copia(e.currentTarget);
  $("[data-enlace]", pie).onclick = () => enlace().catch(mal);

  $$("[data-s]", p).forEach((b) => (b.onclick = () => { seccion = b.dataset.s; camino = []; busca.value = ""; cargar(); }));
  busca.oninput = () => { clearTimeout(reloj); pintarCamino(); reloj = setTimeout(cargar, 350); };
  busca.onkeydown = (e) => { if (e.key === "Enter") { clearTimeout(reloj); busca.blur(); cargar(); } };
  const atras = () => {
    if (elegidos.size) { elegidos.clear(); pintarPie(); return true; }
    if (busca.value.trim()) { busca.value = ""; cargar(); return true; }
    if (camino.length) { camino.pop(); cargar(); return true; }
    return false;
  };
  $("[data-atras]", p).onclick = () => atras() || cerrar();
  cargar();
  return { atras };
}

/** Agrega los enlaces al final de lo escrito, antes de la firma: se lee el nombre del archivo, no la dirección. */
export function ponerEnlaces(ed, l) {
  const firma = $(".firma", ed);
  // El renglón vacío del principio se conserva para seguir escribiendo.
  for (const a of l) {
    const n = nodo(`<p><a href="${esc(a.enlace)}">${esc(a.nombre)}</a> (Google Drive)</p>`);
    firma ? firma.before(n) : ed.append(n);
  }
}

/** Recuadro de Ajustes; null si esta versión no trae Drive. */
export async function panelDrive() {
  const p = nodo(`<section class="panel"><h2>Google Drive</h2><p class="nota"></p><button class="boton ancho"></button></section>`), b = $("button", p);
  const pintar = (e) => {
    $("p", p).textContent = e.conectado ? `Conectado${e.correo ? ` como ${e.correo}` : ""}. Solo para ver y copiar archivos.` : "Para adjuntar sus archivos o poner su enlace sin instalar nada de Google.";
    b.textContent = e.conectado ? "Desconectar" : "Conectar";
    b.onclick = () => con(b, async () => {
      if (!e.conectado) { const n = await conectarDrive(); if (n) pintar(n); return; }
      if (!(await preguntar({ titulo: "¿Desconectar Google Drive?", texto: "LexBuzon dejará de ver sus archivos. En Drive no se borra nada.", botones: [{ valor: "si", texto: "Desconectar", clase: "rojo" }] }))) return;
      await orden("drive_desconectar");
      pintar({ conectado: false });
      aviso("Google Drive desconectado.");
    });
  };
  const e = await estadoDrive();
  if (!e.disponible) return null;
  pintar(e);
  return p;
}
