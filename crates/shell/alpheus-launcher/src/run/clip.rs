//! A clipboard entry's own actions: flattened to one line, typed, or opened as an address or a
//! folder. The text is never logged, and no message here holds a piece of it.

use crate::run::done::Done;
use crate::run::launch::Launch;
use crate::run::perform::{hand_to_copy, start_open};
use crate::state::clip_act::ClipAct;
use crate::state::launcher::Launcher;
use alpheus_bar::launch::run::failure;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::scope::has_program;
use alpheus_ipc::launcher_ipc::scrub::wipe;
use alpheus_launcher_kit::files::mounts::Mounts;
use std::path::Path;

/// What opening a folder reads of the machine: `$HOME` for `~/`, and the mount table.
pub struct ClipPlace<'a> {
    pub home: Option<&'a Path>,
    /// None when the table could not be read: nothing is then held as remote.
    pub mounts: Option<&'a Mounts>,
}

/// The address `text` is, when it is one alone: `http` or `https`, with no space in it.
pub fn url_of(text: &str) -> Option<&str> {
    let t = text.trim();
    let web = t.starts_with("https://") || t.starts_with("http://");
    (web && !t.contains(|c: char| c.is_whitespace() || c.is_control())).then_some(t)
}

/// The path `text` is, when it is one alone: absolute or under `~/`.
pub fn path_of(text: &str) -> Option<&str> {
    let t = text.trim();
    let local = t.starts_with('/') || t.starts_with("~/");
    (local && !t.contains(char::is_control)).then_some(t)
}

/// `text`'s lines, each trimmed, the blank ones dropped, joined by one space.
pub fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(line);
    }
    out
}

/// `act` on the entry whose whole text is `text`. Nothing is recorded; a refusal is said in the box.
pub fn perform_clip(l: &Launcher, ctx: &Launch, act: ClipAct, text: &str, place: &ClipPlace) -> Result<Done, String> {
    match act {
        ClipAct::Type => {
            let command = l.config.type_argv.as_ref().ok_or_else(|| "type: no program configured".to_string())?;
            if !has_program(ctx.run().path_dirs, command.program()) {
                return Err(failure(command.program(), ExecError::NotFound));
            }
            Ok(Done::Type { argv: command.clone(), text: text.to_string(), record: String::new() })
        }
        ClipAct::CopyLine => {
            let mut line = one_line(text);
            let done = hand_to_copy(l, ctx, &line);
            wipe(&mut line);
            done.map(|()| Done::Close)
        }
        ClipAct::OpenUrl => {
            let url = url_of(text).ok_or_else(|| "not a web address".to_string())?;
            start_open(l, ctx, url).map(|()| Done::Close)
        }
        ClipAct::OpenFolder => {
            let folder = folder_of(text, place)?;
            start_open(l, ctx, &folder).map(|()| Done::Close)
        }
    }
}

/// The folder to open for the path `text`: itself, or the one holding it. A remote mount is never
/// asked: a `stat` there can hang, and this runs on the event loop.
fn folder_of(text: &str, place: &ClipPlace) -> Result<String, String> {
    let gone = || "no such file or folder".to_string();
    let path = path_of(text).ok_or_else(gone)?;
    let path = match path.strip_prefix("~/") {
        Some(rest) => place.home.ok_or_else(gone)?.join(rest),
        None => path.into(),
    };
    let shown = path.to_str().ok_or_else(gone)?;
    if place.mounts.is_some_and(|m| m.is_remote(shown)) {
        return Err("not opened: on a network mount".to_string());
    }
    let meta = std::fs::metadata(&path).map_err(|_| gone())?;
    let folder = if meta.is_dir() { Some(path.as_path()) } else { path.parent() };
    folder.and_then(Path::to_str).map(str::to_string).ok_or_else(gone)
}
