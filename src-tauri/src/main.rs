#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod advisers;
mod desk;
mod programs;

use std::ffi::OsStr;
use std::fmt::Display;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bytebroom_core::advice::{self, Adviser, Review};
use bytebroom_core::model::{CleanEvent, Drive, Event};
use bytebroom_core::programs::shown::{Shown, Stopped};
use bytebroom_core::reach::{stays_here, windows_folder};
use bytebroom_core::scratch::{self, Scratch};
use bytebroom_core::update;
use bytebroom_core::walk::drives::Live;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow, WindowEvent};

use advisers::Advisers;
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

#[tauri::command]
async fn inspect_scratch(path: String) -> Result<Scratch, String> {
    in_background(move || scratch::inspect(Path::new(&path)).map_err(|error| error.to_string()))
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

/// The free space of each drive right now. `None` while nobody can see the window.
#[tauri::command]
async fn free_space(
    window: WebviewWindow,
    live: State<'_, Arc<Mutex<Live>>>,
) -> Result<Option<Vec<Drive>>, String> {
    if window.is_minimized().unwrap_or(false) {
        // Files can change now, and the disk can go to sleep after that. So the last answers do not count.
        *live.lock().unwrap() = Live::default();
        return Ok(None);
    }
    let live = live.inner().clone();
    in_background(move || Ok(Some(live.lock().unwrap().now()))).await
}

/// Ends the cleanup after the item it is working on.
#[tauri::command]
fn stop_cleaning(desk: State<'_, Arc<Desk>>) {
    desk.stop();
}

/// The AI apps on this PC, and the online services with an API key, that can give a second opinion.
#[tauri::command]
async fn find_advisers() -> Result<Vec<Adviser>, String> {
    in_background(|| Ok(advice::advisers())).await
}

/// Saves the API key of a service, or removes it. The window never gets one back.
#[tauri::command]
async fn set_key(adviser: Adviser, key: Option<String>) -> Result<(), String> {
    in_background(move || adviser.set_key(key.as_deref())).await
}

/// Asks an AI which of these items of the last scan may be worth keeping. It changes nothing.
/// Only a `full` review lets it read files.
#[tauri::command]
async fn ask_adviser(
    adviser: Adviser,
    ids: Vec<u32>,
    full: bool,
    language: String,
    desk: State<'_, Arc<Desk>>,
    advisers: State<'_, Arc<Advisers>>,
    handle: AppHandle,
) -> Result<Review, String> {
    let items = desk.items(&ids)?;
    let stop = advisers.begin();
    // Nobody puts instructions for an AI there.
    let folder = own_folder(&handle)?;
    in_background(move || Advisers::ask(&stop, adviser, &items, full, &language, &folder)).await
}

#[tauri::command]
fn stop_asking(advisers: State<'_, Arc<Advisers>>) {
    advisers.stop();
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

/// The number of a newer version, if there is one. Asks GitHub for it at most once a day.
#[tauri::command]
async fn find_update(app: AppHandle) -> Result<Option<String>, String> {
    let version = app.package_info().version.to_string();
    let folder = own_folder(&app)?;
    in_background(move || update::find(&version, &folder)).await
}

/// Shows a folder, or a file in its folder, in File Explorer. Without quotes, Explorer ends the
/// path at a comma and starts a program of that name. It also drops a space or dot at the end of
/// a name.
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let path = Path::new(&path);
    let is_plain = |name: &OsStr| !name.to_string_lossy().ends_with([' ', '.']);
    let is_known = path.is_absolute() && path.iter().all(is_plain) && stays_here(path);
    if !is_known || !path.exists() {
        return Err("not there".into());
    }
    // Without this, Explorer would open the file itself, and so run a program.
    let option = if path.is_dir() { "" } else { "/select," };
    // A name cannot hold a quote, and Explorer takes a forward slash for an option.
    let path: PathBuf = path.components().collect();
    explorer(option, path.display())
}

/// Shows the Recycle Bin, where a person can look at things and restore them.
#[tauri::command]
fn open_bin() -> Result<(), String> {
    explorer("", "shell:RecycleBinFolder")
}

/// Shows the terms in the browser. The window cannot name another page.
#[tauri::command]
fn open_terms() -> Result<(), String> {
    explorer("", "https://github.com/Shilo/Shilo/blob/main/TERMS.md")
}

/// Shows the page with the newest version in the browser. The window cannot name another page.
#[tauri::command]
fn open_download() -> Result<(), String> {
    explorer("", "https://github.com/Shilo/ByteBroom/releases/latest")
}

/// Opens a folder, or a web page in the browser.
fn explorer(option: &str, target: impl Display) -> Result<(), String> {
    // By its full path, or Windows would look for it beside `bytebroom.exe` first.
    let windows = windows_folder().ok_or("Windows has no folder")?;
    std::process::Command::new(windows.join("explorer.exe"))
        .raw_arg(format!("{option}\"{target}\""))
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Where ByteBroom may keep files of its own.
fn own_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_local_data_dir();
    folder.map_err(|error| error.to_string())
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
        .manage(Arc::new(Mutex::new(Live::default())))
        .manage(Arc::new(Programs::default()))
        .manage(Arc::new(Advisers::default()))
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
            inspect_scratch,
            clean,
            stop_cleaning,
            free_space,
            find_advisers,
            set_key,
            ask_adviser,
            stop_asking,
            look_at_programs,
            stop_programs,
            find_update,
            open_folder,
            open_bin,
            open_terms,
            open_download
        ])
        .run(tauri::generate_context!())
        .expect("ByteBroom could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    /// Only Explorer knows how it reads its argument. The release runs this test on GitHub.
    #[test]
    #[ignore = "opens real windows of File Explorer"]
    fn never_starts_a_program() {
        let root = std::env::temp_dir().join(format!("bytebroom-open-{}", std::process::id()));
        let folder = root.join("run.cmd,x").join("node_modules");
        fs::create_dir_all(&folder).unwrap();
        let programs = ["run.cmd", "run.cmd,y.cmd"].map(|name| root.join(name));
        for program in &programs {
            fs::write(program, "@echo ran> \"%~dp0marker\"\r\n").unwrap();
        }

        for path in [&folder, &programs[1]] {
            open_folder(path.to_string_lossy().into_owned()).unwrap();
        }
        std::thread::sleep(Duration::from_secs(5));

        let ran = root.join("marker").exists();
        fs::remove_dir_all(&root).unwrap();
        assert!(!ran);
    }

    #[test]
    fn opens_only_what_is_on_this_pc() {
        for path in [
            "src",
            r"\\localhost\C$",
            "//localhost/C$",
            r"C:\Windows.",
            r"C:\no such folder",
        ] {
            assert!(open_folder(path.into()).is_err(), "{path}");
        }
    }
}
