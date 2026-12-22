//! No test asks a real service. A small server on this PC stands in for it.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;
use std::time::Duration;

use super::*;
use crate::advice::{Adviser, run};
use crate::run::curl;

const LAB: &str = "lab-key-1";

/// Gives one answer. It returns what it was asked.
fn server(status: &'static str, reply: &'static str) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/chat", listener.local_addr().unwrap());
    let asked = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut got = Vec::new();
        let mut part = [0; 65536];
        let length = |head: &str| -> usize {
            let line = head.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse().unwrap())
            });
            line.unwrap_or(0)
        };
        loop {
            let more = stream.read(&mut part).unwrap();
            got.extend_from_slice(&part[..more]);
            let text = String::from_utf8_lossy(&got);
            let is_all = text
                .split_once("\r\n\r\n")
                .is_some_and(|(head, _)| got.len() >= head.len() + 4 + length(head));
            if more == 0 || is_all {
                break;
            }
        }
        let size = reply.len();
        write!(
            stream,
            "HTTP/1.1 {status}\r\ncontent-length: {size}\r\nconnection: close\r\n\r\n{reply}"
        )
        .unwrap();
        String::from_utf8(got).unwrap()
    });
    (url, asked)
}

fn ask(url: &str, question: &str) -> Result<String, String> {
    let service = Service {
        url: Box::leak(url.to_owned().into_boxed_str()),
        ..SERVICES[2]
    };
    let input = request(&service, LAB, question);
    let folder = tempfile::tempdir().unwrap();
    let go = AtomicBool::new(false);
    let soon = Duration::from_secs(20);
    let curl = curl().unwrap();
    let output = run(Adviser::DeepSeekKey, &curl, input, folder.path(), &go, soon)?;
    answer(&output)
}

#[test]
fn a_question_reaches_the_service_unchanged_and_its_answer_comes_back() {
    let (url, asked) = server(
        "200 OK",
        r#"{"choices":[{"message":{"content":"{\"keep\":[]}"},"finish_reason":"stop"}],"error":null}"#,
    );
    // As long as a part can be, and with all that could end a line of the settings early.
    let odd = "\"\\\n\turl = \"http://127.0.0.1:9\"\n-K x @y %z \\\" ü 日本\u{1}";
    let question = format!("{}{odd}", "word ".repeat(60_000));
    assert_eq!(ask(&url, &question).as_deref(), Ok(r#"{"keep":[]}"#));

    let asked = asked.join().unwrap();
    let (head, body) = asked.split_once("\r\n\r\n").unwrap();
    let head = head.to_lowercase();
    assert!(head.starts_with("post /chat http/1.1"), "{head}");
    assert!(head.contains("authorization: bearer lab-key-1"), "{head}");
    assert!(head.contains("content-type: application/json"), "{head}");
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["messages"][0]["content"], question);
    assert_eq!(body["model"], "deepseek-flash");
    assert!(body.get("tools").is_none());
}

#[test]
fn a_refusal_says_why_without_the_key() {
    let (url, _asked) = server(
        "401 Unauthorized",
        r#"{"error":{"message":"Wrong key: lab-key-1","type":"authentication_error","code":null}}"#,
    );
    let error = ask(&url, "x").unwrap_err();
    assert_eq!(error, "the service refused: authentication_error");
}

#[test]
fn a_redirect_does_not_get_the_key() {
    let (other, other_asked) = server("200 OK", "{}");
    let reply: &'static str = Box::leak(format!("moved to {other}").into_boxed_str());
    let status: &'static str =
        Box::leak(format!("302 Found\r\nlocation: {other}").into_boxed_str());
    let (url, _asked) = server(status, reply);
    assert_eq!(ask(&url, "x"), Err("the service did not answer".into()));
    assert!(!other_asked.is_finished());
}

#[test]
fn nobody_there_is_an_error() {
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    let url = format!("http://{}/", gone.unwrap());
    assert_eq!(ask(&url, "x"), Err("the service did not answer".into()));
}

#[test]
fn each_service_gets_the_key_its_own_way_and_only_over_https() {
    for service in &SERVICES {
        let request = request(service, LAB, "x");
        assert_eq!(request.matches(LAB).count(), 1);
        assert!(request.contains("url = \"https://"), "{}", service.name);
    }
    let claude = request(&SERVICES[0], LAB, "x");
    assert!(claude.contains("header = \"x-api-key: lab-key-1\""));
    assert!(claude.contains("header = \"anthropic-version: 2026-10-21\""));
}

#[test]
fn reads_what_claude_says_between_its_thoughts() {
    let reply = r#"{"type":"message","content":[{"type":"thinking","thinking":""},{"type":"text","text":"{\"keep\""},{"type":"text","text":":[]}"}],"stop_reason":"end_turn"}"#;
    assert_eq!(answer(reply).as_deref(), Ok(r#"{"keep":[]}"#));
    let refused = r#"{"type":"message","content":[],"stop_reason":"refusal"}"#;
    assert_eq!(answer(refused).as_deref(), Ok(""));
}
