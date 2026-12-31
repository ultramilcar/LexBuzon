"""Comprueba que Google reconoce el permiso de Drive (DRIVE_ID y DRIVE_SECRETO) antes de publicar. Nunca muestra los datos."""
import json, os, sys, urllib.error, urllib.parse, urllib.request
i, s = os.environ.get("DRIVE_ID", "").strip(), os.environ.get("DRIVE_SECRETO", "").strip()
def no(t): print(f"::warning::{t}"); sys.exit(0)
if not i or not s: no("Faltan los secretos DRIVE_ID y DRIVE_SECRETO.")
if not i.endswith(".apps.googleusercontent.com"): no("DRIVE_ID no es un ID de cliente de Google" + (": parece que los dos datos están cambiados." if s.endswith(".apps.googleusercontent.com") else "."))
# Con un código inventado, Google contesta invalid_grant si reconoce el permiso, o invalid_client si algún dato está mal.
d = urllib.parse.urlencode(dict(client_id=i, client_secret=s, code="comprobacion", code_verifier="x" * 50, grant_type="authorization_code", redirect_uri="http://127.0.0.1:1")).encode()
try: r = json.load(urllib.request.urlopen("https://oauth2.googleapis.com/token", d, timeout=30))
except urllib.error.HTTPError as e: r = json.loads(e.read() or b"{}")
print("Google contesta:", r.get("error"))
if r.get("error") != "invalid_grant": no("Google no reconoce el permiso de Drive: revise los secretos DRIVE_ID y DRIVE_SECRETO.")
print("El permiso de Drive es válido.")
with open(os.environ["GITHUB_OUTPUT"], "a") as f: f.write("con_drive=si\n")
