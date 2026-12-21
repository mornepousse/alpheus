//! The control center's vocabulary: tabs, keyboard intents (`Action`), what a button or a palette
//! entry does (`Command`), the external tools, and the palette's entries.
//!
//! These are closed sets, so a `match` over one (`do_action` over `Action`, `run_command` over
//! `Command`) lists its variants and the compiler flags a missing one; the inner matches on the
//! focused `Item` do end in `_ => {}`, so those are not checked that way. The per-tab plain data (`TabSpec`) is in `tab.rs`; what an `Action` or a `Command`
//! does to the state is in `mod.rs` (`run_command`) and `input.rs` (`do_action`).
//!
//! Never:
//! - change any state or read anything: every function here is a pure lookup or a name.
//!
//! See: docs/features/control-center.md.

use super::tab::{TABS, TabSpec};
use super::worker::Domain;
use super::{ToggleId, toggle_label};
use crate::backends::{PowerAction, SessionCommands};
use std::time::Duration;

/// One of the ten tabs, in tab order (the order of `TABS` in `tab.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Home,
    Sound,
    Network,
    Bluetooth,
    Power,
    Displays,
    Appearance,
    Diagnostics,
    Voice,
    Settings,
}

impl Tab {
    /// Every tab, in tab order (derived from `TABS`).
    pub const ALL: [Tab; TABS.len()] = {
        let mut all = [Tab::Home; TABS.len()];
        let mut i = 0;
        while i < TABS.len() {
            all[i] = TABS[i].tab;
            i += 1;
        }
        all
    };

    /// The tab's row in `TABS`.
    pub fn spec(self) -> &'static TabSpec {
        &TABS[self.index()]
    }

    /// The tab's label.
    pub fn title(self) -> &'static str {
        self.spec().title
    }

    /// The tab's label for a bar too narrow for the full titles (the classic layout's tab bar).
    pub fn short_title(self) -> &'static str {
        match self {
            Tab::Network => "Net",
            Tab::Bluetooth => "BT",
            Tab::Appearance => "Theme",
            Tab::Diagnostics => "Diag",
            Tab::Settings => "Prefs",
            t => t.title(),
        }
    }

    /// The tab's position, from 0, in tab order.
    pub fn index(self) -> usize {
        // The enum is `repr`-ordered like `TABS` (checked by a test).
        self as usize
    }

    /// The tab to the right; the last one wraps to the first.
    pub fn next(self) -> Tab {
        Tab::ALL[(self.index() + 1) % Tab::ALL.len()]
    }

    /// The tab to the left; the first one wraps to the last.
    pub fn prev(self) -> Tab {
        Tab::ALL[(self.index() + Tab::ALL.len() - 1) % Tab::ALL.len()]
    }

    /// Tabs whose list is filtered with "/".
    pub fn searchable(self) -> bool {
        self.spec().searchable
    }

    /// Tab name on the command line (`alpheus --tab <name>`).
    pub fn slug(self) -> &'static str {
        self.spec().slug
    }

    /// Refresh period while the tab is visible.
    pub fn refresh(self) -> Option<Duration> {
        self.spec().refresh
    }

    /// A period of its own for one domain of the tab, when it is not the tab's. Only Home has
    /// them: it shows nine domains at once, and the ones that cost a process (the interpreter of
    /// `powerprofilesctl`, two `nmcli`, `bluetoothctl`) or that only change when someone acts
    /// (the action reads them at once) are read much less often than the volume, which keys and
    /// other programs move all the time. Each number is the staleness the owner may see for a
    /// change made outside the center.
    pub fn domain_period(self, d: Domain) -> Option<Duration> {
        if self != Tab::Home {
            return None;
        }
        let secs = match d {
            Domain::Brightness | Domain::Dnd => 2,
            Domain::KeepAwake | Domain::Network | Domain::Bluetooth => 5,
            Domain::Profiles | Domain::KbdBacklight | Domain::NightQuick => 10,
            // The volume keeps the tab's 1 s (a `wpctl` run, moved by keys and media); the rest has no period of its own.
            _ => return None,
        };
        Some(Duration::from_secs(secs))
    }

    /// Domains the tab shows.
    pub fn domains(self) -> &'static [Domain] {
        self.spec().domains
    }

    /// The domains to read now: Keep awake's is left out while bar.toml gives it no toggle (its tile
    /// is hidden, and its `NotConfigured` error would mark the domain failed and be retried).
    pub fn read_domains(self, session: &SessionCommands) -> Vec<Domain> {
        let shown = |d: Domain| match d {
            Domain::KeepAwake => session.keep_awake.is_some(),
            Domain::KbdBacklight => session.kbd_backlight,
            Domain::NightQuick => session.night_light.is_some(),
            _ => true,
        };
        self.domains().iter().copied().filter(|d| shown(*d)).collect()
    }

    /// Tab named `name`, case- and accent-insensitive.
    pub fn from_slug(name: &str) -> Option<Tab> {
        let n = crate::fuzzy::fold_str(name.trim());
        TABS.iter().find(|s| s.slug == n || s.aliases.contains(&n.as_str())).map(|s| s.tab)
    }
}

/// External TUI tool opened in the same window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum External {
    Mixer,
    Network,
    Bluetooth,
    /// `nmtui-edit`, by default: the connection profiles, the VPN ones among them.
    Connections,
}

impl External {
    /// The button's label, and the palette entry's.
    pub fn label(self) -> &'static str {
        match self {
            External::Mixer => "Per-app mixer",
            External::Network => "Choose a network",
            External::Bluetooth => "Pair a device",
            External::Connections => "Edit connections",
        }
    }

    /// The word of `--tool <name>` and of the `center` request's `tool=`.
    pub fn slug(self) -> &'static str {
        match self {
            External::Mixer => "mixer",
            External::Network => "network",
            External::Bluetooth => "bluetooth",
            External::Connections => "connections",
        }
    }

    /// Every tool `--tool` names.
    pub const ALL: [External; 4] = [External::Mixer, External::Network, External::Bluetooth, External::Connections];

    /// The tool named `name` (its `slug`), case ignored.
    pub fn from_slug(name: &str) -> Option<External> {
        External::ALL.into_iter().find(|e| e.slug().eq_ignore_ascii_case(name.trim()))
    }

    /// The command that opens the tool: `[commands]` in config.toml, or its default.
    pub fn argv(self, c: &alpheus_common::config::CommandsConfig) -> Vec<String> {
        match self {
            External::Mixer => c.mixer.clone(),
            External::Network => c.network.clone(),
            External::Bluetooth => c.bluetooth.clone(),
            External::Connections => c.connections.clone(),
        }
    }

    /// The tab the tool belongs to: where the control center stands while it runs.
    pub fn tab(self) -> Tab {
        match self {
            External::Mixer => Tab::Sound,
            External::Network | External::Connections => Tab::Network,
            External::Bluetooth => Tab::Bluetooth,
        }
    }
}

/// Business effect, triggered by a key, the mouse or the palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    ToggleWifi,
    ToggleBluetooth,
    ToggleDnd,
    ToggleKeepAwake,
    ToggleNightLight,
    SetProfile(String),
    Power(PowerAction),
    /// The Power tab's charge limit button: `true` charges to 100 % once, `false` keeps the limit.
    BatteryAsk(bool),
    /// A `[[power.entry]]` row of the bar's power menu, by position in the file, with its name.
    PowerEntry(usize, String),
    Open(External),
    GoTab(Tab),
    /// Applies a display profile (palette "Display profile: …").
    ApplyDisplayProfile(String),
    /// A setting by its key (palette "Bar height"): the Settings tab, on its row.
    Setting(&'static str),
}

impl Command {
    /// The text of the button or the palette entry.
    pub fn label(&self) -> String {
        match self {
            Command::ToggleWifi => toggle_label(ToggleId::Wifi).into(),
            Command::ToggleBluetooth => toggle_label(ToggleId::Bluetooth).into(),
            Command::ToggleDnd => toggle_label(ToggleId::Dnd).into(),
            Command::ToggleKeepAwake => toggle_label(ToggleId::KeepAwake).into(),
            Command::ToggleNightLight => toggle_label(ToggleId::NightLight).into(),
            Command::SetProfile(p) => format!("Profile: {}", profile_label(p)),
            Command::Power(a) => a.label().into(),
            Command::BatteryAsk(true) => "Charge to 100 % until unplugged".into(),
            Command::BatteryAsk(false) => "Keep the limit".into(),
            Command::PowerEntry(_, name) => name.clone(),
            Command::Open(e) => e.label().into(),
            Command::GoTab(t) => format!("Go to: {}", t.title()),
            Command::ApplyDisplayProfile(p) => format!("Display profile: {p}"),
            Command::Setting(path) => alpheus_common::settings::keys::key(path).map_or_else(String::new, |k| k.label.to_string()),
        }
    }
}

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
    pub const ALL: [Action; 35] = [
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
        Action::GoTab(Tab::Voice),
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

    /// The action's name in `[keys]` of config.toml. The tab keys are `tab_1` to `tab_10`, numbered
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

/// The power profile's name as shown; a name the machine invents is shown as it is.
pub fn profile_label(p: &str) -> String {
    match p {
        "performance" => "Performance",
        "balanced" => "Balanced",
        "power-saver" => "Power saver",
        other => other,
    }
    .to_string()
}

/// All palette commands; the profiles (energy, displays) depend on the machine.
pub fn palette_entries(profiles: &[String], display_profiles: &[String], session: &SessionCommands) -> Vec<(String, Command)> {
    let mut v: Vec<Command> = vec![Command::ToggleDnd, Command::ToggleWifi, Command::ToggleBluetooth];
    if session.keep_awake.is_some() {
        v.push(Command::ToggleKeepAwake);
    }
    if session.night_light.is_some() {
        v.push(Command::ToggleNightLight);
    }
    v.extend(Tab::ALL.map(Command::GoTab));
    v.extend(External::ALL.map(Command::Open));
    v.extend(profiles.iter().cloned().map(Command::SetProfile));
    v.extend(display_profiles.iter().cloned().map(Command::ApplyDisplayProfile));
    v.extend(alpheus_common::settings::keys::KEYS.iter().map(|k| Command::Setting(k.path)));
    v.extend(PowerAction::ALL.into_iter().filter(|a| session.shows(*a)).map(Command::Power));
    v.into_iter().map(|c| (c.label(), c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_titles_are_full_names() {
        assert_eq!(Tab::Diagnostics.title(), "Diagnostics");
        assert_eq!(Tab::Appearance.title(), "Appearance");
        assert_eq!(Tab::Bluetooth.title(), "Bluetooth");
    }

    #[test]
    fn the_tabs_wrap_around_at_both_ends() {
        assert_eq!(Tab::Home.prev(), Tab::Settings);
        assert_eq!(Tab::Power.next(), Tab::Displays);
        assert_eq!(Tab::Displays.next(), Tab::Appearance);
        assert_eq!(Tab::Appearance.next(), Tab::Diagnostics);
        assert_eq!(Tab::Diagnostics.next(), Tab::Voice);
        assert_eq!(Tab::Voice.next(), Tab::Settings);
        assert_eq!(Tab::Settings.next(), Tab::Home);
        assert_eq!(Tab::Displays.title(), "Displays");
        assert_eq!(Tab::Network.index(), 2);
    }

    #[test]
    fn tab_names_on_the_command_line() {
        let mut names: Vec<&str> = Tab::ALL.iter().map(|t| t.slug()).collect();
        names.sort();
        assert_eq!(names, ["appearance", "bluetooth", "diagnostics", "displays", "home", "network", "power", "settings", "sound", "voice"]);
        for t in Tab::ALL {
            assert_eq!(Tab::from_slug(t.slug()), Some(t));
        }
        assert_eq!(Tab::from_slug("Network"), Some(Tab::Network));
        assert_eq!(Tab::from_slug(" DISPLAYS "), Some(Tab::Displays));
        assert_eq!(Tab::from_slug("Appearance"), Some(Tab::Appearance));
        assert_eq!(Tab::from_slug("theme"), Some(Tab::Appearance));
        assert_eq!(Tab::from_slug("Bluetooth"), Some(Tab::Bluetooth));
        assert_eq!(Tab::from_slug("diag"), Some(Tab::Diagnostics));
        assert_eq!(Tab::from_slug("Diagnostics"), Some(Tab::Diagnostics));
        assert_eq!(Tab::from_slug("weather"), None);
        assert_eq!(Tab::from_slug(""), None);
    }

    #[test]
    fn action_names_round_trip() {
        for a in Action::ALL {
            assert_eq!(Action::from_name(&a.name()), Some(a), "{}", a.name());
        }
        assert_eq!(Action::GoTab(Tab::Network).name(), "tab_3");
        assert_eq!(Action::GoTab(Tab::Appearance).name(), "tab_7");
        assert_eq!(Action::GoTab(Tab::Diagnostics).name(), "tab_8");
        assert_eq!(Action::PageUp.name(), "page_up");
        assert_eq!(Action::from_name("unit_restart"), Some(Action::UnitRestart));
        assert_eq!(Action::from_name("unit_reset"), Some(Action::UnitReset));
        assert_eq!(Action::from_name("refresh"), Some(Action::Refresh));
        assert_eq!(Action::from_name("fly"), None);
    }

    #[test]
    fn one_go_tab_action_per_tab_in_tab_order() {
        let go: Vec<Tab> = Action::ALL.iter().filter_map(|a| if let Action::GoTab(t) = a { Some(*t) } else { None }).collect();
        assert_eq!(go, Tab::ALL, "Action::ALL needs exactly one GoTab per tab, in tab order");
        let first = Action::ALL.iter().position(|a| *a == Action::PrevTab).unwrap() + 1;
        assert!(Action::ALL[first..first + Tab::ALL.len()].iter().all(|a| matches!(a, Action::GoTab(_))), "GoTab entries follow PrevTab");
    }

    #[test]
    fn every_action_has_a_help_label() {
        assert_eq!(Action::Palette.label(), "Command palette");
        assert_eq!(Action::GoTab(Tab::Sound).label(), "Tab Sound");
    }

    #[test]
    fn the_palette_lists_every_action() {
        let p = palette_entries(
            &["performance".into(), "balanced".into(), "power-saver".into()],
            &["Bureau".into()],
            &SessionCommands::default(),
        );
        let labels: Vec<&str> = p.iter().map(|(l, _)| l.as_str()).collect();
        for expected in [
            "Do not disturb",
            "Wi-Fi",
            "Bluetooth",
            "Lock",
            "Power off",
            "Per-app mixer",
            "Choose a network",
            "Pair a device",
            "Go to: Sound",
            "Profile: Balanced",
            "Go to: Displays",
            "Go to: Appearance",
            "Go to: Bluetooth",
            "Display profile: Bureau",
        ] {
            assert!(labels.contains(&expected), "{expected} missing");
        }
        assert!(p.contains(&("Power off".to_string(), Command::Power(PowerAction::Poweroff))));
        assert!(p.contains(&("Display profile: Bureau".to_string(), Command::ApplyDisplayProfile("Bureau".into()))));
    }

    #[test]
    fn the_palette_drops_keep_awake_when_unconfigured() {
        let labels = |s: &SessionCommands| -> Vec<String> { palette_entries(&[], &[], s).into_iter().map(|(l, _)| l).collect() };
        assert!(!labels(&SessionCommands::default()).contains(&"Keep awake".to_string()));
        let configured = SessionCommands { keep_awake: Some(crate::app::home::test_keep_awake()), ..SessionCommands::default() };
        let p = palette_entries(&[], &[], &configured);
        assert!(p.contains(&("Keep awake".to_string(), Command::ToggleKeepAwake)));
    }
}
