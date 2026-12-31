//! Conexión con el servidor de correo: recibir (IMAP) y enviar (SMTP), siempre cifrada.
use crate::Cuenta;
use lettre::transport::smtp::{authentication::Credentials, client::{Tls, TlsParameters}, extension::ClientId};
use native_tls::TlsStream;
use std::{net::{TcpStream, ToSocketAddrs}, time::Duration};

pub type Sesion = imap::Session<TlsStream<TcpStream>>;

#[derive(Debug, Clone, PartialEq)]
pub enum Fallo {
    /// El servidor no aceptó la contraseña.
    Clave,
    /// No hay conexión.
    Red(String),
    Otro(String),
}
impl Fallo {
    pub fn texto(&self) -> String {
        match self {
            Fallo::Clave => "El servidor no aceptó el correo o la contraseña.".into(),
            Fallo::Red(t) | Fallo::Otro(t) => t.clone(),
        }
    }
}

/// El certificado solo se omite con un servidor de pruebas en la misma computadora.
fn local(servidor: &str) -> bool {
    servidor == "localhost" || servidor == "127.0.0.1"
}

pub fn es_red(e: &imap::Error) -> bool {
    use imap::Error::*;
    matches!(e, Io(_) | ConnectionLost | Bye(_) | Tls(_) | TlsHandshake(_) | TagMismatch(_) | Parse(_))
}
pub fn texto(e: imap::Error) -> String {
    match e {
        ref x if es_red(x) => "Se perdió la conexión con el servidor. Revise su internet e intente de nuevo.".into(),
        imap::Error::No(n) => format!("El servidor no lo permitió: {}", n.information),
        x => format!("El servidor respondió algo inesperado: {x}"),
    }
}

pub fn recibir(c: &Cuenta, clave: &str) -> Result<Sesion, Fallo> {
    let red = |que: String| Fallo::Red(que);
    let sin = format!("No se pudo conectar con {}. Revise su internet y los datos del servidor.", c.imap);
    let dirs = (c.imap.as_str(), c.puerto_imap).to_socket_addrs().map_err(|_| red(sin.clone()))?;
    let tcp = dirs.into_iter().find_map(|d| TcpStream::connect_timeout(&d, Duration::from_secs(15)).ok()).ok_or_else(|| red(sin.clone()))?;
    tcp.set_read_timeout(Some(Duration::from_secs(60))).ok();
    tcp.set_write_timeout(Some(Duration::from_secs(60))).ok();
    tcp.set_nodelay(true).ok();
    let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(local(&c.imap)).build().map_err(|e| Fallo::Otro(e.to_string()))?;
    let flujo = tls.connect(&c.imap, tcp).map_err(|e| match e {
        native_tls::HandshakeError::Failure(_) => Fallo::Red(format!("No se pudo establecer una conexión segura con {}.", c.imap)),
        _ => red(sin.clone()),
    })?;
    let mut cliente = imap::Client::new(flujo);
    cliente.read_greeting().map_err(|_| red(sin.clone()))?;
    cliente.login(&c.correo, clave).map_err(|(e, _)| match e {
        imap::Error::No(n) => {
            let t = n.information.to_uppercase();
            if t.contains("UNAVAILABLE") || t.contains("INTERNAL") || t.contains("TEMPORARY") || t.contains("TOO MANY") {
                Fallo::Red("El servidor de correo no está disponible por el momento.".into())
            } else {
                Fallo::Clave
            }
        }
        imap::Error::Validate(_) => Fallo::Otro("La contraseña tiene un signo que el servidor no admite.".into()),
        e => Fallo::Red(texto(e)),
    })
}

pub fn enviar(c: &Cuenta, clave: &str) -> Result<lettre::SmtpTransport, Fallo> {
    let otro = |e: lettre::transport::smtp::Error| Fallo::Otro(e.to_string());
    let tls = TlsParameters::builder(c.smtp.clone()).dangerous_accept_invalid_certs(local(&c.smtp)).build().map_err(otro)?;
    // 465 es cifrado desde el inicio; 587 comienza en claro y exige pasar a cifrado antes de la contraseña.
    let tls = if c.puerto_smtp == 587 { Tls::Required(tls) } else { Tls::Wrapper(tls) };
    let dominio = c.correo.rsplit('@').next().unwrap_or("lexbuzon").to_string();
    Ok(lettre::SmtpTransport::builder_dangerous(&c.smtp)
        .port(c.puerto_smtp)
        .tls(tls)
        .hello_name(ClientId::Domain(dominio))
        .credentials(Credentials::new(c.correo.clone(), clave.into()))
        .timeout(Some(Duration::from_secs(60)))
        .build())
}

pub fn fallo_smtp(e: &lettre::transport::smtp::Error) -> Fallo {
    let codigo = e.status().map(|c| c.to_string()).unwrap_or_default();
    if codigo.starts_with("53") {
        return Fallo::Clave;
    }
    if e.is_permanent() || e.is_transient() {
        let mut t = e.to_string();
        if let Some(x) = std::error::Error::source(e) {
            t = x.to_string();
        }
        return Fallo::Otro(format!("El servidor rechazó el envío ({codigo}): {t}"));
    }
    Fallo::Red("No se pudo conectar con el servidor de envío. Revise su internet e intente de nuevo.".into())
}
