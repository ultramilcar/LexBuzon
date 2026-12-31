//! Armado de los correos que se envían y de los borradores.
use base64::Engine;
use mail_builder::{headers::{address::Address, content_type::ContentType}, mime::MimePart, MessageBuilder};
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Deserialize, Clone, Default, Debug)]
pub struct Persona {
    #[serde(default)]
    pub nombre: String,
    pub correo: String,
}
/// Adjuntos que vienen de otro correo (reenvío o borrador).
#[derive(Deserialize, Clone, Default, Debug)]
pub struct DeOriginal {
    pub id: i64,
    pub indices: Vec<usize>,
}
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Redactado {
    pub para: Vec<Persona>,
    pub cc: Vec<Persona>,
    pub cco: Vec<Persona>,
    pub asunto: String,
    pub html: String,
    pub texto: String,
    /// Fichas de los archivos elegidos con la ventana de Windows.
    pub anexos: Vec<u64>,
    pub de_original: Option<DeOriginal>,
    pub responde_a: Option<i64>,
    pub reenvia: bool,
    pub borrador: Option<i64>,
}

pub struct Archivo {
    pub nombre: String,
    pub tipo: String,
    pub datos: Vec<u8>,
}
pub struct Hilo {
    pub responde: String,
    pub referencias: Vec<String>,
}

impl Redactado {
    /// Revisa y ordena las direcciones; los repetidos quedan una sola vez.
    pub fn destinatarios(&mut self) -> Result<Vec<lettre::Address>, String> {
        let mut todas: Vec<lettre::Address> = vec![];
        for l in [&mut self.para, &mut self.cc, &mut self.cco] {
            let mut quedan = vec![];
            for p in l.drain(..) {
                let correo = p.correo.trim().to_string();
                let a: lettre::Address = correo.parse().map_err(|_| format!("La dirección “{correo}” no es válida."))?;
                if !correo.rsplit('@').next().is_some_and(|d| d.contains('.')) {
                    return Err(format!("La dirección “{correo}” no es válida."));
                }
                if !todas.iter().any(|t| t.to_string().eq_ignore_ascii_case(&correo)) {
                    todas.push(a);
                    quedan.push(Persona { nombre: crate::mensaje::limpiar(&p.nombre), correo });
                }
            }
            *l = quedan;
        }
        Ok(todas)
    }
}

/// Identificador único del correo, con el dominio del remitente (no revela el nombre de la computadora).
pub fn identificador(correo: &str) -> String {
    use sha2::Digest;
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let semilla = format!("{t}-{}-{}-{correo}", N.fetch_add(1, Ordering::Relaxed), std::process::id());
    let h: String = sha2::Sha256::digest(semilla.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    format!("{h}@{}", correo.rsplit('@').next().unwrap_or("lexbuzon.app"))
}

/// Las imágenes que van dentro del texto como datos pasan a ser partes del correo: muchos programas no muestran las otras.
fn incrustar(html: &str) -> (String, Vec<(String, String, Vec<u8>)>) {
    let mut sale = String::new();
    let mut imagenes: Vec<(String, String, Vec<u8>)> = vec![];
    let mut resto = html;
    while let Some(i) = resto.find("\"data:image/") {
        let (antes, desde) = resto.split_at(i + 1);
        sale.push_str(antes);
        let fin = desde.find('"').unwrap_or(desde.len());
        let uri = &desde[..fin];
        let partes = uri[5..].split_once(";base64,").and_then(|(tipo, b)| Some((tipo.to_string(), base64::engine::general_purpose::STANDARD.decode(b.trim()).ok()?)));
        match partes {
            Some((tipo, datos)) => {
                let cid = match imagenes.iter().find(|(_, _, d)| *d == datos) {
                    Some((c, _, _)) => c.clone(),
                    None => {
                        let c = format!("imagen{}@lexbuzon", imagenes.len() + 1);
                        imagenes.push((c.clone(), tipo, datos));
                        c
                    }
                };
                sale.push_str(&format!("cid:{cid}"));
            }
            None => sale.push_str(uri),
        }
        resto = &desde[fin..];
    }
    sale.push_str(resto);
    (sale, imagenes)
}

fn gente(l: &[Persona]) -> Address<'static> {
    Address::new_list(l.iter().map(|p| Address::new_address((!p.nombre.is_empty()).then(|| p.nombre.clone()), p.correo.clone())).collect())
}

pub fn armar(nombre: &str, correo: &str, r: &Redactado, mid: &str, hilo: Option<&Hilo>, archivos: Vec<Archivo>, con_cco: bool, fecha: i64) -> Result<Vec<u8>, String> {
    let de = Address::new_address((!nombre.is_empty()).then(|| nombre.to_string()), correo.to_string());
    let mut m = MessageBuilder::new().from(de).subject(crate::mensaje::limpiar(&r.asunto)).date(fecha).message_id(mid.to_string());
    if !r.para.is_empty() {
        m = m.to(gente(&r.para));
    }
    if !r.cc.is_empty() {
        m = m.cc(gente(&r.cc));
    }
    if con_cco && !r.cco.is_empty() {
        m = m.bcc(gente(&r.cco));
    }
    if let Some(h) = hilo {
        m = m.in_reply_to(h.responde.clone()).references(h.referencias.clone());
    }
    let (html, imagenes) = incrustar(&r.html);
    let html = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body>{html}</body></html>");
    let mut cuerpo = MimePart::new("multipart/alternative", vec![MimePart::new("text/plain", r.texto.clone()), MimePart::new("text/html", html)]);
    if !imagenes.is_empty() {
        let mut l = vec![cuerpo];
        l.extend(imagenes.into_iter().map(|(cid, tipo, datos)| MimePart::new(tipo, datos).inline().cid(cid)));
        cuerpo = MimePart::new("multipart/related", l);
    }
    if !archivos.is_empty() {
        let mut l = vec![cuerpo];
        l.extend(archivos.into_iter().map(|a| MimePart::new(ContentType::new(a.tipo), a.datos).attachment(a.nombre)));
        cuerpo = MimePart::new("multipart/mixed", l);
    }
    m.body(cuerpo).write_to_vec().map_err(|e| e.to_string())
}

pub fn tipo_de(nombre: &str) -> &'static str {
    match nombre.rsplit('.').next().unwrap_or_default().to_lowercase().as_str() {
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "zip" => "application/zip",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_lee_lo_que_se_arma() {
        let mut r = Redactado {
            para: vec![Persona { nombre: "José Núñez, Lic.".into(), correo: "jose@ejemplo.com".into() }, Persona { nombre: String::new(), correo: "JOSE@ejemplo.com".into() }],
            cco: vec![Persona { nombre: String::new(), correo: "oculto@ejemplo.com".into() }],
            asunto: "Solicitud de información — año 2026".into(),
            html: "<p>Hola</p><img src=\"data:image/png;base64,iVBORw0KGgo=\"><img src=\"data:image/png;base64,iVBORw0KGgo=\">".into(),
            texto: "Hola".into(),
            ..Default::default()
        };
        assert_eq!(r.destinatarios().unwrap().len(), 2);
        let h = Hilo { responde: "a@b".into(), referencias: vec!["z@b".into(), "a@b".into()] };
        let arch = || vec![Archivo { nombre: "Escrito de demanda (año 2026).pdf".into(), tipo: "application/pdf".into(), datos: b"%PDF-\x00\xff".to_vec() }];
        let c = armar("Ana Peña", "ana@prueba.com", &r, "m1@prueba.com", Some(&h), arch(), false, 1_798_000_000).unwrap();
        let t = String::from_utf8_lossy(&c);
        assert!(!t.contains("oculto@") && !t.contains("data:image"));
        let m = crate::mensaje::leer(&c).unwrap();
        assert_eq!(m.subject(), Some("Solicitud de información — año 2026"));
        assert_eq!(m.message_id(), Some("m1@prueba.com"));
        assert_eq!(crate::mensaje::ids(m.references()), ["z@b", "a@b"]);
        assert_eq!(crate::mensaje::direcciones(m.to()), [("José Núñez, Lic.".to_string(), "jose@ejemplo.com".to_string())]);
        let a = crate::mensaje::adjuntos(&m);
        assert_eq!(a.len(), 2);
        let pdf = a.iter().find(|a| a.cid.is_none()).unwrap();
        assert_eq!((pdf.nombre.as_str(), pdf.datos.as_slice()), ("Escrito de demanda (año 2026).pdf", &b"%PDF-\x00\xff"[..]));
        let c = armar("Ana", "ana@prueba.com", &r, "m1@prueba.com", None, vec![], true, 0).unwrap();
        assert!(String::from_utf8_lossy(&c).contains("oculto@"));
    }
    #[test]
    fn direcciones_malas() {
        for malo in ["jose", "jose@", "a b@c.com", "a@localhost", "a@b.com\r\nBcc: x@y.com"] {
            let mut r = Redactado { para: vec![Persona { nombre: String::new(), correo: malo.into() }], ..Default::default() };
            assert!(r.destinatarios().is_err(), "{malo}");
        }
    }
    #[test]
    fn identificadores_distintos() {
        assert_ne!(identificador("a@b.com"), identificador("a@b.com"));
    }
}
