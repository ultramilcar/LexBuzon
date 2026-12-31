// Limpia el HTML de un correo. El correo se muestra además en un marco sin permiso para ejecutar nada:
// aquí se quitan rastreadores, formularios y lo que pueda salirse de su lugar.
const FUERA = "script,iframe,frame,frameset,object,embed,applet,base,link,meta,noscript,template,portal,audio,video,source,track,svg,math,input,button,select,textarea,dialog,title";
const REMOTO = /url\s*\(\s*(['"]?)\s*(?!data:image\/)[^)]*\)/gi;

function estilo(css, remotas) {
  css = css.replace(/@import[^;]*;?/gi, "").replace(/\\/g, "").replace(/position\s*:\s*(fixed|absolute|sticky)/gi, "position:static").replace(/expression\s*\(/gi, "(").replace(/-moz-binding|behavior\s*:/gi, "x:");
  return remotas ? css : css.replace(REMOTO, "none");
}

/** Devuelve { html, bloqueadas, sencillo }. */
export function depurar(html, { incrustadas = {}, remotas = false } = {}) {
  const d = new DOMParser().parseFromString(html, "text/html");
  let bloqueadas = 0;
  d.querySelectorAll(FUERA).forEach((n) => n.remove());
  d.querySelectorAll("form").forEach((n) => n.replaceWith(...n.childNodes));
  d.querySelectorAll("style").forEach((n) => { n.textContent = estilo(n.textContent, remotas); });
  const w = d.createTreeWalker(d.documentElement, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_COMMENT);
  const comentarios = [];
  for (let n = w.currentNode; n; n = w.nextNode()) {
    if (n.nodeType === 8) { comentarios.push(n); continue; }
    for (const { name, value } of [...n.attributes]) {
      const a = name.toLowerCase();
      if (a.startsWith("on") || ["srcdoc", "srcset", "action", "formaction", "ping", "id", "name", "contenteditable", "autofocus", "tabindex", "accesskey"].includes(a)) n.removeAttribute(name);
      else if (a === "style") n.setAttribute("style", estilo(value, remotas));
      else if (a === "background" && !remotas) n.removeAttribute(name);
      else if (a === "href" && (n.localName !== "a" && n.localName !== "area" || !/^\s*(https?:|mailto:|tel:)/i.test(value))) n.removeAttribute(name);
      else if (a === "target") n.removeAttribute(name);
    }
    if (n.localName === "img") {
      const s = (n.getAttribute("src") || "").trim();
      if (/^cid:/i.test(s)) {
        const c = decodeURIComponent(s.slice(4));
        incrustadas[c] ? n.setAttribute("src", incrustadas[c]) : n.removeAttribute("src");
      } else if (/^https?:/i.test(s)) {
        if (!remotas) {
          n.removeAttribute("src");
          // Las imágenes de un punto son rastreadores: ni se cuentan.
          if (!(Number(n.getAttribute("width")) <= 2 && n.hasAttribute("width"))) bloqueadas++;
        } else n.setAttribute("referrerpolicy", "no-referrer");
      } else if (!/^data:image\/(png|jpe?g|gif|webp|bmp);/i.test(s)) n.removeAttribute("src");
      if (!n.hasAttribute("src")) n.classList.add("sin-imagen");
    }
  }
  comentarios.forEach((c) => c.remove());
  const cuerpo = d.body.innerHTML;
  const estilos = [...d.querySelectorAll("head style")].map((s) => s.outerHTML).join("");
  // Un correo escrito a mano se adapta al modo oscuro; uno con diseño propio se muestra como lo hicieron.
  const sencillo = !/bgcolor|background(-color)?\s*:\s*(?!\s*(transparent|none|white|#fff(fff)?|rgb\(255, ?255, ?255\)|inherit|initial))|<table/i.test(estilos + cuerpo);
  return { html: estilos + cuerpo, bloqueadas, sencillo };
}

const e = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
/** Texto sin formato a HTML, con enlaces y lo citado más tenue. */
export function deTexto(t) {
  const linea = (l) => e(l).replace(/(https?:\/\/[^\s<]+[^\s<.,;:!?)\]'"])|([\w.+-]+@[\w-]+(?:\.[\w-]+)+)/g, (m, u) => (u ? `<a href="${u}">${u}</a>` : `<a href="mailto:${m}">${m}</a>`));
  return `<div class="texto">${t.replace(/\s+$/, "").split("\n").map((l) => (/^\s*>/.test(l) ? `<span class="cita">${linea(l)}</span>` : linea(l))).join("\n")}</div>`;
}

/** Deja solo formato simple: para lo que se pega en el editor o se retoma de un borrador. */
export function sencillo(html) {
  const d = new DOMParser().parseFromString(html, "text/html");
  d.querySelectorAll(FUERA + ",style").forEach((n) => n.remove());
  const SI = new Set(["b", "strong", "i", "em", "u", "s", "p", "div", "br", "ul", "ol", "li", "a", "blockquote", "h1", "h2", "h3", "table", "thead", "tbody", "tr", "td", "th", "pre", "hr", "sub", "sup"]);
  [...d.body.querySelectorAll("*")].reverse().forEach((n) => {
    if (!SI.has(n.localName)) return n.replaceWith(...n.childNodes);
    for (const { name, value } of [...n.attributes]) if (!(name === "href" && /^\s*(https?:|mailto:|tel:)/i.test(value)) && !["colspan", "rowspan"].includes(name)) n.removeAttribute(name);
  });
  return d.body.innerHTML;
}
