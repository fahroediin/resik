//! The window: commands the UI may call, and the live data feed.

use crate::cleaner::{self, guard::Guard};
use crate::health::{self, Details};
use crate::monitor::Monitor;
use crate::paths::AppPaths;
use crate::platform::{self, Capabilities};
use crate::settings::{self, Settings};
use crate::storage;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const FEED_EVERY: Duration = Duration::from_secs(2);

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    admin: bool,
    capabilities: Capabilities,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleanable {
    finished_at: String,
    bytes: u64,
}

fn paths() -> Result<AppPaths, String> {
    AppPaths::from_env().map_err(|e| format!("{} is not set", e.0))
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        admin: platform::is_admin(),
        capabilities: platform::capabilities(),
    }
}

#[tauri::command]
fn get_settings() -> Settings {
    paths().map(|p| settings::load(&p.settings_file())).unwrap_or_default()
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    settings::save(&paths()?.settings_file(), &settings).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn system_details() -> Details {
    health::details()
}

#[tauri::command]
fn last_cleanable() -> Option<Cleanable> {
    storage::read_json(&paths().ok()?.last_measure_file())
}

#[tauri::command(async)]
fn measure_cleanable() -> Result<Cleanable, String> {
    let guard = Guard::for_current_user().map_err(|e| format!("{} is not set", e.0))?;
    let result = Cleanable {
        bytes: cleaner::measure_default(&guard),
        finished_at: chrono::Local::now().to_rfc3339(),
    };
    storage::write_json(&paths()?.last_measure_file(), &result).map_err(|e| e.to_string())?;
    Ok(result)
}

/// Samples are only taken while someone can see them.
fn feed(app: AppHandle) {
    let Ok(mut monitor) = Monitor::new() else { return };
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    while let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
        if visible && window.emit("sample", monitor.sample()).is_err() {
            return;
        }
        std::thread::sleep(FEED_EVERY);
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_settings,
            save_settings,
            system_details,
            last_cleanable,
            measure_cleanable
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || feed(handle));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Resik");
}
