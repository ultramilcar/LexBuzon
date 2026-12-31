import json, time, urllib.request, websocket
l = json.load(urllib.request.urlopen("http://127.0.0.1:9222/json")); print([x["url"] for x in l])
w = websocket.create_connection([x for x in l if x["type"] == "page"][0]["webSocketDebuggerUrl"], suppress_origin=True, timeout=60)
def js(e):
    w.send(json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": e, "returnByValue": True, "awaitPromise": True}}))
    while True:
        r = json.loads(w.recv())
        if r.get("id") == 1: return r["result"]
for q in ("version", "buscar_version"):
    print(q, json.dumps(js(f"import('/nucleo.js').then(m=>m.sistema('{q}')).then(v=>JSON.stringify(v),e=>'ERROR '+e)"), ensure_ascii=False))
try: print("actualizar", js("import('/nucleo.js').then(m=>m.sistema('actualizar')).then(v=>JSON.stringify(v),e=>'ERROR '+e)"))
except Exception as e: print("actualizar: se cerró para instalar", type(e).__name__)
