//! Google Drive sin programas de Google: se consulta directo y solo con permiso de lectura.
//! El usuario da el permiso en su propio navegador; aquí llega un pase que se guarda en el lugar seguro de las contraseñas.
use crate::{mensaje, red, Compartido};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{atomic::{AtomicU64, Ordering::SeqCst}, Arc, Mutex},
    time::{Duration, Instant},
};

const PERMISO: &str = "https://www.googleapis.com/auth/drive.readonly";
const PASE: &str = "google-drive";
/// Lo que cabe adjuntar en un correo.
const TOPE: u64 = 36 << 20;
const DE_GOOGLE: &str = "application/vnd.google-apps.";
const CAMPOS: &str = "nextPageToken,files(id,name,mimeType,size,modifiedTime,webViewLink,shared,ownedByMe,permissions(type),shortcutDetails(targetId,targetMimeType))";

struct Espera {
    oyente: TcpListener,
    estado: String,
    prueba: String,
    regreso: String,
}
pub struct Drive {
    dir: PathBuf,
    comun: Arc<Compartido>,
    llave: Mutex<Option<(String, Instant)>>,
    espera: Mutex<Option<Espera>>,
    turno: AtomicU64,
    cuenta: AtomicU64,
}

/// En las pruebas, un Google simulado en esta misma máquina. Ninguna otra dirección se acepta.
fn simulado() -> Option<String> {
    std::env::var("LEXBUZON_GOOGLE").ok().or(option_env!("LEXBUZON_GOOGLE").map(Into::into)).filter(|u| u.starts_with("http://127.0.0.1:"))
}
fn sitio(real: &str, ruta: &str) -> String {
    simulado().unwrap_or_else(|| real.into()) + ruta
}
/// Identificación del permiso creado en Google. Se incluye al construir el programa.
fn identificacion() -> Option<(String, String)> {
    if simulado().is_some() {
        return Some(("prueba.apps.googleusercontent.com".into(), "secreto-de-prueba".into()));
    }
    let (a, b) = (option_env!("DRIVE_ID")?.trim(), option_env!("DRIVE_SECRETO")?.trim());
    (!a.is_empty() && !b.is_empty()).then(|| (a.into(), b.into()))
}
fn azar(n: usize) -> Result<String, String> {
    let mut b = vec![0; n];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}
fn codificar(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn decodificar(s: &str) -> String {
    let b = s.as_bytes();
    let (mut r, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => { r.push(x); i += 2; }
            (b'+', _) => r.push(b' '),
            (x, _) => r.push(x),
        }
        i += 1;
    }
    String::from_utf8_lossy(&r).into_owned()
}
fn sin_red(_: ureq::Error) -> String {
    "No se pudo hablar con Google. Revise su conexión a internet.".into()
}
/// Motivo del rechazo, en palabras del usuario.
fn motivo(codigo: u16, v: &Value) -> String {
    let razon = v["error"]["errors"][0]["reason"].as_str().or(v["error"].as_str()).unwrap_or_default();
    match (codigo, razon) {
        (_, "accessNotConfigured") => "Falta activar la API de Google Drive en el permiso que creó en Google.".into(),
        (_, "cannotDownloadFile" | "cannotExportFile" | "fileNotDownloadable") => "Google no permite copiar ese archivo. Use el enlace.".into(),
        (_, "exportSizeLimitExceeded") => "Ese documento es muy grande para convertirlo. Use el enlace.".into(),
        (404, _) => "Ese archivo ya no está en Drive.".into(),
        (429, _) | (_, "userRateLimitExceeded" | "rateLimitExceeded") => "Google pidió esperar un momento. Intente de nuevo.".into(),
        _ => format!("Google respondió con un error ({codigo})."),
    }
}

fn tipo(mime: &str) -> &'static str {
    match mime {
        "application/vnd.google-apps.folder" => "carpeta",
        "application/pdf" => "pdf",
        "application/vnd.google-apps.document" | "application/msword" | "application/rtf" => "documento",
        "application/vnd.google-apps.spreadsheet" | "application/vnd.ms-excel" | "text/csv" => "hoja",
        "application/vnd.google-apps.presentation" | "application/vnd.ms-powerpoint" => "presentacion",
        m if m.contains("wordprocessingml") => "documento",
        m if m.contains("spreadsheetml") => "hoja",
        m if m.contains("presentationml") => "presentacion",
        m if m.starts_with("image/") || m.ends_with(".photo") || m.ends_with(".drawing") => "imagen",
        m if m.starts_with("video/") || m.starts_with("audio/") => "medio",
        _ => "archivo",
    }
}
/// En qué se convierte un documento propio de Google: (formato, extensión).
fn conversion(mime: &str, como: &str) -> Option<(&'static str, &'static str)> {
    Some(match (mime.strip_prefix(DE_GOOGLE)?, como) {
        ("document", "office") => ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", "docx"),
        ("spreadsheet", "office") => ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "xlsx"),
        ("presentation", "office") => ("application/vnd.openxmlformats-officedocument.presentationml.presentation", "pptx"),
        ("document" | "spreadsheet" | "presentation" | "drawing", _) => ("application/pdf", "pdf"),
        _ => return None,
    })
}

const REGRESO: &str = r##"<!DOCTYPE html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>LexBuzon</title>
<style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:linear-gradient(#11212d,#06141b 60%);color:#ccd0cf;font:16px/1.5 Poppins,'Segoe UI',Roboto,sans-serif}main{max-width:340px;padding:32px;text-align:center}h1{font:400 26px Helvetica,Arial,sans-serif;margin:0 0 8px}p{margin:0;color:#9ba8ab}a{display:block;margin-top:26px;padding:15px;border-radius:16px;background:#ccd0cf;color:#06141b;text-decoration:none}</style>
<main><h1>TITULO</h1><p>TEXTO</p>BOTON</main></html>"##;

fn contestar(mut c: TcpStream, codigo: &str, titulo: &str, texto: &str) {
    let boton = if cfg!(target_os = "android") { r#"<a href="intent://volver#Intent;scheme=lexbuzon;package=com.bernardofunes.lexbuzon;end">Volver a LexBuzon</a>"# } else { "" };
    let h = REGRESO.replace("TITULO", titulo).replace("TEXTO", texto).replace("BOTON", boton);
    let _ = write!(c, "HTTP/1.1 {codigo}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{h}", h.len());
    let _ = c.flush();
}
/// Primera línea de la petición: solo interesa la dirección.
fn direccion(c: &mut TcpStream) -> Option<String> {
    c.set_nonblocking(false).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut b = vec![];
    let mut x = [0; 2048];
    while b.len() < 16_384 && !b.windows(4).any(|w| w == b"\r\n\r\n") {
        match c.read(&mut x) {
            Ok(n) if n > 0 => b.extend_from_slice(&x[..n]),
            _ => break,
        }
    }
    let t = String::from_utf8_lossy(&b);
    let mut l = t.lines().next()?.split(' ');
    (l.next()? == "GET").then(|| l.next().map(Into::into))?
}

impl Drive {
    pub fn abrir(dir: &Path, comun: Arc<Compartido>) -> Drive {
        let dir = dir.join("drive");
        // Las copias bajadas para adjuntar no se acumulan.
        let _ = std::fs::remove_dir_all(dir.join("copias"));
        Drive { dir, comun, llave: Mutex::default(), espera: Mutex::default(), turno: AtomicU64::new(0), cuenta: AtomicU64::new(0) }
    }

    pub fn estado(&self) -> Value {
        let quien: Value = std::fs::read(self.dir.join("cuenta.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        json!({"disponible": identificacion().is_some(), "conectado": identificacion().is_some() && self.comun.claves.leer(PASE).is_some(), "correo": quien["correo"], "nombre": quien["nombre"]})
    }

    /// Prepara el regreso y devuelve la dirección que se abre en el navegador.
    pub fn conectar(&self) -> Result<Value, String> {
        let (id, _) = identificacion().ok_or("Esta versión no trae el permiso de Drive.")?;
        let oyente = TcpListener::bind("127.0.0.1:0").and_then(|o| o.set_nonblocking(true).map(|_| o)).map_err(|e| format!("No se pudo preparar la conexión: {e}"))?;
        let regreso = format!("http://127.0.0.1:{}", oyente.local_addr().map_err(|e| e.to_string())?.port());
        let (prueba, estado) = (azar(48)?, azar(18)?);
        let reto = URL_SAFE_NO_PAD.encode(Sha256::digest(prueba.as_bytes()));
        let datos = [("client_id", id.as_str()), ("redirect_uri", &regreso), ("response_type", "code"), ("scope", PERMISO), ("code_challenge", &reto), ("code_challenge_method", "S256"), ("state", &estado), ("access_type", "offline"), ("prompt", "consent"), ("hl", "es")];
        let enlace = sitio("https://accounts.google.com", "/o/oauth2/v2/auth?") + &datos.map(|(k, v)| format!("{k}={}", codificar(v))).join("&");
        *self.espera.lock().unwrap() = Some(Espera { oyente, estado, prueba, regreso });
        Ok(json!({"enlace": enlace}))
    }
    pub fn cancelar(&self) {
        self.turno.fetch_add(1, SeqCst);
        *self.espera.lock().unwrap() = None;
    }

    /// Espera a que el usuario acepte en el navegador, hasta diez minutos.
    pub fn esperar(&self) -> Result<Value, String> {
        let e = self.espera.lock().unwrap().take().ok_or("La conexión ya no está en espera.")?;
        let turno = self.turno.fetch_add(1, SeqCst) + 1;
        let hasta = Instant::now() + Duration::from_secs(600);
        let codigo = loop {
            if self.turno.load(SeqCst) != turno {
                return Err("Conexión cancelada.".into());
            }
            if Instant::now() > hasta {
                return Err("Pasó mucho tiempo sin respuesta. Intente de nuevo.".into());
            }
            let Ok((mut c, _)) = e.oyente.accept() else {
                std::thread::sleep(Duration::from_millis(120));
                continue;
            };
            let Some(u) = direccion(&mut c) else { continue };
            let datos: Vec<(String, String)> = u.split_once('?').map(|x| x.1).unwrap_or_default().split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.into(), decodificar(v))).collect();
            let dato = |k: &str| datos.iter().find(|x| x.0 == k).map(|x| x.1.clone());
            // Cualquier otra página o programa que toque esta puerta no trae la contraseña de esta conexión.
            if dato("state").as_deref() != Some(&e.estado) {
                contestar(c, "404 Not Found", "Nada por aquí", "");
                continue;
            }
            match dato("code") {
                Some(x) => {
                    contestar(c, "200 OK", "Listo", "Ya puede cerrar esta página y volver a LexBuzon.");
                    break x;
                }
                None => {
                    contestar(c, "200 OK", "No se dio el permiso", "Puede cerrar esta página y volver a LexBuzon.");
                    return Err("No se dio el permiso en Google.".into());
                }
            }
        };
        let (id, secreto) = identificacion().ok_or("Esta versión no trae el permiso de Drive.")?;
        // Con el navegador al frente, el teléfono puede cortar un momento la conexión de la aplicación.
        let mut intento = 0;
        let (n, v) = loop {
            match self.pase(&[("code", &codigo), ("client_id", &id), ("client_secret", &secreto), ("code_verifier", &e.prueba), ("grant_type", "authorization_code"), ("redirect_uri", &e.regreso)]) {
                Ok(x) => break x,
                Err(m) if intento >= 5 => return Err(m),
                Err(_) => { intento += 1; std::thread::sleep(Duration::from_secs(2)); }
            }
        };
        if n != 200 {
            return Err(match v["error"].as_str() {
                Some("invalid_client") => "Google no reconoce el permiso. Revise que los dos datos se copiaron completos.".into(),
                _ => motivo(n, &v),
            });
        }
        if !v["scope"].as_str().is_some_and(|s| s.split(' ').any(|x| x == PERMISO)) {
            return Err("Faltó marcar la casilla para ver los archivos de Drive. Conecte de nuevo y márquela.".into());
        }
        let largo = v["refresh_token"].as_str().ok_or("Google no entregó el pase. Intente de nuevo.")?;
        self.comun.claves.guardar(PASE, largo)?;
        self.recordar(&v);
        let q = self.pedir(&sitio("https://www.googleapis.com", "/drive/v3/about?fields=user(displayName,emailAddress)")).inspect_err(|_| self.olvidar())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        crate::escribir(&self.dir.join("cuenta.json"), &json!({"correo": q["user"]["emailAddress"], "nombre": q["user"]["displayName"]}))?;
        Ok(self.estado())
    }

    fn olvidar(&self) {
        self.comun.claves.borrar(PASE);
        *self.llave.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
    /// Quita el permiso aquí y también en Google.
    pub fn desconectar(&self) {
        if let Some(p) = self.comun.claves.leer(PASE) {
            let _ = red::agente(Duration::from_secs(12)).post(sitio("https://oauth2.googleapis.com", "/revoke")).send_form([("token", p.as_str())]);
        }
        self.olvidar();
    }

    fn pase(&self, datos: &[(&str, &str)]) -> Result<(u16, Value), String> {
        let mut r = red::agente(Duration::from_secs(25)).post(sitio("https://oauth2.googleapis.com", "/token")).send_form(datos.iter().copied()).map_err(sin_red)?;
        let n = r.status().as_u16();
        Ok((n, serde_json::from_str(&r.body_mut().read_to_string().map_err(sin_red)?).unwrap_or_default()))
    }
    fn recordar(&self, v: &Value) -> String {
        let t = v["access_token"].as_str().unwrap_or_default().to_string();
        *self.llave.lock().unwrap() = Some((t.clone(), Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(90))));
        t
    }
    /// Llave de una hora; se renueva sola con el pase guardado.
    fn llave(&self, nueva: bool) -> Result<String, String> {
        if let (false, Some((t, hasta))) = (nueva, self.llave.lock().unwrap().clone()) {
            if Instant::now() < hasta {
                return Ok(t);
            }
        }
        let (id, secreto) = identificacion().ok_or("Esta versión no trae el permiso de Drive.")?;
        let p = self.comun.claves.leer(PASE).ok_or("Drive no está conectado.")?;
        let (n, v) = self.pase(&[("client_id", &id), ("client_secret", &secreto), ("refresh_token", &p), ("grant_type", "refresh_token")])?;
        if v["error"] == "invalid_grant" {
            self.olvidar();
            return Err("Google retiró el permiso. Conecte Drive de nuevo.".into());
        }
        if n != 200 {
            return Err(motivo(n, &v));
        }
        Ok(self.recordar(&v))
    }
    fn responder(&self, url: &str, tiempo: u64) -> Result<ureq::http::Response<ureq::Body>, String> {
        for nueva in [false, true] {
            let r = red::agente(Duration::from_secs(tiempo)).get(url).header("Authorization", format!("Bearer {}", self.llave(nueva)?)).call().map_err(sin_red)?;
            if r.status().as_u16() != 401 {
                return Ok(r);
            }
        }
        Err("Google no aceptó la conexión. Conecte Drive de nuevo.".into())
    }
    fn pedir(&self, url: &str) -> Result<Value, String> {
        let mut r = self.responder(url, 30)?;
        let n = r.status().as_u16();
        let v: Value = serde_json::from_str(&r.body_mut().read_to_string().map_err(sin_red)?).unwrap_or_default();
        if n == 200 { Ok(v) } else { Err(motivo(n, &v)) }
    }

    /// `seccion`: recientes, unidad o compartidos. `carpeta` y `busca` mandan sobre la sección.
    pub fn lista(&self, v: &Value) -> Result<Value, String> {
        let dato = |k: &str| v[k].as_str().map(str::trim).unwrap_or_default();
        let comillas = |s: &str| s.replace('\\', "\\\\").replace('\'', "\\'");
        let (q, orden) = if !dato("busca").is_empty() {
            (dato("busca").split_whitespace().map(|p| format!("name contains '{}'", comillas(p))).collect::<Vec<_>>().join(" and "), "folder,recency desc")
        } else if !dato("carpeta").is_empty() {
            (format!("'{}' in parents", comillas(dato("carpeta"))), "folder,name_natural")
        } else {
            match dato("seccion") {
                "unidad" => ("'root' in parents".into(), "folder,name_natural"),
                "compartidos" => ("sharedWithMe".into(), "folder,recency desc"),
                _ => (format!("mimeType != '{DE_GOOGLE}folder'"), "recency desc"),
            }
        };
        let mut u = sitio("https://www.googleapis.com", "/drive/v3/files?pageSize=60&supportsAllDrives=true&includeItemsFromAllDrives=true");
        for (k, x) in [("q", format!("{q} and trashed = false").as_str()), ("orderBy", orden), ("fields", CAMPOS), ("pageToken", dato("pagina"))] {
            if !x.is_empty() {
                u += &format!("&{k}={}", codificar(x));
            }
        }
        let r = self.pedir(&u)?;
        let l: Vec<Value> = r["files"].as_array().into_iter().flatten().map(|f| {
            let atajo = f["shortcutDetails"]["targetId"].is_string();
            let (id, mime) = if atajo { (&f["shortcutDetails"]["targetId"], &f["shortcutDetails"]["targetMimeType"]) } else { (&f["id"], &f["mimeType"]) };
            let mime = mime.as_str().unwrap_or_default();
            let abierto = f["permissions"].as_array().is_some_and(|p| p.iter().any(|x| x["type"] == "anyone"));
            json!({
                "id": id, "nombre": mensaje::limpiar(f["name"].as_str().unwrap_or("Sin nombre")), "mime": mime, "tipo": tipo(mime),
                "de_google": mime.starts_with(DE_GOOGLE), "adjuntable": !mime.starts_with(DE_GOOGLE) || conversion(mime, "pdf").is_some(),
                "tam": f["size"].as_str().and_then(|s| s.parse::<u64>().ok()),
                "fecha": f["modifiedTime"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.timestamp()),
                "enlace": f["webViewLink"].as_str().filter(|u| u.starts_with("https://")),
                // Quién podría abrir el enlace, hasta donde Google lo dice.
                "acceso": if abierto { "todos" } else if f["shared"] == true { "algunos" } else { "nadie" },
            })
        }).collect();
        Ok(json!({"archivos": l, "sigue": r["nextPageToken"]}))
    }

    /// Baja una copia para adjuntarla y devuelve dónde quedó.
    pub fn traer(&self, v: &Value) -> Result<PathBuf, String> {
        let dato = |k: &str| v[k].as_str().unwrap_or_default();
        let (id, mime) = (codificar(dato("id")), dato("mime"));
        let mut nombre = mensaje::nombre_de_archivo(dato("nombre"));
        let ruta = if mime.starts_with(DE_GOOGLE) {
            let (formato, ext) = conversion(mime, dato("como")).ok_or("Ese tipo de archivo de Google no se puede adjuntar. Use el enlace.")?;
            if !nombre.to_lowercase().ends_with(&format!(".{ext}")) {
                nombre = format!("{nombre}.{ext}");
            }
            format!("/drive/v3/files/{id}/export?mimeType={}", codificar(formato))
        } else {
            format!("/drive/v3/files/{id}?alt=media&supportsAllDrives=true")
        };
        let mut r = self.responder(&sitio("https://www.googleapis.com", &ruta), 600)?;
        let n = r.status().as_u16();
        if n != 200 {
            return Err(motivo(n, &serde_json::from_str(&r.body_mut().read_to_string().unwrap_or_default()).unwrap_or_default()));
        }
        let muy_grande = || format!("“{nombre}” pesa más de 36 MB y no cabe en un correo. Use el enlace.");
        if r.headers().get("content-length").and_then(|l| l.to_str().ok()?.parse::<u64>().ok()).is_some_and(|l| l > TOPE) {
            return Err(muy_grande());
        }
        let dir = self.dir.join("copias").join(self.cuenta.fetch_add(1, SeqCst).to_string());
        std::fs::create_dir_all(&dir).map_err(|e| format!("No se pudo guardar la copia: {e}"))?;
        let destino = dir.join(&nombre);
        let mut f = std::fs::File::create(&destino).map_err(|e| format!("No se pudo guardar la copia: {e}"))?;
        let bajado = std::io::copy(&mut r.body_mut().with_config().limit(u64::MAX).reader().take(TOPE + 1), &mut f);
        drop(f);
        match bajado {
            Ok(x) if x <= TOPE => Ok(destino),
            Ok(_) => { let _ = std::fs::remove_dir_all(dir); Err(muy_grande()) }
            Err(_) => { let _ = std::fs::remove_dir_all(dir); Err("La copia no terminó de bajar. Intente de nuevo.".into()) }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn va_y_vuelve() {
        let t = "Peña & Cía. 100% + “uno”/dos";
        assert_eq!(decodificar(&codificar(t)), t);
        assert_eq!(decodificar("a+b%20c%zz%4"), "a b c%zz%4");
    }
    #[test]
    fn convierte_los_de_google() {
        assert_eq!(conversion("application/vnd.google-apps.document", "office").unwrap().1, "docx");
        assert_eq!(conversion("application/vnd.google-apps.spreadsheet", "pdf").unwrap().1, "pdf");
        assert!(conversion("application/vnd.google-apps.form", "pdf").is_none());
        assert!(conversion("application/pdf", "pdf").is_none());
    }
}
