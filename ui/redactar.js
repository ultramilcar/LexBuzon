// Redactar, contestar y reenviar.
import { $, $$, aviso, con, cuenta, esc, mal, nodo, orden, peso, preguntar, sistema } from "./nucleo.js";
import { icono } from "./iconos.js";
import { depurar, sencillo } from "./depurar.js";
import { estado, ir, volver } from "./app.js";
import { marco } from "./lector.js";

const CORREO = /^[^\s@<>,;"]+@[^\s@<>,;"]+\.[^\s@<>,;".]+$/;
/** "Ana Pérez <ana@x.com>; luis@y.com" → personas */
export function personas(t) {
  return t.split(/[;,\n]+(?![^<"]*[>"])/).map((x) => x.trim()).filter(Boolean).map((x) => {
    const m = x.match(/^(.*?)<\s*([^<>\s]+)\s*>$/);
    return m ? { nombre: m[1].replace(/^["'\s]+|["'\s]+$/g, ""), correo: m[2] } : { nombre: "", correo: x };
  });
}

// Respaldo por si el programa se cierra a medio escribir.
const GUARDA = "sin_enviar";
export const hayPendiente = () => { try { return !!localStorage.getItem(GUARDA); } catch { return false; } };
export async function recuperar() {
  let d;
  try { d = JSON.parse(localStorage.getItem(GUARDA)); localStorage.removeItem(GUARDA); } catch { return; }
  if (!d || d.cuenta !== cuenta.actual) return;
  if (await preguntar({ titulo: "Quedó un correo sin enviar", texto: `“${d.asunto || "Sin asunto"}”. ¿Quiere retomarlo? Los adjuntos tendrá que agregarlos de nuevo.`, botones: [{ valor: "si", texto: "Retomarlo" }] })) ir("redactar", { ...d, html: d.html });
}

export async function verRedactar(p, d) {
  const campos = { para: [...(d.para || [])], cc: [...(d.cc || [])], cco: [...(d.cco || [])] };
  let anexos = [], heredados = d.de_original?.adjuntos || [], original = d.de_original?.id, borrador = d.borrador || null, asunto = d.asunto || "", cuerpo = d.html || "", tocado = !!d.html, terminado = false;
  if (d.borrador) {
    try {
      const m = await orden("abrir", { id: d.borrador });
      Object.assign(campos, { para: m.para, cc: m.cc, cco: m.cco });
      asunto = m.asunto; heredados = m.adjuntos; original = d.borrador;
      cuerpo = m.html ? sencillo(m.html) : esc(m.texto).replace(/\n/g, "<br>");
    } catch (e) { mal(e); }
  } else if (!d.html) {
    const firma = estado.ajustes.firmas?.[cuenta.actual] || "";
    cuerpo = `${d.cuerpo ? esc(d.cuerpo).replace(/\n/g, "<br>") : "<p><br></p>"}${firma ? `<div class="firma"><br>${firma}</div>` : ""}`;
  }
  let conCita = !!d.cita;
  p.append(nodo(`<section class="hoja redaccion">
    <header class="cabecera"><button class="redondo" id="volver" title="Volver (Esc)">${icono("atras")}</button><div class="titulo"><h1>${d.borrador ? "Borrador" : d.reenvia ? "Reenviar" : d.responde_a ? "Contestar" : "Nuevo correo"}</h1></div>
      <div class="opciones-correo"><button id="guardar">${icono("borradores")}<span>Guardar borrador</span></button><button id="descartar" class="rojo" title="Descartar">${icono("papelera")}</button></div></header>
    <div class="destinatarios">
      ${["para", "cc", "cco"].map((k) => `<div class="fila" data-k="${k}" ${k !== "para" && !campos[k].length ? "hidden" : ""}><label for="c-${k}">${{ para: "Para", cc: "Copia", cco: "Copia oculta" }[k]}</label><div class="fichas"><input id="c-${k}" spellcheck="false" autocomplete="off"></div>${k === "para" ? `<button class="plano" data-ver="cc">Copia</button><button class="plano" data-ver="cco">Copia oculta</button>` : ""}<div class="sugeridos" hidden></div></div>`).join("")}
      <div class="fila"><label for="asunto">Asunto</label><input id="asunto" maxlength="300" value="${esc(asunto)}"></div>
    </div>
    <div class="rollo papel-escribir">
      <div id="editor" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Mensaje" spellcheck="true" lang="es"></div>
      ${d.cita ? `<div class="cita-previa"><div class="cita-cab"><span>${d.reenvia ? "Correo reenviado" : "Mensaje anterior"}</span>${d.reenvia ? "" : `<button class="plano" id="sin-cita">Quitar</button>`}</div><p>${d.cita.linea}</p><div id="cita"></div></div>` : ""}
      <div class="anexos"></div>
    </div>
    <footer class="herramientas">
      <div class="formato">${[["bold", "negrita", "Negrita"], ["italic", "cursiva", "Cursiva"], ["underline", "subrayado", "Subrayado"], ["insertUnorderedList", "lista", "Lista"], ["insertOrderedList", "numeros", "Lista numerada"]].map(([c, i, t]) => `<button data-c="${c}" title="${t}">${icono(i)}</button>`).join("")}</div>
      <button id="adjuntar">${icono("adjunto")}Adjuntar</button><button id="enviar" class="resalta" title="Enviar (Ctrl+Enter)">${icono("enviados")}Enviar</button>
    </footer></section>`));
  const ed = $("#editor", p);
  ed.innerHTML = cuerpo;
  document.execCommand("defaultParagraphSeparator", false, "p");
  if (d.cita) $("#cita", p).append(marco(depurar(d.cita.html, {}), {}));

  // ── Destinatarios ──
  const toca = () => { tocado = true; respaldar(); };
  function pintarFichas(k) {
    const f = $(`[data-k="${k}"] .fichas`, p);
    $$(".ficha-persona", f).forEach((x) => x.remove());
    campos[k].forEach((x, i) => {
      const n = nodo(`<span class="ficha-persona ${CORREO.test(x.correo) ? "" : "mala"}" title="${esc(x.correo)}">${esc(x.nombre || x.correo)}<button title="Quitar" tabindex="-1">${icono("cerrar")}</button></span>`);
      $("button", n).onclick = () => { campos[k].splice(i, 1); pintarFichas(k); toca(); };
      n.ondblclick = () => { campos[k].splice(i, 1); pintarFichas(k); $("input", f).value = x.nombre ? `${x.nombre} <${x.correo}>` : x.correo; $("input", f).focus(); };
      f.insertBefore(n, $("input", f));
    });
  }
  const agregar = (k, l) => { for (const x of l) if (!campos[k].some((y) => y.correo.toLowerCase() === x.correo.toLowerCase())) campos[k].push(x); pintarFichas(k); toca(); };
  $$("[data-k]", p).forEach((fila) => {
    const k = fila.dataset.k, i = $("input", fila), s = $(".sugeridos", fila);
    let n = 0, turno = 0;
    const cerrar = () => { turno++; s.hidden = true; s.replaceChildren(); };
    const tomar = () => { if (i.value.trim()) { agregar(k, personas(i.value)); i.value = ""; } cerrar(); };
    const elegir = (x) => { agregar(k, [x]); i.value = ""; cerrar(); i.focus(); };
    $(".fichas", fila).onclick = (e) => { if (e.target.classList.contains("fichas")) i.focus(); };
    i.oninput = async () => {
      toca();
      if (/[;,]\s*$/.test(i.value) && CORREO.test(personas(i.value).at(-1)?.correo || "")) return tomar();
      if (!i.value.trim()) return cerrar();
      const yo = ++turno, l = await orden("contactos", { busca: i.value }).catch(() => []);
      if (yo !== turno) return;
      n = 0;
      s.replaceChildren(...l.map((x, j) => { const b = nodo(`<button class="opcion ${j ? "" : "activa"}" tabindex="-1"><span><b>${esc(x.nombre || x.correo)}</b>${x.nombre ? `<small>${esc(x.correo)}</small>` : ""}</span></button>`); b.onmousedown = (e) => { e.preventDefault(); elegir(x); }; b.persona = x; return b; }));
      s.hidden = !l.length;
    };
    i.onkeydown = (e) => {
      const l = $$(".opcion", s);
      if (!s.hidden && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); n = (n + (e.key === "ArrowDown" ? 1 : -1) + l.length) % l.length; l.forEach((x, j) => x.classList.toggle("activa", j === n)); }
      else if ((e.key === "Enter" || e.key === "Tab") && i.value.trim()) { e.preventDefault(); !s.hidden && !CORREO.test(i.value.trim()) ? elegir(l[n].persona) : tomar(); }
      else if (e.key === "Backspace" && !i.value && campos[k].length) { campos[k].pop(); pintarFichas(k); toca(); }
      else if (e.key === "Escape" && !s.hidden) { e.stopPropagation(); cerrar(); }
    };
    i.onblur = tomar;
    pintarFichas(k);
  });
  $$("[data-ver]", p).forEach((b) => { b.hidden = !!campos[b.dataset.ver].length; b.onclick = () => { b.hidden = true; const f = $(`[data-k="${b.dataset.ver}"]`, p); f.hidden = false; $("input", f).focus(); }; });

  // ── Editor ──
  ed.oninput = toca;
  $("#asunto", p).oninput = toca;
  ed.onpaste = (e) => {
    const h = e.clipboardData.getData("text/html");
    e.preventDefault();
    if (h) document.execCommand("insertHTML", false, sencillo(h)); else document.execCommand("insertText", false, e.clipboardData.getData("text/plain"));
  };
  const estadoFormato = () => $$("[data-c]", p).forEach((b) => b.classList.toggle("puesto", document.queryCommandState(b.dataset.c)));
  $$("[data-c]", p).forEach((b) => (b.onmousedown = (e) => { e.preventDefault(); ed.focus(); document.execCommand(b.dataset.c); estadoFormato(); toca(); }));
  ed.onkeyup = ed.onmouseup = estadoFormato;

  // ── Adjuntos ──
  const pintarAnexos = () => {
    const t = anexos.concat(heredados).reduce((s, a) => s + a.tam, 0);
    $(".anexos", p).replaceChildren(...anexos.map((a) => [a, () => { anexos = anexos.filter((x) => x !== a); }]).concat(heredados.map((a) => [a, () => { heredados = heredados.filter((x) => x !== a); }])).map(([a, quitar]) => {
      const n = nodo(`<div class="adjunto">${icono("archivo")}<span><b title="${esc(a.nombre)}">${esc(a.nombre)}</b><small>${peso(a.tam)}</small></span><button title="Quitar">${icono("cerrar")}</button></div>`);
      $("button", n).onclick = () => { quitar(); pintarAnexos(); toca(); };
      return n;
    }));
    if (t > 36 * 1048576) $(".anexos", p).prepend(nodo(`<p class="nota mal">Los adjuntos pesan ${peso(t)}; el tope es de unos 36 MB por correo.</p>`));
  };
  const sumar = (l) => { if (!l?.length) return; anexos.push(...l); pintarAnexos(); toca(); };
  $("#adjuntar", p).onclick = (e) => con(e.currentTarget, async () => sumar(await sistema("elegir_adjuntos")));
  pintarAnexos();
  $("#sin-cita", p)?.addEventListener("click", () => { conCita = false; $(".cita-previa", p).remove(); toca(); });

  // ── Guardar y enviar ──
  const armar = () => {
    $$("[data-k] input", p).forEach((i) => i.onblur());
    // La cita viaja con su contenido, ya sin rastreadores ni imágenes de internet bloqueadas.
    const cita = conCita ? depurar(d.cita.html, {}).html : "";
    const c = nodo("<div></div>");
    c.innerHTML = cita;
    const firma = ed.innerHTML;
    const linea = conCita ? d.cita.linea : "";
    const texto = ed.innerText.replace(/\u00a0/g, " ").replace(/\n{3,}/g, "\n\n").trim() + (conCita ? `\n\n${nodo(`<div>${linea.replace(/<br>/g, "\n")}</div>`).textContent}\n${(c.innerText || c.textContent).trim().split("\n").map((l) => (d.reenvia ? l : `> ${l}`)).join("\n")}` : "");
    const html = `<div style="font-family:Poppins,'Segoe UI',Arial,sans-serif;font-size:15px;line-height:1.6;color:#06141B">${firma}</div>${conCita ? `<div style="margin-top:18px;font-family:Arial,sans-serif;font-size:13px;color:#4A5C6A">${linea}</div><blockquote style="margin:8px 0 0;padding-left:12px;border-left:2px solid #9BA8AB">${cita}</blockquote>` : ""}`;
    return { ...campos, asunto: $("#asunto", p).value.trim(), html, texto, anexos: anexos.map((a) => a.ficha), de_original: original && heredados.length ? { id: original, indices: heredados.map((a) => a.indice) } : null, responde_a: d.responde_a || null, reenvia: !!d.reenvia, borrador };
  };
  const vacio = () => !ed.innerText.trim() && !anexos.length && !campos.para.length && !$("#asunto", p).value.trim();
  let reloj;
  function respaldar() {
    clearTimeout(reloj);
    reloj = setTimeout(() => { if (terminado) return; try { vacio() ? localStorage.removeItem(GUARDA) : localStorage.setItem(GUARDA, JSON.stringify({ cuenta: cuenta.actual, ...campos, asunto: $("#asunto", p).value, html: ed.innerHTML, responde_a: d.responde_a, reenvia: d.reenvia, cita: conCita ? d.cita : null })); } catch { /* sin espacio */ } }, 700);
  }
  const fin = () => { terminado = true; clearTimeout(reloj); try { localStorage.removeItem(GUARDA); } catch {} };
  const guardar = (x) => con(x, async () => { await orden("guardar_borrador", { correo: armar() }); fin(); aviso("Guardado en Borradores."); return true; });
  $("#guardar", p).onclick = async (e) => { if (await guardar(e.currentTarget)) volver(); };
  $("#descartar", p).onclick = async (e) => {
    const x = e.currentTarget;
    if ((tocado && !vacio()) || borrador) if (!(await preguntar({ titulo: "¿Descartar este correo?", texto: "Lo escrito no se guardará.", botones: [{ valor: "si", texto: "Descartar", clase: "rojo" }] }))) return;
    if (borrador && !(await con(x, async () => { await orden("eliminar", { ids: [borrador] }); return true; }))) return;
    fin(); volver();
  };
  const enviar = async (x) => {
    const c = armar();
    if (![...c.para, ...c.cc, ...c.cco].length) { aviso("Escriba al menos un destinatario.", "mal"); return $("#c-para", p).focus(); }
    const mala = [...c.para, ...c.cc, ...c.cco].find((y) => !CORREO.test(y.correo));
    if (mala) return aviso(`La dirección “${mala.correo}” no es válida.`, "mal");
    const falta = !c.asunto ? ["¿Enviar sin asunto?", "El correo no tiene asunto."] : !anexos.length && !heredados.length && /\badjunt/i.test(ed.innerText) ? ["¿Enviar sin adjuntos?", "El texto menciona un adjunto, pero no hay ninguno."] : null;
    if (falta && !(await preguntar({ titulo: falta[0], texto: falta[1], botones: [{ valor: "si", texto: "Enviar" }] }))) return;
    con(x, async () => {
      p.firstElementChild.classList.add("enviando");
      try { const a = await orden("enviar", { correo: c }); fin(); aviso(a || "Correo enviado.", a ? "mal" : "bien"); volver(); } finally { p.firstElementChild?.classList.remove("enviando"); }
    });
  };
  $("#enviar", p).onclick = (e) => enviar(e.currentTarget);
  $("#volver", p).onclick = volver;
  if (campos.para.length) { ed.focus(); getSelection().setPosition(ed, 0); } else $("#c-para", p).focus();
  tocado = !!d.html;
  return {
    soltados: sumar,
    tecla: (e, escribe) => {
      if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); enviar($("#enviar", p)); return true; }
      if (e.key === "Escape") { volver(); return true; }
      return escribe;
    },
    salir: async () => {
      if (terminado || !tocado || vacio()) { if (!terminado) fin(); return true; }
      const v = await preguntar({ titulo: "¿Guardar este correo?", texto: "Aún no se ha enviado.", botones: [{ valor: "no", texto: "Descartar", clase: "rojo" }, { valor: "si", texto: "Guardar borrador" }] });
      if (v === "no") { fin(); return true; }
      return v === "si" ? !!(await guardar($("#guardar", p))) : false;
    },
  };
}
