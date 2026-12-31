//! Conexiones web seguras (Gravatar y Google Drive).
use std::time::Duration;

fn seguridad() -> ureq::tls::TlsConfig {
    use ureq::tls::*;
    #[cfg(feature = "propia")]
    return TlsConfig::builder().provider(TlsProvider::Rustls).root_certs(RootCerts::WebPki).build();
    #[cfg(not(feature = "propia"))]
    TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()
}

/// `tiempo`: tope para toda la consulta. Los códigos de error se entregan como respuesta, para poder leer el motivo.
pub fn agente(tiempo: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(seguridad())
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_global(Some(tiempo))
        .http_status_as_error(false)
        .build()
        .into()
}
