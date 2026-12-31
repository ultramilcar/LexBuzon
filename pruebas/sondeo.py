"""Recorre LexBuzon en un Android virtual, con toques reales y un servidor de correo de prueba. Uso: telefono.py CARPETA"""
import hashlib, http.server, imaplib, json, os, re, ssl, subprocess, sys, threading, time, traceback, urllib.request
import websocket
C = sys.argv[1]; os.makedirs(C, exist_ok=True); P = "com.bernardofunes.lexbuzon"; malos = []
APK = "android/salida"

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
def desliza(t, a_la_derecha):
    q = f"{BUSCA}('.riel',{json.dumps(t)})"
    js(f"{q}.scrollIntoView({{block:'center'}})"); time.sleep(0.4)
    x0, x1, y = js(f"(e=>{{const r=e.getBoundingClientRect(),d=devicePixelRatio;return [(r.left+40)*d,(r.right-40)*d,(r.top+r.height/2)*d]}})({q})")
    if not a_la_derecha: x0, x1 = x1, x0
    sh(f"input swipe {x0:.0f} {y:.0f} {x1:.0f} {y:.0f} 350"); time.sleep(0.8)
def escribe(t): sh("input text '" + t.replace(" ", "%s") + "'"); time.sleep(0.4)
atras = lambda: (sh("input keyevent 4"), time.sleep(0.8))
def sin_teclado():
    if "mInputShown=true" in sh("dumpsys input_method"): atras()
def libre():
    """Vuelve a Recibidos descartando lo que esté a medias."""
    for _ in range(10):
        r = js("(()=>{const d=document.querySelector('dialog[open]');if(d){([...d.querySelectorAll('button')].find(b=>b.textContent.includes('Descartar'))||d.querySelector('button[value=\"\"]')||d).click();return false}return !document.querySelector('#barra').hidden&&!!document.querySelector('#barra [data-k=recibidos].activo')&&document.querySelectorAll('#pantallas>.pantalla:not([hidden]):not(.se-va)').length===1&&document.querySelector('.eleccion')?.hidden!==false&&!document.querySelector('.pantalla:not([hidden]) [data-atras]')})()")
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


adb("wait-for-device"); sh("while [ \"$(getprop sys.boot_completed)\" != 1 ]; do sleep 1; done", 200)
for p in (9993, 9465, 8099): print(adb("reverse", f"tcp:{p}", f"tcp:{p}"))
time.sleep(20)
# Un Android recién creado actualiza los servicios de Google y al hacerlo cierra las aplicaciones abiertas: se espera a que termine.
g, igual = "", 0
for _ in range(20):
    x = sh("pidof com.google.android.gms.persistent"); igual = igual + 1 if x and x == g else 0; g = x
    if igual >= 5: break
    time.sleep(9)
sin_tropiezos(); adb("logcat", "-G", "16M"); adb("logcat", "-c")

print("root:", adb("root")); time.sleep(4); adb("wait-for-device")
for p in (9993, 9465): adb("reverse", f"tcp:{p}", f"tcp:{p}")
print(adb("install", "-r", f"{APK}/prueba.apk", t=180)); sh("rm -f /data/anr/*")
sh(f"am start -W -n {P}/.Principal"); time.sleep(3); sin_tropiezos(); unir(); hay("form")
pid = sh(f"pidof {P}").split()[0]; vivo = True
def vigila():
    while vivo: sh(f"kill -3 {pid}"); time.sleep(0.7)
threading.Thread(target=vigila, daemon=True).start()
for v in range(8):
    t0 = time.time(); toca("[name=nombre]"); a = time.time() - t0
    t0 = time.time(); r = js("innerHeight"); b = time.time() - t0
    t0 = time.time(); escribe("Ana"); c = time.time() - t0
    t0 = time.time(); r2 = js("document.querySelector('[name=nombre]').value"); d = time.time() - t0
    print(f"vuelta {v}: tocar {a:.1f} medir {b:.2f} escribir {c:.1f} leer {d:.2f} alto {r} valor {r2} carga {sh('cat /proc/loadavg')}", flush=True)
    sin_teclado(); time.sleep(1.5)
vivo = False; time.sleep(2)
x = sh("cat /data/anr/*", 120); open(f"{C}/pilas.txt", "w").write(x)
import collections
q = collections.Counter()
for m in re.finditer(r'"main" prio=.*?\n\n', x, re.S):
    l = [y.strip() for y in m[0].splitlines() if re.match(r"\s+(at|native:)", y)]
    q["\n   ".join(l[:14])] += 1
for k, n in q.most_common(12): print(n, "veces:\n  ", k, "\n")
print(sh(f"dumpsys gfxinfo {P} | head -40")); foto("fin")
