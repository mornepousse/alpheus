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
//! tooltips = true                                           # a tooltip after ½ s of hovering, modules and tray; false (here or in [tray]): no hover timer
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
//! open_tab = ["alpheus", "--tab", "{tab}"]                  # {tab}: home, sound, network, bluetooth, diagnostics
//! resources = ["foot", "-e", "btop"]                        # right click on the resources, and the popup's Monitor…
//! [bindings.volume]                                         # one table per module (not workspaces, tray, osd, quick, displays); none: today's clicks
//! right = ["pavucontrol"]                                   # left, middle, right, wheel_up, wheel_down: argv (1 to 16, {tab} and {output} whole, once) or a verb
//! wheel_up = "none"                                         # none, popup, quick, open_tab, launcher, dnd, mute
//! [resources]
//! interval = 2                                              # seconds between readings, 1 to 60
//! graph = 20                                                # accepted, 0 to 60, and ignored (the sparkline is gone)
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
//! [tray]
//! passive = "dim"                                           # "dim" | "show" | "hide": items that say they are idle
//! tooltips = true                                           # the old spelling of the top-level key: false here turns every tooltip off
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
//! wifi_more = ["foot", "-e", "nmtui"]                       # More… in the Wi-Fi detail; absent: launcher.toml's terminal then nmtui; [] hides it
//! vpn_more = ["foot", "-e", "nmtui-edit"]                   # More… in the VPN detail; absent: launcher.toml's terminal, then nmtui-edit; [] hides it
//! mixer = ["foot", "-e", "wiremix"]                        # Mixer… in the panel; absent: launcher.toml's terminal then wiremix; [] hides it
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
use crate::grid::text_width;
use crate::modules::Needs;
use crate::system::DISKS;
use serde::Deserialize;
use serde::de::IntoDeserializer;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use toml::de::DeTable;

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
    /// manager is in the failed state; nothing at 0. A left click opens the control center's Diag tab.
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
    /// workspaces and the tray, whose zones are per item.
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
    /// Tooltips after ½ s of hovering; false: no hover timer at all.
    pub tooltips: bool,
    /// Overrides of the built-in glyph table, keyed like it (lower-cased at
    /// load): a key matched as a substring of the item's Id, IconName,
    /// tooltip title or process name, a glyph of one or two cells. Two keys
    /// differing only by case are an error (never one picked silently).
    pub icons: BTreeMap<String, String>,
}

impl Default for TrayConfig {
    fn default() -> Self {
        TrayConfig { passive: Passive::Dim, tooltips: true, icons: BTreeMap::new() }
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
    /// Default: `alpheus --tab {tab}`: with no terminal around it opens the control center's own
    /// surface on that tab; a user's own opener replaces it.
    pub open_tab: Vec<String>,
    /// Right click on the resources, and the popup's `Monitor…` row (the left click opens the
    /// popup): a system monitor. Default: btop in
    /// foot (2026-10-05: lightness — foot measures ≈ 9.9 MB
    /// PSS against ≈ 92.6 MB for alacritty, for the same TUI).
    pub resources: Vec<String>,
}

impl Default for ActionsConfig {
    fn default() -> Self {
        ActionsConfig {
            open_tab: ["alpheus", "--tab", "{tab}"].map(String::from).to_vec(),
            resources: ["foot", "-e", "btop"].map(String::from).to_vec(),
        }
    }
}

/// A built-in action a button can be bound to instead of a command (`[bindings.<module>]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    /// Nothing: the button's default silenced.
    None,
    /// The module's own popup (it must have one; the quick panel needs `quick` in `modules`).
    Popup,
    /// The quick panel (needs `quick` in `modules`).
    Quick,
    /// `[actions] open_tab` with the module's control-center tab (it must have one).
    OpenTab,
    /// Toggles the launcher, as its button does.
    Launcher,
    /// Toggles do not disturb (needs `notifications` in `modules`).
    Dnd,
    /// Toggles the default sink's mute.
    Mute,
}

/// What one button of a module does: a verb (a TOML string) or an argv run as written (a list),
/// `{tab}` and `{output}` replaced in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    Verb(Verb),
    Command(Vec<String>),
}

impl<'de> Deserialize<'de> for Binding {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Binding;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a verb (none, popup, quick, open_tab, launcher, dnd, mute) or an argument list")
            }

            // Both errors are fixed words: serde's own would echo the value, and a string here may
            // be a command written without its brackets, which the log must never carry.
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Binding, E> {
                Verb::deserialize(serde::de::value::StrDeserializer::<E>::new(v)).map(Binding::Verb).map_err(|_| {
                    E::custom("unknown verb (expected none, popup, quick, open_tab, launcher, dnd or mute; a command is a list)")
                })
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Binding, A::Error> {
                use serde::de::Error;
                let mut argv = Vec::new();
                while let Some(a) = seq.next_element::<String>().map_err(|_| A::Error::custom("every argument must be a string"))? {
                    argv.push(a);
                }
                Ok(Binding::Command(argv))
            }
        }
        d.deserialize_any(V)
    }
}

/// `[bindings.<module>]`: the five buttons of one module; one left out keeps today's behaviour.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ButtonBindings {
    pub left: Option<Binding>,
    pub middle: Option<Binding>,
    pub right: Option<Binding>,
    pub wheel_up: Option<Binding>,
    pub wheel_down: Option<Binding>,
}

impl ButtonBindings {
    /// Every button with its TOML key, in field order.
    pub fn buttons(&self) -> [(&'static str, Option<&Binding>); 5] {
        [
            ("left", self.left.as_ref()),
            ("middle", self.middle.as_ref()),
            ("right", self.right.as_ref()),
            ("wheel_up", self.wheel_up.as_ref()),
            ("wheel_down", self.wheel_down.as_ref()),
        ]
    }
}

/// The longest argv a binding takes, program included.
pub const BINDING_ARGV_MAX: usize = 16;

/// The words a binding's argv may not hold, as a whole word in any case: a suspend froze the
/// DisplayLink dock, and the power rows never offer one either. `hybrid-sleep` is the word pair
/// `hybrid` `sleep` or the one word `hybridsleep`; `rtcwake` and `zzz` are the suspend tools of
/// util-linux and Void. A best-effort list, not a sandbox: a script of the user's own is not read.
const SLEEP_WORDS: [&str; 5] = ["suspend", "hibernate", "hybridsleep", "rtcwake", "zzz"];

/// `systemd-inhibit`'s options that only describe the lock it takes (`--what=handle-suspend-key`
/// for keep-awake): their values are not read for sleep words.
const INHIBIT_LABELS: [&str; 3] = ["--what", "--who", "--why"];

/// The words of `arg`, lowercased: runs of letters, digits and `_`, also cut where a lowercase
/// letter meets a capital (`SuspendThenHibernate` is three words, `HIBERNATE` one).
fn words(arg: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut prev_lower = false;
    for c in arg.chars() {
        let in_word = c.is_alphanumeric() || c == '_';
        if (!in_word || (prev_lower && c.is_uppercase())) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if in_word {
            word.extend(c.to_lowercase());
        }
        prev_lower = c.is_lowercase();
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Whether `argv` would put the machine to sleep, as far as its words tell: one of `SLEEP_WORDS`
/// as a whole word (`suspend-then-hibernate`, `/usr/bin/suspend`, `HybridSleep` do; `suspended`
/// and `my_suspend` do not), or `systemctl` or `loginctl` whose next argument that is no option is
/// `sleep` (arguments split at blanks too, for a `sh -c` string). When the program is
/// `systemd-inhibit`, the values of `INHIBIT_LABELS` are skipped; the command it runs is still read.
fn sleeps(argv: &[String]) -> bool {
    let inhibit = argv.first().and_then(|p| p.rsplit('/').next()) == Some("systemd-inhibit");
    let mut label_next = false;
    let by_word = argv.iter().any(|a| {
        let is_label = inhibit && INHIBIT_LABELS.iter().any(|l| a.split_once('=').map_or(a == l, |(k, _)| k == *l));
        let value = std::mem::replace(&mut label_next, is_label && !a.contains('='));
        if is_label || value {
            return false;
        }
        let w = words(a);
        w.iter().any(|w| SLEEP_WORDS.contains(&w.as_str())) || w.windows(2).any(|p| p[0] == "hybrid" && p[1] == "sleep")
    });
    let tokens: Vec<&str> = argv.iter().flat_map(|a| a.split_whitespace()).collect();
    let by_pair = tokens
        .iter()
        .enumerate()
        .any(|(i, t)| matches!(t.rsplit('/').next(), Some("systemctl" | "loginctl")) && verb_is_sleep(&tokens[i + 1..]));
    by_word || by_pair
}

/// Whether the first argument of `rest` that is neither an option nor an option's value is `sleep`.
/// Which options take a value is not known here: the word right after a `-x` or `--name` (no `=`)
/// may be its value, so `sleep` there or just after it counts (`--check-inhibitors yes sleep`).
fn verb_is_sleep(rest: &[&str]) -> bool {
    let mut after_option = false;
    for t in rest {
        if t.starts_with('-') {
            after_option = !t.contains('=');
            continue;
        }
        if t.eq_ignore_ascii_case("sleep") {
            return true;
        }
        if !std::mem::take(&mut after_option) {
            return false;
        }
    }
    false
}

/// `[bindings]` checked: bindable modules only; an argv of 1 to `BINDING_ARGV_MAX` items with a
/// non-blank program, no NUL, `{tab}` (only where the module has a tab) and `{output}` each a whole
/// argument at most once; a verb only where what it acts on exists. A table for a module absent from
/// `modules` is accepted (it costs nothing). The message names the key, never the command.
fn check_bindings(b: &BTreeMap<ModuleId, ButtonBindings>, modules: &[ModuleId]) -> Result<(), String> {
    let has = |m: ModuleId| modules.contains(&m);
    for (&m, buttons) in b {
        if !m.bindable() {
            return Err(format!("bindings.{}: this module takes no binding", m.name()));
        }
        let spec = m.spec();
        for (button, binding) in buttons.buttons() {
            let key = format!("bindings.{}.{button}", m.name());
            match binding {
                None => {}
                Some(Binding::Command(argv)) => {
                    if argv.is_empty() {
                        return Err(format!("{key}: empty (use \"none\" to silence a button)"));
                    }
                    if argv.len() > BINDING_ARGV_MAX {
                        return Err(format!("{key}: more than {BINDING_ARGV_MAX} arguments"));
                    }
                    if argv[0].trim().is_empty() {
                        return Err(format!("{key}: the program is blank"));
                    }
                    if argv.iter().any(|a| a.contains('\0')) {
                        return Err(format!("{key}: an argument holds a NUL"));
                    }
                    if sleeps(argv) {
                        return Err(format!("{key}: a binding never puts the machine to sleep"));
                    }
                    let tab = usize::from(spec.tab.is_some());
                    check_placeholders(&key, argv, &[("{tab}", 0, tab), ("{output}", 0, 1)])?;
                }
                Some(Binding::Verb(verb)) => {
                    let missing = match verb {
                        Verb::Popup if spec.popup.is_none() => Some("this module has no popup"),
                        Verb::Popup if spec.popup_needs_quick && !has(ModuleId::Quick) => Some("its popup needs \"quick\" in modules"),
                        Verb::Quick if !has(ModuleId::Quick) => Some("needs \"quick\" in modules"),
                        Verb::OpenTab if spec.tab.is_none() => Some("this module has no control center tab"),
                        Verb::Dnd if !has(ModuleId::Notifications) => Some("needs \"notifications\" in modules"),
                        Verb::None | Verb::Launcher | Verb::Mute | Verb::Popup | Verb::Quick | Verb::OpenTab | Verb::Dnd => None,
                    };
                    if let Some(why) = missing {
                        return Err(format!("{key}: {why}"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Largest `[resources] graph` still accepted (the setting is ignored since the UI refresh).
pub const GRAPH_MAX: u16 = 60;

/// Longest `[resources] disk_interval`, in seconds (five minutes).
pub const DISK_INTERVAL_MAX: u64 = 300;

/// Longest interface name the kernel accepts (`IFNAMSIZ` 16, less the final NUL).
pub const NET_INTERFACE_MAX: usize = 15;

/// One figure of the resources module, in the order `[resources] show` lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceItem {
    Cpu,
    Memory,
    Temperature,
    Net,
    Disk,
    Gpu,
}

impl ResourceItem {
    /// The word `bar.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            ResourceItem::Cpu => "cpu",
            ResourceItem::Memory => "memory",
            ResourceItem::Temperature => "temperature",
            ResourceItem::Net => "net",
            ResourceItem::Disk => "disk",
            ResourceItem::Gpu => "gpu",
        }
    }
}

/// What the `gpu` item shows: its usage (and VRAM in the popup), its temperature, or both. Decided
/// once at start; only what it names is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuMetric {
    /// Usage when a card offering it is found at start, else the temperature.
    #[default]
    Auto,
    Usage,
    Temp,
    Both,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResourcesConfig {
    /// Seconds between two readings of /proc (1 to 60).
    pub interval: u64,
    /// Accepted (0 to 60) and ignored: the CPU sparkline is gone; kept so an existing `bar.toml` still loads.
    pub graph: u16,
    /// Temperature sensor: an hwmon `name` (coretemp, k10temp…) or a thermal
    /// zone `type` (x86_pkg_temp…); empty = automatic.
    pub sensor: String,
    /// The figures shown, in this order (never empty, no repeat).
    pub show: Vec<ResourceItem>,
    /// GPU hwmon `name` (amdgpu, nouveau, i915, xe, nvidia), and the driver of the card read for
    /// usage (amdgpu, i915, xe); empty = automatic (for usage, the `boot_vga` card only).
    pub gpu_sensor: String,
    /// What `gpu` shows: usage, temperature, or both (`auto`: usage when a card offers it).
    pub gpu_metric: GpuMetric,
    /// The interface whose throughput `net` shows; empty = the IPv4 default route's.
    pub net_interface: String,
    /// The paths whose filesystems `disk` measures, in order (at most `DISKS`, absolute, no
    /// repeat); empty = `$HOME`'s.
    pub disk_mounts: Vec<PathBuf>,
    /// Seconds between two readings of the disks (1 to 300): the first pass reads them, the
    /// passes in between repeat the last figures.
    pub disk_interval: u64,
}

impl Default for ResourcesConfig {
    fn default() -> Self {
        ResourcesConfig {
            interval: 2,
            graph: 20,
            sensor: String::new(),
            show: vec![ResourceItem::Cpu, ResourceItem::Memory, ResourceItem::Temperature],
            gpu_sensor: String::new(),
            gpu_metric: GpuMetric::Auto,
            net_interface: String::new(),
            disk_mounts: Vec::new(),
            disk_interval: 15,
        }
    }
}

/// How a battery segment shows up (reason not recorded): every peripheral
/// with a real percentage defaults to "always" (today's behaviour); one that
/// only reports a coarse UPower `BatteryLevel` defaults to "low" (today's
/// behaviour: hidden unless Low, Critical or Action).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BatteryVisibility {
    Always,
    Low,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BatteryConfig {
    /// Peripherals with a real percentage: shown always by default, warn below 20 % and error
    /// below 10 %, as the laptop's own battery (`segments::charge_state`).
    pub peripherals: BatteryVisibility,
    /// Peripherals that only report a coarse level: "always" shows the bare
    /// icon (error tint when low, normal otherwise), "low" (default) shows
    /// it only when Low, Critical or Action, "never" hides it.
    pub coarse: BatteryVisibility,
    /// Percentages at which the discharging laptop battery notifies (sorted descending and
    /// de-duplicated at load, 1 to 99); the lowest is critical; empty turns it off.
    pub warn: Vec<u8>,
}

impl Default for BatteryConfig {
    fn default() -> Self {
        BatteryConfig { peripherals: BatteryVisibility::Always, coarse: BatteryVisibility::Low, warn: vec![20, 10, 5] }
    }
}

/// The narrowest and widest `[media] title_max`, in cells.
pub const TITLE_MAX_MIN: u16 = 8;
pub const TITLE_MAX_MAX: u16 = 80;

/// `[media]`: the title's width in the bar, and the players never shown.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaConfig {
    /// Cells of the title in the bar (8 to 80), "…" included.
    pub title_max: u16,
    /// Substrings of a player's bus name: that player is never queried. playerctld is always
    /// ignored, whatever this holds.
    pub ignore: Vec<String>,
}

impl Default for MediaConfig {
    fn default() -> Self {
        MediaConfig { title_max: 30, ignore: vec!["kdeconnect".into()] }
    }
}

/// `[privacy]`: the apps never shown (`ignore`) and, for the camera scan, where
/// devices and processes are listed (`dev_dir`, `proc_dir`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrivacyConfig {
    /// App names left out of the indicators, compared whole and case-insensitively.
    pub ignore: Vec<String>,
    /// Where video devices are listed (watched, never opened).
    pub dev_dir: PathBuf,
    /// Where processes are listed (their `comm` and open files are read).
    pub proc_dir: PathBuf,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        PrivacyConfig { ignore: Vec::new(), dev_dir: PathBuf::from("/dev"), proc_dir: PathBuf::from("/proc") }
    }
}

/// `[failed]`: how the failed-units count is followed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FailedConfig {
    /// Also count the user manager's failed units (the session bus).
    pub user_units: bool,
    /// `Subscribe()` to systemd so that a change arrives at once (the icon is instant, and systemd
    /// and dbus-daemon send a signal per unit change to every subscriber; the default); false: the
    /// count is read on triggers only (a resume, `failed-refresh`, another domain's wake-up, a
    /// piggyback). See docs/decisions.md, "The failed-units count is pushed by a subscription, and
    /// read on triggers when it is off".
    pub subscribe: bool,
    /// A notification when the count rises.
    pub notify: bool,
}

impl Default for FailedConfig {
    fn default() -> Self {
        FailedConfig { user_units: true, subscribe: true, notify: false }
    }
}

/// `[captures]`: where a screenshot is saved and the external tools of the captures.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CapturesConfig {
    /// Absolute or `~/…`; empty: `$XDG_PICTURES_DIR/screenshots`, else `~/Pictures/screenshots`.
    pub dir: String,
    /// `{file}` and `{out}` are whole elements, once each; empty: no annotation.
    pub annotate: Vec<String>,
    /// `{file}` once; the text on its standard output is what is copied; empty: no OCR.
    pub ocr: Vec<String>,
    /// `{out}` once and `{geometry}` at most once, whole elements; `{geometry}` is the area, or the
    /// whole focused output for `record`; empty: no recording. The recorder must stay in the process
    /// group alpheus starts it in: a stop goes to that group, and a program that leaves it
    /// (`setsid`) gets the signal alone, without what it started. Without `{geometry}` the area is
    /// not passed: `record-area` records whatever the tool picks, and wf-recorder with several
    /// outputs asks on its standard input, which is `/dev/null`, so it would not record as asked.
    pub record: Vec<String>,
    /// The colour picker's text, with `{r}`, `{g}`, `{b}` and `{hex}`.
    pub pick_format: String,
}

impl Default for CapturesConfig {
    fn default() -> Self {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect();
        CapturesConfig {
            dir: String::new(),
            // satty 0.20.1, flags read in its `--help` and its source: `--early-exit` ends it at the
            // first copy or save; its own copy writes the whole image to `sh -c <--copy-command>`
            // and saves to `{out}` (`--save-after-copy`) only if that succeeded. The command here,
            // `cat >/dev/null`, reads the image to its end and throws it away: one that does not
            // read (`true`) breaks the pipe of any image past 64 KiB, satty then saves nothing and
            // the annotation is lost as a silent cancel. So a copy or a save in satty comes back to
            // alpheus, which copies it; the notice is alpheus's (`--disable-notifications`). See
            // docs/decisions.md, "A capture never touches the clipboard unless it succeeded".
            annotate: argv(&[
                "satty",
                "--filename",
                "{file}",
                "--output-filename",
                "{out}",
                "--early-exit",
                "--copy-command",
                "cat >/dev/null",
                "--save-after-copy",
                "--disable-notifications",
            ]),
            ocr: argv(&["tesseract", "{file}", "-", "-l", "eng"]),
            record: argv(&["wf-recorder", "-g", "{geometry}", "-f", "{out}"]),
            pick_format: "{hex}".into(),
        }
    }
}

/// `[captures]` checked: the hard errors of the file.
fn check_captures(c: &CapturesConfig) -> Result<(), String> {
    if !c.dir.is_empty() && (!(c.dir.starts_with('/') || c.dir.starts_with("~/")) || c.dir.contains('\0')) {
        return Err("captures.dir: must be an absolute path (\"/…\" or \"~/…\")".into());
    }
    for (key, command) in [("captures.annotate", &c.annotate), ("captures.ocr", &c.ocr), ("captures.record", &c.record)] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    // How many times each tool must name each placeholder, as (at least, at most).
    let rules = [
        ("captures.annotate", &c.annotate, [("{file}", 1, 1), ("{out}", 1, 1), ("{geometry}", 0, 0)]),
        ("captures.ocr", &c.ocr, [("{file}", 1, 1), ("{out}", 0, 0), ("{geometry}", 0, 0)]),
        ("captures.record", &c.record, [("{file}", 0, 0), ("{out}", 1, 1), ("{geometry}", 0, 1)]),
    ];
    for (key, command, placeholders) in rules {
        check_placeholders(key, command, &placeholders)?;
    }
    check_pick_format(&c.pick_format)
}

/// A tool's placeholders: each a whole argument, never the program, never inside a longer argument,
/// and named between its `(least, most)` times. An empty command (the tool off) has none to check.
/// The message names the key and the placeholder, never the command.
fn check_placeholders(key: &str, command: &[String], placeholders: &[(&str, usize, usize)]) -> Result<(), String> {
    let Some(program) = command.first() else { return Ok(()) };
    for (placeholder, least, most) in placeholders {
        if program == placeholder {
            return Err(format!("{key}: the program must not be \"{placeholder}\""));
        }
        if command.iter().any(|a| a.contains(placeholder) && a != placeholder) {
            return Err(format!("{key}: \"{placeholder}\" must be a whole argument"));
        }
        let count = command.iter().filter(|a| a == placeholder).count();
        if count > 0 && *most == 0 {
            return Err(format!("{key}: \"{placeholder}\" is not accepted here"));
        }
        if count < *least || count > *most {
            let wanted = match (least, most) {
                (1, 1) => "exactly once".to_string(),
                _ => format!("at most {most} time"),
            };
            return Err(format!("{key}: \"{placeholder}\" must be there {wanted}"));
        }
    }
    Ok(())
}

/// The longest `[captures] pick_format`, in bytes: one short line on the clipboard.
pub const PICK_FORMAT_MAX: usize = 256;

/// `pick_format`: one line of at most `PICK_FORMAT_MAX` bytes holding at least one placeholder, and
/// only `{r}`, `{g}`, `{b}` and `{hex}` between braces, so a mistyped one is said, never copied as is.
fn check_pick_format(format: &str) -> Result<(), String> {
    const KEY: &str = "captures.pick_format";
    if format.len() > PICK_FORMAT_MAX {
        return Err(format!("{KEY}: longer than {PICK_FORMAT_MAX} bytes"));
    }
    if format.chars().any(char::is_control) {
        return Err(format!("{KEY}: holds a control character"));
    }
    let mut rest = format;
    let mut placeholders = 0;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return Err(format!("{KEY}: a '{{' is never closed"));
        };
        if !matches!(&after[..close], "r" | "g" | "b" | "hex") {
            return Err(format!("{KEY}: unknown placeholder (expected {{r}}, {{g}}, {{b}} or {{hex}})"));
        }
        placeholders += 1;
        rest = &after[close + 1..];
    }
    if placeholders == 0 {
        return Err(format!("{KEY}: no placeholder (expected {{r}}, {{g}}, {{b}} or {{hex}})"));
    }
    Ok(())
}

/// The longest `[shield] on_text` or `off_text`, in bytes.
pub const SHIELD_TEXT_MAX: usize = 256;

/// `[shield]`: empty by default, no Shield anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShieldConfig {
    /// Absolute path; the mode is on while this file exists.
    pub flag: String,
    pub on: Vec<String>,
    pub off: Vec<String>,
    /// `{id}` as one whole element; empty: the blocked devices cannot be allowed from alpheus.
    pub allow: Vec<String>,
    /// None: USBGuard's own command; `[]`: no device list.
    pub blocked: Option<Vec<String>>,
    pub on_text: Option<String>,
    pub off_text: Option<String>,
}

impl ShieldConfig {
    /// `flag`, `on` and `off` all set.
    pub fn configured(&self) -> bool {
        !self.flag.is_empty() && !self.on.is_empty() && !self.off.is_empty()
    }

    /// The command printing the blocked devices; empty: none.
    pub fn blocked_argv(&self) -> &[String] {
        const DEFAULT: &[&str] = &["usbguard", "list-devices", "--blocked"];
        match &self.blocked {
            Some(v) => v,
            None => {
                static OWNED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
                OWNED.get_or_init(|| DEFAULT.iter().map(|s| s.to_string()).collect())
            }
        }
    }

    pub fn on_body(&self) -> &str {
        self.on_text.as_deref().unwrap_or("Protections for public networks are on.")
    }

    pub fn off_body(&self) -> &str {
        self.off_text.as_deref().unwrap_or("Back to the usual settings.")
    }
}

/// `[shield]` checked: the hard errors of the file.
fn check_shield(sh: &ShieldConfig) -> Result<(), String> {
    if !sh.flag.is_empty() {
        let p = Path::new(&sh.flag);
        if !p.is_absolute() || p.file_name().is_none() || sh.flag.ends_with('/') || sh.flag.contains('\0') {
            return Err("shield.flag: must be an absolute path to a file".into());
        }
    }
    for (key, command) in [
        ("shield.on", sh.on.as_slice()),
        ("shield.off", sh.off.as_slice()),
        ("shield.allow", sh.allow.as_slice()),
        ("shield.blocked", sh.blocked.as_deref().unwrap_or(&[])),
    ] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    if !sh.allow.is_empty() {
        let whole = sh.allow.iter().filter(|a| a.as_str() == "{id}").count();
        let any = sh.allow.iter().filter(|a| a.contains("{id}")).count();
        if whole != 1 || any != 1 {
            return Err("shield.allow: {id} must be a whole element, once".into());
        }
    }
    for (key, t) in [("shield.on_text", &sh.on_text), ("shield.off_text", &sh.off_text)] {
        if t.as_ref().is_some_and(|t| t.len() > SHIELD_TEXT_MAX || t.chars().any(|c| c.is_control() || format_char(c))) {
            return Err(format!("{key}: at most {SHIELD_TEXT_MAX} bytes, no control or format character"));
        }
    }
    Ok(())
}

/// A Unicode format character (Cf) that hides or reorders text: bidi controls, zero width, soft
/// hyphen, word joiner and invisible operators, BOM. (ZWNJ and ZWJ are shaping, but a notice body
/// has no use for them either.)
fn format_char(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// `[displays]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplaysConfig {
    /// Apply the profile whose screens are exactly the connected ones when they change.
    pub auto: bool,
    /// Where the DRM connectors are listed: a screen whose card is driven by `evdi` is DisplayLink.
    pub drm_dir: PathBuf,
}

impl Default for DisplaysConfig {
    fn default() -> Self {
        DisplaysConfig { auto: true, drm_dir: PathBuf::from("/sys/class/drm") }
    }
}

/// `[hooks]`: one argv per event, empty for none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HooksConfig {
    pub started: Vec<String>,
    pub theme_mode: Vec<String>,
    pub dnd: Vec<String>,
    pub battery_charge: Vec<String>,
    pub battery_level: Vec<String>,
    pub power_profile: Vec<String>,
    pub network: Vec<String>,
    pub vpn: Vec<String>,
    pub bluetooth: Vec<String>,
    pub privacy: Vec<String>,
    pub displays: Vec<String>,
    pub shield: Vec<String>,
    pub failed_units: Vec<String>,
}

impl HooksConfig {
    /// Every hook with its TOML key, in field order.
    pub fn commands(&self) -> [(&'static str, &[String]); 13] {
        [
            ("started", &self.started),
            ("theme_mode", &self.theme_mode),
            ("dnd", &self.dnd),
            ("battery_charge", &self.battery_charge),
            ("battery_level", &self.battery_level),
            ("power_profile", &self.power_profile),
            ("network", &self.network),
            ("vpn", &self.vpn),
            ("bluetooth", &self.bluetooth),
            ("privacy", &self.privacy),
            ("displays", &self.displays),
            ("shield", &self.shield),
            ("failed_units", &self.failed_units),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.commands().iter().all(|(_, c)| c.is_empty())
    }
}

/// `[hooks]` checked: a non-empty command has a non-blank program and no NUL in an argument.
fn check_hooks(h: &HooksConfig) -> Result<(), String> {
    for (key, command) in h.commands() {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("hooks.{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("hooks.{key}: an argument holds a NUL"));
        }
    }
    Ok(())
}

/// The bounds of `[notifications]`.
pub const NOTIFY_TIMEOUT_LIMIT: u32 = 600;
pub const NOTIFY_VISIBLE_MAX: u8 = 8;
pub const NOTIFY_WIDTH_MIN: u16 = 24;
pub const NOTIFY_WIDTH_MAX: u16 = 80;
pub const NOTIFY_HISTORY_MAX: u16 = 200;

/// `[notifications]`: the bubbles' timeouts, count and width, and the
/// history's length.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    /// Seconds a bubble stays when the app sends -1.
    pub timeout: u32,
    /// An app's own timeout is clamped to `timeout_min..=timeout_max` seconds; 0 means `timeout_max`.
    pub timeout_min: u32,
    pub timeout_max: u32,
    /// Bubbles shown at once (1 to 8); the others wait.
    pub max_visible: u8,
    /// A bubble's width in cells (24 to 80).
    pub width: u16,
    /// Entries the panel keeps (0 to 200; 0: none).
    pub history: u16,
    /// Do not disturb while the privacy graph shows a screen capture (needs `privacy` in `modules`).
    pub dnd_while_sharing: bool,
    /// `[[notifications.rules]]`: per app, first match wins, at most `NOTIFY_RULES_MAX`.
    pub rules: Vec<NotifyRule>,
}

/// At most this many `[[notifications.rules]]`.
pub const NOTIFY_RULES_MAX: usize = 32;
/// An app name longer than this never matches (the codec caps and cleans names).
pub const NOTIFY_RULE_APP_MAX: usize = 64;

/// What a rule does with a matching notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    /// No bubble; kept in the history and counted unread.
    Mute,
    /// Answered to the sender, never stored.
    Drop,
}

/// The urgency a rule gives a matching notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleUrgency {
    Low,
    Normal,
    Critical,
}

/// One `[[notifications.rules]]` entry: the app's whole name (any case) and what to do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotifyRule {
    pub app: String,
    #[serde(default)]
    pub action: Option<RuleAction>,
    #[serde(default)]
    pub urgency: Option<RuleUrgency>,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        NotificationsConfig {
            timeout: 5,
            timeout_min: 2,
            timeout_max: 20,
            max_visible: 4,
            width: 40,
            history: 50,
            dnd_while_sharing: false,
            rules: Vec::new(),
        }
    }
}

/// The bounds of `[osd]`.
pub const OSD_TIMEOUT_MIN: u32 = 600;
pub const OSD_TIMEOUT_MAX: u32 = 5000;
pub const OSD_WIDTH_MIN: u16 = 24;
pub const OSD_WIDTH_MAX: u16 = 60;
pub const OSD_MARGIN_MAX: u32 = 400;

/// What a pill can show (`[osd] kinds`). The three levels are on by default; the passive kinds are
/// opt-in. See docs/decisions.md, "An OSD kind is opt-in and brings the source it reads".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsdKind {
    /// The default sink's level, and its name card on a switch.
    Volume,
    /// The default source's mute flip.
    Mic,
    /// The backlight, on `alpheus-launch --osd brightness`.
    Brightness,
    /// The adapter powered on or off.
    Bluetooth,
    /// Do-not-disturb on or off, while alpheus serves notifications.
    Dnd,
    /// The active power profile.
    Profile,
    /// The keyboard layout.
    Layout,
    /// A new track while playing.
    Track,
}

impl OsdKind {
    /// The word `bar.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            OsdKind::Volume => "volume",
            OsdKind::Mic => "mic",
            OsdKind::Brightness => "brightness",
            OsdKind::Bluetooth => "bluetooth",
            OsdKind::Dnd => "dnd",
            OsdKind::Profile => "profile",
            OsdKind::Layout => "layout",
            OsdKind::Track => "track",
        }
    }

    /// The source the kind reads, started for it when `osd` is in `modules` (`modules::needs_of`).
    /// Brightness is read on request and do-not-disturb comes from the notifications module: none.
    pub(crate) fn needs(self) -> Needs {
        match self {
            OsdKind::Volume | OsdKind::Mic => Needs::SOUND.or(Needs::OSD_SCOPE),
            OsdKind::Bluetooth => Needs::BLUETOOTH,
            OsdKind::Profile => Needs::POWER_PROFILE,
            OsdKind::Track => Needs::MEDIA,
            OsdKind::Layout => Needs::KEYBOARD,
            OsdKind::Brightness | OsdKind::Dnd => Needs::NONE,
        }
    }
}

/// `[osd]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OsdConfig {
    /// Milliseconds the pill stays after the last change.
    pub timeout_ms: u32,
    /// Cells of the pill's row.
    pub width: u16,
    /// Logical px between the pill and the output's bottom edge.
    pub margin: u32,
    /// A device name in `backlight_dir`; empty: the first one in sorted order.
    pub backlight: String,
    /// Where the backlight devices are listed. Read only, and only on `alpheus-launch --osd brightness`.
    pub backlight_dir: PathBuf,
    /// Which pills show, each once.
    pub kinds: Vec<OsdKind>,
}

impl Default for OsdConfig {
    fn default() -> Self {
        OsdConfig {
            timeout_ms: 1300,
            width: 32,
            margin: 48,
            backlight: String::new(),
            backlight_dir: PathBuf::from("/sys/class/backlight"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    }
}

/// A device name as sysfs lists it: no path, nothing hidden, short.
fn plain_device(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name != "."
        && name != ".."
        && !name.contains(['/', '\0'])
        && !name.chars().any(char::is_control)
}

/// The largest `[quick] step`, in percent.
pub const QUICK_STEP_MAX: u8 = 25;
/// The longest process name `/proc/<pid>/comm` holds (TASK_COMM_LEN − 1).
pub const COMM_MAX: usize = 15;

/// One configured toggle of the panel: the command its row runs, and where its
/// state is read from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleConfig {
    /// Run as given, never through a shell; empty: the row is hidden.
    pub toggle: Vec<String>,
    /// "", "file:<path>" or "process:<name>" (`state_form`).
    pub state: String,
}

/// `[quick]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuickConfig {
    /// Percent per ←/→ or wheel notch on a slider, 1 to 25.
    pub step: u8,
    pub keep_awake: ToggleConfig,
    pub night_light: ToggleConfig,
    /// The session buttons' commands, run as given; an empty one hides its button. Reboot and power
    /// off ask once more first. Nothing here handles sleep or screen-off.
    pub lock: Vec<String>,
    pub logout: Vec<String>,
    pub reboot: Vec<String>,
    pub poweroff: Vec<String>,
    /// The Wi-Fi detail's `More…`, run as given: enterprise Wi-Fi, hidden
    /// networks, VPN, hotspot. None: absent from bar.toml, resolved at load time
    /// (`resolve_wifi_more`); an empty list hides the row.
    pub wifi_more: Option<Vec<String>>,
    /// The VPN detail's `More…`, run as given: editing a profile, a secret. None:
    /// absent from bar.toml, resolved at load time (`resolve_vpn_more`); an empty list hides the row.
    pub vpn_more: Option<Vec<String>>,
    /// The `Mixer…` row, run as given. None: absent from bar.toml, resolved at load time
    /// (`resolve_mixer`; an unresolved config, a test's default, shows no row); an empty list
    /// hides the row.
    pub mixer: Option<Vec<String>>,
    /// The do-not-disturb detail's "Until" entry, `HH:MM` (local time).
    pub dnd_until: String,
    /// The keyboard backlight row (still hidden without a `*::kbd_backlight` LED); false: nothing
    /// read at open.
    pub kbd_backlight: bool,
    /// Where LEDs are listed (absolute): the keyboard backlight is read there, never written.
    pub kbd_backlight_dir: PathBuf,
    /// The airplane mode row (still hidden without a Wi-Fi, Bluetooth or WWAN radio); false:
    /// nothing read at open.
    pub airplane: bool,
    /// Where rfkill switches are listed (absolute): the radios are read there, never written.
    pub rfkill_dir: PathBuf,
}

impl QuickConfig {
    /// `dnd_until` as `(hour, minute)`; 8:00 for a text `check_quick` would have refused.
    pub fn dnd_until_hm(&self) -> (u32, u32) {
        alpheus_common::local_time::parse_clock(&self.dnd_until).unwrap_or((8, 0))
    }
}

impl Default for QuickConfig {
    /// Neutral defaults: the session's lock through logind (hypridle or swayidle run the
    /// lock command), reboot and power off through systemd, no logout and no toggle.
    fn default() -> Self {
        // The session commands are alpheus-common's: the control center's Power tab runs the same.
        let session = alpheus_common::backends::SessionCommands::default();
        QuickConfig {
            step: 5,
            keep_awake: ToggleConfig::default(),
            night_light: ToggleConfig::default(),
            lock: session.lock,
            logout: session.logout,
            reboot: session.reboot,
            poweroff: session.poweroff,
            wifi_more: None,
            vpn_more: None,
            mixer: None,
            dnd_until: "08:00".into(),
            kbd_backlight: true,
            kbd_backlight_dir: PathBuf::from("/sys/class/leds"),
            airplane: true,
            rfkill_dir: PathBuf::from("/sys/class/rfkill"),
        }
    }
}

/// `[quick] wifi_more` absent from bar.toml: the launcher's terminal (launcher.toml's `terminal`),
/// then "nmtui". Given (even empty): kept as is.
pub fn resolve_wifi_more(q: &mut QuickConfig, terminal: &[String]) {
    if q.wifi_more.is_none() {
        q.wifi_more = Some(in_terminal(terminal, "nmtui"));
    }
}

/// `[quick] vpn_more` absent from bar.toml: the launcher's terminal, then "nmtui-edit". Given (even
/// empty): kept as is.
pub fn resolve_vpn_more(q: &mut QuickConfig, terminal: &[String]) {
    if q.vpn_more.is_none() {
        q.vpn_more = Some(in_terminal(terminal, "nmtui-edit"));
    }
}

/// `[quick] mixer` absent from bar.toml: the launcher's terminal, then "wiremix". Given (even
/// empty): kept as is. Not looked up on `$PATH`: the panel has no such lookup, and a missing
/// wiremix is a terminal that closes at once.
pub fn resolve_mixer(q: &mut QuickConfig, terminal: &[String]) {
    if q.mixer.is_none() {
        q.mixer = Some(in_terminal(terminal, "wiremix"));
    }
}

fn in_terminal(terminal: &[String], program: &str) -> Vec<String> {
    terminal.iter().cloned().chain(std::iter::once(program.to_string())).collect()
}

/// A toggle's `state`, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateForm {
    /// "": the row shows `·`.
    Unknown,
    /// "file:<path>": on while the file exists. The path starts with `/`, `~/` or
    /// `$XDG_RUNTIME_DIR/`, the only two expansions (`quick/state.rs`'s `expand`).
    File(String),
    /// "process:<name>": on while a process with that `comm` runs.
    Process(String),
}

/// `state` as written in bar.toml; Err: why it is refused (without the key, which the caller adds).
pub fn state_form(s: &str) -> Result<StateForm, String> {
    if s.is_empty() {
        return Ok(StateForm::Unknown);
    }
    if let Some(path) = s.strip_prefix("file:") {
        let anchored = path.starts_with('/') || path.starts_with("~/") || path.starts_with("$XDG_RUNTIME_DIR/");
        if !anchored {
            return Err(format!("the file must be an absolute path (\"/…\", \"~/…\" or \"$XDG_RUNTIME_DIR/…\"), not {path:?}"));
        }
        if path.chars().any(char::is_control) {
            return Err(format!("the file path holds a control character: {path:?}"));
        }
        return Ok(StateForm::File(path.to_string()));
    }
    if let Some(name) = s.strip_prefix("process:") {
        if name.is_empty() || name.len() > COMM_MAX {
            return Err(format!("a process name is 1 to {COMM_MAX} bytes (as /proc/<pid>/comm keeps it), not {name:?}"));
        }
        if name.contains('/') || name.chars().any(char::is_control) {
            return Err(format!("a process name has no '/' nor control character: {name:?}"));
        }
        return Ok(StateForm::Process(name.to_string()));
    }
    Err(format!("expected \"\", \"file:<path>\" or \"process:<name>\", not {s:?}"))
}

/// `[quick]` checked: `step` in range; every non-empty command with a non-blank program and no NUL; a toggle's
/// `state` only with its `toggle`, and in one of the three forms.
fn check_quick(q: &QuickConfig) -> Result<(), String> {
    if !(1..=QUICK_STEP_MAX).contains(&q.step) {
        return Err(format!("quick.step {} out of range 1 to {QUICK_STEP_MAX}", q.step));
    }
    let no_more: &[String] = &[];
    for (key, command) in [
        ("quick.lock", q.lock.as_slice()),
        ("quick.logout", q.logout.as_slice()),
        ("quick.reboot", q.reboot.as_slice()),
        ("quick.poweroff", q.poweroff.as_slice()),
        ("quick.keep_awake.toggle", q.keep_awake.toggle.as_slice()),
        ("quick.night_light.toggle", q.night_light.toggle.as_slice()),
        ("quick.wifi_more", q.wifi_more.as_deref().unwrap_or(no_more)),
        ("quick.vpn_more", q.vpn_more.as_deref().unwrap_or(no_more)),
        ("quick.mixer", q.mixer.as_deref().unwrap_or(no_more)),
    ] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        // spawn refuses an argument with a NUL in it: refused here, with the reason, never at a click.
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    if alpheus_common::local_time::parse_clock(&q.dnd_until).is_none() {
        return Err(format!("quick.dnd_until: expected a local time HH:MM (0:00 to 23:59), not {:?}", q.dnd_until));
    }
    for (key, t) in [("quick.keep_awake", &q.keep_awake), ("quick.night_light", &q.night_light)] {
        if t.toggle.is_empty() && !t.state.is_empty() {
            return Err(format!("{key}.state without a toggle (the row shows only with one)"));
        }
        state_form(&t.state).map_err(|m| format!("{key}.state: {m}"))?;
    }
    if !q.kbd_backlight_dir.is_absolute() {
        return Err("quick.kbd_backlight_dir must be an absolute path".into());
    }
    if !q.rfkill_dir.is_absolute() {
        return Err("quick.rfkill_dir must be an absolute path".into());
    }
    Ok(())
}

/// At most this many `[[power.entry]]` rows.
pub const POWER_ENTRIES_MAX: usize = 8;
/// The longest countdown, in seconds (`[power] countdown` and a row's own).
pub const POWER_COUNTDOWN_MAX: u8 = 30;
/// The longest row name, in characters.
pub const POWER_NAME_MAX: usize = 24;
/// The words a user row's command may never hold, any case, anywhere in any argument: alpheus
/// never handles sleep or the screens' power (docs/decisions.md, "A user row of the power menu
/// never sleeps").
///
/// The fourth, `dpm`, is the stem of the screens' power word: a guardrail (`tests/guardrails.rs`, "No
/// output power management anywhere") forbids that word in every source, so its stem is matched
/// instead, which catches it and its spellings without naming it; a guardrail test outside the
/// sources checks the word itself.
///
/// The last two: niri's action that turns the screens off and the `wlopm` tool. Sway's
/// `output … power off` is not here: its words are too common to spot without refusing harmless
/// rows.
pub const POWER_SLEEP_WORDS: [&str; 6] = ["suspend", "hibernate", "hybrid-sleep", "dpm", "power-off-monitors", "wlopm"];

/// `[power]`: the ⏻ menu's own settings. Absent: the four `[quick]` rows, as before.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PowerConfig {
    /// Seconds counted after a confirming activation, 0 to 30; 0 is off.
    pub countdown: u8,
    /// false hides the four fixed rows (Lock, Log out, Reboot, Power off).
    pub builtins: bool,
    /// `[[power.entry]]`: the user's rows, after the fixed ones, in file order.
    pub entry: Vec<PowerEntryConfig>,
}

impl Default for PowerConfig {
    fn default() -> Self {
        PowerConfig { countdown: 0, builtins: true, entry: Vec::new() }
    }
}

/// One `[[power.entry]]`: a row of the user's own in the ⏻ menu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerEntryConfig {
    /// The row's label, 1 to 24 characters.
    pub name: String,
    /// One character; None shows `•`.
    #[serde(default)]
    pub icon: Option<String>,
    /// The argv run as given, never through a shell; not empty.
    pub run: Vec<String>,
    /// Asks first, as Reboot and Power off do.
    #[serde(default)]
    pub confirm: bool,
    /// This row's own countdown, 0 to 30, over the global one.
    #[serde(default)]
    pub countdown: Option<u8>,
}

/// `[power]` checked: the countdowns in range, at most 8 rows, each with a name of 1 to 24
/// printable characters, an icon of one, a non-empty `run` whose program is not blank, no NUL, and
/// no sleep word. A message names a row by its position, never its name or command.
fn check_power(p: &PowerConfig) -> Result<(), String> {
    if p.countdown > POWER_COUNTDOWN_MAX {
        return Err(format!("power.countdown {} out of range 0 to {POWER_COUNTDOWN_MAX} s", p.countdown));
    }
    if p.entry.len() > POWER_ENTRIES_MAX {
        return Err(format!("power.entry: at most {POWER_ENTRIES_MAX} (got {})", p.entry.len()));
    }
    for (i, e) in p.entry.iter().enumerate() {
        let at = i + 1;
        let name = e.name.chars().count();
        if !(1..=POWER_NAME_MAX).contains(&name) || e.name.trim().is_empty() {
            return Err(format!("power.entry {at}: name must be 1 to {POWER_NAME_MAX} characters"));
        }
        if e.name.chars().any(|c| c.is_control() || crate::text::invisible(c)) {
            return Err(format!("power.entry {at}: name holds a control character"));
        }
        if let Some(icon) = &e.icon {
            let mut chars = icon.chars();
            let one = chars.next().filter(|c| !c.is_control() && !c.is_whitespace() && !crate::text::invisible(*c));
            if one.is_none() || chars.next().is_some() {
                return Err(format!("power.entry {at}: icon must be one character"));
            }
        }
        if e.run.is_empty() {
            return Err(format!("power.entry {at}: run empty (expected: [\"program\", \"argument\", …])"));
        }
        if e.run.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("power.entry {at}: the program is blank"));
        }
        if e.run.iter().any(|a| a.contains('\0')) {
            return Err(format!("power.entry {at}: an argument holds a NUL"));
        }
        // The word found, from the fixed list, and never the argument, which may be a path or a
        // command naming the user.
        if let Some(w) = e.run.iter().find_map(|a| sleep_word(a)) {
            return Err(format!("power.entry {at}: an argument of run contains \"{w}\" (a row never sleeps nor powers the screens)"));
        }
        if e.countdown.is_some_and(|c| c > POWER_COUNTDOWN_MAX) {
            return Err(format!("power.entry {at}: countdown out of range 0 to {POWER_COUNTDOWN_MAX} s"));
        }
    }
    Ok(())
}

/// The first of `POWER_SLEEP_WORDS` that `arg` holds, any case; None when it holds none.
pub fn sleep_word(arg: &str) -> Option<&'static str> {
    let arg = arg.to_lowercase();
    POWER_SLEEP_WORDS.into_iter().find(|w| arg.contains(w))
}

/// The longest `[timer]` length, in minutes.
pub const TIMER_MINUTES_MAX: u32 = 180;
/// The most `[timer] rounds`.
pub const TIMER_ROUNDS_MAX: u8 = 12;

/// The chip when nothing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TimerIdle {
    /// One dim glyph, so the mouse can reach the popup.
    #[default]
    Glyph,
    /// Nothing drawn.
    Hidden,
}

/// `[clipboard]`: off by default, read at start.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    pub enabled: bool,
}

/// `[keyboard]`: how the keyboard module draws the layout and the mode.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyboardConfig {
    /// `English (US)` → `us` (`segments::short_layout`); false: the full name.
    pub short: bool,
    /// The bind mode after the layout when it is not `default`.
    pub show_mode: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        KeyboardConfig { short: true, show_mode: true }
    }
}

/// `[timer]`. Lengths are minutes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimerConfig {
    /// The popup's Timer row at start.
    pub countdown: u32,
    pub work: u32,
    pub short_break: u32,
    pub long_break: u32,
    /// Work sessions before the long break.
    pub rounds: u8,
    /// Run as given at each end, never through a shell; empty: no sound.
    pub sound: Vec<String>,
    pub idle: TimerIdle,
    /// Where the scheduled shutdown lists processes to tell a locked session (`timer/lockscreen.rs`);
    /// only a test changes it.
    pub proc_dir: PathBuf,
}

impl Default for TimerConfig {
    fn default() -> Self {
        TimerConfig {
            countdown: 10,
            work: 25,
            short_break: 5,
            long_break: 15,
            rounds: 4,
            sound: Vec::new(),
            idle: TimerIdle::Glyph,
            proc_dir: PathBuf::from("/proc"),
        }
    }
}

/// `[timer]` checked: every length 1 to 180 minutes, `rounds` 1 to 12, a non-blank sound program
/// with no NUL (as `[quick]`'s commands).
fn check_timer(t: &TimerConfig) -> Result<(), String> {
    for (key, v) in
        [("timer.countdown", t.countdown), ("timer.work", t.work), ("timer.short_break", t.short_break), ("timer.long_break", t.long_break)]
    {
        if !(1..=TIMER_MINUTES_MAX).contains(&v) {
            return Err(format!("{key} {v} out of range 1 to {TIMER_MINUTES_MAX} minutes"));
        }
    }
    if !(1..=TIMER_ROUNDS_MAX).contains(&t.rounds) {
        return Err(format!("timer.rounds {} out of range 1 to {TIMER_ROUNDS_MAX}", t.rounds));
    }
    if t.sound.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("timer.sound: the program is blank".into());
    }
    if t.sound.iter().any(|a| a.contains('\0')) {
        return Err("timer.sound: an argument holds a NUL".into());
    }
    if !t.proc_dir.is_absolute() {
        return Err("timer.proc_dir must be an absolute path".into());
    }
    Ok(())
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
    /// `[bindings.<module>]`: the buttons bound to a command or a verb; empty: today's clicks.
    pub bindings: BTreeMap<ModuleId, ButtonBindings>,
    /// The hover tooltips of the modules and the tray: `tooltips` and `[tray] tooltips` (its old
    /// spelling) both true; false: no hover timer at all.
    pub tooltips: bool,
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
            bindings: BTreeMap::new(),
            tooltips: true,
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
    bindings: BTreeMap<ModuleId, ButtonBindings> = Default::default(),
    tooltips: bool = true,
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
        let b = Raw::from_table(s)?;
        let modules = b.modules.unwrap_or_else(ModuleId::defaults);
        for (i, m) in modules.iter().enumerate() {
            if modules[..i].contains(m) {
                return Err(format!("duplicate module \"{}\"", m.name()));
            }
        }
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
        if !(1..=60).contains(&b.resources.interval) {
            return Err(format!("resources.interval {} out of range 1 to 60 s", b.resources.interval));
        }
        if b.resources.graph > GRAPH_MAX {
            return Err(format!("resources.graph {} out of range 0 to {GRAPH_MAX} cells", b.resources.graph));
        }
        if b.resources.show.is_empty() {
            return Err("resources.show empty (remove \"resources\" from modules instead; or list at least one of cpu, memory, temperature, net, disk, gpu)".into());
        }
        for (i, item) in b.resources.show.iter().enumerate() {
            if b.resources.show[..i].contains(item) {
                return Err(format!("resources.show: duplicate {:?}", item.name()));
            }
        }
        let n = &b.resources.net_interface;
        if n.len() > NET_INTERFACE_MAX || n.contains(['/', ':']) || n.chars().any(char::is_whitespace) {
            return Err("resources.net_interface: not an interface name (at most 15 bytes, no '/', ':' or space)".into());
        }
        // The paths stay out of the messages: a mount's name can be private (docs/decisions.md).
        let mounts = &b.resources.disk_mounts;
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
        if !(1..=DISK_INTERVAL_MAX).contains(&b.resources.disk_interval) {
            return Err(format!("resources.disk_interval {} out of range 1 to {DISK_INTERVAL_MAX} s", b.resources.disk_interval));
        }
        for (key, command) in [("actions.open_tab", &b.actions.open_tab), ("actions.resources", &b.actions.resources)] {
            if command.first().is_none_or(|p| p.trim().is_empty()) {
                return Err(format!("{key} empty (expected: [\"program\", \"argument\", …])"));
            }
        }
        if !(TITLE_MAX_MIN..=TITLE_MAX_MAX).contains(&b.media.title_max) {
            return Err(format!("media.title_max {} out of range {TITLE_MAX_MIN} to {TITLE_MAX_MAX} cells", b.media.title_max));
        }
        let n = &b.notifications;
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
                return Err(format!(
                    "notifications.rules[{at}]: app too long (over {NOTIFY_RULE_APP_MAX} bytes) or with control characters"
                ));
            }
            if r.action.is_none() && r.urgency.is_none() {
                return Err(format!("notifications.rules[{at}]: needs action or urgency"));
            }
            if r.action == Some(RuleAction::Drop) && r.urgency.is_some() {
                return Err(format!("notifications.rules[{at}]: drop takes no urgency"));
            }
        }
        let o = &b.osd;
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
        if !b.privacy.dev_dir.is_absolute() {
            return Err("privacy.dev_dir must be an absolute path".into());
        }
        if !b.privacy.proc_dir.is_absolute() {
            return Err("privacy.proc_dir must be an absolute path".into());
        }
        if !b.displays.drm_dir.is_absolute() {
            return Err("displays.drm_dir must be an absolute path".into());
        }
        check_quick(&b.quick)?;
        check_power(&b.power)?;
        check_hooks(&b.hooks)?;
        check_shield(&b.shield)?;
        check_captures(&b.captures)?;
        check_timer(&b.timer)?;
        check_bindings(&b.bindings, &modules)?;
        let mut battery = b.battery;
        if let Some(w) = battery.warn.iter().find(|w| !(1..=99).contains(*w)) {
            return Err(format!("battery.warn: {w} out of range 1 to 99"));
        }
        battery.warn.sort_unstable_by(|a, b| b.cmp(a));
        battery.warn.dedup();
        let tooltips = b.tooltips && b.tray.tooltips;
        let tray = TrayConfig { icons: tray_icons(b.tray.icons)?, ..b.tray };
        Ok(BarConfig {
            modules,
            height: b.height,
            font: b.font,
            clock: b.clock,
            workspaces: b.workspaces,
            actions: b.actions,
            resources: b.resources,
            battery,
            tray,
            media: b.media,
            privacy: b.privacy,
            failed: b.failed,
            notifications: {
                let mut n = b.notifications.clone();
                for r in &mut n.rules {
                    r.app = r.app.trim().to_string();
                }
                n
            },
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
            bindings: b.bindings,
            tooltips,
        })
    }
}

#[cfg(test)]
mod tests;
