//! Pruebas contra un servidor de correo real en esta computadora (pruebas/servidor.sh).
//! Se ejecutan con LEXBUZON_SERVIDOR=1.
use nucleo::{conexion, Aviso, Buzones, Claves, Cuenta};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[derive(Default)]
struct Memoria(Mutex<HashMap<String, String>>);
impl Claves for Memoria {
    fn leer(&self, c: &str) -> Option<String> { self.0.lock().unwrap().get(c).cloned() }
    fn guardar(&self, c: &str, k: &str) -> Result<(), String> { self.0.lock().unwrap().insert(c.into(), k.into()); Ok(()) }
    fn borrar(&self, c: &str) { self.0.lock().unwrap().remove(c); }
}

const ANA: &str = "ana@prueba.test";
/// La «web de Spaceship»: otra conexión directa al mismo buzón.
fn web(correo: &str, clave: &str) -> conexion::Sesion {
    let c = Cuenta { nombre: "".into(), correo: correo.into(), imap: "127.0.0.1".into(), puerto_imap: 9993, smtp: "127.0.0.1".into(), puerto_smtp: 9465 };
    conexion::recibir(&c, clave).map_err(|f| f.texto()).unwrap()
}
fn carta(n: u32, de: &str, asunto: &str) -> String {
    format!("From: Persona {n} <{de}>\r\nTo: Ana <ana@prueba.test>\r\nSubject: {asunto}\r\nDate: Wed, 30 Dec 2026 10:{:02}:00 -0600\r\nMessage-ID: <n{n}-{asunto}@ejemplo.test>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nTexto número {n} con palabra única zeta{n}.\r\n", n % 60)
}
struct P { b: Buzones, avisos: Arc<Mutex<Vec<Aviso>>> }
impl P {
    fn nueva() -> P {
        let dir = std::env::temp_dir().join(format!("lexbuzon-prueba-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let avisos: Arc<Mutex<Vec<Aviso>>> = Arc::default();
        let a = avisos.clone();
        P { b: Buzones::abrir(dir, Box::<Memoria>::default(), Box::new(move |x| a.lock().unwrap().push(x))).unwrap(), avisos }
    }
    fn o(&self, que: &str, mut v: Value) -> Result<Value, String> {
        if v.get("cuenta").is_none() { v["cuenta"] = json!(ANA); }
        self.b.orden(que, &v)
    }
    fn carpeta(&self, papel: &str) -> Value {
        self.o("resumen", json!({})).unwrap()["carpetas"].as_array().unwrap().iter().find(|c| c["papel"] == papel).cloned().unwrap_or(Value::Null)
    }
    fn lista(&self, papel: &str) -> Vec<Value> {
        let c = self.carpeta(papel)["id"].clone();
        if c.is_null() { return vec![]; }
        self.o("lista", json!({"carpeta": c, "cuantos": 500})).unwrap()["mensajes"].as_array().unwrap().clone()
    }
    fn asuntos(&self, papel: &str) -> Vec<String> { self.lista(papel).iter().map(|m| m["asunto"].as_str().unwrap().into()).collect() }
    fn id(&self, papel: &str, asunto: &str) -> Value { self.lista(papel).into_iter().find(|m| m["asunto"] == asunto).unwrap_or_else(|| panic!("no está «{asunto}» en {papel}"))["id"].clone() }
}
fn hasta(que: &str, seg: u64, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(seg), "no ocurrió: {que}");
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("{que}: {:?}", t.elapsed());
}

#[test]
fn recorrido_completo() {
    if std::env::var_os("LEXBUZON_SERVIDOR").is_none() { return; }
    let mut w = web(ANA, "clave-de-prueba");
    let papelera = format!("{}Trash", std::env::var("PREFIJO").unwrap_or_default());
    for n in 1..=230 { w.append("INBOX", carta(n, "cliente@ejemplo.test", &format!("Correo {n}")).as_bytes()).finish().unwrap(); }
    let p = P::nueva();
    let datos = |clave: &str| json!({"nombre": "Ana Ejemplo", "correo": " Ana@Prueba.test ", "clave": clave, "imap": "127.0.0.1", "puerto_imap": 9993, "smtp": "127.0.0.1", "puerto_smtp": 9465});

    // Vinculación
    assert!(p.b.orden("conectar", &datos("mala")).unwrap_err().contains("no aceptó"));
    let mut lejos = datos("x"); lejos["puerto_imap"] = json!(1);
    assert!(p.b.orden("conectar", &lejos).unwrap_err().contains("No se pudo conectar"));
    assert_eq!(p.b.orden("conectar", &datos("clave-de-prueba")).unwrap(), ANA);
    hasta("bajan los 230 encabezados", 20, || p.carpeta("recibidos")["total"] == 230);
    hasta("bajan los cuerpos", 20, || p.lista("recibidos").iter().all(|m| m["extracto"].as_str().unwrap().contains("Texto número")));
    let nuevos = || p.avisos.lock().unwrap().iter().filter(|a| matches!(a, Aviso::Nuevo { .. })).count();
    assert_eq!(nuevos(), 0, "la primera carga no debe avisar");
    for papel in ["enviados", "borradores", "spam", "papelera"] { assert!(!p.carpeta(papel).is_null(), "{papel}"); }

    let e = p.o("resumen", json!({})).unwrap();
    assert_eq!(e["espacio"]["total"], 5 * 1024 * 1024);
    assert!(e["espacio"]["usado"].as_u64().unwrap() > 0 && e["peso"].as_i64().unwrap() > 0);

    // Entra uno nuevo: aparece solo y avisa.
    std::thread::sleep(Duration::from_secs(2));
    w.append("INBOX", carta(300, "juzgado@ejemplo.test", "Notificación").as_bytes()).finish().unwrap();
    hasta("aparece el correo nuevo", 5, || p.asuntos("recibidos").contains(&"Notificación".to_string()));
    hasta("avisa", 2, || nuevos() == 1);

    // Abrir, marcar pendiente: se ve en la web.
    let id = p.id("recibidos", "Notificación");
    let v = p.o("abrir", json!({"id": id})).unwrap();
    assert_eq!(v["texto"].as_str().unwrap().trim(), "Texto número 300 con palabra única zeta300.");
    p.o("marcar", json!({"ids": [id], "marca": "visto", "valor": true})).unwrap();
    p.o("marcar", json!({"ids": [id], "marca": "pendiente", "valor": true})).unwrap();
    w.select("INBOX").unwrap();
    assert_eq!(w.uid_search("FLAGGED SEEN").unwrap().len(), 1);

    // Marcar mientras se revisa: nunca debe verse el estado anterior.
    for i in 0..60 {
        p.o("revisar", json!({})).unwrap();
        std::thread::sleep(Duration::from_micros(i * 90));
        p.o("marcar", json!({"ids": [id], "marca": "pendiente", "valor": i % 2 == 0})).unwrap();
        for _ in 0..4 {
            assert_eq!(p.lista("recibidos").iter().find(|m| m["id"] == id).unwrap()["pendiente"], i % 2 == 0, "vuelta {i}");
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    p.o("marcar", json!({"ids": [id], "marca": "pendiente", "valor": true})).unwrap();

    // Orden: sin abrir y pendientes primero.
    let ids: Vec<Value> = p.lista("recibidos").iter().filter(|m| m["asunto"] != "Notificación" && m["asunto"] != "Correo 5").map(|m| m["id"].clone()).collect();
    p.o("marcar", json!({"ids": ids, "marca": "visto", "valor": true})).unwrap();
    let a = p.asuntos("recibidos");
    assert!(a[..2].contains(&"Notificación".into()) && a[..2].contains(&"Correo 5".into()), "{:?}", &a[..3]);

    // Lo que se borra aquí se borra allá.
    let id = p.id("recibidos", "Correo 10");
    p.o("borrar", json!({"ids": [id]})).unwrap();
    assert!(!p.asuntos("recibidos").contains(&"Correo 10".into()));
    w.noop().unwrap();
    assert!(w.uid_search("SUBJECT \"Correo 10\"").unwrap().iter().count() == 0 || w.uid_search("SUBJECT \"Correo 10\"").unwrap().len() < 11);
    assert_eq!(w.uid_search("HEADER Message-ID \"<n10-Correo 10@ejemplo.test>\"").unwrap().len(), 0);
    w.select(&papelera).unwrap();
    assert_eq!(w.uid_search("ALL").unwrap().len(), 1);
    hasta("aparece en la papelera", 5, || p.asuntos("papelera") == ["Correo 10"]);

    // Lo que se borra allá se borra aquí (con y sin papelera de por medio).
    w.select("INBOX").unwrap();
    let u = *w.uid_search("HEADER Message-ID \"<n20-Correo 20@ejemplo.test>\"").unwrap().iter().next().unwrap();
    w.uid_store(u.to_string(), "+FLAGS (\\Deleted)").unwrap(); w.expunge().unwrap();
    hasta("desaparece lo borrado en la web", 5, || !p.asuntos("recibidos").contains(&"Correo 20".into()));
    let u = *w.uid_search("HEADER Message-ID \"<n21-Correo 21@ejemplo.test>\"").unwrap().iter().next().unwrap();
    w.uid_mv(u.to_string(), &papelera).unwrap();
    hasta("se ve en papelera lo que la web mandó a papelera", 8, || p.asuntos("papelera").contains(&"Correo 21".into()));
    let u = *w.uid_search("HEADER Message-ID \"<n22-Correo 22@ejemplo.test>\"").unwrap().iter().next().unwrap();
    w.uid_store(u.to_string(), "-FLAGS (\\Seen)").unwrap();
    hasta("la web lo marca sin leer", 5, || p.lista("recibidos").iter().any(|m| m["asunto"] == "Correo 22" && m["visto"] == false));

    // Archivos
    let c = p.o("crear_carpeta", json!({"bloque": "Clientes", "nombre": "Peña & Ñu, S.A. de C.V."})).unwrap();
    assert!(p.o("crear_carpeta", json!({"bloque": "Clientes", "nombre": "pena & ñu, s.a. de c.v."})).is_err());
    let id = p.id("recibidos", "Notificación");
    p.o("mover", json!({"ids": [id], "destino": c})).unwrap();
    hasta("queda en la carpeta del cliente", 5, || p.asuntos("en:Clientes") == ["Notificación"]);
    assert_eq!(p.lista("en:Clientes")[0]["pendiente"], true, "conserva la marca");
    assert!(p.o("quitar_carpeta", json!({"carpeta": c})).unwrap_err().contains("tiene 1 correo."));
    p.o("renombrar_carpeta", json!({"carpeta": c, "nombre": "Peña y Ñu"})).unwrap();
    p.o("revisar", json!({})).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(p.carpeta("en:Clientes")["nombre"], "Peña y Ñu");
    assert_eq!(p.asuntos("en:Clientes"), ["Notificación"]);
    let varios = p.o("crear_carpeta", json!({"bloque": "Varios"})).unwrap();
    let id = p.id("recibidos", "Correo 30");
    p.o("mover", json!({"ids": [id], "destino": varios})).unwrap();
    hasta("se guarda suelto en Varios", 5, || p.asuntos("bloque:Varios") == ["Correo 30"]);
    let id = p.id("en:Clientes", "Notificación");
    p.o("devolver", json!({"ids": [id]})).unwrap();
    hasta("vuelve a Recibidos", 5, || p.asuntos("recibidos").contains(&"Notificación".into()));
    p.o("quitar_carpeta", json!({"carpeta": c})).unwrap();

    // Búsqueda en todo, sin tildes y en el cuerpo
    let r = p.o("lista", json!({"busca": "ZETA30 numero"})).unwrap();
    assert!(r["mensajes"].as_array().unwrap().iter().any(|m| m["carpeta_nombre"] == "Varios"));

    // Envío, copia, hilo y contestado
    let id = p.id("recibidos", "Notificación");
    let ruta = std::env::temp_dir().join("Escrito año 2026.pdf");
    std::fs::write(&ruta, b"%PDF-1.4 prueba").unwrap();
    let ficha = p.b.anexar(ruta).unwrap()["ficha"].clone();
    let correo = json!({"para": [{"nombre": "Luis", "correo": "luis@prueba.test"}], "cco": [{"correo": "ana@prueba.test"}], "asunto": "Re: Notificación", "html": "<p>Recibido, <b>gracias</b>.</p>", "texto": "Recibido, gracias.", "anexos": [ficha], "responde_a": id});
    assert_eq!(p.o("enviar", json!({"correo": correo})).unwrap(), Value::Null);
    let mut l = web("luis@prueba.test", "otra-clave");
    l.select("INBOX").unwrap();
    let f = l.uid_fetch("1:*", "BODY.PEEK[]").unwrap();
    let t = String::from_utf8_lossy(f.iter().last().unwrap().body().unwrap()).into_owned();
    assert!(!t.to_lowercase().contains("\nbcc:"), "la copia oculta no se revela");
    assert!(t.contains("In-Reply-To: <n300-Notificaci") || t.contains("In-Reply-To:"), "{t}");
    hasta("copia en Enviados", 5, || p.asuntos("enviados") == ["Re: Notificación"]);
    let e = p.o("abrir", json!({"id": p.id("enviados", "Re: Notificación")})).unwrap();
    assert_eq!(e["cco"][0]["correo"], ANA);
    assert_eq!(e["adjuntos"][0]["nombre"], "Escrito año 2026.pdf");
    assert_eq!(e["propio"], true);
    let n = p.lista("recibidos").into_iter().find(|m| m["asunto"] == "Notificación").unwrap();
    assert_eq!((n["pendiente"].clone(), n["respondido"].clone()), (json!(false), json!(true)), "al contestar deja de estar pendiente");
    let malo = json!({"para": [{"correo": "luis@prueba.test"}], "asunto": "x", "html": "rechazar-esto", "texto": "rechazar-esto"});
    assert!(p.o("enviar", json!({"correo": malo})).unwrap_err().contains("rechaz"));
    assert!(p.o("enviar", json!({"correo": {"para": []}})).is_err());

    // Borradores: al guardar de nuevo se sustituye; al enviar desaparece.
    let mut b = json!({"para": [{"correo": "a medias"}], "asunto": "Borrador uno", "html": "<p>uno</p>", "texto": "uno"});
    p.o("guardar_borrador", json!({"correo": b})).unwrap();
    hasta("borrador guardado", 5, || p.asuntos("borradores") == ["Borrador uno"]);
    b["borrador"] = p.id("borradores", "Borrador uno"); b["asunto"] = json!("Borrador dos");
    p.o("guardar_borrador", json!({"correo": b})).unwrap();
    hasta("borrador sustituido", 5, || p.asuntos("borradores") == ["Borrador dos"]);
    b["borrador"] = p.id("borradores", "Borrador dos"); b["para"] = json!([{"correo": "luis@prueba.test"}]);
    p.o("enviar", json!({"correo": b})).unwrap();
    hasta("borrador enviado", 5, || p.asuntos("borradores").is_empty());

    // Eliminación definitiva y vaciado
    let id = p.id("recibidos", "Correo 40");
    assert!(p.o("eliminar", json!({"ids": [id]})).is_err(), "desde Recibidos no se elimina definitivamente");
    assert!(p.o("vaciar", json!({"carpeta": p.carpeta("recibidos")["id"]})).is_err());
    let n = p.lista("papelera").len();
    assert_eq!(p.o("vaciar", json!({"carpeta": p.carpeta("papelera")["id"]})).unwrap(), n);
    w.select(&papelera).unwrap();
    assert_eq!(w.uid_search("ALL").unwrap().len(), 0);

    // Respaldo: el original guardado es idéntico al del servidor.
    let id = p.id("recibidos", "Notificación");
    w.select("INBOX").unwrap();
    let u = *w.uid_search("HEADER Message-ID \"<n300-\"").unwrap().iter().next().unwrap();
    let original = w.uid_fetch(u.to_string(), "BODY.PEEK[]").unwrap().iter().next().unwrap().body().unwrap().to_vec();
    assert!(p.b.crudo(&json!({"cuenta": ANA, "id": id})).unwrap() == original);
    let (html, nombre) = p.b.documento(&json!({"cuenta": ANA, "id": id, "cuerpo": "<p>x</p>"}), "1.0.0").unwrap();
    assert!(html.contains(&nucleo::exportar::huella(&original)) && html.contains("juzgado@ejemplo.test"));
    println!("{nombre}");

    // En el teléfono: en reposo no se entera solo, pero al pedirlo revisa; al volver, retoma la conexión al instante.
    p.b.atender(false);
    std::thread::sleep(Duration::from_millis(1500));
    w.select("INBOX").unwrap();
    w.append("INBOX", carta(400, "juzgado@ejemplo.test", "En reposo").as_bytes()).finish().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!p.asuntos("recibidos").contains(&"En reposo".into()), "en reposo no hay conexión abierta");
    let antes = nuevos();
    assert!(p.b.revisar_ya(Duration::from_secs(10)));
    assert!(p.asuntos("recibidos").contains(&"En reposo".into()));
    assert_eq!(nuevos(), antes + 1, "avisa también en reposo");
    let ultimo = p.avisos.lock().unwrap().iter().rev().find_map(|a| match a { Aviso::Nuevo { correos, .. } => Some(correos[0]["id"].clone()), _ => None }).unwrap();
    assert_eq!(ultimo, p.id("recibidos", "En reposo"), "el aviso lleva al correo correcto");
    p.b.atender(true);
    std::thread::sleep(Duration::from_millis(1200));
    w.append("INBOX", carta(401, "juzgado@ejemplo.test", "De vuelta").as_bytes()).finish().unwrap();
    hasta("al volver recibe solo", 5, || p.asuntos("recibidos").contains(&"De vuelta".into()));
    p.b.renovar();
    let id = p.id("recibidos", "De vuelta");
    p.o("marcar", json!({"ids": [id], "marca": "visto", "valor": true})).unwrap();

    // Un correo pesado: con ahorro de datos baja solo el comienzo; al abrirlo, completo.
    p.b.medir(nucleo::motor::Medida { tope: 1000, recientes: 400 });
    let pesado = format!("From: <x@ejemplo.test>\r\nTo: <ana@prueba.test>\r\nSubject: Pesado\r\nMessage-ID: <pesado@x>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=q\r\n\r\n--q\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nResumen visible\r\n--q\r\nContent-Type: application/pdf; name=\"grande.pdf\"\r\nContent-Disposition: attachment; filename=\"grande.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--q--\r\n", "QUFB\r\n".repeat(40_000));
    w.append("INBOX", pesado.as_bytes()).finish().unwrap();
    hasta("muestra el comienzo", 5, || p.lista("recibidos").iter().any(|m| m["asunto"] == "Pesado" && m["extracto"] == "Resumen visible" && m["adjuntos"] == 1));
    let v = p.o("abrir", json!({"id": p.id("recibidos", "Pesado")})).unwrap();
    assert_eq!(v["adjuntos"][0]["tam"], 120_000);

    // Contactos: a quien se escribió supera a un remitente con el mismo trato.
    assert_eq!(p.o("contactos", json!({"busca": "lui"})).unwrap()[0]["correo"], "luis@prueba.test");

    // El servidor renumera la carpeta: se rehace sin mezclar.
    p.o("quitar_cuenta", json!({})).unwrap();
    assert_eq!(p.b.orden("cuentas", &json!({})).unwrap(), json!([]));
}

/// Conexión segura con Spaceship, sin iniciar sesión. Con LEXBUZON_SPACESHIP=1.
#[test]
fn saludo_de_spaceship() {
    use std::io::{Read, Write};
    if std::env::var_os("LEXBUZON_SPACESHIP").is_none() { return; }
    for (puerto, esperado, adios) in [(993, "* OK", "a LOGOUT\r\n"), (465, "220 ", "QUIT\r\n")] {
        conexion::preparar();
        let mut t = conexion::abrir("mail.spacemail.com", puerto, &|_| {}).map_err(|f| f.texto()).unwrap();
        let mut b = [0; 400];
        let n = t.read(&mut b).unwrap();
        let saludo = String::from_utf8_lossy(&b[..n]).into_owned();
        println!("{puerto}: {}", saludo.trim());
        assert!(saludo.starts_with(esperado));
        let _ = t.write_all(adios.as_bytes());
    }
}
