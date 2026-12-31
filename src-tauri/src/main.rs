// Sin ventana de consola en Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizar;
mod claves;
mod papel;
mod sistema;

use nucleo::{Aviso, Buzones};
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, DragDropEvent, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

type Motor = Arc<Buzones>;

/// Órdenes de correo. Van fuera del hilo de la ventana, para que nunca se congele.
#[tauri::command]
async fn orden(app: AppHandle, que: String, datos: Value) -> Result<Value, String> {
    let b = app.state::<Motor>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || b.orden(&que, &datos)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn sistema(app: AppHandle, que: String, datos: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || sistema::hacer(&app, &que, &datos)).await.map_err(|e| e.to_string())?
}

pub fn mostrar(app: &AppHandle) {
    if let Some(v) = app.get_webview_window("principal") {
        let _ = v.unminimize();
        let _ = v.show();
        let _ = v.set_focus();
    }
}

fn avisar(app: &AppHandle, a: Aviso) {
    match a {
        Aviso::Cambio { cuenta } => {
            let _ = app.emit_to("principal", "aviso", json!({"tipo": "cambio", "cuenta": cuenta}));
        }
        Aviso::Despierta => {}
        Aviso::Nuevo { correos, .. } => {
            use tauri_plugin_notification::NotificationExt;
            if !app.try_state::<Motor>().is_some_and(|b| b.ajuste("avisos", true)) {
                return;
            }
            let dato = |k: &str| correos[0][k].as_str().unwrap_or_default().to_string();
            let (de, asunto, cuantos) = (dato("de"), dato("asunto"), correos.len());
            let (titulo, texto) = if cuantos == 1 { (de, if asunto.is_empty() { "(sin asunto)".into() } else { asunto }) } else { (format!("{cuantos} correos nuevos"), format!("El más reciente, de {de}: {asunto}")) };
            let _ = app.notification().builder().title(titulo).body(texto).show();
        }
    }
}

fn main() {
    let en_silencio = std::env::args().any(|a| a == "--fondo");
    tauri::Builder::default()
        // Debe ir primero: una segunda apertura solo muestra la ventana que ya está.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| mostrar(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--fondo"])))
        .register_uri_scheme_protocol("papel", |ctx, r| papel::servir(ctx.app_handle(), r))
        .manage(papel::Papeles::default())
        .invoke_handler(tauri::generate_handler![orden, sistema])
        .setup(move |app| {
            let h = app.handle().clone();
            let dir = match std::env::var_os("LEXBUZON_DATOS") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            sistema::limpiar_temporales();
            // El motor avisa por la ventana, que se crea después: los avisos previos no hacen falta.
            static APP: OnceLock<AppHandle> = OnceLock::new();
            let _ = APP.set(h.clone());
            let b: Motor = Arc::new(Buzones::abrir(dir, Box::new(claves::Credenciales), Box::new(|a| if let Some(h) = APP.get() { avisar(h, a) }))?);
            app.manage(b);

            let v = WebviewWindowBuilder::new(app, "principal", WebviewUrl::App("index.html".into()))
                .title("LexBuzon")
                .inner_size(1280., 820.)
                .min_inner_size(820., 560.)
                .center()
                .theme(Some(tauri::Theme::Dark))
                .background_color(tauri::webview::Color(22, 22, 22, 255))
                .visible(!en_silencio)
                // El título lleva la cantidad de correos sin abrir.
                .on_document_title_changed(|v, t| drop(v.set_title(&t)))
                // Nada de un correo puede llevar la ventana a otra página.
                .on_navigation(|u| u.scheme() == "tauri" || (u.scheme() == "http" && u.host_str() == Some("tauri.localhost")) || u.scheme() == "about")
                .build()?;
            // En pantallas pequeñas la ventana no cabría completa.
            if let (Ok(Some(m)), false) = (v.primary_monitor(), en_silencio) {
                let t = m.size().to_logical::<f64>(m.scale_factor());
                if t.width < 1320. || t.height < 920. {
                    let _ = v.maximize();
                }
            }
            let w = v.clone();
            v.on_window_event(move |e| match e {
                WindowEvent::CloseRequested { api, .. } => {
                    let app = w.app_handle();
                    if app.state::<Motor>().ajuste("fondo", true) {
                        api.prevent_close();
                        let _ = w.hide();
                    } else {
                        app.exit(0);
                    }
                }
                WindowEvent::DragDrop(DragDropEvent::Enter { .. }) => drop(w.emit_to("principal", "aviso", json!({"tipo": "arrastre", "encima": true}))),
                WindowEvent::DragDrop(DragDropEvent::Leave) => drop(w.emit_to("principal", "aviso", json!({"tipo": "arrastre", "encima": false}))),
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    let b = w.app_handle().state::<Motor>().inner().clone();
                    let l: Vec<Value> = paths.iter().filter_map(|p| b.anexar(p.clone())).collect();
                    let _ = w.emit_to("principal", "aviso", json!({"tipo": "arrastre", "encima": false}));
                    let _ = w.emit_to("principal", "aviso", json!({"tipo": "soltados", "archivos": l}));
                }
                _ => {}
            });

            let menu = Menu::with_items(app, &[
                &MenuItem::with_id(app, "abrir", "Abrir LexBuzon", true, None::<&str>)?,
                &MenuItem::with_id(app, "escribir", "Redactar correo", true, None::<&str>)?,
                &MenuItem::with_id(app, "salir", "Salir", true, None::<&str>)?,
            ])?;
            TrayIconBuilder::with_id("reloj")
                .icon(app.default_window_icon().cloned().ok_or("sin icono")?)
                .tooltip("LexBuzon")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "abrir" => mostrar(app),
                    "escribir" => {
                        mostrar(app);
                        let _ = app.emit_to("principal", "aviso", json!({"tipo": "escribir"}));
                    }
                    "salir" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        mostrar(t.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar LexBuzon");
}
