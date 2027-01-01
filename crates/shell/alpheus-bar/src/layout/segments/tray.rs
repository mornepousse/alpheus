//! The tray's segment: one piece and one click zone per icon.

use crate::layout::grid::style::Style;
use crate::layout::piece::{Piece, piece};
use crate::layout::segment::Segment;
use crate::layout::target::Target;
use alpheus_config::{bar::module_id::ModuleId, modules::passive::Passive, modules::tray_config::TrayConfig};
use alpheus_sources::session::tray::icon::Icon;
use alpheus_sources::session::tray::status::Status;
use alpheus_sources::session::tray::tray_icon::TrayIcon;

/// One tray icon: a glyph NORMAL, a letter BOLD_ACCENT (the
/// clock's style: "bold accent colour, no background"); NeedsAttention ERROR
/// whatever it is; Passive MUTED (`dim`), as Active (`show`) or not drawn
/// (`hide`). Its own zone: the gestures go to that item.
fn tray_piece(i: &TrayIcon, passive: Passive) -> Option<Piece> {
    let (text, style) = match &i.icon {
        Icon::Glyph(g) => (g.clone(), Style::NORMAL),
        Icon::Letter(c) => (c.to_string(), Style::BOLD_ACCENT),
    };
    let style = match (i.status, passive) {
        (Status::NeedsAttention, _) => Style::ERROR,
        (Status::Passive, Passive::Hide) => return None,
        (Status::Passive, Passive::Dim) => Style::MUTED,
        _ => style,
    };
    Some(Piece { text, style, target: Some(Target::TrayItem(i.key.clone())), gauge: None })
}

/// None when nothing is drawn (no icon, or all passive and hidden). One
/// piece per icon, separated by one blank cell, each its own
/// zone (Target::TrayItem); no zone over the whole segment.
pub(crate) fn tray(icons: &[TrayIcon], config: &TrayConfig) -> Option<Segment> {
    let mut pieces = Vec::new();
    for p in icons.iter().filter_map(|i| tray_piece(i, config.passive)) {
        if !pieces.is_empty() {
            pieces.push(piece(" ", Style::NORMAL));
        }
        pieces.push(p);
    }
    if pieces.is_empty() {
        return None;
    }
    Some(Segment { module: ModuleId::Tray, pieces, elastic: false, target: None, withhold_hue: false })
}
