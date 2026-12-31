//! Lo que depende de Windows: ventanas para elegir archivos, adjuntos, PDF, inicio automático y versión.
use crate::{actualizar, papel, Motor};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

fn temporal() -> PathBuf {
    std::env::temp_dir().join("LexBuzon")
}
/// Los adjuntos abiertos en sesiones anteriores no deben quedarse en la computadora.
pub fn limpiar_temporales() {
    let _ = std::fs::remove_dir_all(temporal());
}

/// Marca el archivo como llegado de internet: Word y Excel lo abren en vista protegida.
fn marcar_origen(ruta: &Path) {
    #[cfg(windows)]
    {
        let mut r = ruta.as_os_str().to_os_string();
        r.push(":Zone.Identifier");
        let _ = std::fs::write(r, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(not(windows))]
    let _ = ruta;
}

fn elegir_destino(app: &AppHandle, titulo: &str, nombre: &str, tipo: Option<(&str, &str)>) -> Option<PathBuf> {
    // En las pruebas automáticas no hay quien use la ventana de Windows.
    if let Some(d) = std::env::var_os("LEXBUZON_GUARDAR") {
        return Some(PathBuf::from(d).join(nombre));
    }
    let mut d = app.dialog().file().set_title(titulo).set_file_name(nombre);
    if let Some(v) = app.get_webview_window("principal") {
        d = d.set_parent(&v);
    }
    if let Some((n, x)) = tipo {
        d = d.add_filter(n, &[x]);
    }
    d.blocking_save_file()?.into_path().ok()
}

/// Un nombre libre: nunca se sustituye un archivo sin preguntar.
fn libre(ruta: PathBuf) -> PathBuf {
    let (base, ext) = (ruta.with_extension(""), ruta.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default());
    (2..).map(|i| PathBuf::from(format!("{} ({i}).{ext}", base.display()))).find(|r| !r.exists()).filter(|_| ruta.exists()).unwrap_or(ruta)
}

pub fn hacer(app: &AppHandle, que: &str, v: &Value) -> Result<Value, String> {
    use tauri_plugin_autostart::ManagerExt;
    use tauri_plugin_opener::OpenerExt;
    let b = app.state::<Motor>().inner().clone();
    let version = app.package_info().version.to_string();
    let no = |e: std::io::Error| format!("No se pudo guardar: {e}");
    match que {
        "version" => Ok(json!(version)),
        "tema" => {
            if let Some(w) = app.get_webview_window("principal") {
                let _ = w.set_theme(Some(if v["oscuro"] == false { tauri::Theme::Light } else { tauri::Theme::Dark }));
            }
            Ok(Value::Null)
        }
        "arranque" => Ok(json!(app.autolaunch().is_enabled().unwrap_or(false))),
        "poner_arranque" => {
            let a = app.autolaunch();
            if v["valor"] == true { a.enable() } else { a.disable() }.map_err(|e| format!("Windows no lo permitió: {e}"))?;
            Ok(Value::Null)
        }
        "elegir_adjuntos" => {
            if let Some(d) = std::env::var_os("LEXBUZON_GUARDAR") {
                return Ok(b.anexar(PathBuf::from(d).join("Escrito de prueba.pdf")).into_iter().collect());
            }
            let mut d = app.dialog().file().set_title("Adjuntar archivos");
            if let Some(w) = app.get_webview_window("principal") {
                d = d.set_parent(&w);
            }
            let l = d.blocking_pick_files().unwrap_or_default();
            Ok(l.into_iter().filter_map(|f| b.anexar(f.into_path().ok()?)).collect())
        }
        "guardar_adjunto" => {
            let a = b.adjunto(v)?;
            let Some(r) = elegir_destino(app, "Guardar adjunto", &a.nombre, None) else { return Ok(Value::Null) };
            std::fs::write(&r, a.datos).map_err(no)?;
            marcar_origen(&r);
            Ok(json!(true))
        }
        "abrir_adjunto" => {
            let a = b.adjunto(v)?;
            if nucleo::mensaje::peligroso(&a.nombre) {
                return Err("Ese tipo de archivo no se abre desde el correo.".into());
            }
            let dir = temporal().join(format!("{}-{}", v["id"], v["indice"]));
            std::fs::create_dir_all(&dir).map_err(no)?;
            let r = dir.join(&a.nombre);
            // Si ya está abierto en otro programa, se usa esa misma copia.
            if let Err(e) = std::fs::write(&r, a.datos) {
                if !r.exists() {
                    return Err(no(e));
                }
            }
            marcar_origen(&r);
            app.opener().open_path(r.to_string_lossy(), None::<&str>).map_err(|_| "Windows no tiene un programa para abrir ese archivo. Guárdelo e intente desde la carpeta.".to_string())?;
            Ok(Value::Null)
        }
        "abrir_enlace" => {
            let u = v["enlace"].as_str().unwrap_or_default();
            if !(u.starts_with("https://") || u.starts_with("http://")) || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err("Ese enlace no se puede abrir.".into());
            }
            app.opener().open_url(u, None::<&str>).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "documento" => Ok(json!(b.documento(v, &version)?.0)),
        "exportar" => {
            let (html, nombre) = b.documento(v, &version)?;
            let Some(r) = elegir_destino(app, "Exportar correo en PDF", &format!("{nombre}.pdf"), Some(("Documento PDF", "pdf"))) else { return Ok(Value::Null) };
            let r = if r.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { r } else { PathBuf::from(format!("{}.pdf", r.display())) };
            papel::guardar_pdf(app, html, &r)?;
            if v["respaldo"] == true {
                std::fs::write(libre(r.with_extension("eml")), b.crudo(v)?).map_err(no)?;
            }
            Ok(json!(r.to_string_lossy()))
        }
        "buscar_version" => Ok(json!(actualizar::revisar(&version)?.map(|n| json!({"version": n.version})))),
        "actualizar" => {
            let n = actualizar::revisar(&version)?.ok_or("Ya tiene la última versión.")?;
            let r = actualizar::descargar(&n)?;
            actualizar::instalar(&r)?;
            app.exit(0);
            Ok(Value::Null)
        }
        _ => Err(format!("Orden desconocida: {que}")),
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn nunca_sustituye() {
        let d = std::env::temp_dir().join("lexbuzon-libre");
        std::fs::create_dir_all(&d).unwrap();
        let r = d.join("2026 - S.A. de C.V.eml");
        let _ = std::fs::remove_file(&r);
        assert_eq!(super::libre(r.clone()), r);
        std::fs::write(&r, "x").unwrap();
        assert_ne!(super::libre(r.clone()), r);
    }
}
