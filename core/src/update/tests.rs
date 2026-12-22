//! No test asks the real GitHub. The answers are invented, and a small server on this PC gives them.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::JoinHandle;
use std::time::Instant;

use tempfile::TempDir;

use super::*;

const SOON: Duration = Duration::from_secs(20);

fn release(tag: &str) -> String {
    serde_json::json!({ "url": "https://example.com/1", "tag_name": tag, "assets": [] }).to_string()
}

fn newer(version: &str) -> Result<Option<String>, String> {
    Ok(Some(version.into()))
}

fn no_version() -> Result<Option<String>, String> {
    Err("GitHub named no version".into())
}

/// The first start of a new installation.
fn first(current: &str, answer: &str) -> Result<Option<String>, String> {
    let folder = TempDir::new().unwrap();
    look(current, folder.path(), SystemTime::now(), || {
        Ok(answer.into())
    })
}

/// A start on a day when GitHub must be left alone.
fn again(current: &str, folder: &TempDir, now: SystemTime) -> Result<Option<String>, String> {
    look(current, folder.path(), now, || panic!("asked again"))
}

#[test]
fn only_a_newer_version_is_worth_a_line() {
    for (current, latest) in [("0.2.0", "0.3.0"), ("0.9.0", "0.10.0"), ("0.9.9", "1.0.0")] {
        let answer = first(current, &release(&format!("v{latest}")));
        assert_eq!(answer, newer(latest));
    }
    for (current, latest) in [
        ("0.2.0", "0.2.0"),
        ("0.3.0", "0.2.9"),
        ("0.10.0", "0.9.0"),
        ("1.0.0", "0.9.9"),
    ] {
        let answer = first(current, &release(&format!("v{latest}")));
        assert_eq!(answer, Ok(None), "{latest} on {current}");
    }
}

#[test]
fn a_broken_answer_is_an_error_and_never_shown() {
    for tag in [
        "",
        "v",
        "0.3.0",
        "v0.3",
        "v0.3.0.1",
        "v0.3.0-beta",
        "v0..3",
        "v+0.3.0",
        "v 0.3.0",
        "v0.3.0\n",
        "v٠.٣.٠",
        "v0.3.99999999999",
        "v0.3.0 is broken, get it from example.com",
    ] {
        assert_eq!(first("0.2.0", &release(tag)), no_version(), "{tag:?}");
    }
    for answer in [
        "<html>Sign in to this Wi-Fi</html>",
        r#"{"tag_name":"v0.3.0""#,
        r#"{"tag_name":3}"#,
        r#"{"message":"API rate limit exceeded"}"#,
        "[]",
    ] {
        assert_eq!(first("0.2.0", answer), no_version(), "{answer}");
    }
}

#[test]
fn asks_once_a_day_and_the_line_stays_until_the_update() {
    let folder = TempDir::new().unwrap();
    let now = SystemTime::now();
    let ask = |version: &str| Ok(release(version));
    let start = look("0.2.0", folder.path(), now, || ask("v0.3.0"));
    assert_eq!(start, newer("0.3.0"));
    let later = now + DAY - Duration::from_secs(1);
    assert_eq!(again("0.2.0", &folder, now), newer("0.3.0"));
    assert_eq!(again("0.2.0", &folder, later), newer("0.3.0"));
    assert_eq!(again("0.3.0", &folder, later), Ok(None));
    let start = look("0.2.0", folder.path(), now + DAY, || ask("v0.4.0"));
    assert_eq!(start, newer("0.4.0"));
}

#[test]
fn a_broken_answer_counts_for_the_day_too() {
    let folder = TempDir::new().unwrap();
    let now = SystemTime::now();
    let start = look("0.2.0", folder.path(), now, || Ok("{}".into()));
    assert_eq!(start, no_version());
    assert_eq!(again("0.2.0", &folder, now), Ok(None));
}

#[test]
fn a_start_without_internet_does_not_use_up_the_day() {
    let folder = TempDir::new().unwrap();
    let now = SystemTime::now();
    let start = look("0.2.0", folder.path(), now, || Err("offline".into()));
    assert_eq!(start, Err("offline".into()));
    let start = look("0.2.0", folder.path(), now, || Ok(release("v0.3.0")));
    assert_eq!(start, newer("0.3.0"));
}

#[test]
fn a_clock_that_was_set_back_does_not_stop_the_check() {
    let folder = TempDir::new().unwrap();
    let now = SystemTime::now();
    let next_year = now + 365 * DAY;
    let start = look("0.2.0", folder.path(), next_year, || Ok(release("v0.2.0")));
    assert_eq!(start, Ok(None));
    let start = look("0.2.0", folder.path(), now, || Ok(release("v0.3.0")));
    assert_eq!(start, newer("0.3.0"));
    assert_eq!(again("0.2.0", &folder, now), newer("0.3.0"));
}

#[test]
fn a_damaged_file_is_written_again() {
    for damaged in ["", "{", r#"{"time":1,"latest":"<b>"}"#] {
        let folder = TempDir::new().unwrap();
        fs::write(folder.path().join("update.json"), damaged).unwrap();
        let now = SystemTime::now();
        let start = look("0.2.0", folder.path(), now, || Ok(release("v0.3.0")));
        assert_eq!(start, newer("0.3.0"));
        assert_eq!(again("0.2.0", &folder, now), newer("0.3.0"));
    }
}

/// Answers one request with `reply`. It returns what it was asked.
fn server(reply: impl FnOnce(&mut TcpStream) + Send + 'static) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = listener.local_addr().unwrap();
    let asked = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut got = Vec::new();
        while !got.ends_with(b"\r\n\r\n") {
            let mut letter = [0];
            stream.read_exact(&mut letter).unwrap();
            got.extend(letter);
        }
        reply(&mut stream);
        String::from_utf8(got).unwrap()
    });
    (format!("http://{place}/latest"), asked)
}

fn ask_at(url: &str, limit: Duration) -> Result<Option<String>, String> {
    let folder = TempDir::new().unwrap();
    look("0.2.0", folder.path(), SystemTime::now(), || {
        ask(url, folder.path(), limit)
    })
}

#[test]
fn a_request_says_nothing_about_the_person_or_the_pc() {
    let (url, asked) = server(|stream| {
        let body = release("v0.3.0");
        let size = body.len();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-length: {size}\r\n\r\n{body}"
        )
        .unwrap();
    });
    assert_eq!(ask_at(&url, SOON), newer("0.3.0"));
    let place = url.split('/').nth(2).unwrap();
    assert_eq!(
        asked.join().unwrap(),
        format!(
            "GET /latest HTTP/1.1\r\nHost: {place}\r\nUser-Agent: ByteBroom\r\nAccept: */*\r\n\r\n"
        )
    );
    assert!(LATEST.starts_with("https://"));
}

#[test]
fn a_very_large_answer_is_cut_off() {
    let (url, asked) = server(|stream| {
        let start =
            "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n{\"tag_name\":\"v0.3.0\",\"body\":\"";
        stream.write_all(start.as_bytes()).unwrap();
        // Without an end, so it only ends if ByteBroom hangs up.
        while stream.write_all(&[b'x'; 65536]).is_ok() {}
    });
    assert_eq!(ask_at(&url, SOON), no_version());
    asked.join().unwrap();
}

#[test]
fn a_very_slow_answer_is_given_up() {
    let (url, asked) = server(|stream| {
        // Waits until ByteBroom hangs up.
        let _ = stream.read(&mut [0]);
    });
    let started = Instant::now();
    let answer = ask_at(&url, Duration::from_millis(500));
    assert_eq!(answer, Err("the app took too long".into()));
    asked.join().unwrap();
    assert!(started.elapsed() < SOON / 2);
}

#[test]
fn nobody_there_is_an_error() {
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    let url = format!("http://{}/", gone.unwrap());
    assert_eq!(ask_at(&url, SOON), Err("GitHub did not answer".into()));
}

#[test]
fn a_redirect_leads_nowhere() {
    let (url, _asked) = server(|stream| {
        let head =
            "HTTP/1.1 301 Moved\r\nlocation: http://127.0.0.1:9/\r\ncontent-length: 2\r\n\r\n{}";
        stream.write_all(head.as_bytes()).unwrap();
    });
    assert_eq!(ask_at(&url, SOON), no_version());
}
