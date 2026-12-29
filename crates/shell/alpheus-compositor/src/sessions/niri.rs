//! niri's session, READ ONLY: one connection to `$NIRI_SOCKET` and its event stream.
//!
//! The `"EventStream"` request, then the event stream until it closes. No other request.
//! Blocking read with no delay: no wakeup for nothing.
//!
//! Never:
//! - send a second request: `REQUEST` is the only text, pinned by
//!   `compositor_requests_are_read_only`;
//! - poll or wake at rest: the read blocks until niri writes.
//!
//! See: docs/compositors.md ("niri"), docs/features/privacy.md (niri's cast events, which this
//! stream carries).

use crate::models::niri::Model;
use crate::state::compositor_state::CompositorState;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

/// The only request sent to niri (checked by tests/guardrails.rs).
pub const REQUEST: &str = "\"EventStream\"";

pub fn session(socket: &Path, publish: &mut dyn FnMut(CompositorState) -> bool) -> io::Result<()> {
    let mut s = UnixStream::connect(socket)?;
    s.write_all(REQUEST.as_bytes())?;
    s.write_all(b"\n")?;
    let mut reader = BufReader::new(s);
    let mut model = Model::default();
    let mut line = Vec::new();
    // The stream starts with the full state, WorkspacesChanged and
    // WindowsChanged: nothing is published before both (no half-read
    // state), so the first publication is the initial state and the next
    // ones are events (the supervisor counts on this). Any other event also
    // unblocks it, in case niri changes this order someday.
    let (mut workspaces_read, mut windows_read) = (false, false);
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "niri event stream closed"));
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end();
        match model.apply_line(text) {
            Ok(true) => {
                if text.starts_with("{\"WorkspacesChanged\"") {
                    workspaces_read = true;
                } else if text.starts_with("{\"WindowsChanged\"") {
                    windows_read = true;
                } else {
                    (workspaces_read, windows_read) = (true, true);
                }
                if !(workspaces_read && windows_read) {
                    continue;
                }
                if !publish(model.state()) {
                    return Ok(());
                }
            }
            Ok(false) => {}
            Err(m) => return Err(io::Error::other(m)),
        }
    }
}
