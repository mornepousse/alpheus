//! The workspaces' segment: one piece and one click zone per workspace of the output.

use crate::layout::grid::style::Style;
use crate::layout::grid::truncate::truncate;
use crate::layout::piece::{Piece, piece};
use crate::layout::segment::Segment;
use crate::layout::target::Target;
use crate::state::feed::Feed;
use alpheus_compositor::state::{compositor_state::CompositorState, workspace::Workspace};
use alpheus_config::bar::module_id::ModuleId;

/// Beyond this, a workspace's windows are summarized by "+" (the cut-off's reason is not recorded).
const MAX_DOTS: u16 = 4;
/// A longer workspace name is truncated.
const MAX_NAME: u16 = 12;

fn label(w: &Workspace) -> String {
    let n = w.windows;
    let urgent = if w.urgent { "!" } else { "" };
    let dots = "·".repeat(n.min(MAX_DOTS) as usize);
    let plus = if n > MAX_DOTS { "+" } else { "" };
    format!(" {}{urgent}{dots}{plus} ", truncate(&w.name, MAX_NAME))
}

fn workspace_style(w: &Workspace) -> Style {
    if w.urgent && !w.focused {
        Style::URGENT
    } else if w.focused {
        Style::ACTIVE
    } else if w.visible {
        Style::SURFACE
    } else if w.windows == 0 {
        Style::MUTED
    } else {
        Style::NORMAL
    }
}

/// `None` if the compositor knows no workspace at all: no empty segment (no
/// empty stretch between two separators), rather than a segment with no piece.
pub(crate) fn workspaces(state: &Feed<CompositorState>, output: &str) -> Option<Segment> {
    let pieces = match state {
        Feed::Waiting => vec![piece(" … ", Style::MUTED)],
        Feed::Down => vec![piece(" – ", Style::MUTED)],
        Feed::Ready(e) => {
            let m: Vec<Piece> = e
                .workspaces_of(output)
                .into_iter()
                .map(|w| Piece {
                    text: label(w),
                    style: workspace_style(w),
                    target: Some(Target::Workspace { reference: w.reference.clone(), output: w.output.clone() }),
                })
                .collect();
            if m.is_empty() {
                return None;
            }
            m
        }
    };
    Some(Segment { module: ModuleId::Workspaces, pieces, elastic: false, target: None, withhold_hue: false })
}
