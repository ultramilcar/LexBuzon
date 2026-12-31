//! Documento para imprimir o guardar en PDF, con los datos que respaldan cuándo y de quién se recibió el correo.
use crate::mensaje;
use base64::Engine;
use chrono::{DateTime, Datelike, FixedOffset, Timelike};
use sha2::Digest;

pub fn huella(b: &[u8]) -> String {
    sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}
fn en_el_salvador(t: i64) -> DateTime<FixedOffset> {
    DateTime::from_timestamp(t, 0).unwrap_or_default().with_timezone(&FixedOffset::west_opt(6 * 3600).unwrap())
}
pub fn fecha_larga(t: i64) -> String {
    const DIAS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
    const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
    let d = en_el_salvador(t);
    format!("{} {} de {} de {}, {:02}:{:02}:{:02}", DIAS[d.weekday().num_days_from_monday() as usize], d.day(), MESES[d.month0() as usize], d.year(), d.hour(), d.minute(), d.second())
}
pub fn nombre_sugerido(t: i64, asunto: &str) -> String {
    let a: String = asunto.chars().take(80).collect();
    mensaje::nombre_de_archivo(&format!("{} - {}", en_el_salvador(t).format("%Y-%m-%d %H%M"), if a.trim().is_empty() { "Sin asunto" } else { a.trim() }))
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn peso(n: usize) -> String {
    match n {
        0..=1023 => format!("{n} bytes"),
        1024..=1_048_575 => format!("{:.0} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}
fn gente(l: &[(String, String)]) -> String {
    l.iter().map(|(n, c)| if n.is_empty() { esc(c) } else { format!("{} &lt;{}&gt;", esc(n), esc(c)) }).collect::<Vec<_>>().join("<br>")
}

pub struct Datos<'a> {
    pub crudo: &'a [u8],
    pub buzon: &'a str,
    pub carpeta: &'a str,
    /// Momento en que el servidor lo guardó en el buzón.
    pub servidor: i64,
    pub propio: bool,
    /// Cuerpo ya depurado por la interfaz. Va aislado: sus estilos no pueden tocar los datos de respaldo.
    pub cuerpo: &'a str,
    pub ahora: i64,
    pub version: &'a str,
}

pub fn documento(d: &Datos) -> Result<String, String> {
    let m = mensaje::leer(d.crudo).ok_or("No se pudo leer el correo.")?;
    let mut filas = String::new();
    let mut fila = |k: &str, v: String| {
        if !v.is_empty() {
            filas.push_str(&format!("<tr><th>{k}</th><td>{v}</td></tr>"));
        }
    };
    fila("Asunto", format!("<b>{}</b>", esc(&mensaje::limpiar(m.subject().unwrap_or("(sin asunto)")))));
    fila("De", gente(&mensaje::direcciones(m.from())));
    fila("Para", gente(&mensaje::direcciones(m.to())));
    fila("Con copia", gente(&mensaje::direcciones(m.cc())));
    fila("Copia oculta", gente(&mensaje::direcciones(m.bcc())));
    let enviado = m.date().map(|x| x.to_timestamp());
    if d.propio {
        fila("Enviado", fecha_larga(enviado.unwrap_or(d.servidor)));
    } else {
        fila("Fecha del remitente", enviado.map(fecha_larga).unwrap_or_default());
        fila("Recibido en el buzón", format!("<b>{}</b>", fecha_larga(d.servidor)));
    }

    let adj: Vec<_> = mensaje::adjuntos(&m).into_iter().filter(|a| a.cid.is_none()).collect();
    let adjuntos = if adj.is_empty() {
        String::new()
    } else {
        let l: String = adj.iter().map(|a| format!("<tr><td>{}</td><td class=n>{}</td><td class=h>{}</td></tr>", esc(&a.nombre), peso(a.datos.len()), huella(&a.datos))).collect();
        format!("<h2>Archivos adjuntos ({})</h2><table class=lista><tr><th>Nombre</th><th>Tamaño</th><th>Huella SHA-256</th></tr>{l}</table>", adj.len())
    };

    let mut tec = String::new();
    let mut dato = |k: &str, v: String| {
        if !v.is_empty() {
            tec.push_str(&format!("<tr><th>{k}</th><td>{v}</td></tr>"));
        }
    };
    dato("Buzón", format!("{} (carpeta {})", esc(d.buzon), esc(d.carpeta)));
    dato("Identificador del mensaje", esc(m.message_id().unwrap_or("No consta")));
    let pasos: String = mensaje::recorrido(&m)
        .into_iter()
        .map(|(t, f)| format!("<li>{}{}</li>", f.map(|f| format!("<b>{}</b> · ", fecha_larga(f))).unwrap_or_default(), esc(&t)))
        .collect();
    if !d.propio {
        dato("Servidores por los que pasó", if pasos.is_empty() { "No constan".into() } else { format!("<ol>{pasos}</ol>") });
        dato("Autenticidad del remitente", match mensaje::verificacion(&m) {
            Some(v) => ["spf", "dkim", "dmarc"]
                .iter()
                .filter_map(|k| {
                    v[k].as_str().map(|r| {
                        let r = match r { "pass" => "aprobado", "fail" => "no aprobado", "softfail" => "no aprobado (parcial)", "none" => "sin datos", "neutral" => "neutral", _ => "con error" };
                        format!("{}: {r}", k.to_uppercase())
                    })
                })
                .collect::<Vec<_>>()
                .join(" · ") + " (según el servidor que lo recibió)",
            None => "No consta el resultado de la verificación.".into(),
        });
    }
    dato("Tamaño del correo original", format!("{} bytes", d.crudo.len()));
    dato("Huella SHA-256 del correo original", format!("<span class=h>{}</span>", huella(d.crudo)));
    dato("Documento generado", format!("{}, con LexBuzon {}", fecha_larga(d.ahora), esc(d.version)));

    let nota = if d.propio {
        "Corresponde a la copia guardada en el buzón del remitente. Muestra que el correo se envió; por sí sola no acredita que el destinatario lo recibió o lo leyó."
    } else {
        "Los datos se tomaron del correo tal como lo guarda el servidor del buzón."
    };
    let b64 = base64::engine::general_purpose::STANDARD;
    let letra = |b: &[u8]| b64.encode(b);
    Ok(format!(
        r#"<!DOCTYPE html><html lang="es"><head><meta charset="utf-8"><title>{titulo}</title><style>
@font-face{{font-family:Poppins;src:url(data:font/woff2;base64,{p4})}}
@font-face{{font-family:Poppins;font-weight:500 900;src:url(data:font/woff2;base64,{p5})}}
@font-face{{font-family:Heros;src:url(data:font/woff2;base64,{h})}}
@page{{size:letter;margin:18mm 17mm 20mm;@bottom-left{{content:"{pie}";font:7.5pt Poppins,sans-serif;color:#454444}}@bottom-right{{content:"Página " counter(page) " de " counter(pages);font:7.5pt Poppins,sans-serif;color:#454444}}}}
*{{box-sizing:border-box}}
html{{-webkit-print-color-adjust:exact;print-color-adjust:exact}}
body{{margin:0;background:#fff;color:#161616;font:9.5pt/1.5 Poppins,sans-serif}}
h1{{font:400 17pt/1.2 Heros,Arial,sans-serif;margin:0 0 4mm;padding-bottom:3mm;border-bottom:1.5pt solid #2C2C2C}}
h2{{font:400 12pt/1.3 Heros,Arial,sans-serif;margin:8mm 0 2.5mm;color:#2C2C2C;break-after:avoid}}
table.d{{width:100%;border-collapse:collapse}}
table.d>tbody>tr>th{{width:46mm;text-align:left;vertical-align:top;font-weight:400;color:#454444;padding:1.2mm 4mm 1.2mm 0}}
table.d>tbody>tr>td{{padding:1.2mm 0;overflow-wrap:anywhere}}
table.d>tbody>tr{{border-bottom:.4pt solid #CFD0D4}}
b{{font-weight:500}}
.cuerpo{{position:relative;contain:paint;padding:1mm 0;overflow-wrap:anywhere;font-size:10pt}}
.lista{{width:100%;border-collapse:collapse;font-size:8.5pt}}
.lista th{{text-align:left;font-weight:400;color:#454444;border-bottom:.6pt solid #454444;padding:1mm 3mm 1mm 0}}
.lista td{{border-bottom:.4pt solid #CFD0D4;padding:1.2mm 3mm 1.2mm 0;vertical-align:top;overflow-wrap:anywhere}}
.n{{white-space:nowrap}}
.h{{font:7.5pt/1.4 Consolas,"DejaVu Sans Mono",monospace;overflow-wrap:anywhere}}
.tec{{font-size:8.3pt}} .tec ol{{margin:0;padding-left:4mm}} .tec li{{margin-bottom:1mm}}
.nota{{break-inside:avoid;margin-top:3mm;font-size:8pt;color:#454444}}
</style></head><body>
<h1>{titulo}</h1><table class=d>{filas}</table>
<h2>Mensaje</h2><div class=cuerpo><template shadowrootmode="open"><style>img{{max-width:100%;height:auto}}table{{max-width:100%}}pre,.texto{{white-space:pre-wrap;font:inherit;margin:0}}.sin-imagen{{display:none}}.cita,blockquote{{color:#454444}}</style>{cuerpo}</template></div>
{adjuntos}
<h2>Datos técnicos de respaldo</h2><table class="d tec">{tec}</table>
<p class=nota>Fechas en hora de El Salvador (UTC−6). {nota} Este PDF es una representación: la huella SHA-256 permite comprobar que el archivo original (.eml) no ha cambiado desde que se generó el documento.</p>
</body></html>"#,
        titulo = if d.propio { "Correo electrónico enviado" } else { "Correo electrónico recibido" },
        pie = esc(m.message_id().unwrap_or("")).replace('\\', "").chars().take(90).collect::<String>(),
        cuerpo = d.cuerpo.replace("</template", "&lt;/template"),
        p4 = letra(include_bytes!("../../ui/fonts/poppins-latin-400-normal.woff2")),
        p5 = letra(include_bytes!("../../ui/fonts/poppins-latin-500-normal.woff2")),
        h = letra(include_bytes!("../../ui/fonts/texgyreheros-regular.woff2")),
    ))
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn fechas() {
        assert_eq!(super::fecha_larga(1_798_686_245), "miércoles 30 de diciembre de 2026, 21:04:05");
        assert_eq!(super::nombre_sugerido(1_798_686_245, "Oficio 12/2026: respuesta"), "2026-12-30 2104 - Oficio 12_2026_ respuesta");
        assert_eq!(super::huella(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }
}
