//! What a pass must sync: the bubbles, the panel, or both.

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Changed {
    bubbles: bool,
    panel: bool,
}

impl Changed {
    /// A post or an act: both show it.
    pub(crate) fn both() -> Changed {
        Changed { bubbles: true, panel: true }
    }

    pub(crate) fn mark_bubbles(&mut self) {
        self.bubbles = true;
    }

    pub(crate) fn mark_panel(&mut self) {
        self.panel = true;
    }

    pub(crate) fn bubbles(self) -> bool {
        self.bubbles
    }

    pub(crate) fn panel(self) -> bool {
        self.panel
    }

    pub(crate) fn any(self) -> bool {
        self.bubbles || self.panel
    }
}
