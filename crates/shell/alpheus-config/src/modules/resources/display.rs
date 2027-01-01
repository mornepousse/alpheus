//! `ResourceDisplay`, how `[resources]` renders its items in the bar.

use serde::Deserialize;

/// How the resources module renders each item in the bar:
/// - `text` (default): icon and figure (`󰻠 8%   󰍛 8.0G   󰔏 67°`);
/// - `bars`: flat 3 px inline horizontal micro-gauges, no text;
/// - `auto`: the same micro-gauges at rest, plus the figure beside any metric above its alert
///   threshold (e.g. `86°`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceDisplay {
    #[default]
    Text,
    Bars,
    Auto,
}
