//! What the slider rows show: a slider's value, mute and label, and the audio node behind it.

use super::App;
use crate::state::item::slider_id::SliderId;
use crate::state::loadable::Loadable;
use alpheus_common::backends::sound::node::AudioNode;
use alpheus_common::radios::kbd_backlight::Kbd;

impl App {
    /// The audio node `id`, an output or an input, once the audio data has loaded.
    pub(crate) fn node(&self, id: u32) -> Option<&AudioNode> {
        let audio = self.data.audio.ready()?;
        audio.sinks.iter().chain(&audio.sources).find(|n| n.id == id)
    }

    /// A slider's value as a `Loadable`, so the drawing can say loading or failed.
    pub fn slider_loadable(&self, id: SliderId) -> Loadable<u8> {
        match id {
            SliderId::Volume => self.data.volume.map(|v| v.percent),
            SliderId::Brightness => self.data.brightness.clone(),
            SliderId::Kbd => self.data.kbd.map(|k| k.as_ref().map_or(0, Kbd::percent)),
            SliderId::Node(n) => match &self.data.audio {
                // The data is read but holds no such node (it left between two reads): loading.
                Loadable::Ready(_) => match self.node(n) {
                    Some(x) => Loadable::Ready(x.volume.percent),
                    None => Loadable::Loading,
                },
                other => other.map(|_| 0),
            },
        }
    }

    /// A slider's value, when it is known.
    pub fn slider_value(&self, id: SliderId) -> Option<u8> {
        self.slider_loadable(id).ready().copied()
    }

    /// Whether the slider's node is muted (brightness never is).
    pub fn slider_muted(&self, id: SliderId) -> bool {
        match id {
            SliderId::Volume => self.data.volume.ready().is_some_and(|v| v.muted),
            SliderId::Brightness | SliderId::Kbd => false,
            SliderId::Node(n) => self.node(n).is_some_and(|x| x.volume.muted),
        }
    }

    /// The slider's row label; a node's carries a `●` when it is the default.
    pub fn slider_label(&self, id: SliderId) -> String {
        match id {
            SliderId::Volume => "Volume".into(),
            SliderId::Brightness => "Brightness".into(),
            SliderId::Kbd => "Keyboard backlight".into(),
            SliderId::Node(n) => match self.node(n) {
                Some(x) => format!("{} {}", if x.default { "●" } else { " " }, x.name),
                None => "?".into(),
            },
        }
    }
}
