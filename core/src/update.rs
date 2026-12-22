//! Asks GitHub whether there is a newer version of ByteBroom. It only tells: nothing is
//! downloaded or installed. GitHub learns nothing but that somebody asked.

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::run::{CURL_ARGUMENTS, curl, run};

const LATEST: &str = "https://api.github.com/repos/Shilo/ByteBroom/releases/latest";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const LIMIT: Duration = Duration::from_secs(30);

type Version = [u32; 3];

/// What GitHub said last, so that it is asked at most once a day.
#[derive(Serialize, Deserialize)]
struct Answer {
    time: SystemTime,
    /// `None` if the answer named no version.
    latest: Option<Version>,
}

/// The newest version, if it is newer than `current`. `folder` is ByteBroom's own.
pub fn find(current: &str, folder: &Path) -> Result<Option<String>, String> {
    look(current, folder, SystemTime::now(), || {
        ask(LATEST, folder, LIMIT)
    })
}

fn look(
    current: &str,
    folder: &Path,
    now: SystemTime,
    ask: impl FnOnce() -> Result<String, String>,
) -> Result<Option<String>, String> {
    let current = version(current).ok_or("ByteBroom does not know its own version")?;
    let file = folder.join("update.json");
    // The first time there is none, and a damaged one is only written again.
    let saved = fs::read(&file).ok();
    let saved = saved.and_then(|text| serde_json::from_slice::<Answer>(&text).ok());
    // A time in the future is an error here. It means that the clock was set back.
    let is_fresh = |saved: &Answer| now.duration_since(saved.time).is_ok_and(|age| age < DAY);
    let latest = match saved.filter(is_fresh) {
        Some(saved) => saved.latest,
        None => {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            // Without any answer nothing is saved, so the next start tries again.
            let latest = latest(&ask()?);
            let answer = Answer { time: now, latest };
            let text = serde_json::to_vec(&answer).map_err(|error| error.to_string())?;
            fs::write(&file, text).map_err(|error| error.to_string())?;
            Some(latest.ok_or("GitHub named no version")?)
        }
    };
    let newer = latest.filter(|latest| *latest > current);
    Ok(newer.map(|[major, minor, patch]| format!("{major}.{minor}.{patch}")))
}

/// `curl` follows no redirect, and by itself it would tell its own version.
fn ask(url: &str, folder: &Path, limit: Duration) -> Result<String, String> {
    let curl = curl().ok_or("Windows has no curl")?;
    let request = format!("silent\nuser-agent = \"ByteBroom\"\nurl = \"{url}\"\n");
    let go = AtomicBool::new(false);
    let any = |_: &str| Ok(());
    let answer = run(&curl, &CURL_ARGUMENTS, request, folder, &go, limit, any)?;
    if answer.is_empty() {
        return Err("GitHub did not answer".into());
    }
    Ok(answer)
}

fn latest(answer: &str) -> Option<Version> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    version(answer.get("tag_name")?.as_str()?.strip_prefix('v')?)
}

/// Three numbers and nothing else, because a person gets to read it.
fn version(text: &str) -> Option<Version> {
    let number = |part: &str| {
        let is_plain = part.bytes().all(|letter| letter.is_ascii_digit());
        is_plain.then(|| part.parse().ok())?
    };
    let numbers: Option<Vec<u32>> = text.split('.').map(number).collect();
    numbers?.try_into().ok()
}

#[cfg(test)]
mod tests;
