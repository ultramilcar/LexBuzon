// Archivos en el teléfono: Clientes, Casos y Varios.
import { $, $$, aviso, con, esc, nodo, orden, plural, preguntar } from "../nucleo.js";
import { icono } from "../iconos.js";
import { BLOQUES, carpeta, deBloque, ir, recargarResumen, volver } from "./app.js";
import { encabezado } from "./lista.js";

const QUE = { Clientes: "Una carpeta por cliente", Casos: "Una carpeta por caso", Varios: "Recibos y lo que quiera conservar" };
const llano = (s) => s.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
const franja = (c) => (c.sin_abrir ? "sin-abrir" : c.pendientes ? "pendiente" : "abierto");
const suma = (b) => [...deBloque(b), carpeta(`bloque:${b}`)].filter(Boolean).reduce((t, c) => ({ total: t.total + c.total, sin_abrir: t.sin_abrir + c.sin_abrir, pendientes: t.pendientes + c.pendientes }), { total: 0, sin_abrir: 0, pendientes: 0 });
const detalle = (c) => [plural(c.total, "correo", "correos"), c.pendientes && plural(c.pendientes, "pendiente", "pendientes")].filter(Boolean).join(" · ");

export async function verArchivos(p) {
  p.append(...nodo(`<div>${encabezado("Archivos")}<div class="rollo"><div class="bloques"></div></div></div>`).children);
  $(".titulo p", p).textContent = "Lo que conserva fuera de las bandejas";
  let primera = true;
  const pintar = () => {
    $(".bloques", p).replaceChildren(...BLOQUES.map((b, i) => {
      const s = suma(b), x = nodo(`<button class="tarjeta bloque ${franja(s)} ${primera ? "nace" : ""}" style="--i:${i * 2}"><div class="cara"><span class="foto">${icono(b.toLowerCase())}</span><div><h2>${b}</h2><p>${QUE[b]}</p></div><div class="pie"><span>${plural(deBloque(b).length, "carpeta", "carpetas")}</span><span>${detalle(s)}</span></div></div></button>`);
      x.onclick = () => ir("bloque", { bloque: b });
      return x;
    }));
    primera = false;
  };
  pintar();
  return { refrescar: pintar };
}

async function pedirNombre(titulo, valor = "", texto = "Crear") {
  let n = valor;
  const v = await preguntar({
    titulo, html: `<label class="campo"><span>Nombre</span><input id="nombre-carpeta" maxlength="80" value="${esc(valor)}" spellcheck="false" autocomplete="off" autocapitalize="words" enterkeyhint="done"></label>`, botones: [{ valor: "si", texto }],
    alAbrir: (d) => { const i = $("#nombre-carpeta", d); i.oninput = () => { n = i.value; }; i.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); d.close("si"); } }; i.focus(); },
  });
  return v && n.trim() ? n.trim() : null;
}
/** Cuadro para una carpeta. */
const cuadro = (dibujo, nombre, sub, clase = "") => nodo(`<button class="tarjeta carpeta ${clase}"><div class="cara"><span class="foto">${icono(dibujo)}</span><h3>${esc(nombre)}</h3><p>${esc(sub)}</p></div></button>`);

export async function verBloque(p, d) {
  const b = d.bloque;
  p.append(...nodo(`<div>${encabezado(b, { atras: true })}<div class="rollo"><label class="buscador" hidden>${icono("buscar")}<input id="buscar" type="search" placeholder="Buscar carpeta" autocomplete="off" spellcheck="false"></label><div class="cuadricula carpetas"></div></div></div>`).children);
  const i = $("#buscar", p);
  let primera = true;
  const pintar = () => {
    const todas = deBloque(b), t = i.value.trim(), s = carpeta(`bloque:${b}`);
    const l = todas.filter((c) => llano(c.nombre).includes(llano(t))).sort((x, y) => (y.sin_abrir + y.pendientes > 0) - (x.sin_abrir + x.pendientes > 0));
    $(".titulo p", p).textContent = `${plural(todas.length, "carpeta", "carpetas")} · ${detalle(suma(b))}`;
    i.parentElement.hidden = todas.length < 7;
    const nueva = cuadro("mas", "Nueva carpeta", QUE[b], "nueva");
    nueva.onclick = async () => { const n = await pedirNombre(`Nueva carpeta en ${b}`); if (n) con(nueva, async () => { await orden("crear_carpeta", { bloque: b, nombre: n }); await recargarResumen(); pintar(); }); };
    const cs = [...(t ? [] : [nueva]), ...(s?.total && !t ? [{ ...s, nombre: "Sin carpeta", suelta: true }] : []), ...l].map((c) => {
      if (c === nueva) return c;
      const x = cuadro(c.suelta ? b.toLowerCase() : "carpeta", c.nombre, detalle(c), franja(c));
      x.onclick = () => ir("lista", { carpeta: c.id });
      if (!c.suelta) {
        const m = nodo(`<span class="mas-opciones" role="button" aria-label="Opciones de ${esc(c.nombre)}">${icono("tres_puntos")}</span>`);
        $(".cara", x).append(m);
        m.onclick = async (e) => {
          e.stopPropagation();
          const v = await preguntar({ titulo: c.nombre, texto: c.total ? "Para quitarla, primero traslade o borre sus correos." : "La carpeta está vacía.", botones: [...(c.total ? [] : [{ valor: "quitar", texto: "Quitar carpeta", clase: "rojo" }]), { valor: "nombre", texto: "Cambiar nombre" }] });
          if (v === "nombre") { const n = await pedirNombre("Cambiar nombre", c.nombre, "Guardar"); if (n) con(x, async () => { await orden("renombrar_carpeta", { carpeta: c.id, nombre: n }); await recargarResumen(); pintar(); }); }
          if (v === "quitar") con(x, async () => { await orden("quitar_carpeta", { carpeta: c.id }); aviso("Carpeta quitada."); await recargarResumen(); pintar(); });
        };
      }
      return x;
    });
    cs.forEach((x, n) => { if (primera) { x.classList.add("nace"); x.style.setProperty("--i", Math.min(n, 9)); } });
    primera = false;
    $(".carpetas", p).replaceChildren(...cs);
  };
  pintar();
  i.oninput = pintar;
  $("[data-atras]", p).onclick = () => volver();
  return { refrescar: pintar };
}

let ultimo = "Clientes";
/** Elegir a dónde se traslada un correo. */
export async function verDestino(p, d) {
  let bloque = ultimo;
  p.append(...nodo(`<div>${encabezado("¿A dónde lo traslada?".replace("lo", d.ids.length > 1 ? "los" : "lo"), { atras: true, sub: false })}
    <div class="tres">${BLOQUES.map((b) => `<button data-b="${b}">${icono(b.toLowerCase())}<span>${b}</span></button>`).join("")}</div>
    <div class="rollo"><label class="buscador">${icono("buscar")}<input id="buscar-destino" maxlength="80" placeholder="Buscar o escribir una carpeta nueva" autocomplete="off" spellcheck="false" autocapitalize="words"></label><div class="cuadricula carpetas"></div></div></div>`).children);
  const i = $("#buscar-destino", p);
  const mover = (x, crear, destino, nombre) => con(x, async () => {
    const a = crear ? await orden("crear_carpeta", { bloque, ...crear }) : destino;
    await orden("mover", { ids: d.ids, destino: a });
    ultimo = bloque;
    aviso(d.ids.length === 1 ? `Correo trasladado a ${nombre}.` : `${d.ids.length} correos trasladados a ${nombre}.`);
    await recargarResumen();
    await volver(true);
    d.listo?.();
  });
  const pintar = () => {
    $$("[data-b]", p).forEach((x) => x.classList.toggle("activo", x.dataset.b === bloque));
    const t = i.value.trim(), l = deBloque(bloque).filter((c) => llano(c.nombre).includes(llano(t))), cs = [];
    if (t && !deBloque(bloque).some((c) => llano(c.nombre) === llano(t))) { const x = cuadro("mas", `Crear “${t}”`, `Carpeta nueva en ${bloque}`, "nueva"); x.onclick = () => mover(x, { nombre: t }, 0, t); cs.push(x); }
    l.forEach((c) => { const x = cuadro("carpeta", c.nombre, plural(c.total, "correo", "correos"), "abierto"); x.onclick = () => mover(x, null, c.id, c.nombre); cs.push(x); });
    if (!t) { const x = cuadro(bloque.toLowerCase(), "Sin carpeta", `Suelto en ${bloque}`, "nueva"); x.onclick = () => mover(x, {}, 0, bloque); cs.push(x); }
    $(".carpetas", p).replaceChildren(...cs);
  };
  $$("[data-b]", p).forEach((x) => (x.onclick = () => { bloque = x.dataset.b; pintar(); }));
  i.oninput = pintar;
  $("[data-atras]", p).onclick = () => volver();
  pintar();
  return {};
}
