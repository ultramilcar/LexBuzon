//! Convierte un correo en PDF con el mismo motor que lo dibuja en pantalla.
use std::{collections::HashMap, path::Path, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex}};
use tauri::{http, AppHandle, Manager};

/// Documentos listos para una ventana oculta, por número.
#[derive(Default)]
pub struct Papeles(Mutex<HashMap<String, String>>, AtomicU64);

/// La página del documento no puede ejecutar nada ni pedir más que imágenes.
const POLITICA: &str = "default-src 'none'; img-src data: https: http:; style-src 'unsafe-inline'; font-src data:";

pub fn servir(app: &AppHandle, r: http::Request<Vec<u8>>) -> http::Response<Vec<u8>> {
    let n = r.uri().path().trim_matches('/').to_string();
    let html = app.state::<Papeles>().0.lock().unwrap().get(&n).cloned();
    http::Response::builder()
        .status(if html.is_some() { 200 } else { 404 })
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Content-Security-Policy", POLITICA)
        .header("Referrer-Policy", "no-referrer")
        .body(html.unwrap_or_default().into_bytes())
        .unwrap()
}

#[cfg(windows)]
pub fn guardar_pdf(app: &AppHandle, html: String, ruta: &Path) -> Result<(), String> {
    use std::{sync::mpsc, time::Duration};
    use tauri::{webview::PageLoadEvent, WebviewUrl, WebviewWindowBuilder};
    let p = app.state::<Papeles>();
    let n = p.1.fetch_add(1, Relaxed).to_string();
    p.0.lock().unwrap().insert(n.clone(), html);
    let (tx, rx) = mpsc::channel();
    let v = WebviewWindowBuilder::new(app, format!("papel{n}"), WebviewUrl::CustomProtocol(format!("papel://localhost/{n}").parse().unwrap()))
        .visible(false)
        .skip_taskbar(true)
        .inner_size(816., 1056.)
        .on_page_load(move |_, e| {
            if e.event() == PageLoadEvent::Finished {
                let _ = tx.send(());
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    let r = (|| {
        // Si una imagen de internet no termina de cargar, se sigue sin ella.
        let _ = rx.recv_timeout(Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(350));
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        let destino = ruta.to_string_lossy().into_owned();
        let tx2 = tx.clone();
        v.with_webview(move |w| {
            if let Err(e) = unsafe { imprimir(w, &destino, tx) } {
                let _ = tx2.send(Err(e.message()));
            }
        })
        .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(60)).map_err(|_| "El PDF tardó demasiado en generarse.".to_string())?
    })();
    p.0.lock().unwrap().remove(&n);
    let _ = v.destroy();
    r
}

#[cfg(windows)]
unsafe fn imprimir(w: tauri::webview::PlatformWebview, destino: &str, tx: std::sync::mpsc::Sender<Result<(), String>>) -> windows_core::Result<()> {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, PrintToPdfCompletedHandler};
    use windows_core::{Interface, HSTRING};
    let core: ICoreWebView2_7 = w.controller().CoreWebView2()?.cast()?;
    let entorno: ICoreWebView2Environment6 = w.environment().cast()?;
    let a = entorno.CreatePrintSettings()?;
    // Tamaño carta; los márgenes y el número de página los pone el propio documento.
    a.SetPageWidth(8.5)?;
    a.SetPageHeight(11.0)?;
    a.SetShouldPrintBackgrounds(true)?;
    a.SetShouldPrintHeaderAndFooter(false)?;
    let listo = PrintToPdfCompletedHandler::create(Box::new(move |r, bien| {
        let _ = tx.send(match r {
            Err(e) => Err(e.message()),
            Ok(()) if bien => Ok(()),
            Ok(()) => Err("No se pudo guardar el PDF. Si está abierto en otro programa, ciérrelo e intente de nuevo.".into()),
        });
        Ok(())
    }));
    core.PrintToPdf(&HSTRING::from(destino), &a, &listo)
}

#[cfg(not(windows))]
pub fn guardar_pdf(app: &AppHandle, _: String, _: &Path) -> Result<(), String> {
    app.state::<Papeles>().1.fetch_add(1, Relaxed);
    Err("Solo disponible en Windows.".into())
}
