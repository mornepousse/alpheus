//! Open folder: the file shown in the file manager through `org.freedesktop.FileManager1.ShowItems`
//! (`gdbus call`, with its own 2 s limit), falling back on `open` of the parent folder when `gdbus`
//! fails, times out or cannot start; and the file's URI for a user action's `{uri}`.
//!
//! `gdbus call` prints `Error: ...` and exits 1 when the call fails: no service on the bus
//! (`ServiceUnknown`) and its own `--timeout` both end that way (read from GLib's `gdbus-tool.c`
//! from memory; the source is not in this tree, and no `gdbus` is ever run by a test). The fallback
//! is taken on any end but a clean exit 0, whichever way it ended.

use crate::features::launcher::config::LauncherConfig;
use crate::features::launcher::files::RecentFile;
use crate::features::launcher::run::{Spawner, wrap};
use crate::log::write as log;
use crate::wayland::App;
use alpheus_common::exec::{Executor, Watched};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction, RegistrationToken};
use std::fmt::Write;

/// `file://` plus the path, every byte percent-encoded except `A-Z a-z 0-9 - . _ ~ /`: the result
/// holds no quote, space or `%` that is not an escape, so it sits inside a D-Bus string literal
/// as one element.
pub fn path_uri(path: &str) -> String {
    let mut uri = String::with_capacity(7 + path.len());
    uri.push_str("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(char::from(b));
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

/// What Open folder runs: the `gdbus` call, and the `open` of the parent for when it fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowItems {
    pub gdbus: Vec<String>,
    pub fallback: Option<Vec<String>>,
}

/// The call that shows `file` selected in its folder (a folder row shows itself, in its parent) and
/// the fallback: `open` then the parent, wrapped as every launch is; none without an `open`.
pub fn show_items(file: &RecentFile, config: &LauncherConfig, spawner: Spawner) -> ShowItems {
    let gdbus = [
        "gdbus",
        "call",
        "--session",
        "--dest",
        "org.freedesktop.FileManager1",
        "--object-path",
        "/org/freedesktop/FileManager1",
        "--method",
        "org.freedesktop.FileManager1.ShowItems",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .chain([format!("['{}']", path_uri(&file.path)), String::new(), "--timeout".into(), "2".into()])
    .collect();
    let fallback =
        (!config.open.is_empty()).then(|| wrap(spawner, config.open.iter().cloned().chain([file.parent().to_string()]).collect()));
    ShowItems { gdbus, fallback }
}

/// The `gdbus` call running, until its end is heard.
pub struct ShowRun {
    child: Box<dyn Watched>,
    watch: Option<RegistrationToken>,
    fallback: Option<Vec<String>>,
}

/// Starts the call. A `gdbus` that cannot start runs the fallback at once and gives no run.
pub fn begin(exec: &dyn Executor, items: ShowItems) -> Option<ShowRun> {
    let (prog, args) = items.gdbus.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn_watched(prog, &args, None) {
        Ok(child) => Some(ShowRun { child, watch: None, fallback: items.fallback }),
        Err(_) => {
            fall_back(exec, items.fallback.as_deref());
            None
        }
    }
}

/// `open` of the parent. A failure is a fixed word: the argv holds the path.
fn fall_back(exec: &dyn Executor, fallback: Option<&[String]>) {
    let Some((prog, args)) = fallback.and_then(<[String]>::split_first) else { return };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if exec.spawn(prog, &args).is_err() {
        log("launcher files: folder fallback failed");
    }
}

impl ShowRun {
    /// Whether the call has ended: a clean exit 0 is done, any other end (an error, the timeout, a
    /// signal) runs the fallback. False while it runs.
    pub fn ended(&mut self, exec: &dyn Executor) -> bool {
        match self.child.try_exit() {
            None => false,
            Some(Some(0)) => true,
            Some(_) => {
                fall_back(exec, self.fallback.as_deref());
                true
            }
        }
    }
}

/// Starts Open folder's call and puts its pidfd on the loop: quiet until `gdbus` ends (its 2 s limit
/// at most), and removed with the answer. A call still pending is dropped first (its watch removed,
/// its child killed). No descriptor or no loop: the fallback now.
pub(crate) fn start(app: &mut App, items: ShowItems) {
    drop_pending(app);
    let fallback = items.fallback.clone();
    let Some(mut run) = begin(app.exec.as_ref(), items) else { return };
    let source = run.child.exit_fd().zip(app.loop_handle.clone());
    let Some((fd, handle)) = source else {
        fall_back(app.exec.as_ref(), fallback.as_deref());
        return;
    };
    match handle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, _, app: &mut App| Ok(ended(app))) {
        Ok(token) => {
            run.watch = Some(token);
            app.tools.show = Some(run);
        }
        Err(_) => fall_back(app.exec.as_ref(), fallback.as_deref()),
    }
}

/// The pidfd turned readable: the call ended. Its watch goes with this answer.
fn ended(app: &mut App) -> PostAction {
    let Some(mut run) = app.tools.show.take() else { return PostAction::Remove };
    if run.ended(app.exec.as_ref()) {
        // The loop removes this watch on our answer: it must not be removed again.
        run.watch = None;
        return PostAction::Remove;
    }
    app.tools.show = Some(run);
    PostAction::Continue
}

/// A call still pending is given up: its watch off the loop, its child killed by the drop.
fn drop_pending(app: &mut App) {
    if let Some(run) = app.tools.show.take()
        && let (Some(handle), Some(token)) = (app.loop_handle.as_ref(), run.watch)
    {
        handle.remove(token);
    }
}

#[cfg(test)]
mod tests;
