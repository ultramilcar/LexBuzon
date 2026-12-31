// Archivos: Clientes, Casos y Varios.
import { $, $$, aviso, con, esc, nodo, orden, plural, preguntar } from "./nucleo.js";
import { icono } from "./iconos.js";
import { BLOQUES, carpeta, deBloque, ir, recargarResumen } from "./app.js";

const QUE = { Clientes: "Una carpeta por cada cliente", Casos: "Una carpeta por cada caso", Varios: "Recibos y lo que quiera conservar" };
const llano = (s) => s.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
const franja = (c) => (c.sin_abrir ? "sin-abrir" : c.pendientes ? "pendiente" : "abierto");
const suma = (b) => [...deBloque(b), carpeta(`bloque:${b}`)].filter(Boolean).reduce((t, c) => ({ total: t.total + c.total, sin_abrir: t.sin_abrir + c.sin_abrir, pendientes: t.pendientes + c.pendientes }), { total: 0, sin_abrir: 0, pendientes: 0 });
const detalle = (c) => [plural(c.total, "correo", "correos"), c.pendientes && plural(c.pendientes, "pendiente", "pendientes")].filter(Boolean).join(" · ");

export async function verArchivos(p) {
  const pintar = () => {
    p.replaceChildren(nodo(`<section class="hoja"><header class="cabecera"><div class="titulo"><h1>Archivos</h1><p>Correos que quiere conservar fuera de las bandejas</p></div></header>
      <div class="rollo"><div class="bloques">${BLOQUES.map((b, i) => { const s = suma(b); return `<button class="tarjeta bloque nace ${franja(s)}" style="--i:${i}" data-b="${b}"><div class="cara"><span class="foto">${icono(b.toLowerCase())}</span><h2>${b}</h2><p>${QUE[b]}</p><div class="pie"><span>${plural(deBloque(b).length, "carpeta", "carpetas")}</span><span>${detalle(s)}</span></div></div></button>`; }).join("")}</div></div></section>`));
    $$("[data-b]", p).forEach((x) => (x.onclick = () => ir("bloque", { bloque: x.dataset.b })));
  };
  pintar();
  return { refrescar: () => { pintar(); $$(".nace", p).forEach((x) => x.classList.remove("nace")); } };
}

async function pedirNombre(titulo, valor = "", texto = "Crear") {
  let n = valor;
  const v = await preguntar({
    titulo, html: `<label class="campo"><span>Nombre</span><input id="nombre-carpeta" maxlength="80" value="${esc(valor)}" spellcheck="false" autocomplete="off"></label>`, botones: [{ valor: "si", texto }],
    alAbrir: (d) => { const i = $("#nombre-carpeta", d); i.oninput = () => { n = i.value; }; i.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); d.close("si"); } }; i.focus(); i.select(); },
  });
  return v && n.trim() ? n.trim() : null;
}

export async function verBloque(p, d) {
  const b = d.bloque, dibujo = b.toLowerCase();
  d.busca ||= "";
  p.append(nodo(`<section class="hoja"><header class="cabecera"><div class="titulo"><h1>${b}</h1><p id="cuantas"></p></div>
    <label class="buscador">${icono("buscar")}<input id="buscar" type="search" placeholder="Buscar carpeta" value="${esc(d.busca)}" spellcheck="false"></label>
    <button class="boton fuerte" id="nueva">${icono("mas")}Nueva carpeta</button></header>
    <div class="rollo"><div class="tarjetas carpetas"></div><div class="vacio" hidden></div></div></section>`));
  const caja = $(".carpetas", p);
  let primera = true;
  const pintar = () => {
    const todas = deBloque(b), l = todas.filter((c) => llano(c.nombre).includes(llano(d.busca.trim())));
    // Las que tienen algo por atender van primero.
    l.sort((x, y) => (y.sin_abrir + y.pendientes > 0) - (x.sin_abrir + x.pendientes > 0));
    const s = carpeta(`bloque:${b}`);
    $("#cuantas", p).textContent = `${plural(todas.length, "carpeta", "carpetas")} · ${detalle(suma(b))}`;
    caja.replaceChildren(...[
      s?.total && !d.busca ? { ...s, nombre: "Sin carpeta", suelta: true } : null, ...l,
    ].filter(Boolean).map((c, i) => {
      const t = nodo(`<article class="tarjeta carpeta ${franja(c)} ${primera ? "nace" : ""}" style="--i:${Math.min(i, 14)}" tabindex="0"><div class="cara"><span class="foto">${icono(c.suelta ? dibujo : "carpeta")}</span><div class="datos"><h3>${esc(c.nombre)}</h3><p>${detalle(c)}</p></div>${c.suelta ? "" : `<div class="ajustar"><button class="renombrar" title="Cambiar nombre">${icono("lapiz")}</button><button class="quitar" title="Quitar carpeta">${icono("papelera")}</button></div>`}</div></article>`);
      const abrir = () => ir("lista", { carpeta: c.id });
      t.onclick = abrir;
      t.onkeydown = (e) => { if (e.target === t && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); abrir(); } };
      if (!c.suelta) {
        $(".renombrar", t).onclick = async (e) => { e.stopPropagation(); const x = e.currentTarget, n = await pedirNombre("Cambiar nombre", c.nombre, "Guardar"); if (n) con(x, async () => { await orden("renombrar_carpeta", { carpeta: c.id, nombre: n }); await recargarResumen(); pintar(); }); };
        $(".quitar", t).onclick = async (e) => {
          e.stopPropagation();
          const x = e.currentTarget;
          if (c.total) return void preguntar({ titulo: "La carpeta tiene correos", texto: `“${c.nombre}” guarda ${plural(c.total, "correo", "correos")}. Trasládelos o bórrelos antes de quitarla.`, botones: [] });
          if (await preguntar({ titulo: `¿Quitar “${c.nombre}”?`, texto: "La carpeta está vacía.", botones: [{ valor: "si", texto: "Quitar", clase: "rojo" }] })) con(x, async () => { await orden("quitar_carpeta", { carpeta: c.id }); await recargarResumen(); pintar(); });
        };
      }
      return t;
    }));
    primera = false;
    const v = $(".vacio", p), nada = !caja.children.length;
    v.hidden = !nada;
    if (nada) v.innerHTML = d.busca ? `${icono("buscar")}<h2>Sin resultados</h2>` : `${icono(dibujo)}<h2>Aún no hay carpetas</h2><p>${QUE[b]}. Cree la primera con “Nueva carpeta”.</p>`;
  };
  pintar();
  $("#nueva", p).onclick = async (e) => { const x = e.currentTarget, n = await pedirNombre(`Nueva carpeta en ${b}`); if (n) con(x, async () => { await orden("crear_carpeta", { bloque: b, nombre: n }); await recargarResumen(); pintar(); }); };
  $("#buscar", p).oninput = (e) => { d.busca = e.target.value; pintar(); };
  return { refrescar: pintar };
}

let ultimo = "Clientes";
/** Elige destino y traslada. Devuelve si se hizo. */
export async function trasladar(ids, boton) {
  let bloque = ultimo, busca = "", destino = null, nombre = "";
  const v = await preguntar({
    titulo: ids.length === 1 ? "Trasladar correo" : `Trasladar ${ids.length} correos`, botones: [],
    html: `<div class="filtros">${BLOQUES.map((b) => `<button type="button" data-b="${b}">${icono(b.toLowerCase())}${b}</button>`).join("")}</div>
      <label class="buscador">${icono("buscar")}<input id="buscar-destino" placeholder="Buscar o escribir una carpeta nueva" maxlength="80" spellcheck="false" autocomplete="off"></label><div class="destinos"></div>`,
    alAbrir: (d) => {
      const i = $("#buscar-destino", d), caja = $(".destinos", d);
      const elegir = (f) => { f(); ultimo = bloque; d.close("si"); };
      const pintar = () => {
        $$("[data-b]", d).forEach((x) => x.classList.toggle("activo", x.dataset.b === bloque));
        const t = busca.trim(), l = deBloque(bloque).filter((c) => llano(c.nombre).includes(llano(t)));
        const fila = (dib, texto, sub, f, clase = "") => { const x = nodo(`<button type="button" class="opcion ${clase}">${icono(dib)}<span><b>${esc(texto)}</b>${sub ? `<small>${esc(sub)}</small>` : ""}</span></button>`); x.onclick = () => elegir(f); return x; };
        caja.replaceChildren(
          ...l.map((c) => fila("carpeta", c.nombre, plural(c.total, "correo", "correos"), () => { destino = c.id; nombre = c.nombre; })),
          ...(t && !l.some((c) => llano(c.nombre) === llano(t)) ? [fila("mas", `Crear “${t}”`, `Carpeta nueva en ${bloque}`, () => { destino = "nueva"; nombre = t; }, "nueva")] : []),
          ...(t ? [] : [fila(bloque.toLowerCase(), `En ${bloque}, sin carpeta`, "", () => { destino = "suelto"; nombre = bloque; }, "suelta")]),
        );
      };
      $$("[data-b]", d).forEach((x) => (x.onclick = () => { bloque = x.dataset.b; pintar(); i.focus(); }));
      i.oninput = () => { busca = i.value; pintar(); };
      i.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); if (busca.trim()) $(".opcion", caja)?.click(); } };
      pintar();
      i.focus();
    },
  });
  if (!v || !destino) return false;
  return !!(await con(boton, async () => {
    if (typeof destino === "string") destino = await orden("crear_carpeta", { bloque, ...(destino === "nueva" ? { nombre } : {}) });
    await orden("mover", { ids, destino });
    aviso(ids.length === 1 ? `Correo trasladado a ${nombre}.` : `${ids.length} correos trasladados a ${nombre}.`);
    await recargarResumen();
    return true;
  }));
}
