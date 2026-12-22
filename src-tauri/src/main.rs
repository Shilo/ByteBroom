#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desk;
mod programs;

use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bytebroom_core::model::{CleanEvent, Event};
use bytebroom_core::programs::shown::{Shown, Stopped};
use bytebroom_core::reach::stays_here;
use tauri::ipc::Channel;
use tauri::{AppHandle, State, WindowEvent};

use desk::Desk;
use programs::Programs;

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

/// Looks at the programs that AI apps left running. Takes a second.
#[tauri::command]
async fn look_at_programs(programs: State<'_, Arc<Programs>>) -> Result<Shown, String> {
    let programs = programs.inner().clone();
    in_background(move || programs.look()).await
}

/// Stops programs of the last look, by their numbers.
#[tauri::command]
async fn stop_programs(
    ids: Vec<u32>,
    programs: State<'_, Arc<Programs>>,
) -> Result<Vec<Stopped>, String> {
    let programs = programs.inner().clone();
    in_background(move || programs.stop(&ids)).await
}

/// Shows a folder in File Explorer. Without quotes, Explorer ends the path at a comma and starts
/// a program of that name. It also drops a space or dot at the end of a name.
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let path = Path::new(&path);
    let is_plain = |name: &OsStr| !name.to_string_lossy().ends_with([' ', '.']);
    let is_folder = path.is_absolute() && path.iter().all(is_plain) && stays_here(path);
    if !is_folder || !path.is_dir() {
        return Err("not a folder".into());
    }
    // A name cannot hold a quote, and Explorer takes a forward slash for an option.
    let path: PathBuf = path.components().collect();
    // By its full path, or Windows would look for it beside `bytebroom.exe` first.
    let windows = std::env::var_os("SystemRoot").ok_or("Windows has no folder")?;
    std::process::Command::new(Path::new(&windows).join("explorer.exe"))
        .raw_arg(format!("\"{}\"", path.display()))
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

async fn in_background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| error.to_string())?
}

fn main() {
    let desk = Arc::new(Desk::default());
    tauri::Builder::default()
        .manage(desk.clone())
        .manage(Arc::new(Programs::default()))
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
            look_at_programs,
            stop_programs,
            open_folder
        ])
        .run(tauri::generate_context!())
        .expect("ByteBroom could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    /// Opens a real File Explorer window, because only Explorer knows how it reads its argument.
    #[test]
    fn opening_a_folder_never_starts_a_program_beside_it() {
        let root = std::env::temp_dir().join(format!("bytebroom-open-{}", std::process::id()));
        let folder = root.join("run.cmd,x").join("node_modules");
        fs::create_dir_all(&folder).unwrap();
        fs::write(root.join("run.cmd"), "@echo ran> \"%~dp0marker\"\r\n").unwrap();

        open_folder(folder.to_string_lossy().into_owned()).unwrap();
        std::thread::sleep(Duration::from_secs(5));

        let ran = root.join("marker").exists();
        fs::remove_dir_all(&root).unwrap();
        assert!(!ran);
    }

    #[test]
    fn opens_only_folders_on_this_pc() {
        let program = std::env::current_exe().unwrap();
        for path in [
            "src",
            r"\\localhost\C$",
            "//localhost/C$",
            r"C:\Windows.",
            r"C:\no such folder",
            program.to_str().unwrap(),
        ] {
            assert!(open_folder(path.into()).is_err(), "{path}");
        }
    }
}
