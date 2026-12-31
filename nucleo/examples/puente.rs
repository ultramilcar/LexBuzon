//! Solo para pruebas: sirve la interfaz en http://127.0.0.1:8787 con el mismo motor que usa el programa de Windows.
use nucleo::{Aviso, Buzones, Claves};
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Condvar, Mutex}, time::Duration};

struct EnArchivo(PathBuf);
impl EnArchivo {
    fn todo(&self) -> HashMap<String, String> { std::fs::read(&self.0).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
}
impl Claves for EnArchivo {
    fn leer(&self, c: &str) -> Option<String> { self.todo().get(c).cloned() }
    fn guardar(&self, c: &str, k: &str) -> Result<(), String> { let mut t = self.todo(); t.insert(c.into(), k.into()); std::fs::write(&self.0, json!(t).to_string()).map_err(|e| e.to_string()) }
    fn borrar(&self, c: &str) { let mut t = self.todo(); t.remove(c); let _ = std::fs::write(&self.0, json!(t).to_string()); }
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("carpeta de datos"));
    std::fs::create_dir_all(&dir).unwrap();
    let avisos: Arc<(Mutex<Vec<Value>>, Condvar)> = Arc::default();
    let a = avisos.clone();
    let b = Arc::new(Buzones::abrir(dir.clone(), Box::new(EnArchivo(dir.join("claves.json"))), Box::new(move |x| {
        let v = match x {
            Aviso::Despierta => return,
            Aviso::Cambio { cuenta } => json!({"tipo": "cambio", "cuenta": cuenta}),
            Aviso::Nuevo { cuenta, correos } => json!({"tipo": "nuevo", "cuenta": cuenta, "correos": correos}),
        };
        a.0.lock().unwrap().push(v);
        a.1.notify_all();
    })).unwrap());
    let s = Arc::new(tiny_http::Server::http("127.0.0.1:8787").unwrap());
    println!("listo");
    for _ in 0..12 {
        let (s, b, avisos, dir) = (s.clone(), b.clone(), avisos.clone(), dir.clone());
        std::thread::spawn(move || loop {
            let mut r = s.recv().unwrap();
            let url = r.url().split('?').next().unwrap().to_string();
            let partes: Vec<&str> = url.trim_start_matches('/').split('/').collect();
            let mut t = String::new();
            r.as_reader().read_to_string(&mut t).unwrap();
            let v: Value = serde_json::from_str(&t).unwrap_or_default();
            let sale = match partes[0] {
                "orden" => b.orden(partes[1], &v),
                "sistema" => sistema(&b, &dir, partes[1], &v),
                "avisos" => {
                    let n: usize = partes[1].parse().unwrap();
                    let g = avisos.0.lock().unwrap();
                    let (g, _) = avisos.1.wait_timeout_while(g, Duration::from_secs(20), |l| l.len() <= n).unwrap();
                    Ok(json!({"n": g.len(), "avisos": g[n.min(g.len())..]}))
                }
                _ => {
                    let f = PathBuf::from("ui").join(if url == "/" { "index.html" } else { &url[1..] });
                    let tipo = match f.extension().and_then(|x| x.to_str()) { Some("js") => "text/javascript", Some("css") => "text/css", Some("html") => "text/html", Some("svg") => "image/svg+xml", Some("png") => "image/png", _ => "application/octet-stream" };
                    let csp = serde_json::from_slice::<Value>(&std::fs::read("src-tauri/tauri.conf.json").unwrap()).unwrap()["app"]["security"]["csp"].as_str().unwrap().replace("ipc:", "'self'");
                    match std::fs::read(&f) {
                        Ok(d) => {
                            let h = |k: &str, v: &str| tiny_http::Header::from_bytes(k, v).unwrap();
                            let _ = r.respond(tiny_http::Response::from_data(d).with_header(h("Content-Type", tipo)).with_header(h("Content-Security-Policy", &csp)).with_header(h("Cache-Control", "no-store")));
                        }
                        Err(_) => drop(r.respond(tiny_http::Response::empty(404))),
                    }
                    continue;
                }
            };
            let (c, j) = match sale { Ok(v) => (200, v), Err(e) => (400, json!(e)) };
            let _ = r.respond(tiny_http::Response::from_string(j.to_string()).with_status_code(c));
        });
    }
    loop { std::thread::park(); }
}

/// Remedo de lo que en Windows hacen las ventanas del sistema.
fn sistema(b: &Buzones, dir: &std::path::Path, que: &str, v: &Value) -> Result<Value, String> {
    match que {
        "version" => Ok(json!("de prueba")),
        "buscar_version" => Ok(Value::Null),
        "modo_avisos" => Ok(json!("rato")),
        "elegir_adjuntos" => {
            let f = dir.join("Escrito de prueba.pdf");
            std::fs::write(&f, vec![b'x'; 48_000]).unwrap();
            Ok(json!([b.anexar(f).unwrap()]))
        }
        "documento" => Ok(json!(b.documento(v, "1.0.0")?.0)),
        "exportar" => {
            let (html, nombre) = b.documento(v, "1.0.0")?;
            std::fs::write(dir.join("documento.html"), html).unwrap();
            std::fs::write(dir.join("documento.eml"), b.crudo(v)?).unwrap();
            Ok(json!(nombre))
        }
        "guardar_adjunto" | "abrir_adjunto" => { let a = b.adjunto(v)?; std::fs::write(dir.join("adjunto"), a.datos).unwrap(); Ok(json!(a.nombre)) }
        "abrir_enlace" => {
            let e = v["enlace"].as_str().unwrap().to_string();
            std::fs::write(dir.join("enlace"), &e).unwrap();
            // El permiso de Drive lo da un navegador; aquí se sigue el camino del Google simulado.
            if e.starts_with("http://127.0.0.1:") {
                std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(900)); let _ = ureq::get(&e).call(); });
            }
            Ok(Value::Null)
        }
        _ => Ok(Value::Null),
    }
}
