//! Drive contra el Google simulado: `LEXBUZON_GOOGLE=http://127.0.0.1:8098 cargo test -p nucleo --test drive` con pruebas/google.py en marcha.
use nucleo::{Buzones, Claves};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{Arc, Mutex}};

#[derive(Clone, Default)]
struct Caja(Arc<Mutex<HashMap<String, String>>>);
impl Claves for Caja {
    fn leer(&self, c: &str) -> Option<String> { self.0.lock().unwrap().get(c).cloned() }
    fn guardar(&self, c: &str, k: &str) -> Result<(), String> { self.0.lock().unwrap().insert(c.into(), k.into()); Ok(()) }
    fn borrar(&self, c: &str) { self.0.lock().unwrap().remove(c); }
}

#[test]
fn drive() {
    let Ok(google) = std::env::var("LEXBUZON_GOOGLE") else { return };
    let dir = std::env::temp_dir().join(format!("lexbuzon-drive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let caja = Caja::default();
    let abrir = || Arc::new(Buzones::abrir(dir.clone(), Box::new(caja.clone()), Box::new(|_| {})).unwrap());
    let b = abrir();
    let estado = |v: Value| drop(ureq::post(format!("{google}/prueba/estado")).send(v.to_string()).unwrap());
    let registro = || serde_json::from_str::<Value>(&ureq::get(format!("{google}/prueba/registro")).call().unwrap().body_mut().read_to_string().unwrap()).unwrap();
    let hacer = |b: &Buzones, q: &str, v: Value| b.orden(q, &v);
    // Lo que haría el navegador del usuario: abrir la dirección y seguir el regreso.
    let conectar = |b: &Arc<Buzones>| {
        let enlace = hacer(b, "drive_conectar", json!({})).unwrap()["enlace"].as_str().unwrap().to_string();
        let c = b.clone();
        let h = std::thread::spawn(move || c.orden("drive_esperar", &json!({})));
        std::thread::sleep(std::time::Duration::from_millis(300));
        // Un programa cualquiera que toque la puerta no la abre.
        let regreso = enlace.split("redirect_uri=").nth(1).unwrap().split('&').next().unwrap().replace("%3A", ":").replace("%2F", "/");
        assert!(ureq::get(format!("{regreso}/?code=robado&state=otro")).call().is_err());
        let pagina = ureq::get(&enlace).call().unwrap().body_mut().read_to_string().unwrap();
        assert!(pagina.contains("LexBuzon"));
        h.join().unwrap()
    };

    assert_eq!(hacer(&b, "drive_estado", json!({})).unwrap()["conectado"], false);
    assert!(hacer(&b, "drive_lista", json!({})).unwrap_err().contains("no está conectado"));
    estado(json!({"negar": true}));
    assert!(conectar(&b).unwrap_err().contains("No se dio el permiso"));
    estado(json!({"sin_casilla": true}));
    assert!(conectar(&b).unwrap_err().contains("casilla"));
    assert!(caja.leer("google-drive").is_none());
    estado(json!({}));
    let e = conectar(&b).unwrap();
    assert_eq!((e["conectado"].as_bool(), e["correo"].as_str()), (Some(true), Some("ana.ejemplo@gmail.test")));
    // El pase solo está en el lugar seguro, no en la carpeta de datos.
    let mut todo = String::new();
    for f in std::fs::read_dir(dir.join("drive")).unwrap() { todo += &std::fs::read_to_string(f.unwrap().path()).unwrap_or_default(); }
    assert!(!todo.contains("pase-largo"));

    let nombres = |v: &Value| v["archivos"].as_array().unwrap().iter().map(|a| a["nombre"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let r = hacer(&b, "drive_lista", json!({"seccion": "recientes"})).unwrap();
    assert_eq!(nombres(&r)[0], "Contrato de arrendamiento.pdf");
    assert!(r["archivos"].as_array().unwrap().iter().all(|a| a["tipo"] != "carpeta"));
    assert_eq!((r["archivos"][0]["acceso"].as_str(), r["archivos"][1]["acceso"].as_str(), r["archivos"][1]["de_google"].as_bool()), (Some("nadie"), Some("todos"), Some(true)));
    let r2 = hacer(&b, "drive_lista", json!({"seccion": "recientes", "pagina": r["sigue"]})).unwrap();
    assert!(nombres(&r2).len() > 10 && r2["sigue"].is_null());
    let r = hacer(&b, "drive_lista", json!({"seccion": "unidad"})).unwrap();
    assert_eq!(nombres(&r)[..2], ["Casos 2026", "Plantillas"]);
    let r = hacer(&b, "drive_lista", json!({"carpeta": "c1"})).unwrap();
    let atajo = r["archivos"].as_array().unwrap().iter().find(|a| a["nombre"] == "Atajo al contrato").unwrap();
    assert_eq!((atajo["id"].as_str(), atajo["tipo"].as_str()), (Some("f1"), Some("pdf")));
    assert_eq!(nombres(&hacer(&b, "drive_lista", json!({"busca": "o'brien"})).unwrap()), ["O'Brien & Peña"]);
    assert_eq!(nombres(&hacer(&b, "drive_lista", json!({"seccion": "compartidos"})).unwrap()), ["Resolución compartida.pdf"]);

    let bajar = |b: &Buzones, id: &str, nombre: &str, mime: &str, como: &str| hacer(b, "drive_traer", json!({"id": id, "nombre": nombre, "mime": mime, "como": como}));
    let a = bajar(&b, "f1", "Contrato: de/arrendamiento.pdf", "application/pdf", "").unwrap();
    assert_eq!((a["tam"].as_u64(), a["nombre"].as_str()), (Some(182_000), Some("Contrato_ de_arrendamiento.pdf")));
    assert_eq!(bajar(&b, "f2", "Propuesta de honorarios", "application/vnd.google-apps.document", "office").unwrap()["nombre"], "Propuesta de honorarios.docx");
    assert_eq!(bajar(&b, "f3", "Control de plazos", "application/vnd.google-apps.spreadsheet", "pdf").unwrap()["nombre"], "Control de plazos.pdf");
    assert!(bajar(&b, "f6", "Audiencia grabada.mp4", "video/mp4", "").unwrap_err().contains("36 MB"));
    assert!(bajar(&b, "f8", "Formulario", "application/vnd.google-apps.form", "").unwrap_err().contains("enlace"));
    assert!(bajar(&b, "zz", "x", "application/pdf", "").unwrap_err().contains("ya no está"));

    // La llave vence cada hora: se renueva sola, también al volver a abrir el programa.
    estado(json!({"caduca": true}));
    estado(json!({}));
    assert!(hacer(&b, "drive_lista", json!({})).is_ok());
    drop(b);
    let b = abrir();
    assert!(!dir.join("drive/copias").exists());
    assert_eq!(hacer(&b, "drive_estado", json!({})).unwrap()["correo"], "ana.ejemplo@gmail.test");
    assert!(hacer(&b, "drive_lista", json!({})).is_ok());
    // Si el usuario retira el permiso en su cuenta de Google, se avisa y se olvida.
    estado(json!({"caduca": true, "retirado": true}));
    assert!(hacer(&b, "drive_lista", json!({})).unwrap_err().contains("Conecte Drive de nuevo"));
    assert_eq!(hacer(&b, "drive_estado", json!({})).unwrap()["conectado"], false);
    estado(json!({}));
    conectar(&b).unwrap();
    hacer(&b, "drive_desconectar", json!({})).unwrap();
    assert!(caja.leer("google-drive").is_none());
    assert!(registro().as_array().unwrap().iter().any(|r| r["ruta"] == "/revoke" && r["token"] == "pase-largo-de-prueba"));

    // Cancelar suelta la espera de inmediato.
    hacer(&b, "drive_conectar", json!({})).unwrap();
    let c = b.clone();
    let h = std::thread::spawn(move || c.orden("drive_esperar", &json!({})));
    std::thread::sleep(std::time::Duration::from_millis(400));
    hacer(&b, "drive_cancelar", json!({})).unwrap();
    assert!(h.join().unwrap().unwrap_err().contains("cancelada"));
    let _ = std::fs::remove_dir_all(dir);
}
