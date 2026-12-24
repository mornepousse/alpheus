use crate::sessions::niri::*;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

const STREAM: &str = include_str!("../../../tests/fixtures/niri-events.jsonl");

#[test]
fn session_reads_stream_until_closed() {
    let directory = std::env::temp_dir().join(format!("alpheus-niri-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("niri.sock");
    let l = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (c, _) = l.accept().unwrap();
        let mut reader = BufReader::new(c.try_clone().unwrap());
        let mut request = String::new();
        reader.read_line(&mut request).unwrap();
        let mut c = c;
        c.write_all(STREAM.as_bytes()).unwrap(); // then close
        request
    });
    let (tx, rx) = mpsc::channel();
    let r = session(&path, &mut |e| tx.send(e).is_ok());
    assert_eq!(server.join().unwrap().trim_end(), REQUEST);
    assert_eq!(r.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    let last = rx.try_iter().last().expect("at least one state published");
    assert_eq!(last.window.unwrap().class, "com.mitchellh.ghostty");
    assert!(rx.recv_timeout(Duration::from_millis(10)).is_err());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn request_is_the_json_string_eventstream() {
    // niri expects a JSON request: the string "EventStream" in quotes.
    assert_eq!(serde_json::from_str::<String>(REQUEST).unwrap(), "EventStream");
}

#[test]
fn niri_absent_error() {
    assert!(session(Path::new("/nonexistent/niri.sock"), &mut |_| true).is_err());
}
