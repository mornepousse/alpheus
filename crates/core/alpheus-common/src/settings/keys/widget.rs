//! `Widget`, how a key is edited, with its bounds.

/// What a row is drawn as, with the bounds the center needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Widget {
    Switch,
    /// `off`: the value that reads "off" (at or below `min`).
    Slider {
        min: f64,
        max: f64,
        step: f64,
        off: Option<f64>,
    },
    Chooser(&'static [&'static str]),
    Text {
        max: usize,
    },
    Path,
    /// A list of fixed words, each a switch; `ordered` when the order is the user's.
    Words {
        all: &'static [&'static str],
        ordered: bool,
    },
    /// A list of free strings.
    Strings {
        max_items: usize,
        max_len: usize,
        ordered: bool,
    },
    Rules,
    NightLight,
}
