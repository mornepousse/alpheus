//! `bar.toml`: every setting of the daemon, read once at start.
//!
//! The file is optional. Absent, the defaults apply with no message; invalid, the defaults apply
//! with one warning in the log, and never an abort. A setting costs nothing while the module that
//! reads it is not in `modules`. The example below is the whole file, with each key's default and
//! what it does; docs/configuration.md is the same thing as a page, with the bounds.
//!
//! ```toml
//! modules = ["launcher", "workspaces", "window", "timer", "clock"]   # order and presence, left to right; absent: every module in `ModuleId::ALL`'s order but "keyboard" ("timer" just before "clock")
//! height = 22                                               # logical px
//! tooltips = true                                           # a tooltip after ½ s of hovering, modules and tray; false: no hover timer
//! [font]
//! family = "JetBrainsMono Nerd Font Mono"                   # absent: a monospace font from the system
//! size = 14.0
//! fallback = ["DejaVu Sans Mono"]                           # used only for characters `family` lacks; setting it replaces this default (list DejaVu to keep it), [] disables it
//! [clock]
//! format = "%H:%M"
//! date = "%a %e %b"                                         # "": no date
//! calendar = true                                           # a left click on the clock opens the month
//! week_numbers = false                                      # ISO week numbers in the calendar
//! [workspaces]
//! command = ["wm-set", "workspace", "{workspace}", "{output}"]
//! [actions]                                                 # clicks on the system modules
//! # open_tab = ["my-opener", "{tab}"]                       # absent or []: the managed window; {tab}: home, sound, network, bluetooth, diagnostics
//! resources = ["foot", "-e", "btop"]                        # right click on the resources, and the popup's Monitor…
//! [bindings.volume]                                         # one table per module (not workspaces, tray, osd, quick, displays); none: today's clicks
//! right = ["pavucontrol"]                                   # left, middle, right, wheel_up, wheel_down: argv (1 to 16, {tab} and {output} whole, once) or a verb
//! wheel_up = "none"                                         # none, popup, quick, open_tab, launcher, dnd, mute
//! [resources]
//! interval = 2                                              # seconds between readings, 1 to 60
//! sensor = ""                                               # hwmon name or thermal zone type; "": automatic
//! show = ["cpu", "memory", "temperature"]   # in this order; also "net", "disk" (disk_mounts, else $HOME's filesystem), "gpu"
//! gpu_sensor = ""   # GPU hwmon name (amdgpu, nouveau, i915, xe, nvidia), also the card's driver for usage; "": automatic
//! gpu_metric = "auto"   # "auto" | "usage" | "temp" | "both": auto shows usage when a card offers it (amdgpu, i915, xe), else the temperature
//! net_interface = ""   # the interface "net" follows (wlan0, enp3s0…); "": the IPv4 default route's
//! disk_mounts = []   # up to 4 absolute paths "disk" measures, in order; []: $HOME's filesystem; a path on a network filesystem (nfs, cifs, sshfs…) or an automount shows —
//! disk_interval = 15   # seconds between disk readings, 1 to 300; the last figures repeat in between
//! [battery]
//! peripherals = "always"                                    # "always" | "low" | "never": peripherals with a real percentage
//! coarse = "low"                                            # "always" | "low" | "never": peripherals with only a coarse level
//! warn = [20, 10, 5]  # notify when the laptop battery, discharging, reaches each %; the lowest is critical (a single one too); [] turns it off; read at start, no hot reload (needs "notifications")
//! charge_limit = ...   # unset: never touch UPower's charge limit; true: turn it on at start (and the one-shot full charge in the quick panel); false: turn it off; read at start (needs "battery")
//! [tray]
//! passive = "dim"                                           # "dim" | "show" | "hide": items that say they are idle
//! [tray.icons]                                              # glyph overrides, keyed like the built-in table
//! keepassxc = "󰌋"
//! [media]
//! title_max = 30                                            # cells of the title in the bar, 8 to 80
//! ignore = ["kdeconnect"]                                   # players never shown: substrings of their bus name (playerctld always is)
//! [privacy]                                                 # the microphone, camera and screen indicators (with "privacy" in modules)
//! ignore = []                                               # apps never shown: names compared whole, case-insensitively
//! dev_dir = "/dev"                                          # where video devices are listed (watched, never opened)
//! proc_dir = "/proc"                                        # where processes are listed (a camera opened outside PipeWire)
//! [failed]                                                  # the failed-units count (systemd's)
//! user_units = true                                         # also count the user manager's failed units (the session bus)
//! subscribe = true                                          # true: Subscribe() to systemd so that a change arrives at once (costs systemd and dbus-daemon a signal per unit change); false: read on triggers only
//! notify = false                                            # a notification when the count rises
//! [notifications]                                           # the bubbles and the bell (with "notifications" in modules)
//! timeout = 5                                               # seconds a bubble stays when the app leaves it to us
//! timeout_min = 2                                           # an app's own timeout is clamped to timeout_min..timeout_max
//! timeout_max = 20                                          # 1 ≤ timeout_min ≤ timeout ≤ timeout_max ≤ 600
//! max_visible = 4                                           # bubbles at once, 1 to 8 (newest on top)
//! width = 40                                                # bubble width in cells, 24 to 80
//! history = 50                                              # entries kept for the panel, 0 to 200 (0: none)
//! dnd_while_sharing = false  # do not disturb while the screen is shared (needs "privacy" and "notifications" in modules); a change made meanwhile wins
//! [[notifications.rules]]  # per app, first match wins, at most 32
//! app = "Chatty"  # the whole app name, any case
//! action = "mute"  # "mute": no bubble, kept and counted; "drop": ignored
//! urgency = "low"  # "low" | "normal" | "critical": replaces the app's (not with "drop")
//! [osd]                                                     # the volume, microphone and brightness pill (with "osd" in modules)
//! kinds = ["volume", "mic", "brightness"]                   # which pills show; also "bluetooth", "dnd" (needs "notifications"), "profile", "layout", "track"; each brings the source it reads
//! timeout_ms = 1300                                         # how long it stays after the last change, 600 to 5000
//! width = 32                                                # cells of the pill's row, 24 to 60
//! margin = 48                                               # logical px above the bottom edge, 0 to 400
//! backlight = ""                                            # a device in backlight_dir; "": the first one, in sorted order
//! backlight_dir = "/sys/class/backlight"                    # where backlight devices are listed; read on `alpheus-launch --osd brightness` and for the quick panel's brightness row
//! [quick]                                                   # the quick settings panel (with "quick" in modules)
//! step = 5                                                  # % per ←/→ or wheel notch on a slider, 1 to 25
//! keep_awake = { toggle = [], state = "" }                  # toggle: argv, run as given; [] hides the row
//! night_light = { toggle = [], state = "" }                 # state: "" (unknown), "file:<path>" (on while it exists), "process:<name>" (on while it runs)
//! lock = ["loginctl", "lock-session"]                       # session buttons and the ⏻ menu's entries, run as given; [] hides one
//! logout = []
//! reboot = ["systemctl", "reboot"]                          # reboot and poweroff ask once more first
//! poweroff = ["systemctl", "poweroff"]
//! wifi_more = ["foot", "-e", "nmtui"]                       # More… in the Wi-Fi detail; absent: the managed window on the network tool; [] hides it
//! vpn_more = ["foot", "-e", "nmtui-edit"]                   # More… in the VPN detail; absent: the managed window on the connection editor; [] hides it
//! mixer = ["foot", "-e", "wiremix"]                        # Mixer… in the panel; absent: the managed window on the mixer; [] hides it
//! dnd_until = "08:00"                                       # the do-not-disturb detail's "Until" entry, HH:MM
//! kbd_backlight = true                                      # the keyboard backlight row (hidden without a *::kbd_backlight LED); false: nothing read
//! kbd_backlight_dir = "/sys/class/leds"                     # where LEDs are listed (an absolute path); read when the panel opens, never written
//! airplane = true                                           # the airplane mode row (hidden without a Wi-Fi, Bluetooth or WWAN radio); false: nothing read
//! rfkill_dir = "/sys/class/rfkill"                          # where rfkill switches are listed (an absolute path); read when the panel opens, never written
//! [power]                                                   # the ⏻ menu's own rows (read at start)
//! countdown = 0                                             # seconds, 0 to 30 (0: off), after a confirming activation
//! builtins = true                                           # false hides the four [quick] rows
//! [[power.entry]]   # a row of your own after the fixed ones, at most 8; never a sleep or screen power word
//! name = "Quit session"                                     # 1 to 24 characters
//! icon = "•"                                                # one character; absent: •
//! run = ["my-session-quit"]                                 # argv, run as given, never through a shell; not empty
//! confirm = false                                           # true: asks first, a second activation 0.4 s to 3 s later runs it
//! # countdown = 5                                           # 0 to 30, this row's own, over the global one
//! [timer]                                                  # the focus timer (with "timer" in modules); read at start
//! countdown = 10                                            # minutes, the popup's Timer row at start, 1 to 180
//! work = 25                                                 # Pomodoro, minutes, 1 to 180
//! short_break = 5                                           # minutes, 1 to 180
//! long_break = 15                                           # minutes, 1 to 180
//! rounds = 4                                                # work sessions before the long break, 1 to 12
//! sound = []                                                # argv run at each end (not under do-not-disturb); [] none
//! idle = "glyph"                                            # "glyph" | "hidden": the chip when nothing runs
//! proc_dir = "/proc"                                        # where the scheduled shutdown looks for a screen locker (an absolute path)
//! [keyboard]                                                # the layout and the bind mode (with "keyboard" in modules); read at start
//! short = true                                              # "English (US)" -> "us": 2 or 3 ASCII letters in parentheses, else the name's first two; false: the full name
//! show_mode = true                                          # the bind mode after the layout when it is not "default"
//! [displays]                                                # the screens through the output protocol (with "displays" in modules)
//! auto = true                                               # apply the displays.toml profile matching the connected screens
//! drm_dir = "/sys/class/drm"                                # where DRM connectors are listed (DisplayLink detection; read, never watched)
//! [clipboard]                                               # the text clipboard history (read at start)
//! enabled = false                                           # true: follow the clipboard (data-control), 50 entries in memory, never on disk
//! [shield]                                                  # Shield mode for public networks (none set: no Shield anywhere); read at start
//! flag = "/var/lib/shield/on"                               # absolute; the mode is on while this file exists (not in alpheus's config directory)
//! on = ["pkexec", "/usr/local/bin/shield-root", "on"]    # argv, run as given; their program asks for authorisation itself
//! off = ["pkexec", "/usr/local/bin/shield-root", "off"]
//! allow = ["pkexec", "/usr/local/bin/shield-root", "allow", "{id}"]   # {id}: one whole element, once; absent: the blocked USB devices are listed only
//! # blocked = ["usbguard", "list-devices", "--blocked"]     # the default; [] turns the device list off
//! # on_text = "Protections for public networks are on."     # the notices' bodies, no control or format character, at most 256 bytes
//! # off_text = "Back to the usual settings."
//! [auto]                                                   # automatic behaviours; each key absent by default and free while absent
//! # power_saver = 20                                        # percent, 5 to 50: on battery at or under it, power-saver and a dimmer screen, once
//! # shield = { trusted_wifi = ["Home"] }                    # Shield on any other Wi-Fi; needs [shield]; exact, case-sensitive names, [] allowed
//! # headset_pause = true                                    # pause when a Bluetooth headset leaves, resume within 10 minutes of its return
//! # night_light = { latitude = 48.85, longitude = 2.35, temperature = 4000 }   # or { from = "21:00", to = "07:00" }, or {}; not with [quick] night_light
//! [voice]                                                  # read aloud and dictation; each half off while its engine's argv is absent
//! # tts = ["my-tts", "--out", "{out}"]                      # the sentence on standard input; {out} once, {speed} at most once; absent or []: read aloud off
//! player = ["pw-play", "{file}"]                            # {file} once, {speed} at most once ({speed} in tts or here, not both)
//! speed = 1.0                                               # the starting speed, 0.5 to 3.0
//! # lexicon = "~/.config/alpheus/lexicon.txt"               # one `word = replacement` per line; absolute
//! # stt = ["whisper-cli", "-m", "/path/model.bin", "-f", "{file}"]   # {file} once; the text on its standard output; absent or []: dictation off
//! record = ["pw-record", "--rate", "16000", "--channels", "1", "{out}"]   # {out} once
//! type = ["wtype", "-"]                                     # the text on standard input; []: always copy
//! max_seconds = 60                                          # a recording is stopped there, 5 to 300
//! [network]                                                # the captive portal's login page
//! # portal = ["xdg-open"]                                  # the opener's argv, the URL appended; []: no bubble and no Log in… row
//! [hooks]                                                   # a command run on an event, its data in ALPHEUS_* variables (none set: nothing runs)
//! started = ["notify-send", "alpheus up"]                   # argv, run as given (no ~ or $VAR expansion), detached; [] or absent: no hook
//! theme_mode = []                                           # also dnd, battery_charge, battery_level, power_profile, network, vpn, bluetooth, privacy, shield, failed_units, displays
//! ```
//!
//! Never:
//! - abort on a bad file: an unknown key or a value out of bounds makes the whole file fall back to
//!   the defaults, with one line in the log naming the key; the daemon always starts;
//! - read the file again: `bar.toml` is read once at start, so a change needs a restart (the theme
//!   files and `launcher.toml` are the two that reload, each in its own place);
//! - cost anything for a module that is not in `modules`: no source of its own is started
//!   (`startup::wanted`), and the memory suite measures each one.
//!
//! See: docs/configuration.md (every key, its default and its bounds, written from this file),
//! docs/features/*.md ("Configuration" of each feature), docs/cli.md (when each file is read).

use crate::clock;
use crate::features::auto::AutoConfig;
use crate::features::battery::BatteryConfig;
use crate::features::portal::{NetworkConfig, check_network};
use crate::features::voice::VoiceConfig;
use crate::grid::text_width;
use crate::modules::Needs;
use crate::system::DISKS;
use serde::Deserialize;
use serde::de::IntoDeserializer;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use toml::de::DeTable;

mod bindings;
pub use bindings::*;
mod resources;
pub use resources::*;
mod captures;
pub use captures::*;
mod notify;
pub use notify::*;
mod quick;
pub use quick::*;
mod timer;
pub use timer::*;

/// The bar's modules, left to right by default: `[bar] modules` both orders the bar and
/// says which daemon features run at all, so the OSD, the quick panel and the screens are named
/// here although they draw no segment. An unknown name is an error when the file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModuleId {
    /// The launcher's button (opens the launcher on a left click).
    Launcher,
    Workspaces,
    Window,
    /// The keyboard layout and the compositor's bind mode, display only. Opt-in: not in the
    /// default `modules` (`ModuleId::defaults`).
    Keyboard,
    Media,
    /// The privacy indicators: who holds the microphone, the camera or the screen.
    Privacy,
    /// Shield mode: a green glyph drawn only while the mode is on; its row and
    /// detail live in the quick panel.
    Shield,
    /// The failed-units count: `󰀦 N` when a unit of the system or the user
    /// manager is in the failed state; nothing at 0. A left click opens the control center's Diagnostics tab.
    Failed,
    Volume,
    Network,
    Bluetooth,
    Battery,
    Resources,
    Tray,
    Notifications,
    /// The on-screen display: volume, microphone and brightness in a pill at the bottom
    /// of the focused output. No segment in the bar.
    Osd,
    /// The quick settings panel: opened by a left click on the volume, network or
    /// Bluetooth module, or `alpheus-launch --quick`. No segment in the bar.
    Quick,
    /// The screens: read and changed through the output management protocol, the
    /// matching profile applied on hotplug. No segment in the bar.
    Displays,
    /// The focus timer: a chip with a countdown, a Pomodoro or a stopwatch, a popup
    /// under it and `alpheus-launch --timer`. One dim glyph at rest unless `[timer] idle = "hidden"`.
    Timer,
    Clock,
    /// The power button: ⏻ at the bar's end, a left click opens its menu with
    /// `[quick]`'s lock, logout, reboot and poweroff. No segment when all four are empty.
    Power,
}

impl ModuleId {
    /// Every module, in `modules::MODULES`' order (the default bar, left to right).
    pub const ALL: [ModuleId; crate::modules::COUNT] = {
        let mut all = [ModuleId::Launcher; crate::modules::COUNT];
        let mut i = 0;
        while i < all.len() {
            all[i] = crate::modules::MODULES[i].id;
            i += 1;
        }
        all
    };

    /// Name in bar.toml.
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    /// The modules of a `bar.toml` without `modules`: every one in `ALL`'s order but the opt-in
    /// keyboard, which a user names (it makes the compositor source read the layout).
    pub fn defaults() -> Vec<ModuleId> {
        ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Keyboard).collect()
    }

    /// Whether `[bindings.<module>]` may name it: every module that draws a segment, except the
    /// workspaces and the tray, whose zones are per item, and the quick button, which has the one rule.
    pub fn bindable(self) -> bool {
        !matches!(self, ModuleId::Workspaces | ModuleId::Tray | ModuleId::Osd | ModuleId::Quick | ModuleId::Displays)
    }
}

pub use alpheus_common::config::font::FontConfig;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClockConfig {
    /// The time, in bold accent.
    pub format: String,
    /// The date, muted, before the time; empty = no date.
    pub date: String,
    /// A left click on the clock opens the calendar (default true:
    /// docs/features/calendar.md).
    pub calendar: bool,
    /// ISO week numbers in the calendar (default false).
    pub week_numbers: bool,
}

impl Default for ClockConfig {
    fn default() -> Self {
        ClockConfig { format: "%H:%M".into(), date: "%a %e %b".into(), calendar: true, week_numbers: false }
    }
}

/// How a tray item whose `Status` is `Passive` (idle, nothing to report)
/// is drawn: dimmed (default), like an active one, or not at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Passive {
    #[default]
    Dim,
    Show,
    Hide,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrayConfig {
    pub passive: Passive,
    /// Overrides of the built-in glyph table, keyed like it (lower-cased at
    /// load): a key matched as a substring of the item's Id, IconName,
    /// tooltip title or process name, a glyph of one or two cells. Two keys
    /// differing only by case are an error (never one picked silently).
    pub icons: BTreeMap<String, String>,
}

impl Default for TrayConfig {
    fn default() -> Self {
        TrayConfig { passive: Passive::Dim, icons: BTreeMap::new() }
    }
}

/// Most `[tray.icons]` entries accepted.
pub const TRAY_ICONS_MAX: usize = 128;

/// `[tray.icons]` checked and its keys lower-cased: at most
/// `TRAY_ICONS_MAX` entries, no blank key, no blanks around a key, no two
/// keys differing only by case, each glyph one or two cells with no
/// control character.
fn tray_icons(raw: BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    if raw.len() > TRAY_ICONS_MAX {
        return Err(format!("tray.icons: {} entries, at most {TRAY_ICONS_MAX}", raw.len()));
    }
    let mut icons = BTreeMap::new();
    for (key, glyph) in raw {
        if key.trim().is_empty() {
            return Err("tray.icons: empty key".into());
        }
        if key.trim() != key {
            return Err(format!("tray.icons.{key:?}: blanks around the key (the needle would never match)"));
        }
        if key.chars().any(char::is_control) {
            return Err(format!("tray.icons.{key:?}: a control character in the key (the needle would never match)"));
        }
        if glyph.chars().any(char::is_control) || !(1..=2).contains(&text_width(&glyph)) {
            return Err(format!("tray.icons.{key:?}: expected a glyph of one or two cells, got {glyph:?}"));
        }
        let lower = key.to_lowercase();
        if icons.insert(lower, glyph).is_some() {
            return Err(format!("tray.icons.{key:?}: another key differs from it only by case"));
        }
    }
    Ok(icons)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspacesConfig {
    /// Command run to go to a workspace (click, wheel); `{workspace}` and `{output}` are replaced
    /// in it. Default: `wm-set`, a script of the maintainer's own session (docs/compositors.md,
    /// "External commands"). This command is the one write to the compositor the daemon makes:
    /// everything else it does with the compositor is a read (CONTRIBUTING.md, "The rules").
    pub command: Vec<String>,
}

impl Default for WorkspacesConfig {
    fn default() -> Self {
        WorkspacesConfig { command: ["wm-set", "workspace", "{workspace}", "{output}"].map(String::from).to_vec() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActionsConfig {
    /// Opens alpheus on a tab (left click on volume, network, Bluetooth, battery, `failed`);
    /// `{tab}` becomes home, sound, network, bluetooth or diagnostics (the TUI's `--tab`).
    /// Default `[]`: the managed window, on that tab (`center/`); a set command is run as given.
    pub open_tab: Vec<String>,
    /// Right click on the resources, and the popup's `Monitor…` row (the left click opens the
    /// popup): a system monitor. Default: btop in
    /// foot (2026-10-05: lightness — foot measures ≈ 9.9 MB
    /// PSS against ≈ 92.6 MB for alacritty, for the same TUI).
    pub resources: Vec<String>,
}

impl Default for ActionsConfig {
    fn default() -> Self {
        ActionsConfig { open_tab: Vec::new(), resources: ["foot", "-e", "btop"].map(String::from).to_vec() }
    }
}

pub const DEFAULT_HEIGHT: u32 = 22;

#[derive(Debug, Clone, PartialEq)]
pub struct BarConfig {
    pub modules: Vec<ModuleId>,
    /// Height of the bar, in logical px.
    pub height: u32,
    pub font: FontConfig,
    pub clock: ClockConfig,
    pub workspaces: WorkspacesConfig,
    pub actions: ActionsConfig,
    pub resources: ResourcesConfig,
    pub battery: BatteryConfig,
    pub tray: TrayConfig,
    pub media: MediaConfig,
    pub privacy: PrivacyConfig,
    pub failed: FailedConfig,
    pub notifications: NotificationsConfig,
    pub osd: OsdConfig,
    pub quick: QuickConfig,
    pub power: PowerConfig,
    pub timer: TimerConfig,
    pub keyboard: KeyboardConfig,
    pub clipboard: ClipboardConfig,
    pub displays: DisplaysConfig,
    pub hooks: HooksConfig,
    pub shield: ShieldConfig,
    pub captures: CapturesConfig,
    pub auto: AutoConfig,
    pub voice: VoiceConfig,
    pub network: NetworkConfig,
    /// `[bindings.<module>]`: the buttons bound to a command or a verb; empty: today's clicks.
    pub bindings: BTreeMap<ModuleId, ButtonBindings>,
    /// The hover tooltips of the modules and the tray; false: no hover timer at all.
    pub tooltips: bool,
    /// One line per retired key the file still holds (`retired::RETIRED_KEYS`), for the start's log.
    pub notes: Vec<String>,
}

impl Default for BarConfig {
    fn default() -> Self {
        BarConfig {
            modules: ModuleId::defaults(),
            height: DEFAULT_HEIGHT,
            font: FontConfig::default(),
            clock: ClockConfig::default(),
            workspaces: WorkspacesConfig::default(),
            actions: ActionsConfig::default(),
            resources: ResourcesConfig::default(),
            battery: BatteryConfig::default(),
            tray: TrayConfig::default(),
            media: MediaConfig::default(),
            privacy: PrivacyConfig::default(),
            failed: FailedConfig::default(),
            notifications: NotificationsConfig::default(),
            osd: OsdConfig::default(),
            quick: QuickConfig::default(),
            power: PowerConfig::default(),
            timer: TimerConfig::default(),
            keyboard: KeyboardConfig::default(),
            clipboard: ClipboardConfig::default(),
            displays: DisplaysConfig::default(),
            hooks: HooksConfig::default(),
            shield: ShieldConfig::default(),
            captures: CapturesConfig::default(),
            auto: AutoConfig::default(),
            voice: VoiceConfig::default(),
            network: NetworkConfig::default(),
            bindings: BTreeMap::new(),
            tooltips: true,
            notes: Vec::new(),
        }
    }
}

/// One value read as `T`, the error reduced to its message.
#[inline(never)]
fn read<'de, T: Deserialize<'de>>(value: impl IntoDeserializer<'de, toml::de::Error>) -> Result<T, String> {
    T::deserialize(value.into_deserializer()).map_err(|e| e.message().to_string())
}

/// What `bar.toml` holds, read one section at a time (`Raw::from_table`): each section is its own
/// `Deserialize` call (`read`), so the compiler keeps one visitor per section instead of folding them
/// into a single one for the whole file. The words of an error are the derive's: same messages, and the
/// first in the keys' alphabetical order (the table is a sorted map).
macro_rules! raw {
    ($($key:ident: $ty:ty = $default:expr,)*) => {
        struct Raw { $($key: $ty,)* }

        impl Raw {
            fn from_table(text: &str) -> Result<Raw, String> {
                let table = DeTable::parse(text).map_err(|e| e.message().to_string())?.into_inner();
                let mut raw = Raw { $($key: $default,)* };
                for (key, value) in table {
                    match &**key.get_ref() {
                        $(stringify!($key) => raw.$key = read(value)?,)*
                        _ => {
                            const KEYS: &[&str] = &[$(stringify!($key)),*];
                            return Err(<toml::de::Error as serde::de::Error>::unknown_field(key.get_ref(), KEYS).message().to_string());
                        }
                    }
                }
                Ok(raw)
            }
        }
    };
}

raw! {
    modules: Option<Vec<ModuleId>> = None,
    height: u32 = DEFAULT_HEIGHT,
    font: FontConfig = Default::default(),
    clock: ClockConfig = Default::default(),
    workspaces: WorkspacesConfig = Default::default(),
    actions: ActionsConfig = Default::default(),
    resources: ResourcesConfig = Default::default(),
    battery: BatteryConfig = Default::default(),
    tray: TrayConfig = Default::default(),
    media: MediaConfig = Default::default(),
    privacy: PrivacyConfig = Default::default(),
    failed: FailedConfig = Default::default(),
    notifications: NotificationsConfig = Default::default(),
    osd: OsdConfig = Default::default(),
    quick: QuickConfig = Default::default(),
    power: PowerConfig = Default::default(),
    timer: TimerConfig = Default::default(),
    keyboard: KeyboardConfig = Default::default(),
    clipboard: ClipboardConfig = Default::default(),
    displays: DisplaysConfig = Default::default(),
    hooks: HooksConfig = Default::default(),
    shield: ShieldConfig = Default::default(),
    captures: CapturesConfig = Default::default(),
    auto: AutoConfig = Default::default(),
    voice: VoiceConfig = Default::default(),
    network: NetworkConfig = Default::default(),
    bindings: BTreeMap<ModuleId, ButtonBindings> = Default::default(),
    tooltips: bool = true,
}

/// `n` with the app name of each rule trimmed.
fn with_trimmed_apps(n: &NotificationsConfig) -> NotificationsConfig {
    let mut n = n.clone();
    for r in &mut n.rules {
        r.app = r.app.trim().to_string();
    }
    n
}

impl BarConfig {
    /// Absent → defaults with no message; unreadable or invalid → defaults + message.
    pub fn load(path: &Path) -> (BarConfig, Option<String>) {
        match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (BarConfig::default(), None),
            Err(e) => (BarConfig::default(), Some(format!("bar.toml unreadable: {}", crate::log::kind_word(e.kind())))),
            Ok(s) => match Self::from_text(&s) {
                Ok(c) => (c, None),
                Err(m) => (BarConfig::default(), Some(format!("bar.toml invalid: {m}"))),
            },
        }
    }

    pub fn from_text(s: &str) -> Result<BarConfig, String> {
        let mut b = Raw::from_table(s)?;
        let modules = b.modules.take().unwrap_or_else(ModuleId::defaults);
        check_no_duplicate_modules(&modules)?;
        check_bar_basics(&b)?;
        check_resources(&b.resources)?;
        check_commands(&b.actions)?;
        check_media(&b.media)?;
        check_notifications(&b.notifications)?;
        check_osd(&b.osd, &modules)?;
        check_dirs(&b)?;
        check_quick(&b.quick)?;
        check_power(&b.power)?;
        check_hooks(&b.hooks)?;
        check_shield(&b.shield)?;
        check_captures(&b.captures)?;
        let voice = b.voice.checked()?;
        check_timer(&b.timer)?;
        check_bindings(&b.bindings, &modules)?;
        Ok(BarConfig {
            height: b.height,
            font: b.font,
            clock: b.clock,
            workspaces: b.workspaces,
            actions: b.actions,
            resources: b.resources,
            battery: b.battery.checked(&modules)?,
            modules,
            auto: b.auto.checked(&b.shield, &b.quick)?,
            network: check_network(b.network)?,
            tray: TrayConfig { icons: tray_icons(b.tray.icons)?, ..b.tray },
            media: b.media,
            privacy: b.privacy,
            failed: b.failed,
            notifications: with_trimmed_apps(&b.notifications),
            osd: b.osd,
            quick: b.quick,
            power: b.power,
            timer: b.timer,
            keyboard: b.keyboard,
            clipboard: b.clipboard,
            displays: b.displays,
            hooks: b.hooks,
            shield: b.shield,
            captures: b.captures,
            voice,
            bindings: b.bindings,
            tooltips: b.tooltips,
            notes: Vec::new(),
        })
    }
}

fn check_no_duplicate_modules(modules: &[ModuleId]) -> Result<(), String> {
    for (i, m) in modules.iter().enumerate() {
        if modules[..i].contains(m) {
            return Err(format!("duplicate module \"{}\"", m.name()));
        }
    }
    Ok(())
}

fn check_bar_basics(b: &Raw) -> Result<(), String> {
    if !(12..=64).contains(&b.height) {
        return Err(format!("height {} out of range 12 to 64 px", b.height));
    }
    if !(6.0..=48.0).contains(&b.font.size) {
        return Err(format!("font.size {} out of range 6 to 48 px", b.font.size));
    }
    if b.font.family.trim().is_empty() {
        return Err("font.family empty".into());
    }
    if b.clock.format.trim().is_empty() {
        return Err("clock.format empty".into());
    }
    clock::validate(&b.clock.format).map_err(|m| format!("clock.format: {m}"))?;
    clock::validate(&b.clock.date).map_err(|m| format!("clock.date: {m}"))?;
    if b.workspaces.command.first().is_none_or(|p| p.trim().is_empty()) {
        return Err("workspaces.command empty (expected: [\"program\", \"argument\", …])".into());
    }
    Ok(())
}

fn check_resources(r: &ResourcesConfig) -> Result<(), String> {
    if !(1..=60).contains(&r.interval) {
        return Err(format!("resources.interval {} out of range 1 to 60 s", r.interval));
    }
    if r.show.is_empty() {
        return Err("resources.show empty (remove \"resources\" from modules instead; or list at least one of cpu, memory, temperature, net, disk, gpu)".into());
    }
    for (i, item) in r.show.iter().enumerate() {
        if r.show[..i].contains(item) {
            return Err(format!("resources.show: duplicate {:?}", item.name()));
        }
    }
    let n = &r.net_interface;
    if n.len() > NET_INTERFACE_MAX || n.contains(['/', ':']) || n.chars().any(char::is_whitespace) {
        return Err("resources.net_interface: not an interface name (at most 15 bytes, no '/', ':' or space)".into());
    }
    // The paths stay out of the messages: a mount's name can be private (docs/decisions.md).
    let mounts = &r.disk_mounts;
    if mounts.len() > DISKS {
        return Err(format!("resources.disk_mounts: {} entries, at most {DISKS}", mounts.len()));
    }
    for (i, path) in mounts.iter().enumerate() {
        if !path.is_absolute() {
            return Err(format!("resources.disk_mounts: entry {} is not an absolute path", i + 1));
        }
        // Never resolved (resolving could hang on a network mount), so a `..` would match the
        // path against the wrong mount point.
        if path.components().any(|c| c == std::path::Component::ParentDir) {
            return Err(format!("resources.disk_mounts: entry {} holds a '..' component", i + 1));
        }
        if mounts[..i].contains(path) {
            return Err(format!("resources.disk_mounts: entry {} repeats an earlier one", i + 1));
        }
    }
    if !(1..=DISK_INTERVAL_MAX).contains(&r.disk_interval) {
        return Err(format!("resources.disk_interval {} out of range 1 to {DISK_INTERVAL_MAX} s", r.disk_interval));
    }
    Ok(())
}

fn check_commands(actions: &ActionsConfig) -> Result<(), String> {
    // `open_tab` may be empty: the managed window. A set one needs a program.
    for (key, command, may_be_empty) in [("actions.open_tab", &actions.open_tab, true), ("actions.resources", &actions.resources, false)] {
        if command.first().is_none_or(|p| p.trim().is_empty()) && !(may_be_empty && command.is_empty()) {
            return Err(format!("{key} empty (expected: [\"program\", \"argument\", …])"));
        }
    }
    Ok(())
}

fn check_media(media: &MediaConfig) -> Result<(), String> {
    if !(TITLE_MAX_MIN..=TITLE_MAX_MAX).contains(&media.title_max) {
        return Err(format!("media.title_max {} out of range {TITLE_MAX_MIN} to {TITLE_MAX_MAX} cells", media.title_max));
    }
    Ok(())
}

fn check_notifications(n: &NotificationsConfig) -> Result<(), String> {
    if !((1..=n.timeout).contains(&n.timeout_min) && (n.timeout..=NOTIFY_TIMEOUT_LIMIT).contains(&n.timeout_max)) {
        return Err(format!(
            "notifications: need 1 ≤ timeout_min ≤ timeout ≤ timeout_max ≤ {NOTIFY_TIMEOUT_LIMIT} s (got {}, {}, {})",
            n.timeout_min, n.timeout, n.timeout_max
        ));
    }
    if !(1..=NOTIFY_VISIBLE_MAX).contains(&n.max_visible) {
        return Err(format!("notifications.max_visible {} out of range 1 to {NOTIFY_VISIBLE_MAX}", n.max_visible));
    }
    if !(NOTIFY_WIDTH_MIN..=NOTIFY_WIDTH_MAX).contains(&n.width) {
        return Err(format!("notifications.width {} out of range {NOTIFY_WIDTH_MIN} to {NOTIFY_WIDTH_MAX} cells", n.width));
    }
    if n.history > NOTIFY_HISTORY_MAX {
        return Err(format!("notifications.history {} out of range 0 to {NOTIFY_HISTORY_MAX}", n.history));
    }
    if n.rules.len() > NOTIFY_RULES_MAX {
        return Err(format!("notifications.rules: at most {NOTIFY_RULES_MAX} (got {})", n.rules.len()));
    }
    for (i, r) in n.rules.iter().enumerate() {
        let at = i + 1;
        let app = r.app.trim();
        if app.is_empty() {
            return Err(format!("notifications.rules[{at}]: app empty"));
        }
        if app.len() > NOTIFY_RULE_APP_MAX || app.chars().any(|c| c.is_control() || crate::text::invisible(c)) {
            return Err(format!("notifications.rules[{at}]: app too long (over {NOTIFY_RULE_APP_MAX} bytes) or with control characters"));
        }
        if r.action.is_none() && r.urgency.is_none() {
            return Err(format!("notifications.rules[{at}]: needs action or urgency"));
        }
        if r.action == Some(RuleAction::Drop) && r.urgency.is_some() {
            return Err(format!("notifications.rules[{at}]: drop takes no urgency"));
        }
    }
    Ok(())
}

fn check_osd(o: &OsdConfig, modules: &[ModuleId]) -> Result<(), String> {
    if !(OSD_TIMEOUT_MIN..=OSD_TIMEOUT_MAX).contains(&o.timeout_ms) {
        return Err(format!("osd.timeout_ms {} out of range {OSD_TIMEOUT_MIN} to {OSD_TIMEOUT_MAX} ms", o.timeout_ms));
    }
    if !(OSD_WIDTH_MIN..=OSD_WIDTH_MAX).contains(&o.width) {
        return Err(format!("osd.width {} out of range {OSD_WIDTH_MIN} to {OSD_WIDTH_MAX} cells", o.width));
    }
    if o.margin > OSD_MARGIN_MAX {
        return Err(format!("osd.margin {} out of range 0 to {OSD_MARGIN_MAX} px", o.margin));
    }
    if !o.backlight.is_empty() && !plain_device(&o.backlight) {
        return Err(format!("osd.backlight must be a device name (as listed in backlight_dir), not {:?}", o.backlight));
    }
    if !o.backlight_dir.is_absolute() {
        return Err("osd.backlight_dir must be an absolute path".into());
    }
    for (i, kind) in o.kinds.iter().enumerate() {
        if o.kinds[..i].contains(kind) {
            return Err(format!("osd.kinds: duplicate {:?}", kind.name()));
        }
    }
    // Do-not-disturb is the notification server's: without the module there is nothing to follow.
    if o.kinds.contains(&OsdKind::Dnd) && !modules.contains(&ModuleId::Notifications) {
        return Err("osd.kinds: \"dnd\" needs \"notifications\" in modules".into());
    }
    Ok(())
}

fn check_dirs(b: &Raw) -> Result<(), String> {
    if !b.privacy.dev_dir.is_absolute() {
        return Err("privacy.dev_dir must be an absolute path".into());
    }
    if !b.privacy.proc_dir.is_absolute() {
        return Err("privacy.proc_dir must be an absolute path".into());
    }
    if !b.displays.drm_dir.is_absolute() {
        return Err("displays.drm_dir must be an absolute path".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
