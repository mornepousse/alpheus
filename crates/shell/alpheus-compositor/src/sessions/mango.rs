//! Mango's session, READ ONLY: two connections that only receive its full snapshots.
//!
//! The socket is the one `$MANGO_INSTANCE_SIGNATURE` names; one request
//! line each (`REQUESTS`, checked by tests/guardrails.rs), then the full snapshots Mango writes
//! on every change, one JSON line each. Nothing else is ever written. The thread blocks in one
//! `poll` on both connections, never with a timeout: no wake-up at rest. Mango's command-line
//! client is never run.
//!
//! Never:
//! - write anything but the two request lines (`mango_writes_only_its_request_lines`), and never
//!   run Mango's command-line client, whose name is a forbidden word in the daemon's sources;
//! - poll: the thread blocks in one `poll` on both connections, with no timeout;
//! - panic on a snapshot (`the_mango_and_sway_backends_have_no_panicking_path`).
//!
//! See: docs/compositors.md ("Mango"), docs/features/bar.md.

use crate::models::mango::Model;
use crate::models::mango::watch::Watch;
use crate::state::compositor_state::CompositorState;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;

/// The only two lines ever sent to Mango, one per connection (each followed by a newline).
pub const REQUESTS: [&str; 2] = ["watch all-monitors", "watch all-clients"];
/// A line longer than this (its newline aside) ends the session.
pub const MAX_LINE: usize = 1 << 20;
/// One read at most; a snapshot is about 5 KB.
const CHUNK: usize = 64 * 1024;

/// One watch connection and the bytes read past its last complete line.
struct Stream {
    watch: Watch,
    socket: UnixStream,
    pending: Vec<u8>,
}

impl Stream {
    fn open(path: &Path, watch: Watch) -> io::Result<Stream> {
        let mut socket = UnixStream::connect(path)?;
        socket.write_all(request_line(watch).as_bytes())?;
        Ok(Stream { watch, socket, pending: Vec::new() })
    }

    /// One read: `poll` said readable, so it does not block. EOF ends the session.
    fn fill(&mut self, chunk: &mut [u8]) -> io::Result<()> {
        let n = loop {
            match self.socket.read(chunk) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                r => break r?,
            }
        };
        if n == 0 {
            let which = if self.watch == Watch::Monitors { "monitors" } else { "clients" };
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("mango closed the {which} watch")));
        }
        self.pending.extend_from_slice(chunk.get(..n).unwrap_or_default());
        Ok(())
    }

    /// The next complete line, its newline removed; None until one is complete. A line past
    /// MAX_LINE, complete or not, ends the session.
    fn next_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        match self.pending.iter().position(|&b| b == b'\n') {
            Some(i) if i > MAX_LINE => Err(too_long()),
            Some(i) => {
                let mut line: Vec<u8> = self.pending.drain(..=i).collect();
                line.pop();
                if self.pending.is_empty() && self.pending.capacity() > 4 * CHUNK {
                    self.pending = Vec::new(); // a long line read: its buffer is not kept
                }
                Ok(Some(line))
            }
            None if self.pending.len() > MAX_LINE => Err(too_long()),
            None => Ok(None),
        }
    }
}

fn request_line(watch: Watch) -> String {
    let [monitors, clients] = REQUESTS;
    let request = match watch {
        Watch::Monitors => monitors,
        Watch::Clients => clients,
    };
    format!("{request}\n")
}

fn too_long() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "a mango line over 1 MiB")
}

/// Blocks until one of the two connections is readable or hung up. No timeout: no wake-up at rest.
fn wait(streams: &[Stream; 2]) -> io::Result<[bool; 2]> {
    let mut fds = streams.each_ref().map(|s| libc::pollfd { fd: s.socket.as_raw_fd(), events: libc::POLLIN, revents: 0 });
    alpheus_base::sys::calls::poll(&mut fds, -1)?;
    Ok(fds.map(|f| f.revents != 0))
}

/// One session on `socket`; `keyboard`: the states carry the keyboard layout and mode.
pub fn session(socket: &Path, keyboard: bool, publish: &mut dyn FnMut(CompositorState) -> bool) -> io::Result<()> {
    let mut streams = [Stream::open(socket, Watch::Monitors)?, Stream::open(socket, Watch::Clients)?];
    let mut model = Model::new(keyboard);
    let mut chunk = vec![0u8; CHUNK];
    let mut last: Option<CompositorState> = None;
    loop {
        let readable = wait(&streams)?;
        for (stream, ready) in streams.iter_mut().zip(readable) {
            if !ready {
                continue;
            }
            stream.fill(&mut chunk)?;
            while let Some(line) = stream.next_line()? {
                // Lossy: a badly encoded title must not make the whole state unreadable.
                model.apply(stream.watch, &String::from_utf8_lossy(&line)).map_err(io::Error::other)?;
            }
        }
        // Nothing before both first snapshots (no half-read state); then only a state that
        // changed: Mango rewrites every client's geometry on a move.
        if !model.ready() {
            continue;
        }
        let state = model.state();
        if last.as_ref() == Some(&state) {
            continue;
        }
        if !publish(state.clone()) {
            return Ok(());
        }
        last = Some(state);
    }
}

#[cfg(any(test, feature = "testing"))]
#[allow(clippy::unwrap_used, reason = "a test double: a broken socket must fail its test")]
pub mod fake {
    //! Fake Mango: a socket in a temporary directory; each connection's request line recorded, the
    //! first snapshot the test gives written back at once, the connection kept for `push` and
    //! `close`. Never a real Mango socket.
    //!
    //! Kept in the crate (not in `tests/support`) because the unit tests of `session` and of
    //! `sources/compositor.rs` cannot reach the integration tests' support code.
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    pub const MONITORS: &str = include_str!("../../tests/fixtures/mango-all-monitors.json");
    pub const CLIENTS: &str = include_str!("../../tests/fixtures/mango-all-clients.json");

    pub struct FakeMango {
        pub socket: PathBuf,
        directory: PathBuf,
        requests: Arc<Mutex<Vec<String>>>,
        streams: Arc<Mutex<Vec<(String, UnixStream)>>>,
    }

    impl FakeMango {
        /// `monitors`/`clients`: the line each watch writes as soon as its request arrives (a
        /// newline added); None: nothing until `push`.
        pub fn start(name: &str, monitors: Option<&str>, clients: Option<&str>) -> FakeMango {
            let directory = std::env::temp_dir().join(format!("alpheus-mango-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&directory);
            std::fs::create_dir_all(&directory).unwrap();
            let socket = directory.join("mango.sock");
            let listener = UnixListener::bind(&socket).unwrap();
            let (requests, streams) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
            let (r, s) = (requests.clone(), streams.clone());
            let first = [monitors.map(|t| format!("{}\n", t.trim_end())), clients.map(|t| format!("{}\n", t.trim_end()))];
            std::thread::spawn(move || {
                for c in listener.incoming() {
                    let Ok(mut c) = c else { return };
                    let mut line = String::new();
                    if BufReader::new(&c).read_line(&mut line).is_err() {
                        continue;
                    }
                    let reply = match line.as_str() {
                        "watch all-monitors\n" => first[0].clone(),
                        "watch all-clients\n" => first[1].clone(),
                        _ => Some("{\"error\":\"unknown command\"}\n".to_string()),
                    };
                    // Recorded before the reply: once the state is read, the request is there.
                    r.lock().unwrap().push(line.clone());
                    if let Some(reply) = reply {
                        let _ = c.write_all(reply.as_bytes());
                    }
                    s.lock().unwrap().push((line.trim_end().to_string(), c));
                }
            });
            FakeMango { socket, directory, requests, streams }
        }

        /// The request lines received, newline included, in arrival order.
        pub fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }

        /// Writes `bytes` to the connection that sent `request` ("watch all-clients"), once it is
        /// there (5 s at most).
        pub fn push(&self, request: &str, bytes: &[u8]) {
            let t = Instant::now();
            loop {
                if let Some((_, c)) = self.streams.lock().unwrap().iter_mut().find(|(r, _)| r == request) {
                    c.write_all(bytes).unwrap();
                    return;
                }
                assert!(t.elapsed() < Duration::from_secs(5), "{request} never connected");
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// Closes the connection that sent `request` (Mango going away).
        pub fn close(&self, request: &str) {
            let t = Instant::now();
            loop {
                if let Some((_, c)) = self.streams.lock().unwrap().iter().find(|(r, _)| r == request) {
                    let _ = c.shutdown(std::net::Shutdown::Both);
                    return;
                }
                assert!(t.elapsed() < Duration::from_secs(5), "{request} never connected");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    impl Drop for FakeMango {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }
}
