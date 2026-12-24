//! `Step`, what a press of a door does.

/// What a press does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Start a new terminal.
    Start,
    /// Bring our window to the front.
    Focus { selector: String },
    /// Bring it to the front and send it the tab (or tool) asked.
    FocusAndShow { selector: String },
    /// Send the tab (or tool) asked to the window still opening, without focusing: it is not
    /// listed yet.
    Show,
    /// End our terminal.
    Close,
    /// Nothing: a tool is running in the focused window.
    Nothing,
    /// Nothing: our terminal was just started and its window is not listed yet.
    Wait,
}
