//! `Command`, what a key, a click or the palette makes happen.

use crate::state::intent::external::External;
use crate::state::item::toggle_id::ToggleId;
use crate::state::item::toggle_id::toggle_label;
use crate::state::tab::Tab;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;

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
