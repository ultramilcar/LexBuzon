//! Conexión con el servidor de correo: recibir (IMAP) y enviar (SMTP), siempre cifrada.
use crate::Cuenta;
use lettre::transport::smtp::{authentication::Credentials, client::{Tls, TlsParameters}, extension::ClientId};
use std::{io::{self, Read, Write}, net::{TcpStream, ToSocketAddrs}, time::Duration};

pub type Sesion = imap::Session<Flujo>;

trait Canal: Read + Write + Send {}
impl<T: Read + Write + Send> Canal for T {}

/// Conexión cifrada con el servidor, sin importar qué biblioteca la cifre.
pub struct Flujo {
    canal: Box<dyn Canal>,
    tcp: TcpStream,
}
impl Read for Flujo {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.canal.read(b)
    }
}
impl Write for Flujo {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.canal.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.canal.flush()
    }
}
impl imap::extensions::idle::SetReadTimeout for Flujo {
    fn set_read_timeout(&mut self, t: Option<Duration>) -> imap::Result<()> {
        self.tcp.set_read_timeout(t).map_err(imap::Error::Io)
    }
}

/// Prepara la seguridad propia una sola vez.
pub fn preparar() {
    #[cfg(feature = "propia")]
    let _ = proveedor().install_default();
}

/// `ring` se compila para Android sin herramientas adicionales.
#[cfg(feature = "propia")]
#[allow(deprecated)]
fn proveedor() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

#[cfg(all(feature = "sistema", not(feature = "propia")))]
fn cifrar(servidor: &str, tcp: TcpStream) -> Result<Box<dyn Canal>, String> {
    let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(local(servidor)).build().map_err(|e| e.to_string())?;
    Ok(Box::new(tls.connect(servidor, tcp).map_err(|e| e.to_string())?))
}

#[cfg(feature = "propia")]
fn cifrar(servidor: &str, mut tcp: TcpStream) -> Result<Box<dyn Canal>, String> {
    use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore, StreamOwned};
    use std::sync::{Arc, OnceLock};
    static NORMAL: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    let base = || ClientConfig::builder_with_provider(Arc::new(proveedor())).with_safe_default_protocol_versions().expect("protocolos");
    let config = if local(servidor) {
        Arc::new(base().dangerous().with_custom_certificate_verifier(Arc::new(prueba::SinRevisar)).with_no_client_auth())
    } else {
        NORMAL.get_or_init(|| Arc::new(base().with_root_certificates(RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }).with_no_client_auth())).clone()
    };
    let nombre = ServerName::try_from(servidor.to_string()).map_err(|e| e.to_string())?;
    let mut c = ClientConnection::new(config, nombre).map_err(|e| e.to_string())?;
    while c.is_handshaking() {
        c.complete_io(&mut tcp).map_err(|e| e.to_string())?;
    }
    Ok(Box::new(StreamOwned::new(c, tcp)))
}

/// Solo para el servidor de pruebas en la misma computadora.
#[cfg(feature = "propia")]
mod prueba {
    use rustls::{client::danger::*, pki_types::*, DigitallySignedStruct, Error, SignatureScheme};
    #[derive(Debug)]
    pub struct SinRevisar;
    impl ServerCertVerifier for SinRevisar {
        fn verify_server_cert(&self, _: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            super::proveedor().signature_verification_algorithms.supported_schemes()
        }
    }
}

/// Abre la conexión cifrada. `al_abrir` recibe el enchufe, para poder cortarlo desde fuera.
pub fn abrir(servidor: &str, puerto: u16, al_abrir: &dyn Fn(TcpStream)) -> Result<Flujo, Fallo> {
    let sin = || Fallo::Red(format!("No se pudo conectar con {servidor}. Revise su internet y los datos del servidor."));
    let dirs = (servidor, puerto).to_socket_addrs().map_err(|_| sin())?;
    let tcp = dirs.into_iter().find_map(|d| TcpStream::connect_timeout(&d, Duration::from_secs(15)).ok()).ok_or_else(sin)?;
    tcp.set_read_timeout(Some(Duration::from_secs(60))).ok();
    tcp.set_write_timeout(Some(Duration::from_secs(60))).ok();
    tcp.set_nodelay(true).ok();
    if let Ok(t) = tcp.try_clone() {
        al_abrir(t);
    }
    let espejo = tcp.try_clone().map_err(|_| sin())?;
    let canal = cifrar(servidor, tcp).map_err(|_| Fallo::Red(format!("No se pudo establecer una conexión segura con {servidor}.")))?;
    Ok(Flujo { canal, tcp: espejo })
}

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
    matches!(e, Io(_) | ConnectionLost | Bye(_) | TagMismatch(_) | Parse(_))
}
pub fn texto(e: imap::Error) -> String {
    match e {
        ref x if es_red(x) => "Se perdió la conexión con el servidor. Revise su internet e intente de nuevo.".into(),
        imap::Error::No(n) => format!("El servidor no lo permitió: {}", n.information),
        x => format!("El servidor respondió algo inesperado: {x}"),
    }
}

pub fn recibir(c: &Cuenta, clave: &str) -> Result<Sesion, Fallo> {
    recibir_con(c, clave, &|_| {})
}
pub fn recibir_con(c: &Cuenta, clave: &str, al_abrir: &dyn Fn(TcpStream)) -> Result<Sesion, Fallo> {
    let sin = format!("No se pudo conectar con {}. Revise su internet y los datos del servidor.", c.imap);
    let flujo = abrir(&c.imap, c.puerto_imap, al_abrir)?;
    let mut cliente = imap::Client::new(flujo);
    cliente.read_greeting().map_err(|_| Fallo::Red(sin.clone()))?;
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
    let tls = TlsParameters::builder(c.smtp.clone()).dangerous_accept_invalid_certs(local(&c.smtp)).dangerous_accept_invalid_hostnames(local(&c.smtp)).build().map_err(otro)?;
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
