//! Who holds the microphone, the camera and the screen, read from the capture graph.

use super::{GraphLink, GraphNode};
use alpheus_vocab::privacy::capture::Capture;
use alpheus_vocab::privacy::indicator::{Indicator, MAX_NAMES};
use std::collections::HashMap;

/// The model keeps no more nodes and links than this.
pub const MAX_NODES: usize = 1024;
pub const MAX_LINKS: usize = 4096;

/// Which indicator a running producer node can light.
enum Kind {
    Mic,
    Camera,
    Screen,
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
                    hold(&mut out.mic, if declared { None } else { to.app.as_deref() });
                }
            }
            Some(Kind::Camera) => {
                if live && to.class == "Stream/Input/Video" {
                    hold(&mut out.camera, to.app.as_deref());
                }
            }
            // A screen producer counts when its link is active or the producer itself runs: a
            // portal's producer names no app, so the consumer's name is used.
            Some(Kind::Screen) if link.active || from.running => hold(&mut out.screen, to.app.as_deref()),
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

/// Adds one holder to an indicator: its name in its sorted place (once), or the unnamed flag.
pub fn hold(this: &mut Indicator, app: Option<&str>) {
    let Some(app) = app else {
        this.unnamed = true;
        return;
    };
    // `binary_search_by` gives `Err(at)` when the name is not there yet, with the place where it
    // belongs. A name that would land past `MAX_NAMES` is dropped.
    if let Err(at) = this.names.binary_search_by(|n| n.as_str().cmp(app))
        && at < MAX_NAMES
    {
        this.names.insert(at, app.to_string());
        this.names.truncate(MAX_NAMES);
    }
}
