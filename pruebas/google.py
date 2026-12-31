"""Google simulado para las pruebas de Drive: permiso, pases y archivos ficticios. Uso: google.py [PUERTO]
Para probar fallas: POST /prueba/estado {"negar": true, "sin_casilla": true, "retirado": true, "caduca": true}. GET /prueba/registro devuelve lo pedido."""
import base64, hashlib, http.server, json, re, sys, urllib.parse as u
P = int(sys.argv[1]) if len(sys.argv) > 1 else 8098
AMBITO = "https://www.googleapis.com/auth/drive.readonly"; G = "application/vnd.google-apps."; O = "application/vnd.openxmlformats-officedocument."
estado, codigos, llaves, pases, registro = {}, {}, set(), set(), []
def a(id, nombre, mime, padre="root", tam=None, mes=12, dia=20, quien=None, compartido=False, mio=True):
    return dict(id=id, name=nombre, mimeType=mime, parents=[padre], modifiedTime=f"2026-{mes:02}-{dia:02}T15:30:00.000Z", webViewLink=f"https://drive.google.com/file/d/{id}/view", shared=compartido, ownedByMe=mio, **({"size": str(tam)} if tam else {}), **({"permissions": quien} if quien else {}))
DUENO = [{"type": "user"}]; TODOS = DUENO + [{"type": "anyone"}]
F = [a("c1", "Casos 2026", G + "folder", dia=2), a("c2", "Plantillas", G + "folder", dia=1), a("c3", "O'Brien & Peña", G + "folder", "c1", dia=3),
     a("f1", "Contrato de arrendamiento.pdf", "application/pdf", tam=182_000, dia=30, quien=DUENO), a("f2", "Propuesta de honorarios", G + "document", dia=29, quien=TODOS, compartido=True),
     a("f3", "Control de plazos", G + "spreadsheet", dia=28, quien=DUENO), a("f4", "Poder general.docx", O + "wordprocessingml.document", "c1", tam=48_000, dia=27, quien=DUENO),
     a("f5", "Fotografía del inmueble con un nombre bastante largo para la tarjeta.jpg", "image/jpeg", "c3", tam=2_400_000, dia=26, quien=DUENO), a("f6", "Audiencia grabada.mp4", "video/mp4", "c1", tam=420_000_000, dia=25, quien=DUENO),
     a("f7", "Resolución compartida.pdf", "application/pdf", "ajeno", tam=96_000, dia=24, compartido=True, mio=False), a("f8", "Formulario de clientes", G + "form", dia=23, quien=DUENO), a("f9", "Presentación.pptx", O + "presentationml.presentation", tam=900_000, dia=22, quien=DUENO)]
F += [a(f"m{i}", f"Documento de muestra {i + 1}.pdf", "application/pdf", "c2", tam=20_000 + i, mes=11, dia=1 + i % 28, quien=DUENO) for i in range(75)]
F.append(dict(a("s1", "Atajo al contrato", G + "shortcut", "c1", dia=4), shortcutDetails={"targetId": "f1", "targetMimeType": "application/pdf"}))
def contenido(f): return (f"copia de {f['name']} ".encode() * 40_000)[:int(f.get("size", 5000))]
class S(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *x): pass
    def sale(self, codigo, datos, tipo="application/json", **cab):
        b = datos if isinstance(datos, bytes) else json.dumps(datos).encode()
        self.send_response(codigo); self.send_header("Content-Type", tipo); self.send_header("Content-Length", str(len(b)))
        for k, v in cab.items(): self.send_header(k, v)
        self.end_headers(); self.wfile.write(b)
    def error(self, codigo, razon): self.sale(codigo, {"error": {"code": codigo, "errors": [{"reason": razon}]}})
    def do_POST(self):
        c = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode(); r = u.urlparse(self.path).path
        if r == "/prueba/estado": estado.clear(); estado.update(json.loads(c)); (llaves.clear() if estado.get("caduca") else None); return self.sale(200, {})
        d = dict(u.parse_qsl(c)); registro.append({"ruta": r, **{k: v for k, v in d.items() if k in ("grant_type", "token")}})
        if r == "/revoke": pases.discard(d["token"]); return self.sale(200, {})
        if d.get("client_id") != "prueba.apps.googleusercontent.com" or d.get("client_secret") != "secreto-de-prueba": return self.sale(401, {"error": "invalid_client"})
        if d["grant_type"] == "authorization_code":
            q = codigos.pop(d.get("code"), None)
            if not q or q["redirect_uri"] != d["redirect_uri"] or base64.urlsafe_b64encode(hashlib.sha256(d["code_verifier"].encode()).digest()).decode().rstrip("=") != q["code_challenge"]: return self.sale(400, {"error": "invalid_grant"})
            pases.add("pase-largo-de-prueba"); extra = {"refresh_token": "pase-largo-de-prueba", "scope": "openid" if estado.get("sin_casilla") else f"openid {AMBITO}"}
        elif estado.get("retirado") or d.get("refresh_token") not in pases: return self.sale(400, {"error": "invalid_grant"})
        else: extra = {"scope": AMBITO}
        llave = f"llave-{len(registro)}"; llaves.add(llave); self.sale(200, {"access_token": llave, "expires_in": 3599, "token_type": "Bearer", **extra})
    def do_GET(self):
        x = u.urlparse(self.path); q = dict(u.parse_qsl(x.query)); r = x.path
        if r == "/prueba/registro": return self.sale(200, registro)
        registro.append({"ruta": r, **{k: q[k] for k in ("q", "orderBy", "pageToken", "mimeType", "scope") if k in q}})
        if r == "/o/oauth2/v2/auth":
            assert q["scope"] == AMBITO and q["code_challenge_method"] == "S256" and q["redirect_uri"].startswith("http://127.0.0.1:")
            if estado.get("negar"): fin = {"error": "access_denied"}
            else: codigos[f"codigo/{len(registro)}"] = q; fin = {"code": f"codigo/{len(registro)}"}
            return self.sale(302, b"", Location=q["redirect_uri"] + "/?" + u.urlencode({**fin, "state": q["state"]}))
        if self.headers.get("Authorization", "").removeprefix("Bearer ") not in llaves: return self.error(401, "authError")
        if r == "/drive/v3/about": return self.sale(200, {"user": {"displayName": "Ana Ejemplo", "emailAddress": "ana.ejemplo@gmail.test"}})
        if r == "/drive/v3/files":
            l = F; t = q["q"]
            for n in re.findall(r"name contains '((?:[^'\\]|\\.)*)'", t): l = [f for f in l if re.sub(r"\\(.)", r"\1", n).lower() in f["name"].lower()]
            if m := re.search(r"'([^']+)' in parents", t): l = [f for f in l if m[1] in f["parents"]]
            if "sharedWithMe" in t: l = [f for f in l if not f["ownedByMe"]]
            if "mimeType !=" in t: l = [f for f in l if not f["mimeType"].endswith(".folder")]
            l = sorted(l, key=lambda f: (f["mimeType"] != G + "folder" if "folder" in q["orderBy"] else 0, f["name"].lower() if "name" in q["orderBy"] else "", [-ord(c) for c in f["modifiedTime"]]))
            i = int(q.get("pageToken", 0)); n = int(q["pageSize"]); return self.sale(200, {"files": l[i:i + n], **({"nextPageToken": str(i + n)} if len(l) > i + n else {})})
        if m := re.fullmatch(r"/drive/v3/files/([^/]+)(/export)?", r):
            f = next((f for f in F if f["id"] == m[1]), None)
            if not f: return self.error(404, "notFound")
            if m[2]: return self.sale(200, b"%PDF-1.4 " + b"g" * 30_000, q["mimeType"])
            if f["mimeType"].startswith(G): return self.error(403, "fileNotDownloadable")
            if int(f["size"]) > 50_000_000: self.send_response(200); self.send_header("Content-Length", f["size"]); self.end_headers(); self.close_connection = True; return
            return self.sale(200, contenido(f), f["mimeType"])
        self.error(404, "notFound")
if __name__ == "__main__":
    print("google simulado", P, flush=True); http.server.ThreadingHTTPServer(("127.0.0.1", P), S).serve_forever()
