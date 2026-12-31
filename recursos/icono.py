"""Dibuja el icono de LexBuzon y las imágenes del instalador. Uso: python3 recursos/icono.py"""
import base64, io, os, subprocess
from PIL import Image
from playwright.sync_api import sync_playwright
A = os.path.dirname(os.path.abspath(__file__)); R = os.path.dirname(A)
heros = base64.b64encode(open(f"{R}/ui/fonts/texgyreheros-regular.woff2", "rb").read()).decode()
mono = base64.b64encode(open(f"{R}/ui/img/monograma.png", "rb").read()).decode()
LETRA = f"<style>@font-face{{font-family:H;src:url(data:font/woff2;base64,{heros})}}</style>"

def icono(nombre=False, chico=False):
    """Un buzón de esquinas suaves con la carta entrando por la ranura en V."""
    g = 26 if chico else 15
    lineas = f'<path d="M168 {164 if chico else 158}H344" stroke="#4A5C6A" stroke-width="{g}" stroke-linecap="round"/>'
    if not chico:
        lineas += '<path d="M168 200H292" stroke="#9BA8AB" stroke-width="15" stroke-linecap="round"/>'
    letrero = '<text x="256" y="412" font-family="H" font-size="70" fill="#CCD0CF" text-anchor="middle" letter-spacing="-.5">LexBuzon</text>' if nombre else ""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs>
<linearGradient id="f" x2="0" y2="1"><stop stop-color="#253745"/><stop offset="1" stop-color="#11212D"/></linearGradient>
<linearGradient id="b" x2="0" y2="1"><stop stop-color="#1B2C39"/><stop offset="1" stop-color="#06141B"/></linearGradient>
<linearGradient id="c" x2=".4" y2="1"><stop stop-color="#E2E5E4"/><stop offset="1" stop-color="#AEB8BA"/></linearGradient>
<linearGradient id="o" x2="0" y2="1"><stop stop-color="#6B7D8A"/><stop offset="1" stop-color="#253745"/></linearGradient>
<clipPath id="r"><rect x="20" y="20" width="472" height="472" rx="118"/></clipPath>
<filter id="s" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dy="-6" stdDeviation="9" flood-color="#02090D" flood-opacity=".65"/></filter></defs>
<g clip-path="url(#r)"><rect width="512" height="512" fill="url(#f)"/>
<rect x="104" y="92" width="304" height="300" rx="34" fill="url(#c)"/>{lineas}
<path d="M0 196Q22 196 44 209L228 {316 if not chico else 322}Q256 {331 if not chico else 338} 284 {316 if not chico else 322}L468 209Q490 196 512 196V512H0Z" fill="url(#b)" filter="url(#s)"/>
<path d="M0 196Q22 196 44 209L228 {316 if not chico else 322}Q256 {331 if not chico else 338} 284 {316 if not chico else 322}L468 209Q490 196 512 196" fill="none" stroke="#4A5C6A" stroke-width="{10 if chico else 4}"/>{letrero}</g>
<rect x="23" y="23" width="466" height="466" rx="115" fill="none" stroke="url(#o)" stroke-width="{12 if chico else 6}"/></svg>'''

def bmp(png, bmp, w, h):
    subprocess.run(["convert", png, "-resize", f"{w}x{h}!", "-background", "#06141B", "-flatten", "-type", "TrueColor", f"BMP3:{bmp}"], check=True)

with sync_playwright() as p:
    n = p.chromium.launch()
    def foto(cuerpo, w, h, sale, fondo="transparent"):
        g = n.new_page(viewport={"width": w, "height": h})
        g.set_content(f"<!DOCTYPE html>{LETRA}<style>*{{margin:0}}html,body{{background:{fondo};width:{w}px;height:{h}px;overflow:hidden}}svg{{display:block}}</style>{cuerpo}")
        g.evaluate("document.fonts.ready"); g.wait_for_timeout(120)
        g.screenshot(path=sale, omit_background=True); g.close()
    def svg(s, t): return s.replace("<svg ", f'<svg width="{t}" height="{t}" ', 1)
    ic = f"{R}/src-tauri/icons"
    for t, nom in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (512, "icon.png")]:
        foto(svg(icono(chico=t <= 48), t), t, t, f"{ic}/{nom}")
    capas = []
    for t in (16, 20, 24, 32, 40, 48, 64, 128, 256):
        foto(svg(icono(chico=t <= 48), t), t, t, "/tmp/c.png"); capas.append((t, open("/tmp/c.png", "rb").read()))
    # Sin comprimir: la barra de tareas de Windows no siempre lee las capas PNG pequeñas.
    im = [Image.open(io.BytesIO(b)).convert("RGBA") for _, b in capas]
    im[-1].save(f"{ic}/icon.ico", format="ICO", sizes=[(t, t) for t, _ in capas], append_images=im[:-1], bitmap_format="bmp")
    open(f"{R}/ui/img/icono.svg", "w").write(icono())
    foto(svg(icono(nombre=True), 512), 512, 512, f"{R}/ui/img/icono-nombre.png")
    foto(svg(icono(nombre=True), 512), 512, 512, f"{A}/icono-con-nombre.png")
    # Android: el dibujo llega a los bordes y el teléfono le da la forma. Lo importante queda en el centro.
    res = f"{R}/android/app/res/drawable-nodpi"
    ancho = icono().split("<rect x=\"23\"")[0].replace(' clip-path="url(#r)"', "", 1).replace('viewBox="0 0 512 512"', 'viewBox="-90 -76 692 692"', 1) + "</svg>"
    ancho = ancho.replace('<rect width="512" height="512"', '<rect x="-90" y="-76" width="692" height="692"').replace("M0 196Q22 196", "M-200 196H0Q22 196").replace('196 512 196V512H0Z"', '196 512 196H712V712H-200Z"').replace('196 512 196" fill="none"', '196 512 196H712" fill="none"')
    foto(svg(ancho, 432), 432, 432, f"{res}/icono_frente.png")
    foto(svg(icono(), 480), 480, 480, f"{res}/inicio_img.png")
    caja = "display:flex;align-items:center;justify-content:center;flex-direction:column;width:100%;height:100%"
    foto(f'<div style="{caja};background:linear-gradient(#11212D,#06141B)">{svg(icono(nombre=True), 420)}<img src="data:image/png;base64,{mono}" style="width:130px;margin-top:260px;opacity:.75"></div>', 656, 1256, "/tmp/l.png")
    bmp("/tmp/l.png", f"{R}/src-tauri/instalador/lateral.bmp", 164, 314)
    foto(f'<div style="{caja};background:#fff;align-items:flex-end;padding-right:24px;box-sizing:border-box">{svg(icono(), 200)}</div>', 600, 228, "/tmp/h.png")
    bmp("/tmp/h.png", f"{R}/src-tauri/instalador/cabecera.bmp", 150, 57)
    foto('<div style="background:#CCD0CF;padding:20px;display:flex;gap:20px;align-items:center;width:900px;height:320px;box-sizing:border-box">' + svg(icono(nombre=True), 256) + svg(icono(), 256) + svg(icono(chico=True), 48) + svg(icono(chico=True), 32) + svg(icono(chico=True), 16) + "</div>", 900, 320, "/tmp/muestra.png")
    n.close()
