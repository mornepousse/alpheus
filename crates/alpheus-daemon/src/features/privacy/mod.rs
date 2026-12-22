//! The privacy indicators' model: which apps hold the microphone, the camera or the screen, and what
//! the bar and the popup show of it.
//!
//! Never: read a clock, a file or a socket, start a thread or a process, run a command, or panic.
//! See: docs/features/privacy.md, docs/decisions.md ("Every stream that records the microphone
//!   lights it")

use crate::grid::{Grid, Hue, Style, text_width};
use crate::list::{self, Boxed};
use std::collections::HashMap;
use std::time::Duration;
#[cfg(test)]
use std::time::Instant;

pub use crate::vocab::{CAMERA, Capture, Indicator, MAX_NAMES, MIC, OFF_DELAY, Privacy, RECORDER, SCREEN};

/// A compositor's screencast release counts only after this hold: Hyprland sends a short blip for a
/// screenshot. See docs/decisions.md, "A compositor's screencast release counts
/// after a one-second hold".
pub const CAST_HOLD: Duration = Duration::from_secs(1);
/// The model keeps no more nodes and links than this.
pub const MAX_NODES: usize = 1024;
pub const MAX_LINKS: usize = 4096;
/// The popup is at most this many cells wide, a longer name being cut.
pub const POPUP_WIDTH: u16 = 32;

/// A node as the privacy rules need it. `class` is the raw `media.class`; the parser has already
/// worked out `camera_device` (a v4l2 or libcamera device, or the Camera role) and the app name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphNode {
    pub class: String,
    pub running: bool,
    /// `stream.monitor`.
    pub monitor: bool,
    /// `stream.capture.sink`.
    pub capture_sink: bool,
    /// A member of a `node.link-group`.
    pub link_group: bool,
    /// `node.passive`.
    pub passive: bool,
    pub camera_device: bool,
    pub app: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphLink {
    pub output: u32,
    pub input: u32,
    pub active: bool,
}

/// Whether the model keeps a node of this class for privacy.
pub fn kept(class: &str) -> bool {
    audio_source(class) || matches!(class, "Stream/Input/Audio" | "Stream/Input/Video" | "Stream/Output/Video") || video_source(class)
}

fn audio_source(class: &str) -> bool {
    class == "Audio/Source" || class.starts_with("Audio/Source/")
}

fn video_source(class: &str) -> bool {
    class == "Video/Source" || class.starts_with("Video/Source/")
}

/// Which indicator a running producer node can light.
enum Kind {
    Mic,
    Camera,
    Screen,
}

/// The indicator a producer node can light, or None when the node is no producer. A video source
/// is the camera when it is a camera device, and the screen otherwise; a `Stream/Output/Video` (a
/// portal's or niri's screen cast) is the screen.
fn producer(n: &GraphNode) -> Option<Kind> {
    if audio_source(&n.class) {
        Some(Kind::Mic)
    } else if video_source(&n.class) {
        Some(if n.camera_device { Kind::Camera } else { Kind::Screen })
    } else if n.class == "Stream/Output/Video" {
        Some(Kind::Screen)
    } else {
        None
    }
}

/// Who holds the microphone, the camera and the screen. It walks the links once,
/// then adds the running producers that no link was seen for.
pub fn capture(nodes: &HashMap<u32, GraphNode>, links: &HashMap<u32, GraphLink>) -> Capture {
    let mut out = Capture::default();
    // The running camera and screen producers, until a link from them is seen: one that never gets
    // a link lights its indicator with no app name.
    let mut alone: Vec<u32> = Vec::new();
    for (id, node) in nodes {
        if node.running && matches!(producer(node), Some(Kind::Camera | Kind::Screen)) {
            alone.push(*id);
        }
    }
    for link in links.values() {
        // A link to or from a node the model does not keep is skipped.
        let (Some(from), Some(to)) = (nodes.get(&link.output), nodes.get(&link.input)) else {
            continue;
        };
        // `retain` keeps the ids for which the closure is true: this drops the producer.
        alone.retain(|id| *id != link.output);
        // A link counts when it is active or its consumer runs.
        let live = link.active || to.running;
        match producer(from) {
            Some(Kind::Mic) => {
                // Every recording stream counts. The properties a client sets about itself
                // (meter, sink monitor, link group, passive) exempt nothing, and its name comes
                // from the same client: such a stream is shown unnamed, so the ignore list cannot
                // match it. See docs/decisions.md, "Every stream that records the microphone
                // lights it".
                if live && to.class == "Stream/Input/Audio" {
                    let declared = to.monitor || to.capture_sink || to.link_group || to.passive;
                    out.mic.hold(if declared { None } else { to.app.as_deref() });
                }
            }
            Some(Kind::Camera) => {
                if live && to.class == "Stream/Input/Video" {
                    out.camera.hold(to.app.as_deref());
                }
            }
            // A screen producer counts when its link is active or the producer itself runs: a
            // portal's producer names no app, so the consumer's name is used.
            Some(Kind::Screen) if link.active || from.running => out.screen.hold(to.app.as_deref()),
            _ => {}
        }
    }
    for id in alone {
        let kind = match nodes.get(&id) {
            Some(node) => producer(node),
            None => None,
        };
        match kind {
            // A running camera with no link lights it with no name. See docs/decisions.md, "A
            // running camera with no link lights it unnamed".
            Some(Kind::Camera) => out.camera.unnamed = true,
            // The same for a screen producer, but only while no screen holder was found by a link.
            Some(Kind::Screen) if !out.screen.active() => out.screen.unnamed = true,
            _ => {}
        }
    }
    out
}

/// The popup's rows, drawn from the bar's `Privacy` (a trait, since the type is the vocabulary's).
pub(crate) trait RenderPopup {
    fn render(&self) -> Boxed;
}

impl RenderPopup for Privacy {
    /// The popup, drawn inside `list::boxed`'s ring as the power menu is. It has
    /// one heading per shown indicator in the module's order, with its glyph in its hue (the
    /// microphone dim while the default source is muted, as in the bar), then each app indented
    /// 4 cells, or `(unnamed)`. It is as wide as its longest row plus a blank cell on each side, at
    /// most `POPUP_WIDTH`. Nothing on it can be selected (see docs/decisions.md, "The privacy popup
    /// lists apps and selects nothing").
    fn render(&self) -> Boxed {
        let mic = if self.mic_muted() { Style::MUTED } else { Style::hue(Hue::Orange) };
        let mut lines: Vec<(Option<(char, Style)>, String)> = Vec::new();
        for (i, (glyph, style, word)) in
            [(MIC, mic, "Microphone"), (CAMERA, Style::hue(Hue::Green), "Camera"), (SCREEN, Style::hue(Hue::Red), "Screen")]
                .into_iter()
                .enumerate()
        {
            let shown = [&self.shown().mic, &self.shown().camera, &self.shown().screen][i];
            if !shown.active() {
                continue;
            }
            lines.push((Some((glyph, style)), format!(" {word}")));
            for name in &shown.names {
                lines.push((None, format!("    {name}")));
            }
            if shown.names.is_empty() {
                lines.push((None, "    (unnamed)".into()));
            }
        }
        let mut longest = 0;
        for line in &lines {
            longest = longest.max(row_width(line));
        }
        // The rows are built inside a ring of one blank cell, which `list::boxed` removes.
        let columns = longest.saturating_add(2).min(POPUP_WIDTH) + 2;
        let mut out = vec![Grid::empty(columns)];
        for (glyph, text) in &lines {
            let mut g = Grid::empty(columns);
            let mut x = 2;
            if let Some((c, style)) = glyph {
                x = g.write(x, columns - 1, &c.to_string(), *style);
            }
            g.write(x, columns - 1, text, Style::NORMAL);
            out.push(g);
        }
        out.push(Grid::empty(columns));
        list::boxed(&out, &[], None)
    }
}

/// The width in cells of one popup row: its text, and its glyph if it has one.
fn row_width(line: &(Option<(char, Style)>, String)) -> u16 {
    let (glyph, text) = line;
    match glyph {
        Some((c, _)) => text_width(text) + text_width(&c.to_string()),
        None => text_width(text),
    }
}

pub mod app;
pub(crate) use app::{Follow, Out};
pub mod camera;
pub mod camera_app;
mod privacy_app;
pub(crate) use privacy_app::PrivacyApp;

#[cfg(test)]
mod tests;
