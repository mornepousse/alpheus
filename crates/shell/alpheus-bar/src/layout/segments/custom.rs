//! The `custom` module's segment: one piece (and optional click/tooltip zone) per active slot.

use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::piece::{Piece, piece};
use crate::layout::segment::Segment;
use crate::layout::target::Target;
use crate::state::custom::CustomSlot;
use alpheus_base::text::clean;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::modules::custom_config::CustomSlotConfig;
use alpheus_ipc::launcher_ipc::verbs::custom::CustomHue;

fn slot_style(hue: Option<CustomHue>) -> Style {
    match hue {
        Some(CustomHue::Blue) => Style::hue(Hue::Blue),
        Some(CustomHue::Cyan) => Style::hue(Hue::Cyan),
        Some(CustomHue::Green) => Style::hue(Hue::Green),
        Some(CustomHue::Yellow) => Style::hue(Hue::Yellow),
        Some(CustomHue::Orange) => Style::hue(Hue::Orange),
        Some(CustomHue::Purple) => Style::hue(Hue::Purple),
        Some(CustomHue::Error) => Style::ERROR,
        Some(CustomHue::Muted) => Style::MUTED,
        None => Style::NORMAL,
    }
}

/// Renders active custom slots in declaration order, separated by two spaces. Returns `None` when
/// no slot has content (no cells, no separator, no block). Each slot carries a `Target::CustomSlot`
/// zone only when it has a tooltip (with `tooltips` enabled) or at least one click binding.
pub(crate) fn custom(slots: &[CustomSlot], configs: &[CustomSlotConfig], tooltips: bool) -> Option<Segment> {
    let mut pieces = Vec::new();
    for slot in slots {
        let cleaned = clean(&slot.text);
        let text = match (slot.icon, cleaned.is_empty()) {
            (Some(icon), true) => icon.to_string(),
            (Some(icon), false) => format!("{icon} {cleaned}"),
            (None, false) => cleaned,
            (None, true) => continue,
        };
        let has_click = configs.iter().find(|c| c.id == slot.id).is_some_and(CustomSlotConfig::has_binding);
        let has_tip = tooltips && !slot.tooltip.is_empty();
        let target = (has_click || has_tip).then(|| Target::CustomSlot(slot.id.clone()));
        if !pieces.is_empty() {
            pieces.push(piece("  ", Style::NORMAL));
        }
        pieces.push(Piece { text, style: slot_style(slot.hue), target, gauge: None });
    }
    if pieces.is_empty() {
        return None;
    }
    Some(Segment { module: ModuleId::Custom, pieces, elastic: false, target: None, withhold_hue: false })
}
