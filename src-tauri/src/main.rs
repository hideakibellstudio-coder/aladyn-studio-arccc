// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod native_session;
mod tablet_win32;

use native_session::{
    NativeEngineSession, NativeSessionExportBufferRequest, NativeSessionRequest,
    NativeSessionThumbnailReadRequest,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Mutex;
use tablet_win32::{NativeTabletInfo, TabletHardwareManager};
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
fn query_tablets() -> Result<Vec<NativeTabletInfo>, String> {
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
        architecture: "ARCcC Native Engine Session protocol v2 (Rust)".to_string(),
        engine_status:
            "Owner Rust único via NativeEngineSession protocol v2 e NativeStudioBridgeAdapter"
                .to_string(),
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
    session
        .execute_frame(request)
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
fn native_session_export_lumen(state: State<AppState>) -> Result<String, String> {
    let session = state.session.lock().unwrap();
    session.export_document()
}

#[tauri::command]
fn native_session_read_layer_thumbnail(
    state: State<AppState>,
    request: NativeSessionThumbnailReadRequest,
) -> Result<tauri::ipc::Response, String> {
    let session = state.session.lock().unwrap();
    session
        .read_layer_thumbnail(request)
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
fn native_session_render_export_buffer(
    state: State<AppState>,
    request: NativeSessionExportBufferRequest,
) -> Result<tauri::ipc::Response, String> {
    let session = state.session.lock().unwrap();
    session
        .render_export_buffer(request)
        .map(tauri::ipc::Response::new)
}

fn required_ipc_header(
    request: &tauri::ipc::Request<'_>,
    name: &'static str,
) -> Result<String, String> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| {
            format!("NATIVE_RASTER_IMPORT|MISSING_HEADER|Missing or invalid {name} header.")
        })
}

fn parse_raster_header<T: std::str::FromStr>(
    request: &tauri::ipc::Request<'_>,
    name: &'static str,
) -> Result<T, String> {
    let value = required_ipc_header(request, name)?;
    value.parse::<T>().map_err(|_| {
        format!("NATIVE_RASTER_IMPORT|INVALID_HEADER|Header {name} has an invalid value.")
    })
}

fn decode_percent_encoded_header(value: &str) -> Result<String, String> {
    fn hex_value(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }

    let source = value.as_bytes();
    let mut decoded = Vec::with_capacity(source.len());
    let mut index = 0;
    while index < source.len() {
        if source[index] == b'%' {
            if index + 2 >= source.len() {
                return Err(
                    "NATIVE_RASTER_IMPORT|INVALID_DOCUMENT_NAME|Malformed percent escape."
                        .to_string(),
                );
            }
            let high = hex_value(source[index + 1]);
            let low = hex_value(source[index + 2]);
            let (Some(high), Some(low)) = (high, low) else {
                return Err(
                    "NATIVE_RASTER_IMPORT|INVALID_DOCUMENT_NAME|Malformed percent escape."
                        .to_string(),
                );
            };
            decoded.push((high << 4) | low);
            index += 3;
        } else {
            decoded.push(source[index]);
            index += 1;
        }
    }

    String::from_utf8(decoded).map_err(|_| {
        "NATIVE_RASTER_IMPORT|INVALID_DOCUMENT_NAME|Document name is not valid UTF-8.".to_string()
    })
}

#[tauri::command]
fn native_session_import_raster(
    state: State<AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<tauri::ipc::Response, String> {
    let protocol_version: u16 = parse_raster_header(&request, "x-aladyn-protocol-version")?;
    let session_id = required_ipc_header(&request, "x-aladyn-session-id")?;
    let sequence: u64 = parse_raster_header(&request, "x-aladyn-sequence")?;
    let expected_state_revision: u64 = parse_raster_header(&request, "x-aladyn-state-revision")?;
    let expected_document_generation: u64 =
        parse_raster_header(&request, "x-aladyn-document-generation")?;
    let width: usize = parse_raster_header(&request, "x-aladyn-width")?;
    let height: usize = parse_raster_header(&request, "x-aladyn-height")?;
    let encoded_name = required_ipc_header(&request, "x-aladyn-document-name")?;
    let document_name = decode_percent_encoded_header(&encoded_name)?;

    let tauri::ipc::InvokeBody::Raw(rgba_bytes) = request.body() else {
        return Err(
            "NATIVE_RASTER_IMPORT|RAW_BODY_REQUIRED|Raster import requires an application/octet-stream body."
                .to_string(),
        );
    };

    let mut session = state.session.lock().unwrap();
    session
        .import_raster_rgba_frame(
            protocol_version,
            &session_id,
            sequence,
            expected_state_revision,
            expected_document_generation,
            width,
            height,
            document_name,
            rgba_bytes,
        )
        .map(tauri::ipc::Response::new)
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
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{}", msg);
        let _ = file.flush();
    }
}

#[cfg(test)]
mod raster_import_header_tests {
    use super::decode_percent_encoded_header;

    #[test]
    fn decodes_unicode_document_names_from_ipc_headers() {
        assert_eq!(
            decode_percent_encoded_header("foto-%C3%B3leo.png").unwrap(),
            "foto-óleo.png",
        );
        assert_eq!(
            decode_percent_encoded_header("brush%20study%20%231.png").unwrap(),
            "brush study #1.png",
        );
    }

    #[test]
    fn rejects_malformed_percent_encoding_and_invalid_utf8() {
        assert!(decode_percent_encoded_header("broken%2").is_err());
        assert!(decode_percent_encoded_header("broken%GG").is_err());
        assert!(decode_percent_encoded_header("%FF").is_err());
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
            native_session_read_layer_thumbnail,
            native_session_render_export_buffer,
            native_session_import_raster,
            save_artwork_file,
            read_artwork_file
        ]);

    log_startup("[DESKTOP] Launching Tauri application context...");
    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| match event {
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
    });
}
