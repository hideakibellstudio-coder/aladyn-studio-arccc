// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use engine::{
    DocumentEngine, NativeTabletInfo, PointerSample, Rect, TabletHardwareManager,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Mutex;
use tauri::State;

#[derive(Serialize, Deserialize)]
pub struct EngineStats {
    pub active_tiles: usize,
    pub allocated_kib: f32,
    pub layer_count: usize,
    pub architecture: String,
    pub engine_status: String,
}

pub struct AppState {
    pub engine: Mutex<DocumentEngine>,
}

#[tauri::command]
fn query_tablets() -> Vec<NativeTabletInfo> {
    TabletHardwareManager::query_system_tablets()
}

#[tauri::command]
fn get_native_engine_stats(state: State<AppState>) -> EngineStats {
    let engine = state.engine.lock().unwrap();
    let mut total_tiles = 0;
    for l in engine.layer_stack.layers() {
        total_tiles += l.grid.active_tile_count();
    }
    if let Some(ref scratch) = engine.scratch_grid {
        total_tiles += scratch.active_tile_count();
    }

    EngineStats {
        active_tiles: total_tiles,
        allocated_kib: engine.get_allocated_kib(),
        layer_count: engine.layer_stack.layers().len(),
        architecture: "ARCcC 5-Pillar Native Desktop Engine (Rust 2021 / Win32 DirectInk)".to_string(),
        engine_status: "Totalmente transcrito e operacional em Rust/Desktop".to_string(),
    }
}

#[tauri::command]
fn native_begin_stroke(state: State<AppState>, sample: PointerSample) -> Option<Rect> {
    let mut engine = state.engine.lock().unwrap();
    engine.begin_stroke(sample)
}

#[tauri::command]
fn native_continue_stroke(state: State<AppState>, sample: PointerSample) -> Option<Rect> {
    let mut engine = state.engine.lock().unwrap();
    engine.continue_stroke(sample)
}

#[tauri::command]
fn native_end_stroke(state: State<AppState>) -> Option<Rect> {
    let mut engine = state.engine.lock().unwrap();
    engine.end_stroke()
}

#[tauri::command]
fn native_undo(state: State<AppState>) -> bool {
    let mut engine = state.engine.lock().unwrap();
    engine.undo()
}

#[tauri::command]
fn native_redo(state: State<AppState>) -> bool {
    let mut engine = state.engine.lock().unwrap();
    engine.redo()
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

fn main() {
    let app_state = AppState {
        engine: Mutex::new(DocumentEngine::new(1024, 768)),
    };

    tauri::Builder::default()
        .manage(app_state)
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            query_tablets,
            get_native_engine_stats,
            native_begin_stroke,
            native_continue_stroke,
            native_end_stroke,
            native_undo,
            native_redo,
            save_artwork_file,
            read_artwork_file,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar aplicativo desktop Aladyn Studio");
}
