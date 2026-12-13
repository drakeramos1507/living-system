//! Tauri shell. The collector runs on its own background thread and never
//! depends on the webview; the UI only reads a bounded view model and sends
//! operator actions back through Tauri commands.

use living_core::engine::ViewState;
use living_core::engine::{DestinationDetail, GroupDetail, ProcessDetail, SnapshotCompare};
use living_core::settings::Settings;
use living_core::store::Store;
use living_core::Engine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::State;

struct AppState {
    engine: Arc<Mutex<Engine>>,
    paused: Arc<AtomicBool>,
}

fn engine_lock<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, Engine>, String> {
    state
        .engine
        .lock()
        .map_err(|_| "Engine lock was poisoned by a previous failure.".to_string())
}

#[tauri::command]
fn get_view(state: State<'_, AppState>) -> Result<ViewState, String> {
    Ok(engine_lock(&state)?.view())
}

#[tauri::command]
fn get_group(state: State<'_, AppState>, group_key: String) -> Result<Option<GroupDetail>, String> {
    Ok(engine_lock(&state)?.group_detail(&group_key))
}

#[tauri::command]
fn get_destination(
    state: State<'_, AppState>,
    address: String,
) -> Result<Option<DestinationDetail>, String> {
    Ok(engine_lock(&state)?.destination_detail(&address))
}

#[tauri::command]
fn get_process(
    state: State<'_, AppState>,
    process_key: String,
) -> Result<Option<ProcessDetail>, String> {
    Ok(engine_lock(&state)?.process_detail(&process_key))
}

#[tauri::command]
fn create_snapshot(state: State<'_, AppState>, name: String) -> Result<i64, String> {
    engine_lock(&state)?.create_snapshot(&name)
}

#[tauri::command]
fn compare_snapshot(state: State<'_, AppState>, id: i64) -> Result<SnapshotCompare, String> {
    engine_lock(&state)?.compare_snapshot(id)
}

#[tauri::command]
fn acknowledge_notifications(state: State<'_, AppState>) -> Result<(), String> {
    engine_lock(&state)?.acknowledge_all()
}

#[tauri::command]
fn classify(
    state: State<'_, AppState>,
    kind: String,
    key: String,
    class: String,
) -> Result<(), String> {
    engine_lock(&state)?.classify(&kind, &key, &class)
}

#[tauri::command]
fn clear_classification(
    state: State<'_, AppState>,
    kind: String,
    key: String,
) -> Result<(), String> {
    engine_lock(&state)?.clear_classification(&kind, &key)
}

#[tauri::command]
fn approve_entity(state: State<'_, AppState>, kind: String, key: String) -> Result<(), String> {
    engine_lock(&state)?.approve(&kind, &key)
}

#[tauri::command]
fn set_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    engine_lock(&state)?.set_settings(settings)
}

#[tauri::command]
fn set_paused(state: State<'_, AppState>, paused: bool) -> Result<(), String> {
    state.paused.store(paused, Ordering::SeqCst);
    let mut engine = engine_lock(&state)?;
    engine.set_paused(paused);
    Ok(())
}

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({
        "version": living_core::version(),
        "database": living_core::database_path().to_string_lossy(),
        "dataDir": living_core::data_dir().to_string_lossy(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store = match Store::open(&living_core::database_path()) {
        Ok(store) => store,
        Err(error) => {
            eprintln!(
                "Living System could not open its local database: {}\nPath: {}",
                error,
                living_core::database_path().display()
            );
            std::process::exit(1);
        }
    };
    let engine = match Engine::new(store) {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("Living System failed to start the collector: {}", error);
            std::process::exit(1);
        }
    };

    let engine = Arc::new(Mutex::new(engine));
    let paused = Arc::new(AtomicBool::new(false));
    let tick_engine = Arc::clone(&engine);
    let tick_paused = Arc::clone(&paused);

    std::thread::Builder::new()
        .name("living-collector".to_string())
        .spawn(move || loop {
            let interval = tick_engine
                .lock()
                .map(|engine| engine.refresh_ms())
                .unwrap_or(1500)
                .clamp(250, 30_000);
            std::thread::sleep(Duration::from_millis(interval));
            if tick_paused.load(Ordering::Relaxed) {
                continue;
            }
            match tick_engine.lock() {
                Ok(mut engine) => {
                    if let Err(error) = engine.tick() {
                        eprintln!("collector tick failed: {}", error);
                    }
                }
                Err(_) => break,
            }
        })
        .expect("spawn collector thread");

    tauri::Builder::default()
        .manage(AppState { engine, paused })
        .invoke_handler(tauri::generate_handler![
            get_view,
            get_group,
            get_destination,
            get_process,
            create_snapshot,
            compare_snapshot,
            acknowledge_notifications,
            classify,
            clear_classification,
            approve_entity,
            set_settings,
            set_paused,
            app_info
        ])
        .run(tauri::generate_context!())
        .expect("error while running Living System");
}
