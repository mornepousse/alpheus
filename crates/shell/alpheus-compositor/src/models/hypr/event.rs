//! `Event`, one line of Hyprland's event stream, read.

use super::address::address;
use crate::state::window::Window;

/// Events after which the state is reread (workspaces, windows, screens).
/// `configreloaded`: Hyprland reloaded its config (a reload command, or a
/// script that regenerates it) — workspaces, monitors or window rules may
/// have changed without any other structure event being emitted.
const STRUCTURE: [&str; 21] = [
    "workspace",
    "workspacev2",
    "focusedmon",
    "focusedmonv2",
    "createworkspace",
    "createworkspacev2",
    "destroyworkspace",
    "destroyworkspacev2",
    "moveworkspace",
    "moveworkspacev2",
    "renameworkspace",
    "openwindow",
    "movewindow",
    "movewindowv2",
    "monitoradded",
    "monitoraddedv2",
    "monitorremoved",
    "monitorremovedv2",
    "activespecial",
    "activespecialv2",
    "configreloaded",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Workspaces, windows or screens changed: reread the state.
    Structure,
    /// `activewindow>>class,title` (None: no more active window).
    ActiveWindow(Option<Window>),
    /// `activewindowv2>>address`.
    Focus(Option<String>),
    /// `windowtitlev2>>address,title`.
    Title {
        address: String,
        title: String,
    },
    Urgent(String),
    /// `closewindow>>address` (also structure).
    Closed(String),
    /// `screencast>>1,…` / `screencastv2>>0,…`: a screen cast started or stopped.
    Screencast(bool),
    Ignore,
}

pub fn parse_line(line: &str) -> Event {
    let Some((name, data)) = line.split_once(">>") else { return Event::Ignore };
    match name {
        "activewindow" => {
            // The class has no comma; the title may have some.
            let (class, title) = data.split_once(',').unwrap_or((data, ""));
            if class.is_empty() && title.is_empty() {
                Event::ActiveWindow(None)
            } else {
                Event::ActiveWindow(Some(Window { class: class.into(), title: title.into() }))
            }
        }
        "activewindowv2" => {
            let a = address(data);
            Event::Focus((!a.is_empty()).then_some(a))
        }
        "windowtitlev2" => match data.split_once(',') {
            Some((a, t)) => Event::Title { address: address(a), title: t.into() },
            None => Event::Ignore,
        },
        "urgent" => Event::Urgent(address(data)),
        "closewindow" => Event::Closed(address(data)),
        "screencast" | "screencastv2" => match data.split(',').next() {
            Some("1") => Event::Screencast(true),
            Some("0") => Event::Screencast(false),
            _ => Event::Ignore,
        },
        n if STRUCTURE.contains(&n) => Event::Structure,
        _ => Event::Ignore,
    }
}
