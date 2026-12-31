// Escribir, contestar y reenviar en el teléfono.
import { $, $$, aviso, con, cuenta, esc, mal, nodo, orden, peso, preguntar, sistema } from "../nucleo.js";
import { icono } from "../iconos.js";
import { sencillo, depurar } from "../depurar.js";
import { armar as unir, CORREO, marco, personas } from "../correo.js";
import { driveListo, estadoDrive, ponerEnlaces } from "../drive.js";
import { estado, ir, volver } from "./app.js";

const GUARDA = "sin_enviar";
export const hayPendiente = () => { try { return !!localStorage.getItem(GUARDA); } catch { return false; } };
export async function recuperar() {
  let d;
  try { d = JSON.parse(localStorage.getItem(GUARDA)); localStorage.removeItem(GUARDA); } catch { return; }
  if (!d || d.cuenta !== cuenta.actual) return;
  if (await preguntar({ titulo: "Quedó un correo sin enviar", texto: `“${d.asunto || "Sin asunto"}”. ¿Quiere retomarlo? Los adjuntos tendrá que agregarlos de nuevo.`, botones: [{ valor: "si", texto: "Retomarlo" }] })) ir("redactar", d);
}

export async function verRedactar(p, d) {
  const campos = { para: [...(d.para || [])], cc: [...(d.cc || [])], cco: [...(d.cco || [])] };
  let anexos = [...(d.anexos || [])], heredados = d.de_original?.adjuntos || [], original = d.de_original?.id, borrador = d.borrador || null, asunto = d.asunto || "", cuerpo = d.html || "", tocado = !!d.html || !!anexos.length, terminado = false, conCita = !!d.cita;
  if (d.borrador) {
    const m = await orden("abrir", { id: d.borrador });
    Object.assign(campos, { para: m.para, cc: m.cc, cco: m.cco });
    asunto = m.asunto; heredados = m.adjuntos; original = d.borrador;
    cuerpo = m.html ? sencillo(m.html) : esc(m.texto).replace(/\n/g, "<br>");
  } else if (!d.html) {
    const firma = estado.ajustes.firmas?.[cuenta.actual] || "";
    cuerpo = `${d.cuerpo ? esc(d.cuerpo).replace(/\n/g, "<br>") : "<p><br></p>"}${firma ? `<div class="firma"><br>${firma}</div>` : ""}`;
  }
  const ver = campos.cc.length || campos.cco.length;
  p.append(...nodo(`<div><header class="cabecera"><button class="redondo" data-atras aria-label="Volver">${icono("atras")}</button><div class="titulo"><h1>${d.borrador ? "Borrador" : d.reenvia ? "Reenviar" : d.responde_a ? "Contestar" : "Nuevo correo"}</h1></div><button class="boton fuerte" id="enviar">${icono("enviados")}Enviar</button></header>
    <div class="rollo escribir">
      <div class="destinatarios">
        ${["para", "cc", "cco"].map((k) => `<div class="fila" data-k="${k}" ${k !== "para" && !ver ? "hidden" : ""}><label for="c-${k}">${{ para: "Para", cc: "Copia", cco: "Oculta" }[k]}</label><div class="fichas"><input id="c-${k}" type="email" inputmode="email" enterkeyhint="next" autocapitalize="none" autocomplete="off" spellcheck="false"></div>${k === "para" && !ver ? `<button class="mas-campos" aria-label="Copia y copia oculta">${icono("flecha")}</button>` : ""}</div><div class="sugeridos" data-s="${k}" hidden></div>`).join("")}
        <div class="fila"><label for="asunto">Asunto</label><input id="asunto" maxlength="300" value="${esc(asunto)}" autocapitalize="sentences" enterkeyhint="next"></div>
      </div>
      <div class="hoja-escribir"><div id="editor" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Mensaje" lang="es" data-vacio="Escriba su mensaje"></div>
        <div class="anexos"></div>
        ${d.cita ? `<details class="cita-previa"><summary>${d.reenvia ? "Correo reenviado" : "Mensaje anterior"}${icono("flecha")}</summary><p>${d.cita.linea}</p><div id="cita"></div>${d.reenvia ? "" : `<button class="boton chico" id="sin-cita">No incluirlo</button>`}</details>` : ""}</div>
    </div>
    <footer class="formato">${[["bold", "negrita", "Negrita"], ["italic", "cursiva", "Cursiva"], ["underline", "subrayado", "Subrayado"], ["insertUnorderedList", "lista", "Lista"], ["insertOrderedList", "numeros", "Lista numerada"]].map(([c, i, t]) => `<button data-c="${c}" aria-label="${t}">${icono(i)}</button>`).join("")}<button id="adjuntar">${icono("adjunto")}Adjuntar</button></footer></div>`).children);
  const ed = $("#editor", p);
  ed.innerHTML = cuerpo;
  document.execCommand("defaultParagraphSeparator", false, "p");
  $(".cita-previa", p)?.addEventListener("toggle", (e) => { if (e.target.open && !$("#cita iframe", p)) $("#cita", p).append(marco(depurar(d.cita.html, {}), {})); });

  // ── Destinatarios ──
  const toca = () => { tocado = true; respaldar(); };
  function pintarFichas(k) {
    const f = $(`[data-k="${k}"] .fichas`, p);
    $$(".ficha-persona", f).forEach((x) => x.remove());
    campos[k].forEach((x, i) => {
      const n = nodo(`<button class="ficha-persona ${CORREO.test(x.correo) ? "" : "mala"}">${esc(x.nombre || x.correo)}${icono("cerrar")}</button>`);
      n.onclick = (e) => { e.stopPropagation(); campos[k].splice(i, 1); pintarFichas(k); toca(); };
      f.insertBefore(n, $("input", f));
    });
  }
  const agregar = (k, l) => { for (const x of l) if (!campos[k].some((y) => y.correo.toLowerCase() === x.correo.toLowerCase())) campos[k].push(x); pintarFichas(k); toca(); };
  $$("[data-k]", p).forEach((fila) => {
    const k = fila.dataset.k, i = $("input", fila), s = $(`[data-s="${k}"]`, p);
    let turno = 0;
    const cerrar = () => { turno++; s.hidden = true; s.replaceChildren(); };
    const tomar = () => { if (i.value.trim()) { agregar(k, personas(i.value)); i.value = ""; } cerrar(); };
    $(".fichas", fila).onclick = () => i.focus();
    i.oninput = async () => {
      toca();
      if (/[;,\s]$/.test(i.value) && CORREO.test(personas(i.value.trim()).at(-1)?.correo || "")) return tomar();
      if (!i.value.trim()) return cerrar();
      const yo = ++turno, l = await orden("contactos", { busca: i.value }).catch(() => []);
      if (yo !== turno) return;
      s.replaceChildren(...l.slice(0, 4).map((x) => { const b = nodo(`<button><b>${esc(x.nombre || x.correo)}</b>${x.nombre ? `<small>${esc(x.correo)}</small>` : ""}</button>`); b.onpointerdown = (e) => e.preventDefault(); b.onclick = () => { agregar(k, [x]); i.value = ""; cerrar(); i.focus(); }; return b; }));
      s.hidden = !l.length;
    };
    i.onkeydown = (e) => {
      if (e.key === "Enter") { e.preventDefault(); i.value.trim() ? tomar() : $("#asunto", p).focus(); }
      else if (e.key === "Backspace" && !i.value && campos[k].length) { campos[k].pop(); pintarFichas(k); toca(); }
    };
    i.onblur = tomar;
    pintarFichas(k);
  });
  $(".mas-campos", p)?.addEventListener("click", (e) => { e.currentTarget.remove(); $$('[data-k="cc"],[data-k="cco"]', p).forEach((x) => (x.hidden = false)); $("#c-cc", p).focus(); });

  // ── Editor ──
  const vacioEd = () => ed.classList.toggle("vacio-ed", !ed.innerText.trim() && !$("img,li", ed));
  ed.oninput = () => { vacioEd(); toca(); };
  vacioEd();
  $("#asunto", p).oninput = toca;
  $("#asunto", p).onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); ed.focus(); } };
  ed.onpaste = (e) => { const h = e.clipboardData.getData("text/html"); e.preventDefault(); document.execCommand(h ? "insertHTML" : "insertText", false, h ? sencillo(h) : e.clipboardData.getData("text/plain")); };
  const formato = () => $$("[data-c]", p).forEach((b) => b.classList.toggle("puesto", document.activeElement === ed && document.queryCommandState(b.dataset.c)));
  $$("[data-c]", p).forEach((b) => { b.onpointerdown = (e) => e.preventDefault(); b.onclick = () => { ed.focus(); document.execCommand(b.dataset.c); formato(); toca(); }; });
  ed.onkeyup = ed.onclick = formato;

  // ── Adjuntos ──
  const pintarAnexos = () => {
    const t = anexos.concat(heredados).reduce((s, a) => s + a.tam, 0);
    $(".anexos", p).replaceChildren(...[...anexos, ...heredados].map((a) => {
      const n = nodo(`<div class="adjunto suelto"><span class="tipo">${icono("archivo")}</span><b>${esc(a.nombre)}</b><small>${peso(a.tam)}</small><button aria-label="Quitar">${icono("cerrar")}</button></div>`);
      $("button", n).onclick = () => { anexos = anexos.filter((x) => x !== a); heredados = heredados.filter((x) => x !== a); pintarAnexos(); toca(); };
      return n;
    }));
    if (t > 36 * 1048576) $(".anexos", p).prepend(nodo(`<p class="nota mal">Los adjuntos pesan ${peso(t)}; el tope es de unos 36 MB por correo.</p>`));
  };
  const sumar = (l) => { if (!l?.length) return; anexos.push(...l); pintarAnexos(); toca(); $(".anexos", p).scrollIntoView({ block: "center", behavior: "smooth" }); };
  $("#adjuntar", p).onclick = (e) => con(e.currentTarget, async () => {
    const de = (await estadoDrive()).disponible ? await preguntar({ titulo: "Adjuntar", html: `<div class="origenes"><button value="telefono">${icono("telefono")}Del teléfono</button><button value="drive">${icono("drive")}De Google Drive</button></div>`, botones: [] }) : "telefono";
    if (de === "telefono") sumar(await sistema("elegir_adjuntos"));
    if (de !== "drive") return;
    const x = await driveListo();
    if (x) await ir("drive", { quien: x.correo, listo: (r) => { sumar(r.anexos); if (r.enlaces) { ponerEnlaces(ed, r.enlaces); vacioEd(); toca(); } } });
  });
  pintarAnexos();
  $("#sin-cita", p)?.addEventListener("click", () => { conCita = false; $(".cita-previa", p).remove(); toca(); });

  // ── Guardar y enviar ──
  const armar = () => {
    $$("[data-k] input", p).forEach((i) => i.onblur());
    const { html, texto } = unir(ed, conCita ? d.cita : null, d.reenvia);
    return { ...campos, asunto: $("#asunto", p).value.trim(), html, texto, anexos: anexos.map((a) => a.ficha), de_original: original && heredados.length ? { id: original, indices: heredados.map((a) => a.indice) } : null, responde_a: d.responde_a || null, reenvia: !!d.reenvia, borrador };
  };
  const nada = () => !ed.innerText.trim() && !anexos.length && !campos.para.length && !$("#asunto", p).value.trim();
  let reloj;
  function respaldar() {
    clearTimeout(reloj);
    reloj = setTimeout(() => { if (terminado) return; try { nada() ? localStorage.removeItem(GUARDA) : localStorage.setItem(GUARDA, JSON.stringify({ cuenta: cuenta.actual, ...campos, asunto: $("#asunto", p).value, html: ed.innerHTML, responde_a: d.responde_a, reenvia: d.reenvia, cita: conCita ? d.cita : null })); } catch { /* sin espacio */ } }, 600);
  }
  const fin = () => { terminado = true; clearTimeout(reloj); try { localStorage.removeItem(GUARDA); } catch {} };
  const guardar = (x) => con(x, async () => { await orden("guardar_borrador", { correo: armar() }); fin(); aviso("Guardado en Borradores."); return true; });
  $("#enviar", p).onclick = async (e) => {
    const x = e.currentTarget, c = armar(), l = [...c.para, ...c.cc, ...c.cco];
    if (!l.length) { aviso("Escriba al menos un destinatario.", "mal"); return $("#c-para", p).focus(); }
    const mala = l.find((y) => !CORREO.test(y.correo));
    if (mala) return aviso(`La dirección “${mala.correo}” no es válida.`, "mal");
    const falta = !c.asunto ? ["¿Enviar sin asunto?", "El correo no tiene asunto."] : !anexos.length && !heredados.length && !ed.querySelector('a[href*=".google.com/"]') && /\badjunt/i.test(ed.innerText) ? ["¿Enviar sin adjuntos?", "El texto menciona un adjunto, pero no hay ninguno."] : null;
    if (falta && !(await preguntar({ titulo: falta[0], texto: falta[1], botones: [{ valor: "si", texto: "Enviar" }] }))) return;
    con(x, async () => {
      p.classList.add("enviando");
      try { const a = await orden("enviar", { correo: c }); fin(); aviso(a || "Correo enviado.", a ? "mal" : "bien"); volver(true); } finally { p.classList.remove("enviando"); }
    });
  };
  $("[data-atras]", p).onclick = () => volver();
  setTimeout(() => { if (campos.para.length) { ed.focus({ preventScroll: true }); getSelection().setPosition(ed, 0); } else $("#c-para", p).focus({ preventScroll: true }); }, 280);
  return {
    salir: async () => {
      if (terminado || !tocado || nada()) { if (!terminado) fin(); return true; }
      const v = await preguntar({ titulo: "¿Guardar este correo?", texto: "Aún no se ha enviado.", botones: [{ valor: "no", texto: "Descartar", clase: "rojo" }, { valor: "si", texto: "Guardar borrador" }] });
      if (v === "no") { fin(); if (borrador) await orden("eliminar", { ids: [borrador] }).catch(mal); return true; }
      return v === "si" ? !!(await guardar($("#enviar", p))) : false;
    },
  };
}
