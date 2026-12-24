//! `PopupClose`, why a popup closed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupClose {
    Escape,
    /// A press on the bar itself while the popup is open (delivered to the bar, same client).
    OutsideClick,
    /// The compositor ended the grab (`xdg_popup.done`): a click elsewhere, or its own reasons.
    Dismissed,
    Activated,
    OutputGone,
    Replaced,
    ItemGone,
    Timeout,
    /// Its item's `Menu` path moved under it (a duplicate registration):
    /// never a real timeout, so it gets its own, honestly-named reason.
    MenuMoved,
    Launcher,
    /// A tooltip: the pointer left its icon.
    HoverEnded,
    /// Its bar was re-placed for a new style (to or from floating): the popup's anchor and size no
    /// longer match.
    Restyled,
    /// The media popup: no player left to show, or the connection hosting them went.
    PlayerGone,
    /// The quick panel: `alpheus-launch --quick` again.
    Verb,
    /// The privacy popup: every indicator went off, the off-delay passed.
    NothingCaptured,
    Error,
}

impl PopupClose {
    /// For the log: `"popup closed (<text>)"`.
    pub fn text(self) -> &'static str {
        match self {
            PopupClose::Escape => "escape",
            PopupClose::OutsideClick => "outside click",
            PopupClose::Dismissed => "dismissed",
            PopupClose::Activated => "activated",
            PopupClose::OutputGone => "output gone",
            PopupClose::Replaced => "replaced",
            PopupClose::ItemGone => "item gone",
            PopupClose::Timeout => "timeout",
            PopupClose::MenuMoved => "menu moved",
            PopupClose::Launcher => "launcher",
            PopupClose::HoverEnded => "hover ended",
            PopupClose::Restyled => "restyled",
            PopupClose::PlayerGone => "player gone",
            PopupClose::Verb => "verb",
            PopupClose::NothingCaptured => "nothing captured",
            PopupClose::Error => "error",
        }
    }
}
