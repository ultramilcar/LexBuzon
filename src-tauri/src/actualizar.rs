//! Revisión de versiones nuevas en GitHub e instalación.
use serde::Deserialize;
use std::path::PathBuf;

const FUENTE: &str = "https://api.github.com/repos/ultramilcar/LexBuzon/releases/latest";
const DOCUMENTO: &str = "https://raw.githubusercontent.com/ultramilcar/LexBuzon/versiones/windows.json";
const INSTALADOR: &str = "LexBuzon-Instalador.exe";

#[derive(Deserialize)]
struct Publicacion {
    tag_name: String,
    assets: Vec<Archivo>,
}
#[derive(Deserialize)]
struct Archivo {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct Documento {
    version: String,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nueva {
    pub version: String,
    url: String,
    sha256: String,
}

fn numeros(v: &str) -> Vec<u32> {
    v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect()
}

fn agente() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_global(Some(std::time::Duration::from_secs(600)))
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .user_agent("LexBuzon")
        .build()
        .into()
}

/// Pide un documento sin aceptar copias guardadas en el camino.
fn pedir<T: serde::de::DeserializeOwned>(enlace: &str) -> Result<T, String> {
    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut r = agente()
        .get(format!("{enlace}?t={ahora}"))
        .header("Accept", "application/json")
        .header("Cache-Control", "no-cache")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(n) => format!("GitHub no respondió la consulta ({n}). Intente de nuevo en unos minutos."),
            _ => "No se pudo consultar GitHub. Revise su conexión a internet.".to_string(),
        })?;
    r.body_mut().read_json().map_err(|_| "GitHub respondió algo inesperado.".to_string())
}

/// La publicación más reciente, según la lista de GitHub.
fn de_la_lista() -> Result<Nueva, String> {
    let p: Publicacion = pedir(FUENTE)?;
    let a = p.assets.into_iter().find(|a| a.name == INSTALADOR).ok_or("La versión nueva aún no tiene instalador.")?;
    let sha256 = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).ok_or("La versión nueva no trae su comprobación de integridad.")?.to_lowercase();
    Ok(Nueva { version: p.tag_name.trim_start_matches('v').into(), url: a.browser_download_url, sha256 })
}

/// La misma respuesta por otro camino: un documento que se escribe al publicar y que no tiene límite de consultas.
fn del_documento() -> Result<Nueva, String> {
    let d: Documento = pedir(DOCUMENTO)?;
    if !d.version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err("GitHub respondió algo inesperado.".into());
    }
    Ok(Nueva { url: format!("https://github.com/ultramilcar/LexBuzon/releases/download/v{}/{INSTALADOR}", d.version), version: d.version, sha256: d.sha256.to_lowercase() })
}

/// `Ok(None)`: ya está al día. Solo se afirma si alguna de las dos fuentes contestó y ninguna ofrece algo más nuevo.
pub fn revisar(actual: &str) -> Result<Option<Nueva>, String> {
    elegir(actual, de_la_lista(), del_documento)
}

fn elegir(actual: &str, lista: Result<Nueva, String>, documento: impl FnOnce() -> Result<Nueva, String>) -> Result<Option<Nueva>, String> {
    let nueva = |n: &Nueva| numeros(&n.version) > numeros(actual);
    match lista {
        Ok(n) if nueva(&n) => Ok(Some(n)),
        lista => match (documento(), lista) {
            (Ok(n), _) if nueva(&n) => Ok(Some(n)),
            (Err(_), Err(e)) => Err(e),
            _ => Ok(None),
        },
    }
}

/// Descarga el instalador y confirma que llegó íntegro.
pub fn descargar(n: &Nueva) -> Result<PathBuf, String> {
    use sha2::Digest;
    let mal = |_| "La descarga se interrumpió. Intente de nuevo.".to_string();
    let mut r = agente().get(&n.url).call().map_err(mal)?;
    let b = r.body_mut().with_config().limit(200 << 20).read_to_vec().map_err(mal)?;
    let h: String = sha2::Sha256::digest(&b).iter().map(|b| format!("{b:02x}")).collect();
    if h != n.sha256 {
        return Err("El instalador descargado no coincide con el publicado. No se instaló.".into());
    }
    let ruta = std::env::temp_dir().join(format!("LexBuzon-{}-Instalador.exe", n.version));
    std::fs::write(&ruta, b).map_err(|e| e.to_string())?;
    Ok(ruta)
}

/// /P muestra solo el avance, /UPDATE conserva los accesos directos y /R abre el programa al final.
pub fn instalar(ruta: &std::path::Path) -> Result<(), String> {
    std::process::Command::new(ruta).args(["/P", "/UPDATE", "/R"]).spawn().map(|_| ()).map_err(|e| format!("No se pudo iniciar el instalador: {e}"))
}

#[cfg(test)]
mod pruebas {
    /// Con LEXBUZON_RED=1 consulta GitHub de verdad y descarga el instalador publicado.
    #[test]
    fn version_publicada() {
        if std::env::var_os("LEXBUZON_RED").is_none() {
            return;
        }
        let n = super::revisar("0.0.1").unwrap().expect("hay una versión publicada");
        assert_eq!(super::revisar(&n.version).unwrap(), None);
        let r = super::descargar(&n).unwrap();
        println!("publicada {} en {} ({} bytes)", n.version, r.display(), std::fs::metadata(&r).unwrap().len());
        let malo = super::Nueva { sha256: "00".into(), ..n };
        assert!(super::descargar(&malo).is_err());
    }
    #[test]
    fn dos_fuentes() {
        use super::{elegir, Nueva};
        let n = |v: &str| Ok(Nueva { version: v.into(), url: String::new(), sha256: String::new() });
        let mal = || Err("sin respuesta".to_string());
        let version = |r: Result<Option<Nueva>, String>| r.map(|n| n.map(|n| n.version));
        assert_eq!(version(elegir("1.0.0", n("1.2.0"), || panic!("no hacía falta"))), Ok(Some("1.2.0".into())));
        // Una lista atrasada o que no contesta no debe hacer creer que se está al día.
        assert_eq!(version(elegir("1.0.0", n("1.0.0"), || n("1.2.0"))), Ok(Some("1.2.0".into())));
        assert_eq!(version(elegir("1.0.0", mal(), || n("1.2.0"))), Ok(Some("1.2.0".into())));
        assert_eq!(version(elegir("1.2.0", n("1.2.0"), mal)), Ok(None));
        assert_eq!(version(elegir("1.2.0", mal(), mal)), Err("sin respuesta".into()));
    }
    #[test]
    fn orden_de_versiones() {
        assert!(super::numeros("v1.10.0") > super::numeros("1.9.3"));
        assert!(super::numeros("1.0.0") <= super::numeros("1.0.0"));
    }
}
