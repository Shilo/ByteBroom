#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;

use bytebroom_core::model::Event;
use tauri::ipc::Channel;

/// Streams what it finds. Runs off the main thread so the window stays responsive.
#[tauri::command]
async fn scan(events: Channel<Event>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        // A closed window drops the channel; the scan then finishes unheard.
        bytebroom_core::scan::run(&|event| {
            let _ = events.send(event);
        });
    })
    .await
    .map_err(|error| error.to_string())
}

/// Shows a folder in File Explorer. Explorer gets one existing folder and nothing else,
/// so a crafted name cannot start a program.
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let path = Path::new(&path);
    if !path.is_absolute() || !path.is_dir() {
        return Err("not a folder".into());
    }
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![scan, open_folder])
        .run(tauri::generate_context!())
        .expect("ByteBroom could not start");
}
