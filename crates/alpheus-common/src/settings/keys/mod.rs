//! The table of keys the control center can set: one `const`, read by both sides. The daemon
//! refuses any other key; the center draws its pages from it. The order is the spec's: the order
//! of a page's rows and of the lines of the settings file.
//!
//! Never:
//! - list a key whose value is a command, a hook, a binding, an action, a source, a colour or an
//!   engine's argv (`no_out_of_scope_key`): those stay file-only;
//! - let a bound drift from the daemon's own check: the daemon's tests run each bound through both.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (the Settings tab).

/// Where a key is drawn: the four pages of the Settings tab, and Appearance's own rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Bar,
    Launcher,
    Notifications,
    Automations,
    Appearance,
}

impl Page {
    /// The pages the Settings tab lists, in its rail's order.
    pub const LISTED: [Page; 4] = [Page::Bar, Page::Launcher, Page::Notifications, Page::Automations];

    pub fn slug(self) -> &'static str {
        match self {
            Page::Bar => "bar",
            Page::Launcher => "launcher",
            Page::Notifications => "notifications",
            Page::Automations => "automations",
            Page::Appearance => "appearance",
        }
    }

    pub fn from_slug(s: &str) -> Option<Page> {
        Page::LISTED.into_iter().chain([Page::Appearance]).find(|p| p.slug() == s)
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Bar => "Bar",
            Page::Launcher => "Launcher",
            Page::Notifications => "Notifications",
            Page::Automations => "Automations",
            Page::Appearance => "Appearance",
        }
    }
}

/// Whose words a key is in (what Show as TOML prints, what its checks say).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum File {
    Bar,
    Launcher,
    Theme,
}

impl File {
    pub fn name(self) -> &'static str {
        match self {
            File::Bar => "bar.toml",
            File::Launcher => "launcher.toml",
            File::Theme => "theme.toml",
        }
    }
}

/// How a change applies: **L** in place, **R** a surface or a reader rebuilt in place, **S** the
/// daemon restarts itself when the change starts or stops a source (else as L or R).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    InPlace,
    Rebuild,
    MayRestart,
}

/// What a row is drawn as, with the bounds the center needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Widget {
    Switch,
    /// `off`: the value that reads "off" (at or below `min`).
    Slider {
        min: f64,
        max: f64,
        step: f64,
        off: Option<f64>,
    },
    Chooser(&'static [&'static str]),
    Text {
        max: usize,
    },
    Path,
    /// A list of fixed words, each a switch; `ordered` when the order is the user's.
    Words {
        all: &'static [&'static str],
        ordered: bool,
    },
    /// A list of free strings.
    Strings {
        max_items: usize,
        max_len: usize,
        ordered: bool,
    },
    Rules,
    NightLight,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub path: &'static str,
    pub page: Page,
    pub label: &'static str,
    pub widget: Widget,
    pub class: Class,
    pub file: File,
}

// The bounds are never NaN (`slider_bounds_match_the_spec`): a key equals itself, which the
// center's overlays rely on to be `Eq`.
impl Eq for Key {}

/// Every module of `bar.toml`'s `modules`, in the daemon's order.
pub const MODULES: &[&str] = &[
    "launcher",
    "workspaces",
    "window",
    "keyboard",
    "media",
    "privacy",
    "shield",
    "failed",
    "volume",
    "network",
    "bluetooth",
    "battery",
    "resources",
    "tray",
    "notifications",
    "osd",
    "quick",
    "displays",
    "timer",
    "clock",
    "power",
];
pub const RESOURCE_ITEMS: &[&str] = &["cpu", "memory", "temperature", "net", "disk", "gpu"];
pub const OSD_KINDS: &[&str] = &["volume", "mic", "brightness", "bluetooth", "dnd", "profile", "layout", "track"];
pub const SKIN_TONES: &[&str] = &["none", "light", "medium-light", "medium", "medium-dark", "dark"];
pub const BAR_STYLES: &[&str] = &["flat", "underline", "powerline", "powerline-round", "floating", "ghost", "gradient"];

/// A row of the table; the file follows the page (the launcher's keys, the theme's keys).
const fn row(path: &'static str, page: Page, label: &'static str, widget: Widget, class: Class) -> Key {
    let file = match page {
        Page::Launcher => File::Launcher,
        Page::Appearance => File::Theme,
        _ => File::Bar,
    };
    Key { path, page, label, widget, class, file }
}

const fn slider(min: f64, max: f64, step: f64) -> Widget {
    Widget::Slider { min, max, step, off: None }
}

const fn slider_off(min: f64, max: f64, step: f64, off: f64) -> Widget {
    Widget::Slider { min, max, step, off: Some(off) }
}

/// In the spec's order: the order of a page's rows and of the settings file.
pub const KEYS: &[Key] = {
    use Class::{InPlace as L, MayRestart as S, Rebuild as R};
    use Page::{Appearance, Automations, Bar, Launcher, Notifications};
    use Widget::{Chooser, NightLight, Path, Rules, Strings, Switch, Text, Words};
    &[
        row("modules", Bar, "Modules", Words { all: MODULES, ordered: true }, S),
        row("height", Bar, "Bar height", slider(12.0, 64.0, 1.0), R),
        row("font.family", Bar, "Font", Text { max: 64 }, R),
        row("font.size", Bar, "Size", slider(6.0, 48.0, 0.5), R),
        row("font.fallback", Bar, "Fallback fonts", Strings { max_items: 8, max_len: 64, ordered: true }, R),
        row("clock.format", Bar, "Clock format", Text { max: 64 }, L),
        row("clock.date", Bar, "Date format", Text { max: 64 }, L),
        row("clock.calendar", Bar, "Calendar on click", Switch, L),
        row("clock.week_numbers", Bar, "Week numbers", Switch, L),
        row("resources.show", Bar, "Resources shown", Words { all: RESOURCE_ITEMS, ordered: true }, S),
        row("resources.disk_mounts", Bar, "Disks measured", Strings { max_items: 4, max_len: 256, ordered: true }, R),
        row("launcher.rows", Launcher, "Results listed", slider(3.0, 30.0, 1.0), L),
        row("launcher.search", Launcher, "Web search URL", Text { max: 512 }, L),
        row("launcher.history", Launcher, "History size", slider(0.0, 1000.0, 10.0), L),
        row("launcher.query_history", Launcher, "Search history", slider_off(0.0, 200.0, 5.0, 0.0), L),
        row("launcher.recent_files", Launcher, "Recent files", slider_off(0.0, 2000.0, 50.0, 0.0), L),
        row("launcher.skin_tone", Launcher, "Skin tone", Chooser(SKIN_TONES), L),
        row("launcher.wallpaper.dir", Launcher, "Wallpaper folder", Path, R),
        row("launcher.wallpaper.remember", Launcher, "Remember the wallpaper", Switch, L),
        row("notifications.timeout", Notifications, "Bubble time", slider(1.0, 600.0, 1.0), L),
        row("notifications.timeout_min", Notifications, "Shortest", slider(1.0, 600.0, 1.0), L),
        row("notifications.timeout_max", Notifications, "Longest", slider(1.0, 600.0, 1.0), L),
        row("notifications.max_visible", Notifications, "Bubbles at once", slider(1.0, 8.0, 1.0), L),
        row("notifications.width", Notifications, "Bubble width", slider(24.0, 80.0, 1.0), L),
        row("notifications.history", Notifications, "History size", slider(0.0, 200.0, 5.0), L),
        row("notifications.dnd_while_sharing", Notifications, "Do not disturb while sharing", Switch, L),
        row("notifications.rules", Notifications, "Per-app rules", Rules, L),
        row("failed.notify", Notifications, "Notify on failed units", Switch, L),
        row("osd.timeout_ms", Notifications, "Pill time", slider(600.0, 5000.0, 100.0), L),
        row("osd.kinds", Notifications, "Pills shown", Words { all: OSD_KINDS, ordered: false }, S),
        row("auto.night_light", Automations, "Night light", NightLight, L),
        row("auto.power_saver", Automations, "Power saver at", slider_off(5.0, 50.0, 1.0, 0.0), S),
        row("auto.headset_pause", Automations, "Pause on headset loss", Switch, S),
        row("auto.shield.trusted_wifi", Automations, "Trusted Wi-Fi", Strings { max_items: 32, max_len: 32, ordered: false }, S),
        // The battery thread keeps the limit with a connection made at start: a change restarts.
        row("battery.charge_limit", Automations, "Charge limit", Chooser(&["on", "off"]), S),
        row("displays.auto", Automations, "Displays: apply profiles", Switch, L),
        row("clipboard.enabled", Automations, "Clipboard history", Switch, L),
        row("timer.work", Automations, "Pomodoro work", slider(1.0, 180.0, 1.0), L),
        row("timer.short_break", Automations, "Pomodoro short break", slider(1.0, 180.0, 1.0), L),
        row("timer.long_break", Automations, "Pomodoro long break", slider(1.0, 180.0, 1.0), L),
        row("timer.rounds", Automations, "Pomodoro rounds", slider(1.0, 12.0, 1.0), L),
        row("voice.max_seconds", Automations, "Dictation limit", slider(5.0, 300.0, 5.0), L),
        row("theme.opacity", Appearance, "Opacity", slider(0.3, 1.0, 0.05), L),
        row("theme.theme", Appearance, "Theme", Text { max: 32 }, L),
        row("theme.mode", Appearance, "Mode", Chooser(&["auto", "dark", "light"]), L),
        row("theme.style", Appearance, "Style", Chooser(BAR_STYLES), L),
        row("theme.module_colors", Appearance, "Module colors", Chooser(&["none", "icons", "full", "pills"]), L),
    ]
};

/// The key `path` names, None for any other.
pub fn key(path: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.path == path)
}

/// The keys of a page, in the table's order.
pub fn on_page(page: Page) -> impl Iterator<Item = &'static Key> {
    KEYS.iter().filter(move |k| k.page == page)
}

#[cfg(test)]
mod tests;
