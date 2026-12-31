"""Recorre LexBuzon en un Android virtual, con toques reales y un servidor de correo de prueba. Uso: telefono.py CARPETA"""
import hashlib, http.server, imaplib, json, os, re, ssl, subprocess, sys, threading, time, traceback, urllib.request
import websocket
C = sys.argv[1]; os.makedirs(C, exist_ok=True); P = "com.bernardofunes.lexbuzon"; malos = []
APK = "android/salida"; V = open("android/version.txt").read().strip()

def adb(*a, t=60, bruto=False):
    r = subprocess.run(["adb", *a], capture_output=True, timeout=t)
    return r.stdout if bruto else (r.stdout + r.stderr).decode(errors="replace").strip()
sh = lambda c, t=60: adb("shell", c, t=t)
def ok(que, bien):
    print("bien:" if bien else "MAL:", que, flush=True)
    if not bien: malos.append(que)
    return bien
def hasta(f, seg=20, cada=0.4):
    fin = time.time() + seg
    while time.time() < fin:
        try:
            r = f()
            if r: return r
        except Exception: pass
        time.sleep(cada)
    return None
def foto(n, seg=0.7):
    time.sleep(seg); open(f"{C}/{n}.png", "wb").write(adb("exec-out", "screencap", "-p", bruto=True))
foco = lambda: " ".join(re.findall(r"mCurrentFocus=.*|mFocusedApp=.*", sh("dumpsys window")))

# ── La interfaz, a través del depurador de la versión de prueba ──
ws, cuenta = None, 0
def unir():
    global ws
    def f():
        global ws
        pid = sh(f"pidof {P}").split()[0]
        adb("forward", "tcp:9222", f"localabstract:webview_devtools_remote_{pid}")
        l = [x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=4)) if "movil/index.html" in x["url"]]
        ws = websocket.create_connection(l[0]["webSocketDebuggerUrl"], suppress_origin=True, timeout=25)
        return js("!!document.body")
    return hasta(f, 40)
def js(e):
    global cuenta
    cuenta += 1
    ws.send(json.dumps({"id": cuenta, "method": "Runtime.evaluate", "params": {"expression": e, "returnByValue": True, "awaitPromise": True}}))
    while True:
        r = json.loads(ws.recv())
        if r.get("id") == cuenta:
            r = r["result"]
            if "exceptionDetails" in r: raise RuntimeError(json.dumps(r["exceptionDetails"])[:600])
            return r["result"].get("value")
# El último que esté a la vista: diálogo, pantalla de entrada o pantalla de arriba.
BUSCA = """((s,t)=>{const v=e=>{const r=e.getBoundingClientRect();return r.width&&r.height&&getComputedStyle(e).visibility!=='hidden'&&!e.closest('.se-va')};
const d=document.querySelector('dialog[open]');const l=(d?.matches(s)?[d]:[...(d||document).querySelectorAll(s)]).filter(v).filter(e=>!t||e.textContent.includes(t));
const p=[...document.querySelectorAll('#pantallas>.pantalla:not([hidden]):not(.se-va)')].at(-1);return l.find(e=>p?.contains(e))||l[0]})"""
def hay(s, t="", seg=15):
    return hasta(lambda: js(f"!!{BUSCA}({json.dumps(s)},{json.dumps(t)})"), seg)
def toca(s, t="", largo=0, seg=15):
    if not hay(s, t, seg): raise RuntimeError(f"no aparece {s} {t}")
    time.sleep(0.25)
    q = f"{BUSCA}({json.dumps(s)},{json.dumps(t)})"
    js(f"(e=>{{const r=e.getBoundingClientRect(),b=document.querySelector('#barra:not([hidden])')?.getBoundingClientRect().top??innerHeight;if(!e.closest('#barra')&&(r.top<90||r.bottom>b-10))e.scrollIntoView({{block:'center'}})}})({q})"); time.sleep(0.35)
    x, y = js(f"(e=>{{const r=e.getBoundingClientRect();return [(r.left+r.width/2)*devicePixelRatio,(r.top+Math.min(r.height/2,60))*devicePixelRatio]}})({q})")
    sh(f"input swipe {x:.0f} {y:.0f} {x:.0f} {y:.0f} {largo}" if largo else f"input tap {x:.0f} {y:.0f}"); time.sleep(0.45)
def escribe(t): sh("input text '" + t.replace(" ", "%s") + "'"); time.sleep(0.4)
atras = lambda: (sh("input keyevent 4"), time.sleep(0.8))
def sin_teclado():
    if "mInputShown=true" in sh("dumpsys input_method"): atras()
def libre():
    """Vuelve a Recibidos descartando lo que esté a medias."""
    for _ in range(10):
        r = js("(()=>{const d=document.querySelector('dialog[open]');if(d){([...d.querySelectorAll('button')].find(b=>b.textContent.includes('Descartar'))||d.querySelector('button[value=\"\"]')||d).click();return 'clic'}return !document.querySelector('#barra').hidden&&!!document.querySelector('#barra [data-k=recibidos].activo')&&document.querySelectorAll('#pantallas>.pantalla:not([hidden]):not(.se-va)').length===1&&document.querySelector('.eleccion')?.hidden!==false&&!document.querySelector('.pantalla:not([hidden]) [data-atras]')})()")
        if r is True: return
        if r != "clic": js("window.__atras()")
        time.sleep(1)
inicio = lambda: (sh("input keyevent 3"), time.sleep(1.5))
def abrir(): sh(f"am start -W -n {P}/.Principal"); time.sleep(1); return unir()
def boton_android(*textos, seg=12):
    """Pulsa un botón de una ventana del propio Android."""
    def f():
        sh("uiautomator dump /sdcard/u.xml"); x = sh("cat /sdcard/u.xml")
        for t in textos:
            m = re.search(r'text="(?i:' + t + r')"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', x)
            if m:
                a, b, c, d = map(int, m.groups()); sh(f"input tap {(a + c) // 2} {(b + d) // 2}"); time.sleep(1); return True
    return hasta(f, seg)

def sin_tropiezos():
    """El teléfono virtual recién encendido a veces muestra que su propio inicio no responde."""
    for _ in range(6):
        if "Not Responding" not in foco() and not re.search("mCurrentFocus=null", foco()): return
        boton_android("wait", "close app", seg=4); time.sleep(3)

# ── El servidor, visto desde fuera ──
def imap():
    m = imaplib.IMAP4_SSL("127.0.0.1", 9993, ssl_context=ssl._create_unverified_context()); m.login("ana@prueba.test", "clave-de-prueba"); return m
def en(carpeta, asunto):
    m = imap(); m.select(f'"{carpeta}"', True); r = m.search(None, "SUBJECT", f'"{asunto}"')[1][0].split()
    f = [m.fetch(x, "(FLAGS)")[1][0].decode() for x in r]; m.logout(); return f
def llega(asunto, de="Roberto Alas <ralas@constructora.test>"):
    m = imap(); m.append("INBOX", None, None, f"From: {de}\r\nTo: ana@prueba.test\r\nSubject: {asunto}\r\nMessage-ID: <{time.time()}@prueba.test>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nTexto de prueba.\r\n".encode()); m.logout()
avisado = lambda t, seg=25: hasta(lambda: t in sh("dumpsys notification --noredact"), seg, 1)

pasos = []
def paso(f): pasos.append(f); return f

@paso
def entrada():
    print(adb("install", "-r", f"{APK}/antigua.apk", t=180)); sh("settings put secure show_ime_with_hard_keyboard 1"); sh("input keyevent 82")
    t = sh(f"am start -W -n {P}/.Principal"); print(t); time.sleep(3); sin_tropiezos(); unir(); ok("abre en la pantalla para vincular el correo", hay("form")); foto("01-entrada", 1.5)
    toca("[name=nombre]"); escribe("Ana Ejemplo"); foto("02-teclado", 1)
    ok("el teclado no tapa el campo", js("document.activeElement.getBoundingClientRect().bottom<innerHeight && innerHeight<screen.height*0.8"))
    toca("[name=correo]"); escribe("ana@prueba.test"); toca("[name=clave]"); escribe("mala"); sin_teclado()
    toca("summary")
    for k, v in dict(imap="127.0.0.1", puerto_imap="9993", smtp="127.0.0.1", puerto_smtp="9465").items(): js(f"document.querySelector('[name={k}]').value='{v}'")
    foto("03-avanzada"); toca("form .ancho"); hay(".error:not([hidden])"); foto("04-clave-mala"); ok("explica la contraseña incorrecta", "no aceptó" in js("document.querySelector('.error').textContent"))
    js("document.querySelector('[name=clave]').value=''"); toca("[name=clave]"); escribe("clave-de-prueba"); sin_teclado(); toca("form .ancho"); ok("se vincula", hay("[data-modo]", seg=30)); foto("05-avisos", 2.5)
    toca("[data-modo=instante]"); foto("06-permiso", 1.2)
    if int(sh("getprop ro.build.version.sdk")) >= 33: ok("Android pide permiso para avisar", boton_android("allow", "permitir"))
    foto("07-bateria", 1.2); ok("pide la excepción de batería", boton_android("allow", "permitir"))
    ok("muestra los correos", hay(".correo", "Certificación literal", 40)); foto("08-recibidos", 2.5)
    ok("la contraseña no queda a la vista en ningún archivo", sh(f"run-as {P} grep -rl clave-de-prueba . ; echo fin").splitlines()[-1:] == ["fin"] and "./" not in sh(f"run-as {P} grep -rl clave-de-prueba ."))
    ok("el teclado y la barra respetan los bordes", js("getComputedStyle(document.documentElement).getPropertyValue('--arriba').trim()!='0px'"))

@paso
def tarjetas():
    ok("dos tarjetas por línea", js("(l=>l.filter(t=>Math.abs(t.getBoundingClientRect().top-l[0].getBoundingClientRect().top)<2).length)([...document.querySelectorAll('.correo')])") == 2)
    toca(".correo", "Certificación literal", largo=700); toca("#marcar"); ok("se deja pendiente desde la lista", hasta(lambda: js(f"{BUSCA}('.correo','Certificación literal').className.includes('pendiente')"), 8))
    ok("y queda marcado en el servidor", hasta(lambda: "Flagged" in en("INBOX", "Certificaci")[0] if en("INBOX", "Certificaci") else "Flagged" in en("INBOX", "partida")[0], 12))
    time.sleep(1.5); js(f"{BUSCA}('.correo','Confirmación de reunión').querySelector('.quitar').id='otro'"); toca("#otro"); ok("pregunta antes de borrar", hay("dialog[open]")); foto("09-borrar"); toca("dialog button:not(.rojo)"); time.sleep(0.5)
    js(f"{BUSCA}('.correo','Mario Zelaya').querySelector('.quitar').id='este'"); toca("#este"); toca("dialog .rojo"); ok("borrar en el teléfono lo pasa a la Papelera de Spaceship", hasta(lambda: en("Trash", "Agradecimiento") and not en("INBOX", "Agradecimiento"), 15)); foto("10-borrado", 0.3)
    m = imap(); m.select("INBOX"); u = m.search(None, "SUBJECT", "entregado")[1][0].split()[0]; m.store(u, "+FLAGS", r"(\Deleted)"); m.expunge(); m.logout()
    ok("lo borrado en Spaceship desaparece del teléfono", hasta(lambda: not js(f"!!{BUSCA}('.correo','Su envío fue entregado')"), 25))
    toca(".correo", "Consulta sobre arrendamiento", largo=700); ok("mantener presionado elige", hay("#mover")); foto("11-eleccion"); atras()
    ok("atrás quita la selección sin salir", js("document.querySelector('.eleccion').hidden") and P in foco())

@paso
def correo():
    toca(".correo", "Certificación literal"); ok("abre el correo", hay(".marco")); foto("12-correo", 2)
    toca("#exportar"); foto("13-exportar"); toca("dialog button", "Guardar en Descargas")
    l = hasta(lambda: (lambda x: x if len(x) == 2 else None)([y for y in sh("ls /sdcard/Download/LexBuzon").splitlines() if y.endswith((".pdf", ".eml"))]), 60)
    if not ok("exporta el PDF y el original", l): foto("13-falla")
    if l:
        for a in l: adb("pull", f"/sdcard/Download/LexBuzon/{a}", f"{C}/exportado{a[-4:]}")
        t = subprocess.run(["pdftotext", "-layout", f"{C}/exportado.pdf", "-"], capture_output=True, text=True).stdout; i = subprocess.run(["pdfinfo", f"{C}/exportado.pdf"], capture_output=True, text=True).stdout
        h = hashlib.sha256(open(f"{C}/exportado.eml", "rb").read()).hexdigest()
        print(l, re.findall(r"Pages.*|Page size.*", i)); ok("PDF en tamaño carta", "612 x 792" in i); ok("la huella del PDF es la del correo original", h in re.sub(r"\s", "", t).lower()); ok("el PDF lleva asunto y remitente", "Certificación literal" in t and "marta@ejemplo.test" in t)
        subprocess.run(["pdftoppm", "-r", "70", "-png", f"{C}/exportado.pdf", f"{C}/exportado"])
    hay("#exportar:not(.ocupado)"); time.sleep(1); toca("#exportar"); toca("dialog .fuerte"); ok("ofrece compartir el PDF", hasta(lambda: re.search("resolver|chooser", foco(), re.I), 45)); foto("14-compartir", 1.5); atras(); hasta(lambda: "Principal" in foco(), 8)
    toca("#imprimir"); ok("abre la impresión de Android", hasta(lambda: "printspooler" in foco(), 30)); foto("15-imprimir", 6); atras(); hasta(lambda: "Principal" in foco(), 8)
    toca(".adjunto", "Partida"); toca("dialog button", "Guardar"); ok("guarda un adjunto", hasta(lambda: "Partida de nacimiento.pdf" in sh("ls /sdcard/Download/LexBuzon"), 30))
    atras(); ok("atrás vuelve a la lista", hay("h1", "Recibidos")); toca(".correo", "Su estado de cuenta"); hay(".marco"); foto("16-con-diseno", 2); atras()

@paso
def enviar():
    toca(".correo", "Confirmación de reunión"); hay(".marco"); time.sleep(0.8); toca("#contestar"); hay("#editor"); time.sleep(1.2); escribe("Confirmado para el viernes"); foto("17-contestar", 1)
    ok("los botones de enviar quedan sobre el teclado", js("(r=>r.bottom<=innerHeight+1&&r.height>0)(document.querySelector('#enviar').getBoundingClientRect())"))
    toca("#enviar"); ok("envía y deja copia en Enviados", hasta(lambda: en("Sent", "Re: Confirm"), 25)); foto("18-enviado", 0.4); hasta(lambda: not js("!!document.querySelector('#editor')"), 8); atras(); hay("h1", "Recibidos")

@paso
def desde_fuera():
    sh("am start -a android.intent.action.SENDTO -d 'mailto:luis@prueba.test?subject=Desde%20un%20enlace' " + P); ok("una dirección de correo abre un mensaje nuevo", hay("#asunto") and hay("#editor") and hasta(lambda: js("document.querySelector('#asunto').value") == "Desde un enlace", 8)); foto("19-enlace", 2.5); escribe("Hola"); sin_teclado(); atras(); foto("20-descartar", 0.5); ok("atrás pregunta antes de perder un mensaje", js("!!document.querySelector('dialog[open]')")); libre()
    n = re.search(r"_id=(\d+)", sh("content query --uri content://media/external/downloads --projection _id:_display_name --where \"_display_name='Partida de nacimiento.pdf'\""))
    sh(f"am start -a android.intent.action.SEND -t application/pdf --eu android.intent.extra.STREAM content://media/external/downloads/{n[1]} -n {P}/.Principal"); ok("lo compartido desde otra aplicación queda adjunto", hay(".anexos .adjunto", "Partida", 20)); foto("21-compartido", 1); libre()
    sh(f"am start -a android.intent.action.SEND -t application/pdf --eu android.intent.extra.STREAM file:///data/data/{P}/shared_prefs/lexbuzon.xml -n {P}/.Principal"); ok("otra aplicación no puede sacar archivos internos", hay(".aviso", "no se puede adjuntar", 10) and not js("!!document.querySelector('.anexos .adjunto')")); foto("22-rechazado", 0.1); libre()

@paso
def drive():
    sh("echo '_ --disable-fre --no-default-browser-check --no-first-run' > /data/local/tmp/chrome-command-line"); sh("am set-debug-app --persistent com.android.chrome")
    toca("#barra .escribir"); hay("#editor"); time.sleep(1); escribe("ana@prueba.test"); toca("#asunto"); escribe("Con Drive"); toca("#editor"); escribe("Le comparto los documentos"); sin_teclado()
    toca("#adjuntar"); foto("50-adjuntar"); toca(".origenes [value=drive]"); toca("dialog .fuerte", "Abrir"); ok("abre el navegador para dar el permiso", hasta(lambda: P not in foco().split("mFocusedApp")[0], 30)); time.sleep(5); boton_android("no thanks", seg=8); foto("51-navegador", 1.5)
    if not boton_android("volver a lexbuzon", seg=25): print("  (el navegador no mostró el botón de volver)"); sh(f"am start -n {P}/.Principal")
    ok("vuelve con Drive conectado", hasta(lambda: "Principal" in foco(), 10) and hay(".pieza", "Contrato", 40)); foto("52-drive", 1.5)
    toca(".pieza", "Contrato"); toca(".pieza", "Propuesta"); foto("53-elegidos"); toca("[data-copia]"); toca("dialog .fuerte", "PDF"); ok("adjunta copias de Drive", hay(".anexos .adjunto", "Propuesta de honorarios.pdf", 25)); foto("54-adjuntos", 1)
    toca("#adjuntar"); toca(".origenes [value=drive]"); hay(".pieza"); time.sleep(1); toca("[data-s=unidad]"); toca(".pieza", "Casos 2026"); hay(".pieza", "Audiencia"); atras(); ok("atrás sube a la carpeta anterior", hay(".pieza", "Plantillas")); toca(".pieza", "Casos 2026"); toca(".pieza", "Audiencia"); foto("55-carpeta"); toca("[data-enlace]"); toca("dialog .fuerte"); ok("pone el enlace con el nombre del archivo", hay("#editor a", "Audiencia grabada.mp4")); foto("56-enlace", 1)
    toca("#enviar"); ok("envía lo de Drive", hasta(lambda: en("Sent", "Con Drive"), 30)); m = imap(); m.select("Sent", True); t = m.fetch(m.search(None, "SUBJECT", '"Con Drive"')[1][0].split()[-1], "(BODY.PEEK[])")[1][0][1].decode(errors="replace"); m.logout()
    ok("van los dos archivos y el enlace", t.count("Content-Disposition: attachment") == 2 and "drive.google.com/file/d/f6" in t.replace("=\r\n", "")); libre()
    ok("el pase de Drive no queda a la vista en ningún archivo", "./" not in sh(f"run-as {P} grep -rl pase-largo ."))

@paso
def avisos():
    inicio(); ok("la vigilancia queda en marcha", "Atento" in sh(f"dumpsys activity services {P}"))
    t = time.time(); llega("Audiencia reprogramada"); ok("avisa al instante con la aplicación cerrada", avisado("Audiencia reprogramada")); print(f"  tardó {time.time() - t:.1f} s")
    sh("cmd statusbar expand-notifications"); foto("23-notificacion", 2)
    ok("al tocar el aviso se abre ese correo", boton_android("Audiencia reprogramada") and unir() and hay(".encabezado h1", "Audiencia reprogramada", 15)); foto("24-desde-aviso", 1); atras(); inicio()
    sh("dumpsys battery unplug"); sh("input keyevent 26"); time.sleep(1); print(sh("dumpsys deviceidle force-idle")); time.sleep(3); llega("Con el telefono en reposo"); ok("avisa con el teléfono en reposo profundo", avisado("Con el telefono en reposo", 60))
    sh("dumpsys deviceidle unforce"); sh("dumpsys battery reset"); sh("input keyevent 224"); sh("input keyevent 82"); time.sleep(1)
    abrir(); toca("#barra [data-k=mas]"); foto("25-mas", 1); toca(".losa", "Ajustes"); foto("26-ajustes", 1); toca("[data-modo=rato]"); ok("al cambiar el modo se quita la notificación fija", hasta(lambda: "ServiceRecord" not in sh(f"dumpsys activity services {P}/.Atento"), 10)); atras(); inicio()
    time.sleep(2); sh(f"am kill {P}"); ok("Android puede cerrarla", hasta(lambda: not sh(f"pidof {P}"), 15)); llega("Revision periodica"); print(sh(f"cmd jobscheduler run -f {P} 1")); ok("la revisión periódica avisa con la aplicación cerrada del todo", avisado("Revision periodica", 60))

@paso
def actualizar():
    d = open(f"{APK}/prueba.apk", "rb").read()
    archivo = {"name": "LexBuzon.apk", "browser_download_url": "http://127.0.0.1:8099/LexBuzon.apk", "digest": "sha256:" + hashlib.sha256(d).hexdigest()}
    lista = [{"tag_name": "v9.9.9", "assets": []}]
    documento = json.dumps({"version": V, "sha256": hashlib.sha256(d).hexdigest()}).encode()
    class S(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            b = documento if "android.json" in self.path else json.dumps(lista).encode() if "lista.json" in self.path else d; self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
        def log_message(self, *a): pass
    threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", 8099), S).serve_forever, daemon=True).start()
    abrir(); toca("#barra [data-k=mas]"); toca(".losa", "Ajustes")
    if not hay("#version-nueva", V, 9): toca("#revisar-version")
    ok("encuentra la versión nueva", hay("#version-nueva", V) or "settings" in foco())
    foto("27-version"); ok("la encuentra aunque la lista de GitHub venga atrasada", js("import(new URL('../nucleo.js',location.href).href).then(m=>m.sistema('buscar_version')).then(v=>v?.version)") == V)
    lista.append({"tag_name": f"android-v{V}", "assets": [archivo]})
    if "settings" not in foco(): toca("#revisar-version")
    ok("lleva al permiso para instalar", hasta(lambda: "settings" in foco(), 10)); foto("27-permiso-instalar", 1); sh(f"appops set {P} REQUEST_INSTALL_PACKAGES allow"); time.sleep(1); atras(); ok("Android pide confirmar la actualización", boton_android("update", "actualizar", "install", seg=40))
    boton_android("update anyway", "install without scanning", seg=5)
    ok("se actualiza sola", hasta(lambda: f"versionName={V}" in sh(f"dumpsys package {P}"), 60)); time.sleep(2)
    ok("conserva la cuenta y los correos", abrir() and hay(".correo", "Certificación literal", 30)); llega("Despues de actualizar"); ok("y sigue recibiendo", hay(".correo", "Despues de actualizar", 30)); foto("28-actualizada")

@paso
def aspecto():
    toca("#barra [data-k=archivos]"); foto("29-archivos", 1); toca("#barra [data-k=mas]"); toca(".losa", "Modo claro"); foto("30-claro-mas", 1); toca("#barra [data-k=recibidos]"); foto("31-claro", 1)
    sh("settings put system accelerometer_rotation 0"); sh("settings put system user_rotation 1"); foto("32-horizontal", 3); sh("settings put system user_rotation 0"); time.sleep(2)
    sh("settings put system font_scale 1.3"); foto("33-letra-grande", 3); toca(".correo", "Certificación literal"); hay(".marco"); foto("33-letra-grande-correo", 2); toca("#contestar"); foto("33-letra-grande-contestar", 2.5); libre(); toca("#barra [data-k=mas]"); foto("33-letra-grande-mas", 1); toca("#barra [data-k=recibidos]"); sh("settings put system font_scale 1.0"); time.sleep(1.5)
    inicio(); sh(f"am force-stop {P}"); sh(f"am start -n {P}/.Principal"); foto("34-inicio", 0.25); foto("35-abriendo", 1); foto("35-abierta", 3); t = sh(f"am force-stop {P}; am start -W -n {P}/.Principal"); print(re.findall("TotalTime.*", t)); unir()
    sh("svc wifi disable; svc data disable"); time.sleep(3); ok("sin internet siguen los correos guardados", hay(".correo")); foto("36-sin-red", 2); sh("svc wifi enable; svc data enable")
    print(sh(f"dumpsys meminfo {P} | grep -E 'TOTAL PSS|TOTAL:'")); inicio()
    sh("input swipe 540 1900 540 500 200"); foto("37-icono", 1.5)

@paso
def github():
    """Una 1.0.0 con las direcciones verdaderas debe encontrar lo que esté publicado hoy."""
    adb("uninstall", P); print(adb("install", f"{APK}/publica.apk", t=180)); sh(f"am start -W -n {P}/.Principal"); time.sleep(3); unir()
    v = js("import(new URL('../nucleo.js',location.href).href).then(m=>m.sistema('buscar_version')).then(v=>v?.version||'ninguna',e=>'ERROR '+(e?.message||e))"); print("  publicada:", v)
    ok("encuentra la versión publicada en GitHub", re.fullmatch(r"\d+\.\d+\.\d+", v or "") and tuple(map(int, v.split("."))) > (1, 0, 0))

adb("wait-for-device"); sh("while [ \"$(getprop sys.boot_completed)\" != 1 ]; do sleep 1; done", 200)
for p in (9993, 9465, 8099, 8098): print(adb("reverse", f"tcp:{p}", f"tcp:{p}"))
time.sleep(20)
# Un Android recién creado actualiza los servicios de Google y al hacerlo cierra las aplicaciones abiertas: se espera a que termine.
# Sin tarjeta gráfica, dibujar 1080x2400 satura la máquina de pruebas; con menos puntos se ve la misma distribución.
sh("wm size 720x1600; wm density 280")
g, igual = "", 0
for _ in range(20):
    x = sh("pidof com.google.android.gms.persistent"); igual = igual + 1 if x and x == g else 0; g = x
    if igual >= 5: break
    time.sleep(9)
hasta(lambda: float(sh("cat /proc/loadavg").split()[0]) < 4, 240, 5); print("carga al empezar:", sh("cat /proc/loadavg"))
sin_tropiezos(); adb("logcat", "-G", "16M"); adb("logcat", "-c")
for f in pasos:
    print(f"\n── {f.__name__}", flush=True)
    muertes = lambda: sh(f"dumpsys activity exit-info {P}").count("DEPENDENCY DIED")
    antes = muertes()
    try:
        try: f()
        except Exception:
            if muertes() == antes: raise
            print("  (los servicios de Google se actualizaron y Android cerró la aplicación; se repite)"); time.sleep(15); sin_tropiezos()
            if f.__name__ != "entrada": abrir()
            f()
    except Exception as e:
        traceback.print_exc(); print("  proceso:", sh(f"pidof {P}"), "| foco:", foco()[:200], "\n", "\n".join(re.findall(r"reason=.*|description=.*|timestamp=.*", sh(f"dumpsys activity exit-info {P}")))[:900]); malos.append(f"{f.__name__}: {e}"); foto(f"falla-{f.__name__}", 0.1)
        try:
            if "Principal" not in foco(): abrir()
            libre()
        except Exception: pass
r = adb("logcat", "-d", "-v", "time"); print(re.findall(r"Interfaz lista en \d+ ms", r)); open(f"{C}/registro.txt", "w").write("\n".join(l for l in r.splitlines() if re.search(r"AndroidRuntime|lexbuzon|LexBuzon|chromium|DEBUG|lowmemory|ANR|am_", l) and not re.search(r"artd|ziparchive|StrictMode|cr_", l)))
ok("ningún cierre inesperado", not re.search(r"FATAL EXCEPTION[^\n]*\n[^\n]*" + re.escape(P), r) and f">>> {P} <<<" not in r)
print("\n" + ("\n".join(malos) or "TODO BIEN")); open(f"{C}/resultado.txt", "w").write("\n".join(malos) or "TODO BIEN"); sys.exit(bool(malos))
