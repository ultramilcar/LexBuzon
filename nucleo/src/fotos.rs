//! Foto de las personas: la que el usuario asigna o la que publicaron en Gravatar.
use base64::Engine;
use std::{path::{Path, PathBuf}, time::Duration};

fn ruta(dir: &Path, correo: &str, ext: &str) -> PathBuf {
    dir.join("fotos").join(format!("{}.{ext}", crate::exportar::huella(correo.trim().to_lowercase().as_bytes())))
}
fn uri(b: &[u8]) -> Option<String> {
    let tipo = match b {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, ..] => "jpeg",
        [b'G', b'I', b'F', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return None,
    };
    Some(format!("data:image/{tipo};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

fn seguridad() -> ureq::tls::TlsConfig {
    use ureq::tls::*;
    #[cfg(feature = "propia")]
    return TlsConfig::builder().provider(TlsProvider::Rustls).root_certs(RootCerts::WebPki).build();
    #[cfg(not(feature = "propia"))]
    TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()
}

pub fn leer(dir: &Path, correo: &str, buscar: bool) -> Option<String> {
    if let Ok(b) = std::fs::read(ruta(dir, correo, "propia")) {
        return uri(&b);
    }
    if !buscar {
        return None;
    }
    let copia = ruta(dir, correo, "red");
    let reciente = std::fs::metadata(&copia).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|t| t < Duration::from_secs(30 * 86400));
    if reciente {
        return uri(&std::fs::read(&copia).ok()?);
    }
    let h = crate::exportar::huella(correo.trim().to_lowercase().as_bytes());
    let agente: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(seguridad())
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let b = match agente.get(format!("https://gravatar.com/avatar/{h}?s=160&d=404")).call() {
        Ok(mut r) => r.body_mut().with_config().limit(2 << 20).read_to_vec().ok()?,
        Err(ureq::Error::StatusCode(404)) => vec![],
        Err(_) => return None,
    };
    std::fs::create_dir_all(copia.parent()?).ok()?;
    std::fs::write(&copia, &b).ok()?;
    uri(&b)
}

/// Guarda la foto elegida (ya reducida por la interfaz); vacía, la quita.
pub fn poner(dir: &Path, correo: &str, datos: &str) -> Result<(), String> {
    let r = ruta(dir, correo, "propia");
    if datos.is_empty() {
        let _ = std::fs::remove_file(r);
        return Ok(());
    }
    let b = datos.split_once("base64,").and_then(|(_, b)| base64::engine::general_purpose::STANDARD.decode(b).ok()).filter(|b| uri(b).is_some()).ok_or("Esa imagen no se pudo usar.")?;
    std::fs::create_dir_all(r.parent().unwrap()).and_then(|_| std::fs::write(r, b)).map_err(|e| e.to_string())
}
