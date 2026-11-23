// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tablet_win32;
mod native_session;

use native_session::{NativeEngineSession, NativeSessionRequest};
use tablet_win32::{NativeTabletInfo, TabletHardwareManager};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Mutex;
use tauri::{Manager, State};

#[derive(Serialize, Deserialize)]
pub struct EngineStats {
    pub active_tiles: usize,
    pub allocated_kib: f32,
    pub layer_count: usize,
    pub architecture: String,
    pub engine_status: String,
}

pub struct AppState {
    pub session: Mutex<NativeEngineSession>,
}

#[tauri::command]
fn query_tablets() -> Vec<NativeTabletInfo> {
    TabletHardwareManager::query_system_tablets()
}

#[tauri::command]
fn get_native_engine_stats(state: State<AppState>) -> EngineStats {
    let session = state.session.lock().unwrap();
    let total_tiles = session.engine.get_all_active_tiles().len();
    let layer_count = session.engine.get_layers_metadata().len();

    EngineStats {
        active_tiles: total_tiles,
        allocated_kib: (total_tiles * 64) as f32,
        layer_count,
        architecture: "ARCcC Native Engine Session protocol v1 (Rust)".to_string(),
        engine_status: "Owner nativo versionado e isolado; integração do CanvasViewport ainda não cortada".to_string(),
    }
}

#[tauri::command]
fn native_session_bootstrap(state: State<AppState>) -> Result<tauri::ipc::Response, String> {
    let session = state.session.lock().unwrap();
    session.bootstrap_frame().map(tauri::ipc::Response::new)
}

#[tauri::command]
fn native_session_frame(
    state: State<AppState>,
    request: NativeSessionRequest,
) -> Result<tauri::ipc::Response, String> {
    let mut session = state.session.lock().unwrap();
    session.execute_frame(request).map(tauri::ipc::Response::new)
}

#[tauri::command]
fn native_session_export_lumen(state: State<AppState>) -> Result<String, String> {
    let session = state.session.lock().unwrap();
    session.export_document()
}

#[tauri::command]
fn save_artwork_file(path: String, data: Vec<u8>) -> Result<String, String> {
    fs::write(&path, &data).map_err(|e| format!("Falha ao salvar arquivo: {}", e))?;
    Ok(format!("Arquivo salvo com sucesso em: {}", path))
}

#[tauri::command]
fn read_artwork_file(path: String) -> Result<Vec<u8>, String> {
    fs::read(&path).map_err(|e| format!("Falha ao ler arquivo: {}", e))
}

fn log_startup(msg: &str) {
    println!("{}", msg);
    let log_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("aladyn_startup.log")))
        .unwrap_or_else(|| std::path::PathBuf::from("aladyn_startup.log"));
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
        use std::io::Write;
        let _ = writeln!(file, "{}", msg);
        let _ = file.flush();
    }
}

fn main() {
    let log_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("aladyn_startup.log")))
        .unwrap_or_else(|| std::path::PathBuf::from("aladyn_startup.log"));
    let _ = std::fs::write(&log_path, "=== Aladyn Studio Desktop Startup ===\n");
    std::panic::set_hook(Box::new(|panic_info| {
        let msg = format!("[PANIC]: {}", panic_info);
        log_startup(&msg);
    }));
    log_startup("[DESKTOP] Initializing Aladyn Studio Native Host...");
    let app_state = AppState {
        session: Mutex::new(NativeEngineSession::new()),
    };
    log_startup("[DESKTOP] AppState ready.");

    let builder = tauri::Builder::default()
        .manage(app_state)
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                log_startup("[DESKTOP] Setup hook: Window 'main' found. Requesting show & focus.");
                let _ = window.show();
                let _ = window.set_focus();
            } else {
                log_startup("[DESKTOP] Setup hook executed. Main window created.");
            }
            Ok(())
        })
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            query_tablets,
            get_native_engine_stats,
            native_session_bootstrap,
            native_session_frame,
            native_session_export_lumen,
            save_artwork_file,
            read_artwork_file
        ]);

    log_startup("[DESKTOP] Launching Tauri application context...");
    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| {
        match event {
            tauri::RunEvent::Ready => log_startup("[TAURI EVENT] Ready"),
            tauri::RunEvent::Resumed => log_startup("[TAURI EVENT] Resumed"),
            tauri::RunEvent::Exit => log_startup("[TAURI EVENT] Exit requested"),
            tauri::RunEvent::ExitRequested { api: _, .. } => {
                log_startup("[TAURI EVENT] ExitRequested");
            }
            tauri::RunEvent::WindowEvent { label, event, .. } => {
                log_startup(&format!("[TAURI WINDOW EVENT] {} : {:?}", label, event));
            }
            _ => {}
        }
    });
}
