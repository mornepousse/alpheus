//! The control center's vocabulary: tabs, intents (`Action`), commands (`Command`), tools, palette entries.
//! An `Action` is a keyboard intent; a `Command` is what a button or a palette entry does.
//!
//! These are closed sets, so a `match` over one (`do_action` over `Action`, `run_command` over
//! `Command`) lists its variants and the compiler flags a missing one; the inner matches on the
//! focused `Item` do end in `_ => {}`, so those are not checked that way. The per-tab plain data (`TabSpec`) is in `tab_spec.rs`; what an `Action` or a `Command`
//! does to the state is in `app/center/commands.rs` (`run_command`) and `app/center/input/keys.rs` (`do_action`).
//!
//! Never:
//! - change any state or read anything: every function here is a pure lookup or a name.
//!
//! See: docs/features/control-center.md.

use crate::state::tab::Tab;

/// Keyboard intent, configurable by name in config.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Quit,
    Back,
    Help,
    Palette,
    Search,
    NextTab,
    PrevTab,
    GoTab(Tab),
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Toggle,
    Activate,
    Decrease,
    Increase,
    /// Diagnostics tab: restart the failed or looping unit under the cursor.
    UnitRestart,
    /// Diagnostics tab: clear the failed state of the unit under the cursor.
    UnitReset,
    /// Read the tab again, now.
    Refresh,
    /// Sound tab: mute or unmute the node under the cursor.
    Mute,
    /// Settings tab: move the selected entry of an ordered list up or down.
    MoveUp,
    MoveDown,
}

impl Action {
    /// Every action. One `GoTab` per tab, right after `PrevTab`, in tab
    /// order (a test checks the list against `Tab::ALL`).
    pub const ALL: [Action; 34] = [
        Action::Quit,
        Action::Back,
        Action::Help,
        Action::Palette,
        Action::Search,
        Action::NextTab,
        Action::PrevTab,
        Action::GoTab(Tab::Home),
        Action::GoTab(Tab::Sound),
        Action::GoTab(Tab::Network),
        Action::GoTab(Tab::Bluetooth),
        Action::GoTab(Tab::Power),
        Action::GoTab(Tab::Displays),
        Action::GoTab(Tab::Appearance),
        Action::GoTab(Tab::Diagnostics),
        Action::GoTab(Tab::Settings),
        Action::Left,
        Action::Right,
        Action::Up,
        Action::Down,
        Action::PageUp,
        Action::PageDown,
        Action::Home,
        Action::End,
        Action::Toggle,
        Action::Activate,
        Action::Decrease,
        Action::Increase,
        Action::UnitRestart,
        Action::UnitReset,
        Action::Refresh,
        Action::Mute,
        Action::MoveUp,
        Action::MoveDown,
    ];

    /// The action's name in `[keys]` of config.toml. The tab keys are `tab_1` to `tab_9`, numbered
    /// as the tab bar is.
    pub fn name(self) -> String {
        match self {
            Action::Quit => "quit".into(),
            Action::Back => "back".into(),
            Action::Help => "help".into(),
            Action::Palette => "palette".into(),
            Action::Search => "search".into(),
            Action::NextTab => "next_tab".into(),
            Action::PrevTab => "prev_tab".into(),
            Action::GoTab(t) => format!("tab_{}", t.index() + 1),
            Action::Left => "left".into(),
            Action::Right => "right".into(),
            Action::Up => "up".into(),
            Action::Down => "down".into(),
            Action::PageUp => "page_up".into(),
            Action::PageDown => "page_down".into(),
            Action::Home => "home".into(),
            Action::End => "end".into(),
            Action::Toggle => "toggle".into(),
            Action::Activate => "activate".into(),
            Action::Decrease => "decrease".into(),
            Action::Increase => "increase".into(),
            Action::UnitRestart => "unit_restart".into(),
            Action::UnitReset => "unit_reset".into(),
            Action::Refresh => "refresh".into(),
            Action::Mute => "mute".into(),
            Action::MoveUp => "move_up".into(),
            Action::MoveDown => "move_down".into(),
        }
    }

    /// The action called `s` in config.toml, if there is one.
    pub fn from_name(s: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.name() == s)
    }

    /// Help label.
    pub fn label(self) -> String {
        match self {
            Action::Quit => "Quit".into(),
            Action::Back => "Back".into(),
            Action::Help => "Help".into(),
            Action::Palette => "Command palette".into(),
            Action::Search => "Search".into(),
            Action::NextTab => "Next tab".into(),
            Action::PrevTab => "Previous tab".into(),
            Action::GoTab(t) => format!("Tab {}", t.title()),
            Action::Left => "Left".into(),
            Action::Right => "Right".into(),
            Action::Up => "Up".into(),
            Action::Down => "Down".into(),
            Action::PageUp => "Page up".into(),
            Action::PageDown => "Page down".into(),
            Action::Home => "Home".into(),
            Action::End => "End".into(),
            Action::Toggle => "Toggle".into(),
            Action::Activate => "Activate".into(),
            Action::Decrease => "Decrease".into(),
            Action::Increase => "Increase".into(),
            Action::UnitRestart => "Restart unit".into(),
            Action::UnitReset => "Clear failed state".into(),
            Action::Refresh => "Refresh".into(),
            Action::Mute => "Mute".into(),
            Action::MoveUp => "Move entry up".into(),
            Action::MoveDown => "Move entry down".into(),
        }
    }
}
