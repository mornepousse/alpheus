//! The real binary started as gpg-agent starts it, with a `WAYLAND_DISPLAY` that names no
//! compositor (a stale agent environment): every card is cancelled at once and the session goes on.
//! The environment is cleared, the runtime directory is the test's own: no session is reached.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn no_display_cancels_at_once() {
    let runtime = std::env::temp_dir().join(format!("alpheus-pinentry-nodisplay-{}", std::process::id()));
    std::fs::create_dir_all(&runtime).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_alpheus-pinentry"));
    command
        .env_clear()
        .env("HOME", &runtime)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("XDG_CONFIG_HOME", runtime.join("config"))
        .env("WAYLAND_DISPLAY", "wayland-nowhere")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: one prctl(2) between fork and exec: the pinentry dies with the test.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = command.spawn().unwrap();
    let mut to = child.stdin.take().unwrap();
    let mut from = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    let mut read = |line: &mut String| {
        line.clear();
        from.read_line(line).unwrap();
        line.trim_end().to_string()
    };
    assert_eq!(read(&mut line), "OK Pleased to meet you");
    let start = Instant::now();
    writeln!(to, "GETPIN").unwrap();
    assert_eq!(read(&mut line), "ERR 83886179 Operation cancelled");
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    writeln!(to, "GETINFO flavor").unwrap();
    assert_eq!(read(&mut line), "D alpheus");
    assert_eq!(read(&mut line), "OK");
    writeln!(to, "BYE").unwrap();
    assert_eq!(read(&mut line), "OK");
    assert_eq!(child.wait().unwrap().code(), Some(0));
    let _ = std::fs::remove_dir_all(&runtime);
}
