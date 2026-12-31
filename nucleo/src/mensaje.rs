//! Lectura de un correo: encabezados, cuerpo, adjuntos y comprobaciones de autenticidad.
use crate::base::Fila;
use base64::Engine;
use mail_parser::{Address, HeaderValue, Message, MessageParser, MimeHeaders, PartType};
use serde_json::{json, Value};

pub fn leer(crudo: &[u8]) -> Option<Message<'_>> {
    MessageParser::default().parse(crudo)
}

/// Direcciones de un encabezado como [{nombre, correo}].
pub fn direcciones(a: Option<&Address>) -> Vec<(String, String)> {
    a.map(|a| {
        a.iter()
            .filter_map(|x| {
                let correo = x.address()?.trim().to_lowercase();
                (!correo.is_empty()).then(|| (limpiar(x.name().unwrap_or_default()), correo))
            })
            .collect()
    })
    .unwrap_or_default()
}
pub fn a_json(l: &[(String, String)]) -> Value {
    l.iter().map(|(n, c)| json!({"nombre": n, "correo": c})).collect()
}

/// Quita saltos, signos invisibles y los que cambian el sentido de lectura (se usan para disfrazar nombres).
pub fn limpiar(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| if c.is_control() || c.is_whitespace() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{ad}' | '\u{34f}'))
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn fila(uid: u32, encabezados: &[u8], fecha_servidor: Option<i64>, tam: u32) -> Fila {
    let m = MessageParser::default().parse_headers(encabezados);
    let m = m.as_ref();
    let de = direcciones(m.and_then(|m| m.from()).or(m.and_then(|m| m.sender())));
    let (de_nombre, de_correo) = de.into_iter().next().unwrap_or_default();
    let mut para = direcciones(m.and_then(|m| m.to()));
    para.extend(direcciones(m.and_then(|m| m.cc())));
    para.truncate(50);
    Fila {
        uid,
        de_nombre,
        de_correo,
        para: a_json(&para).to_string(),
        asunto: limpiar(m.and_then(|m| m.subject()).unwrap_or_default()),
        fecha: fecha_servidor.or_else(|| m.and_then(|m| m.date()).map(|d| d.to_timestamp())).unwrap_or(0),
        visto: false,
        pendiente: false,
        respondido: false,
        tam,
        mid: m.and_then(|m| m.message_id()).unwrap_or_default().to_string(),
    }
}

pub struct Adjunto {
    pub nombre: String,
    pub tipo: String,
    pub datos: Vec<u8>,
    /// Identificador, si es una imagen que va dentro del texto.
    pub cid: Option<String>,
}

fn html_de(m: &Message) -> Option<String> {
    let partes: Vec<String> = m
        .html_body
        .iter()
        .filter_map(|i| match &m.parts.get(*i as usize)?.body {
            PartType::Html(h) => Some(h.to_string()),
            _ => None,
        })
        .collect();
    (!partes.is_empty()).then(|| partes.join("<br>"))
}
pub fn texto_de(m: &Message) -> String {
    (0..m.text_body.len()).filter_map(|i| m.body_text(i)).map(|t| t.replace("\r\n", "\n")).collect::<Vec<_>>().join("\n")
}

/// Todos los adjuntos, en orden. Las imágenes que se muestran dentro del texto llevan `cid`.
pub fn adjuntos(m: &Message) -> Vec<Adjunto> {
    let html = html_de(m).unwrap_or_default();
    m.attachments
        .iter()
        .filter_map(|i| m.parts.get(*i as usize))
        .enumerate()
        .map(|(n, p)| {
            let datos = match &p.body {
                PartType::Message(x) => x.raw_message().to_vec(),
                _ => p.contents().to_vec(),
            };
            let tipo = p.content_type().map(|t| match t.subtype() {
                Some(s) => format!("{}/{}", t.ctype(), s).to_lowercase(),
                None => t.ctype().to_lowercase(),
            });
            let tipo = tipo.unwrap_or_else(|| if matches!(p.body, PartType::Message(_)) { "message/rfc822".into() } else { "application/octet-stream".into() });
            let cid = p.content_id().map(|c| c.trim_matches(['<', '>']).to_string()).filter(|c| tipo.starts_with("image/") && html.contains(&format!("cid:{c}")));
            let nombre = p.attachment_name().map(limpiar).filter(|n| !n.is_empty()).unwrap_or_else(|| match (&p.body, tipo.as_str()) {
                (PartType::Message(x), _) => format!("{}.eml", limpiar(x.subject().unwrap_or("Correo adjunto"))),
                (_, "application/pdf") => format!("Documento {}.pdf", n + 1),
                (_, "text/calendar") => "Invitación.ics".into(),
                (_, t) if t.starts_with("image/") => format!("Imagen {}.{}", n + 1, t[6..].replace("jpeg", "jpg")),
                _ => format!("Adjunto {}", n + 1),
            });
            Adjunto { nombre: nombre_de_archivo(&nombre), tipo, datos, cid }
        })
        .collect()
}

/// Nombre que Windows acepta como archivo.
pub fn nombre_de_archivo(n: &str) -> String {
    let n: String = limpiar(n).chars().map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let mut n = n.trim_matches([' ', '.']).to_string();
    while n.len() > 150 {
        let (base, ext) = n.rsplit_once('.').map(|(b, e)| (b.to_string(), format!(".{e}"))).unwrap_or((n.clone(), String::new()));
        if base.is_empty() || ext.len() > 20 {
            n = n.chars().take(100).collect();
            break;
        }
        let mut b = base;
        b.pop();
        n = b + &ext;
    }
    let base = n.split('.').next().unwrap_or_default().to_uppercase();
    let reservado = ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()));
    if n.is_empty() || reservado {
        n = format!("Archivo {n}").trim().into();
    }
    n
}

/// Archivos que al abrirse ejecutan algo en la computadora: solo se pueden guardar.
pub fn peligroso(nombre: &str) -> bool {
    const EXT: [&str; 56] = [
        "exe", "com", "bat", "cmd", "scr", "pif", "msi", "msp", "mst", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "wsc", "hta", "cpl", "jar", "jnlp",
        "reg", "lnk", "url", "inf", "scf", "sct", "dll", "sys", "chm", "hlp", "gadget", "application", "msc", "iso", "img", "vhd", "vhdx", "library-ms", "search-ms", "settingcontent-ms", "one", "html", "htm", "svg", "apk", "apks", "xapk", "apkm", "sh",
    ];
    nombre.trim_end_matches([' ', '.']).rsplit_once('.').is_some_and(|(_, x)| EXT.contains(&x.to_lowercase().as_str()))
}

pub fn extracto(m: &Message) -> String {
    let t = texto_de(m);
    let t: String = t.lines().filter(|l| !l.trim_start().starts_with('>')).collect::<Vec<_>>().join(" ");
    limpiar(&t).chars().take(220).collect()
}

/// Valor de un encabezado tal como llegó, sin los saltos de línea.
fn crudos<'a>(m: &'a Message<'a>, nombre: &str) -> Vec<(usize, String)> {
    m.headers()
        .iter()
        .enumerate()
        .filter(|(_, h)| h.name().eq_ignore_ascii_case(nombre))
        .map(|(i, h)| {
            let b = m.raw_message().get(h.offset_start() as usize..h.offset_end() as usize).unwrap_or_default();
            (i, limpiar(&String::from_utf8_lossy(b)))
        })
        .collect()
}

/// SPF, DKIM y DMARC según el servidor que recibió. Solo se aceptan los resultados puestos por ese servidor:
/// los que aparecen antes del segundo «Received»; los de más abajo pudo escribirlos el remitente.
pub fn verificacion(m: &Message) -> Option<Value> {
    let limite = crudos(m, "Received").get(1).map(|(i, _)| *i).unwrap_or(usize::MAX);
    let l: Vec<String> = crudos(m, "Authentication-Results").into_iter().filter(|(i, _)| *i < limite).map(|(_, t)| t.to_lowercase()).collect();
    if l.is_empty() {
        return None;
    }
    let de = |que: &str| -> Option<String> {
        let mut hallados: Vec<String> = l
            .iter()
            .flat_map(|t| t.split(';'))
            .filter_map(|p| p.trim().strip_prefix(que)?.trim_start().strip_prefix('=').map(|r| r.trim_start().chars().take_while(|c| c.is_ascii_alphabetic()).collect()))
            .collect();
        // Con varias firmas DKIM basta una válida.
        hallados.sort_by_key(|r| r != "pass");
        hallados.into_iter().next()
    };
    let (spf, dkim, dmarc) = (de("spf"), de("dkim"), de("dmarc"));
    (spf.is_some() || dkim.is_some() || dmarc.is_some()).then(|| json!({"spf": spf, "dkim": dkim, "dmarc": dmarc}))
}

/// Servidores por los que pasó, del primero al último: (texto, fecha).
pub fn recorrido(m: &Message) -> Vec<(String, Option<i64>)> {
    let mut r: Vec<_> = crudos(m, "Received")
        .into_iter()
        .map(|(_, t)| {
            let fecha = t.rsplit_once(';').and_then(|(_, f)| chrono::DateTime::parse_from_rfc2822(f.split('(').next().unwrap_or(f).trim()).ok()).map(|d| d.timestamp());
            (t.rsplit_once(';').map(|(a, _)| a.to_string()).unwrap_or(t), fecha)
        })
        .collect();
    r.reverse();
    r
}

pub fn ids(v: &HeaderValue) -> Vec<String> {
    match v {
        HeaderValue::Text(t) => vec![t.to_string()],
        HeaderValue::TextList(l) => l.iter().map(|t| t.to_string()).collect(),
        _ => vec![],
    }
}

/// Todo lo que la pantalla de lectura necesita.
pub fn vista(crudo: &[u8]) -> Value {
    let Some(m) = leer(crudo) else {
        return json!({"html": null, "texto": String::from_utf8_lossy(crudo), "adjuntos": [], "incrustadas": {}, "cc": [], "cco": [], "responder_a": []});
    };
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut incrustadas = serde_json::Map::new();
    let mut lista = vec![];
    for (i, a) in adjuntos(&m).into_iter().enumerate() {
        match a.cid {
            Some(c) if a.tipo != "image/svg+xml" => {
                incrustadas.insert(c, json!(format!("data:{};base64,{}", a.tipo, b64.encode(&a.datos))));
            }
            _ => lista.push(json!({"indice": i, "nombre": a.nombre, "tipo": a.tipo, "tam": a.datos.len(), "peligroso": peligroso(&a.nombre)})),
        }
    }
    json!({
        "html": html_de(&m), "texto": texto_de(&m), "incrustadas": incrustadas, "adjuntos": lista,
        "para": a_json(&direcciones(m.to())), "cc": a_json(&direcciones(m.cc())), "cco": a_json(&direcciones(m.bcc())),
        "responder_a": a_json(&direcciones(m.reply_to())), "enviado": m.date().map(|d| d.to_timestamp()),
        "verificacion": verificacion(&m),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const CORREO: &str = "Received: from mx.ejemplo.com (1.2.3.4) by mail.spacemail.com with ESMTPS;\r\n Wed, 30 Dec 2026 15:04:05 +0000 (UTC)\r\nAuthentication-Results: mail.spacemail.com; spf=pass smtp.mailfrom=ejemplo.com;\r\n dkim=fail; dkim=pass header.d=ejemplo.com; dmarc=pass\r\nReceived: from pc by mx.ejemplo.com; Wed, 30 Dec 2026 15:04:00 +0000\r\nAuthentication-Results: falso; dmarc=fail\r\nFrom: =?utf-8?B?Sm9zw6kgUMOpcmV6?= <JOSE@Ejemplo.com>\r\nTo: Ana <ana@prueba.com>, otro@prueba.com\r\nSubject: =?utf-8?Q?Solicitud_de_informaci=C3=B3n?=\r\nDate: Wed, 30 Dec 2026 09:04:00 -0600\r\nMessage-ID: <a1@ejemplo.com>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: multipart/related; boundary=y\r\n\r\n--y\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Buenos d\u{ed}as</p><img src=\"cid:logo@1\">\r\n--y\r\nContent-Type: image/png; name=logo.png\r\nContent-ID: <logo@1>\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--y--\r\n--x\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment; filename=\"Escrito: final.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERi0=\r\n--x\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"factura.pdf.exe\"\r\n\r\nMZ\r\n--x--\r\n";

    #[test]
    fn completo() {
        let f = fila(7, CORREO.as_bytes(), None, 10);
        assert_eq!((f.de_nombre.as_str(), f.de_correo.as_str(), f.asunto.as_str()), ("José Pérez", "jose@ejemplo.com", "Solicitud de información"));
        assert_eq!(f.mid, "a1@ejemplo.com");
        let v = vista(CORREO.as_bytes());
        assert!(v["html"].as_str().unwrap().contains("Buenos días"));
        assert_eq!(v["incrustadas"].as_object().unwrap().len(), 1);
        assert_eq!(v["adjuntos"][0]["nombre"], "Escrito_ final.pdf");
        assert_eq!(v["adjuntos"][0]["tam"], 5);
        assert_eq!(v["adjuntos"][1]["peligroso"], true);
        assert_eq!(v["para"].as_array().unwrap().len(), 2);
        assert_eq!(v["verificacion"], json!({"spf": "pass", "dkim": "pass", "dmarc": "pass"}));
        let m = leer(CORREO.as_bytes()).unwrap();
        let r = recorrido(&m);
        assert_eq!(r.len(), 2);
        assert!(r[0].0.contains("mx.ejemplo.com") && r[1].0.contains("spacemail"));
        assert_eq!(r[1].1.unwrap() - r[0].1.unwrap(), 5);
        assert!(extracto(&m).starts_with("Buenos días"));
    }
    #[test]
    fn nombres_seguros() {
        assert_eq!(nombre_de_archivo("../../a.pdf"), "_.._a.pdf");
        assert_eq!(nombre_de_archivo("con.txt"), "Archivo con.txt");
        assert_eq!(nombre_de_archivo("  "), "Archivo");
        assert!(nombre_de_archivo(&("ñ".repeat(300) + ".pdf")).ends_with(".pdf"));
        assert!(peligroso("x.EXE") && peligroso("x.js. ") && !peligroso("x.pdf") && !peligroso("exe"));
        assert_eq!(limpiar("fdp.\u{202e}exe"), "fdp.exe");
    }
}
