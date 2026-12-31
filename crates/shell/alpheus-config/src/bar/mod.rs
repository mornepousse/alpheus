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
//! zones = []                                                # world clocks under the calendar ("UTC", "NYC=America/New_York"; up to 8)
//! calendars = []                                            # local .ics files or folders read when the calendar opens (~/ allowed; up to 8)
//! [workspaces]
//! command = ["alpheus-wm", "workspace", "{workspace}", "{output}"]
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
//! lock = ["alpheus-lock"]                                   # session buttons and the ⏻ menu's entries, run as given; [] hides one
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

pub mod bar_config;
pub mod errors;
pub mod keys;
pub mod module_id;
pub mod needs;
pub mod raw;
pub mod stale;
#[cfg(test)]
mod tests;
