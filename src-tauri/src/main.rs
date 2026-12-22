#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desk;

use std::path::Path;
use std::sync::Arc;

use bytebroom_core::model::{CleanEvent, Event};
use tauri::ipc::Channel;
use tauri::{AppHandle, State, WindowEvent};

use desk::Desk;

/// Streams what it finds. Runs off the main thread so the window stays responsive.
#[tauri::command]
async fn scan(events: Channel<Event>, desk: State<'_, Arc<Desk>>) -> Result<(), String> {
    let desk = desk.inner().clone();
    in_background(move || {
        desk.scan(&|event| {
            // A closed window drops the channel; the scan then finishes unheard.
            let _ = events.send(event);
        })
    })
    .await
}

/// Cleans items of the last scan, by their numbers. The window cannot name a path.
#[tauri::command]
async fn clean(
    ids: Vec<u32>,
    events: Channel<CleanEvent>,
    desk: State<'_, Arc<Desk>>,
    app: AppHandle,
) -> Result<(), String> {
    let desk = desk.inner().clone();
    in_background(move || {
        let result = desk.clean(&ids, &|event| {
            let _ = events.send(event);
        });
        if desk.wants_to_close() {
            app.exit(0);
        }
        result
    })
    .await
}

/// Ends the cleanup after the item it is working on.
#[tauri::command]
fn stop_cleaning(desk: State<'_, Arc<Desk>>) {
    desk.stop();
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

async fn in_background(
    job: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| error.to_string())?
}

fn main() {
    let desk = Arc::new(Desk::default());
    tauri::Builder::default()
        .manage(desk.clone())
        .on_window_event(move |_, event| {
            // Never quits in the middle of an item. The cleanup closes the app when it has stopped.
            if let WindowEvent::CloseRequested { api, .. } = event
                && desk.close_after_cleaning()
            {
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            scan,
            clean,
            stop_cleaning,
            open_folder
        ])
        .run(tauri::generate_context!())
        .expect("ByteBroom could not start");
}
