//! `Background`, how the background is made, decided once from the compositor's globals.

/// How the background is made (decided once from the globals the compositor offers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    /// One 1x1 bar_bg buffer per lock surface, stretched by a viewport. `content`: the
    /// subcompositor is there too, so a subsurface can carry the clock.
    Stretched { content: bool },
    /// One whole-output bar_bg buffer per output and no text: a lock that does not lock is worse
    /// than a heavy one (owner, 2026-12-03).
    WholeOutput,
}

pub fn background_plan(viewporter: bool, subcompositor: bool) -> Background {
    if viewporter { Background::Stretched { content: subcompositor } } else { Background::WholeOutput }
}

impl Background {
    /// The fixed log line for a missing global, if one is.
    pub fn notice(self) -> Option<&'static str> {
        match self {
            Background::Stretched { content: true } => None,
            Background::Stretched { content: false } => Some("wl_subcompositor missing: no clock"),
            Background::WholeOutput => Some("wp_viewporter missing: a full-size background"),
        }
    }
}
