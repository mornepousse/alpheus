//! The whole program: the arguments parsed, standard input read, one request sent, its answer the exit code.

use super::client_error::{ClientError, exchange};
use super::reply::reply_to_exit;
use crate::args::invocation::{Invocation, request_of};
use crate::args::parse::parse_args;
use crate::args::usage::USAGE;
use crate::{EXIT_ERROR, EXIT_OK, EXIT_UNREACHABLE};
use alpheus_common::local_time::wall_clock;
use alpheus_ipc::launcher_ipc::limits::{MAX_DMENU_BYTES, MAX_LINES, MAX_NOTES_APPEND};
use alpheus_ipc::launcher_ipc::lines::numbered_lines;
use alpheus_ipc::launcher_ipc::request::Request;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

/// stdin → lines, refused (Err message) above the protocol's limits — before any connection.
/// With `numbered`, also each line's position on stdin (`numbered_lines`), for `--index`.
fn read_lines(stdin: &mut dyn Read, numbered: bool) -> Result<(Vec<String>, Vec<usize>), String> {
    let mut bytes = Vec::new();
    (&mut *stdin).take(MAX_DMENU_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|e| format!("cannot read standard input: {e}"))?;
    let too_large = || format!("standard input is larger than {} MiB", MAX_DMENU_BYTES >> 20);
    if bytes.len() > MAX_DMENU_BYTES {
        return Err(too_large());
    }
    let (mut lines, mut positions) = (Vec::new(), Vec::new());
    for (position, line) in numbered_lines(&String::from_utf8_lossy(&bytes)) {
        lines.push(line.to_string());
        if numbered {
            positions.push(position);
        }
    }
    if lines.len() > MAX_LINES {
        return Err(format!("more than {MAX_LINES} lines on standard input"));
    }
    // U+FFFD takes 3 bytes where an invalid byte took 1: check the body as it will be sent.
    if lines.iter().map(|l| l.len() + 1).sum::<usize>().saturating_sub(1) > MAX_DMENU_BYTES {
        return Err(too_large());
    }
    Ok((lines, positions))
}

/// Appends ` #<tag>` when `--tag` was provided.
fn apply_note_tag(text: String, tag: Option<&str>) -> String {
    match tag {
        Some(tag) => format!("{text} #{tag}"),
        None => text,
    }
}

/// Reads `--notes-append -` from standard input (at most `MAX_NOTES_APPEND` bytes, valid UTF-8).
fn read_notes_append(stdin: &mut dyn Read, tag: Option<&str>) -> Result<String, String> {
    let mut bytes = Vec::new();
    (&mut *stdin).take(MAX_NOTES_APPEND as u64 + 1).read_to_end(&mut bytes).map_err(|e| format!("cannot read standard input: {e}"))?;
    if bytes.len() > MAX_NOTES_APPEND {
        return Err(format!("standard input is larger than {MAX_NOTES_APPEND} bytes"));
    }
    let text = String::from_utf8(bytes).map_err(|_| "standard input is not valid UTF-8".to_string())?;
    let trimmed = text.trim_end_matches(['\r', '\n']);
    if trimmed.is_empty() {
        return Err("nothing on standard input to append".into());
    }
    let combined = apply_note_tag(trimmed.to_string(), tag);
    if combined.len() > MAX_NOTES_APPEND {
        return Err(format!("standard input with --tag is larger than {MAX_NOTES_APPEND} bytes"));
    }
    Ok(combined)
}

/// One line on stderr; the exit code for a plain failure.
pub(super) fn fail(stderr: &mut dyn Write, m: &str) -> i32 {
    let _ = writeln!(stderr, "alpheus-launch: {m}");
    EXIT_ERROR
}

/// The whole program, injectable: returns the exit code.
/// dmenu: reads stdin (at most MAX_DMENU_BYTES + 1 bytes; more → EXIT_ERROR before connecting),
/// lossy UTF-8, numbered_lines; Chosen(s) → prints s + '\n', EXIT_OK; Cancelled → EXIT_CANCELLED;
/// Busy → stderr "another menu is already open", EXIT_ERROR; Done for toggle/close → EXIT_OK;
/// NotRunning → stderr "… not running …", EXIT_UNREACHABLE; any other failure → EXIT_ERROR.
pub fn run(args: &[OsString], socket: &Path, stdin: &mut dyn Read, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    // `--index`: the stdin position of each line sent (empty lines are not sent but counted).
    let mut positions = Vec::new();
    let request = match parse_args(args) {
        Err(m) => return fail(stderr, &format!("{m} (see --help)")),
        Ok(Invocation::Help) => {
            return if stdout.write_all(USAGE.as_bytes()).and_then(|()| stdout.flush()).is_ok() { EXIT_OK } else { EXIT_ERROR };
        }
        Ok(
            i @ (Invocation::Toggle
            | Invocation::Close
            | Invocation::Dnd(..)
            | Invocation::ClearNotifications
            | Invocation::FailedRefresh
            | Invocation::Osd(_)
            | Invocation::OsdShow(_)
            | Invocation::Custom(_)
            | Invocation::Bar(_)
            | Invocation::Quick(_)
            | Invocation::Popup(_)
            | Invocation::Center(_)
            | Invocation::Calc
            | Invocation::Windows
            | Invocation::Timer(_)
            | Invocation::Notes
            | Invocation::Clipboard
            | Invocation::ClipboardClear
            | Invocation::Tools
            | Invocation::Binds
            | Invocation::Kill
            | Invocation::Power
            | Invocation::Shield(_)
            | Invocation::Capture(_)
            | Invocation::Wallpaper(_)),
        ) => match request_of(i, wall_clock::unix_secs() as i64) {
            Ok(request) => request,
            Err(m) => return fail(stderr, &m),
        },
        Ok(Invocation::NotesAppend { text: Some(text), tag }) => Request::NotesAppend(apply_note_tag(text, tag.as_deref())),
        Ok(Invocation::NotesAppend { text: None, tag }) => match read_notes_append(stdin, tag.as_deref()) {
            Ok(text) => Request::NotesAppend(text),
            Err(m) => return fail(stderr, &m),
        },
        // --password: stdin is still read (a writer is never cut off), then ignored — fuzzel
        // accepts it too; no line leaves the client.
        Ok(Invocation::Dmenu { prompt, flags }) => match read_lines(stdin, flags.index) {
            Ok((lines, p)) => {
                positions = p;
                Request::Dmenu { prompt, lines: if flags.password { Vec::new() } else { lines }, flags }
            }
            Err(m) => return fail(stderr, &m),
        },
    };
    match exchange(socket, &request) {
        Ok(reply) => reply_to_exit(&request, reply, &positions, stdout, stderr),
        Err(ClientError::NotRunning(m)) => {
            fail(stderr, &m);
            EXIT_UNREACHABLE
        }
        Err(ClientError::Protocol(m)) => fail(stderr, &m),
    }
}
