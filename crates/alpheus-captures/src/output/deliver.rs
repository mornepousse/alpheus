//! What the worker thread does with a frame: cut, encode, copy or save, and say how it ended.
//!
//! It cuts the frame to its area, encodes it, then copies it to the clipboard or saves it; for the
//! colour picker it copies the value.
//!
//! Never: copy or save a capture that failed; write over a file of the user; keep a frame, a buffer
//! or a file once it has ended; panic or log (the glue logs one fixed word per ending).
//! See: docs/features/captures.md, docs/decisions.md ("A screenshot reaches the copy command as a
//! file on its standard input")

use crate::output::delivery::Delivery;
use crate::output::paths::numbered;
use crate::output::tools::is_tool_file;
use crate::pixels::encode::{EncodeError, encode_png};
use crate::pixels::frame::{Frame, cut_size, to_rgba};
use crate::pixels::rect::Rect;
use crate::request::goal::Goal;
use crate::steps::cause::Cause;
use crate::steps::finish::Finish;
use alpheus_base::files::state_file::{dir_is_ours, remove_private, write_private};
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Duration;

/// The name of the private file the copy command reads: one capture at a time, so one name.
const COPY_FILE: &str = "capture.png";
/// The colour picker's: its value's text.
const PICK_FILE: &str = "pick.txt";
/// A text recognition's: the text to copy.
const OCR_FILE: &str = "ocr.txt";

/// The longest the copy command's foreground may take to read the image and exit.
pub const COPY_LIMIT: Duration = Duration::from_secs(5);

/// The most numbered tries for a save name taken already: past it the save fails.
const MAX_TRIES: u32 = 99;

/// What the worker is handed.
pub enum Work {
    /// A frame, and its area in buffer pixels (None: all of it), to encode and deliver.
    Image { frame: Frame, area: Option<Rect> },
    /// The colour picker's value, to copy as text.
    Text(String),
    /// The annotation tool's image, the file of this name in `temp_dir`: copied as a PNG, then
    /// removed.
    Annotated(String),
    /// The text a recognition printed, to copy as text.
    Recognised(String),
}

impl Work {
    /// The private file this work owns, which goes on every path once it is handed over: the
    /// annotation tool's image. None for the others (they hold their bytes, not a file).
    pub fn private_file(&self) -> Option<&str> {
        match self {
            Work::Annotated(name) => Some(name),
            _ => None,
        }
    }
}

/// Clears what a daemon killed mid-copy or mid-tool left in `dir` (the private folder):
/// `capture.png`, `pick.txt`, `ocr.txt`, a tool run's `capture-<n>.png`, `capture-<n>-out.png` and
/// `capture-<n>.txt`, and the writer's `.<name>.<pid>` of each, best effort, never anything else,
/// never a folder that is not ours.
pub fn remove_stale(dir: &Path) {
    if dir_is_ours(dir).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let ours = |file: &str| name == file || name.starts_with(&format!(".{file}."));
        if ours(COPY_FILE) || ours(PICK_FILE) || ours(OCR_FILE) || is_tool_file(&name) {
            let _ = remove_private(dir, &name);
        }
    }
}

/// The frame cut to `area` (buffer pixels; None: all of it) and encoded as a PNG. An empty cut, an
/// area wholly outside the frame, is an error.
pub fn render(frame: &Frame, area: Option<Rect>) -> Result<Vec<u8>, EncodeError> {
    let area = area.unwrap_or(Rect { x: 0, y: 0, width: frame.width, height: frame.height });
    let (width, height) = cut_size(frame, area);
    encode_png(&to_rgba(frame, area), width, height)
}

/// Removes the private file `name` (`Work::private_file`) of a work the worker never ran or gave up
/// on: a thread that could not start, a panic.
pub fn remove_unrun(temp_dir: &Path, name: Option<&str>) {
    if let Some(name) = name {
        let _ = remove_private(temp_dir, name);
    }
}

/// The whole job: render, then deliver; or copy the picked value. A frame that renders to nothing
/// is `CaptureFailed`, and then nothing is copied or saved.
///
/// A panic anywhere in it (the executor included) is caught: the capture ends as `CaptureFailed`
/// and the private file is removed, so the flow is never left waiting for a worker that is gone.
pub fn run(exec: &dyn Executor, work: Work, d: &Delivery) -> Finish {
    // Taken before the work goes into the job: a panic there must still remove it.
    let owned = work.private_file().map(str::to_owned);
    let done = catch_unwind(AssertUnwindSafe(|| match work {
        Work::Image { frame, area } => {
            let png = render(&frame, area);
            // The frame's pixels are not needed past here: dropped before the copy waits on anything.
            drop(frame);
            match png {
                Ok(png) => deliver(exec, &png, d),
                Err(_) => Finish::CaptureFailed,
            }
        }
        // The text as written, by the copy command as written: no image type for it.
        Work::Text(value) => match copy_through(exec, d.copy, value.as_bytes(), d.temp_dir, PICK_FILE) {
            Ok(()) => Finish::Picked(value),
            Err(why) => copy_failed(why),
        },
        Work::Annotated(name) => copy_file(exec, d, &name),
        Work::Recognised(text) => {
            copy_through(exec, d.copy, text.as_bytes(), d.temp_dir, OCR_FILE).map_or_else(copy_failed, |()| Finish::TextCopied)
        }
    }));
    done.unwrap_or_else(|_| {
        let _ = remove_private(d.temp_dir, COPY_FILE);
        let _ = remove_private(d.temp_dir, PICK_FILE);
        let _ = remove_private(d.temp_dir, OCR_FILE);
        if let Some(input) = d.tool_input {
            let _ = remove_private(d.temp_dir, input);
        }
        remove_unrun(d.temp_dir, owned.as_deref());
        Finish::CaptureFailed
    })
}

/// The copy command for a PNG: the user's, as written, unless it is the bare default `wl-copy`,
/// which is told the type (it would guess from the bytes, but only with the type does every
/// paste target see an image). A custom command must accept PNG on its standard input.
pub fn copy_argv(copy: &[String]) -> Vec<String> {
    let mut argv = copy.to_vec();
    if copy == ["wl-copy"] {
        argv.extend(["--type".to_string(), "image/png".to_string()]);
    }
    argv
}

thread_local! {
    /// Why this thread's last failed copy or save failed: beside the ending, on its worker only.
    static WHY: Cell<Option<Cause>> = const { Cell::new(None) };
}

impl Finish {
    /// Hands `tell` why this ending, a copy or a save that failed on this thread, did so, when that
    /// is known.
    pub fn telling_why(self, tell: impl FnOnce(Cause)) -> Finish {
        let why = WHY.take();
        if let (Finish::CopyFailed | Finish::SaveFailed, Some(why)) = (&self, why) {
            tell(why);
        }
        self
    }
}

fn copy_failed(why: Option<Cause>) -> Finish {
    WHY.set(why);
    Finish::CopyFailed
}

fn save_failed(why: Option<Cause>) -> Finish {
    WHY.set(why);
    Finish::SaveFailed
}

/// How the copy command's foreground ended: only an exit 0 is a copy.
fn copy_ending(ended: Result<Option<i32>, ExecError>) -> Result<(), Option<Cause>> {
    match ended {
        Ok(Some(0)) => Ok(()),
        Ok(_) => Err(Some(Cause::ProgramFailed)),
        Err(ExecError::NotFound) => Err(Some(Cause::ProgramNotFound)),
        Err(ExecError::Timeout) => Err(Some(Cause::TimedOut)),
        Err(ExecError::Io(_)) => Err(None),
    }
}

/// Copies or saves the PNG as `d.job` says, and reports how it ended.
pub fn deliver(exec: &dyn Executor, png: &[u8], d: &Delivery) -> Finish {
    match d.job.goal {
        Goal::Copy => copy(exec, png, d),
        Goal::Save => save(png, d),
        Goal::Annotate | Goal::Ocr => prepare(png, d),
        // A recording never reaches the worker: nothing to deliver.
        Goal::Record => Finish::CaptureFailed,
    }
}

/// The PNG written, owner only, where the external tool will open it: `Prepared`, the tool runs next.
fn prepare(png: &[u8], d: &Delivery) -> Finish {
    let Some(input) = d.tool_input else { return Finish::CaptureFailed };
    if write_private(d.temp_dir, input, png).is_ok() {
        Finish::Prepared
    } else {
        let _ = remove_private(d.temp_dir, input);
        Finish::CaptureFailed
    }
}

/// The annotated image `name` (in `d.temp_dir`, written by the tool) copied as a PNG, through the
/// file itself on the copy command's standard input, then removed whatever came of it.
fn copy_file(exec: &dyn Executor, d: &Delivery, name: &str) -> Finish {
    let argv = copy_argv(d.copy);
    let copied = match argv.split_first() {
        Some((prog, args)) => {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            copy_ending(exec.run_with_stdin_file(prog, &args, &d.temp_dir.join(name), COPY_LIMIT))
        }
        None => Err(None),
    };
    let _ = remove_private(d.temp_dir, name);
    copied.map_or_else(copy_failed, |()| Finish::Annotated)
}

fn copy(exec: &dyn Executor, png: &[u8], d: &Delivery) -> Finish {
    copy_through(exec, &copy_argv(d.copy), png, d.temp_dir, COPY_FILE).map_or_else(copy_failed, |()| Finish::Copied(d.job.scope))
}

/// Runs `argv` with `bytes` on its standard input, through the private file `name` of `temp_dir`,
/// and says whether it took them (else why, when known): copied means its foreground exit is 0 (`wl-copy` forks to hold the
/// clipboard and its foreground ends once it has read the file), as `screenshot.sh` checks it.
fn copy_through(exec: &dyn Executor, argv: &[String], bytes: &[u8], temp_dir: &Path, name: &str) -> Result<(), Option<Cause>> {
    let Some((prog, args)) = argv.split_first() else { return Err(None) };
    write_private(temp_dir, name, bytes).map_err(|e| Cause::of_io(&e))?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ended = exec.run_with_stdin_file(prog, &args, &temp_dir.join(name), COPY_LIMIT);
    // The command has read it, or never started, or was killed: the file goes either way.
    let _ = remove_private(temp_dir, name);
    copy_ending(ended)
}

fn save(png: &[u8], d: &Delivery) -> Finish {
    let Some(save_dir) = d.save_dir else { return save_failed(None) };
    if let Err(e) = std::fs::create_dir_all(save_dir) {
        return save_failed(Cause::of_io(&e));
    }
    // A taken name gets a number: never over a file the user has.
    for n in std::iter::once(0).chain(2..=MAX_TRIES) {
        let name = numbered(&d.file_name, n);
        match OpenOptions::new().write(true).create_new(true).open(save_dir.join(&name)) {
            Ok(mut file) => {
                let written = file.write_all(png).inspect_err(|_| {
                    let _ = std::fs::remove_file(save_dir.join(&name));
                });
                return written.map_or_else(|e| save_failed(Cause::of_io(&e)), |()| Finish::Saved(name));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return save_failed(Cause::of_io(&e)),
        }
    }
    save_failed(None)
}
