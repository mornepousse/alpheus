//! The launcher protocol's verbs: the do-not-disturb, OSD, capture, shield, quick, popup, wallpaper and
//! timer enums, each with its words and its parsing.

use crate::settings::keys::Page;

/// The shortest and longest timed do-not-disturb, in seconds (1 minute, 24 hours).
pub const DND_MIN_SECS: u32 = 60;
pub const DND_MAX_SECS: u32 = 86_400;

/// When a timed do-not-disturb ends: after this many seconds, or at this Unix time (the client
/// resolves a local `HH:MM` itself, so the daemon needs no time zone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndEnd {
    For(u32),
    Until(u64),
}

/// `--dnd`'s word: the bar's do-not-disturb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndVerb {
    On,
    Off,
    Toggle,
}

impl DndVerb {
    pub const ALL: [DndVerb; 3] = [DndVerb::On, DndVerb::Off, DndVerb::Toggle];

    pub fn word(self) -> &'static str {
        match self {
            DndVerb::On => "on",
            DndVerb::Off => "off",
            DndVerb::Toggle => "toggle",
        }
    }

    pub fn parse(s: &str) -> Option<DndVerb> {
        DndVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `--osd`'s word: what the on-screen display reads, then shows. Volume and the
/// microphone have none: the bar follows them on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdVerb {
    Brightness,
}

impl OsdVerb {
    pub const ALL: [OsdVerb; 1] = [OsdVerb::Brightness];

    pub fn word(self) -> &'static str {
        match self {
            OsdVerb::Brightness => "brightness",
        }
    }

    pub fn parse(s: &str) -> Option<OsdVerb> {
        OsdVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `--capture`'s word: what to capture and what to do with it. `select` is the debug verb: it
/// runs the area selector alone and captures nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureVerb {
    /// The focused output, copied.
    Full,
    /// An area picked with the selector, copied.
    Area,
    /// An area, saved to the pictures folder.
    AreaSave,
    /// The colour of one pixel, copied.
    Pick,
    /// An area, handed to the annotation tool.
    Annotate,
    /// An area's text, copied.
    Ocr,
    /// The focused output, recorded.
    Record,
    /// An area, recorded.
    RecordArea,
    /// Ends the recording.
    Stop,
    Select,
}

impl CaptureVerb {
    pub const ALL: [CaptureVerb; 10] = [
        CaptureVerb::Full,
        CaptureVerb::Area,
        CaptureVerb::AreaSave,
        CaptureVerb::Pick,
        CaptureVerb::Annotate,
        CaptureVerb::Ocr,
        CaptureVerb::Record,
        CaptureVerb::RecordArea,
        CaptureVerb::Stop,
        CaptureVerb::Select,
    ];

    pub fn word(self) -> &'static str {
        match self {
            CaptureVerb::Full => "full",
            CaptureVerb::Area => "area",
            CaptureVerb::AreaSave => "area-save",
            CaptureVerb::Pick => "pick",
            CaptureVerb::Annotate => "annotate",
            CaptureVerb::Ocr => "ocr",
            CaptureVerb::Record => "record",
            CaptureVerb::RecordArea => "record-area",
            CaptureVerb::Stop => "stop",
            CaptureVerb::Select => "select",
        }
    }

    pub fn parse(s: &str) -> Option<CaptureVerb> {
        CaptureVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `--shield`'s word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldVerb {
    On,
    Off,
    Toggle,
    /// Prints the state, and the blocked USB devices while on.
    Status,
    /// Opens the picker of the blocked USB devices in the launcher's box.
    Allow,
}

impl ShieldVerb {
    pub const ALL: [ShieldVerb; 5] = [ShieldVerb::On, ShieldVerb::Off, ShieldVerb::Toggle, ShieldVerb::Status, ShieldVerb::Allow];

    pub fn word(self) -> &'static str {
        match self {
            ShieldVerb::On => "on",
            ShieldVerb::Off => "off",
            ShieldVerb::Toggle => "toggle",
            ShieldVerb::Status => "status",
            ShieldVerb::Allow => "allow",
        }
    }

    pub fn parse(s: &str) -> Option<ShieldVerb> {
        ShieldVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `--quick`'s optional word: where the panel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickVerb {
    /// `--quick`: the first row.
    Top,
    /// `--quick sound`: the volume row.
    Sound,
    /// `--quick wifi`: the Wi-Fi detail, open at once.
    Wifi,
    /// `--quick bluetooth`: the Bluetooth detail.
    Bluetooth,
    /// `--quick vpn`: the VPN detail, open at once.
    Vpn,
    /// `--quick shield`: the Shield detail.
    Shield,
    /// `--quick dnd`: the do-not-disturb detail.
    Dnd,
    /// `--quick battery`: the Battery row, no detail.
    Battery,
}

impl QuickVerb {
    pub const ALL: [QuickVerb; 8] = [
        QuickVerb::Top,
        QuickVerb::Sound,
        QuickVerb::Wifi,
        QuickVerb::Bluetooth,
        QuickVerb::Vpn,
        QuickVerb::Shield,
        QuickVerb::Dnd,
        QuickVerb::Battery,
    ];

    /// The word after `quick` (wire) and `--quick` (command line); None for the top.
    pub fn word(self) -> Option<&'static str> {
        match self {
            QuickVerb::Top => None,
            QuickVerb::Sound => Some("sound"),
            QuickVerb::Wifi => Some("wifi"),
            QuickVerb::Bluetooth => Some("bluetooth"),
            QuickVerb::Vpn => Some("vpn"),
            QuickVerb::Shield => Some("shield"),
            QuickVerb::Dnd => Some("dnd"),
            QuickVerb::Battery => Some("battery"),
        }
    }

    /// A word after `quick`: "sound", "wifi", "bluetooth", "vpn", "shield", "dnd" or "battery".
    pub fn parse(s: &str) -> Option<QuickVerb> {
        QuickVerb::ALL.into_iter().find(|v| v.word() == Some(s))
    }
}

/// `--wallpaper`'s word: the folder's next image, for an external timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperVerb {
    /// The image after the last one applied (remembered, or in memory with `remember = false`; the
    /// first when none), applied with `then`.
    Next,
}

impl WallpaperVerb {
    pub const ALL: [WallpaperVerb; 1] = [WallpaperVerb::Next];

    pub fn word(self) -> &'static str {
        match self {
            WallpaperVerb::Next => "next",
        }
    }

    pub fn parse(s: &str) -> Option<WallpaperVerb> {
        WallpaperVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `--read`'s words: what the reading aloud is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadVerb {
    /// Read the newer of the selection and the clipboard.
    Selection,
    /// Select an area, recognise its text, read it.
    Area,
    Pause,
    Faster,
    Slower,
    Next,
    Stop,
    /// Read the configured sample sentence with the chosen settings (the control center's Voice tab).
    Sample,
}

impl ReadVerb {
    pub const ALL: [ReadVerb; 8] = [
        ReadVerb::Selection,
        ReadVerb::Area,
        ReadVerb::Pause,
        ReadVerb::Faster,
        ReadVerb::Slower,
        ReadVerb::Next,
        ReadVerb::Stop,
        ReadVerb::Sample,
    ];

    pub fn word(self) -> &'static str {
        match self {
            ReadVerb::Selection => "selection",
            ReadVerb::Area => "area",
            ReadVerb::Pause => "pause",
            ReadVerb::Faster => "faster",
            ReadVerb::Slower => "slower",
            ReadVerb::Next => "next",
            ReadVerb::Stop => "stop",
            ReadVerb::Sample => "sample",
        }
    }

    pub fn parse(s: &str) -> Option<ReadVerb> {
        ReadVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `--dictate`'s words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictateVerb {
    /// Start recording, or stop it and transcribe.
    Toggle,
    /// Stop and throw the recording away.
    Cancel,
}

impl DictateVerb {
    pub const ALL: [DictateVerb; 2] = [DictateVerb::Toggle, DictateVerb::Cancel];

    pub fn word(self) -> &'static str {
        match self {
            DictateVerb::Toggle => "toggle",
            DictateVerb::Cancel => "cancel",
        }
    }

    pub fn parse(s: &str) -> Option<DictateVerb> {
        DictateVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// The shortest and the longest countdown `--timer start` asks for, in seconds.
pub const TIMER_MIN_SECS: u32 = 1;
pub const TIMER_MAX_SECS: u32 = 86_400;

/// `--timer`'s verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerVerb {
    /// A countdown of this many seconds (`TIMER_MIN_SECS..=TIMER_MAX_SECS`).
    Start(u32),
    Pomodoro,
    Stopwatch,
    Pause,
    Resume,
    Toggle,
    Stop,
    Skip,
    /// Opens or closes the popup.
    Popup,
    /// Schedules a shutdown this many seconds from now (`TIMER_MIN_SECS..=TIMER_MAX_SECS`),
    /// replacing any pending one. It runs alongside the timer.
    Shutdown(u32),
    /// Cancels the scheduled shutdown.
    ShutdownCancel,
}

impl TimerVerb {
    /// The word after `timer` (wire) and `--timer` (command line); `start` for a countdown.
    pub fn word(self) -> &'static str {
        match self {
            TimerVerb::Start(_) => "start",
            TimerVerb::Pomodoro => "pomodoro",
            TimerVerb::Stopwatch => "stopwatch",
            TimerVerb::Pause => "pause",
            TimerVerb::Resume => "resume",
            TimerVerb::Toggle => "toggle",
            TimerVerb::Stop => "stop",
            TimerVerb::Skip => "skip",
            TimerVerb::Popup => "popup",
            TimerVerb::Shutdown(_) => "shutdown",
            TimerVerb::ShutdownCancel => "shutdown-cancel",
        }
    }

    /// Every word but `start` and `shutdown`, which carry a duration.
    pub fn parse_word(s: &str) -> Option<TimerVerb> {
        [
            TimerVerb::Pomodoro,
            TimerVerb::Stopwatch,
            TimerVerb::Pause,
            TimerVerb::Resume,
            TimerVerb::Toggle,
            TimerVerb::Stop,
            TimerVerb::Skip,
            TimerVerb::Popup,
            TimerVerb::ShutdownCancel,
        ]
        .into_iter()
        .find(|v| v.word() == s)
    }
}

/// What `center` asks for after the tab: a preset of the Diagnostics tab or a tool to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CenterThen {
    Preset(String),
    Tool(String),
}

/// `--center [TAB] [--preset SLUG | --tool NAME]`: the words are only checked for their shape
/// here (`center_word_ok`); `alpheus` checks their meaning.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CenterAsk {
    pub tab: Option<String>,
    pub then: Option<CenterThen>,
}

/// A `center` word: ASCII `a-z0-9-`, 1 to 24 bytes, never starting with `-`.
pub fn center_word_ok(w: &str) -> bool {
    (1..=24).contains(&w.len())
        && w.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A `center` tab: a word, or a word and a page after a `/` (`settings/notifications`), each of
/// the shape `center_word_ok`. The page rides on the tab because the wire has no field for it.
pub fn center_tab_ok(t: &str) -> bool {
    match t.split_once('/') {
        None => center_word_ok(t),
        Some((tab, page)) => center_word_ok(tab) && center_word_ok(page),
    }
}

/// `night-light`'s word: the switch of the control center's Displays tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightSet {
    Auto,
    On,
    Off,
}

impl NightSet {
    pub const ALL: [NightSet; 3] = [NightSet::Auto, NightSet::On, NightSet::Off];

    pub fn word(self) -> &'static str {
        match self {
            NightSet::Auto => "auto",
            NightSet::On => "on",
            NightSet::Off => "off",
        }
    }

    pub fn parse(s: &str) -> Option<NightSet> {
        NightSet::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// `voice-set`: what the control center's Voice tab changes. The voice goes by name, never by
/// the engine's value (which never crosses the socket).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceSet {
    /// The default speed, in the engine's unit, as the state file holds it.
    Speed(u16),
    Voice(String),
    /// Forget what the page saved: back to the configuration's speed and first voice.
    Reset,
}

/// `--popup`'s word: the bar module whose left click opens a popup from a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupVerb {
    Media,
    Privacy,
    Shield,
    Volume,
    Network,
    Bluetooth,
    Battery,
    Resources,
    Notifications,
    Timer,
    Clock,
    Power,
}

impl PopupVerb {
    pub const ALL: [PopupVerb; 12] = [
        PopupVerb::Media,
        PopupVerb::Privacy,
        PopupVerb::Shield,
        PopupVerb::Volume,
        PopupVerb::Network,
        PopupVerb::Bluetooth,
        PopupVerb::Battery,
        PopupVerb::Resources,
        PopupVerb::Notifications,
        PopupVerb::Timer,
        PopupVerb::Clock,
        PopupVerb::Power,
    ];

    /// The module's own name in `modules`.
    pub fn word(self) -> &'static str {
        match self {
            PopupVerb::Media => "media",
            PopupVerb::Privacy => "privacy",
            PopupVerb::Shield => "shield",
            PopupVerb::Volume => "volume",
            PopupVerb::Network => "network",
            PopupVerb::Bluetooth => "bluetooth",
            PopupVerb::Battery => "battery",
            PopupVerb::Resources => "resources",
            PopupVerb::Notifications => "notifications",
            PopupVerb::Timer => "timer",
            PopupVerb::Clock => "clock",
            PopupVerb::Power => "power",
        }
    }

    pub fn parse(s: &str) -> Option<PopupVerb> {
        PopupVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}

/// The control center's settings verbs (`settings ...`): the daemon's saved configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsVerb {
    /// `settings`: every settable key with its value and where it comes from.
    List,
    /// `settings check <key> <len>\n<toml>`: would this value pass, and would it restart the bar?
    Check { key: String, value: String },
    /// `settings set <key> <len>\n<toml>`: validate, save and apply.
    Set { key: String, value: String },
    /// `settings reset <key>`: forget the saved value.
    Reset(String),
    /// `settings reset-page <page>`: forget the saved values of a page.
    ResetPage(Page),
    /// `settings check-reset <key>`: would that reset restart the bar? Nothing changes.
    CheckReset(String),
    /// `settings check-reset-page <page>`: the same for a page's reset.
    CheckResetPage(Page),
    /// `settings toml <page>`: the page's saved lines in the user file's words.
    Toml(Page),
    /// `settings apps`: the apps of the notification history, newest first.
    Apps,
}
