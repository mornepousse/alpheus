# Configuration reference

Every key of every file alpheus reads, with its type, its default, the bounds the code enforces and
one sentence. The tables are checked against the configuration structs, not against other
documents: `crates/shell/alpheus-config/src/bar/mod.rs` and the sections' folders beside `bar/` (`bar.toml`),
`crates/shell/alpheus-config/src/launcher/launcher_config.rs` and `crates/shell/alpheus-config/src/tools/tools_config.rs` (`launcher.toml`),
`crates/core/alpheus-common/src/theme/settings/theme_settings.rs` (`theme.toml`; its parser is `settings/mod.rs`),
`crates/control/alpheus-center/src/config/mod.rs` (`config.toml`) and
`crates/shell/alpheus-ipc/src/displays/profiles/file.rs` (`displays.toml`).

- [Where the files are and when they are read](#where-the-files-are-and-when-they-are-read)
- [`bar.toml`](#bartoml): the bar and everything else the daemon runs
- [`launcher.toml`](#launchertoml): the launcher and the Tools menu
- [`theme.toml`](#themetoml): colours, mode, bar style (and the wallpaper colour files)
- [`config.toml`](#configtoml): the control center
- [`displays.toml`](#displaystoml): screen profiles

## Where the files are and when they are read

Everything is optional, under `$XDG_CONFIG_HOME/alpheus/` (`~/.config/alpheus/` when the variable
is unset). A missing file means the defaults, with no message. An invalid file falls back to
default values with a warning, never a crash: `bar.toml`, `launcher.toml`, `config.toml` and
`displays.toml` reject unknown keys, so a single typo (or an unknown module name) discards that
whole file (one exception: a `[voice]` section left in `bar.toml`, see [`[voice]` (removed)](#voice-removed)). An invalid `bar.toml` is also said in a bubble when alpheus serves the notifications
(`bar.toml ignored, defaults in use`, the first error with its line, and `Fix it, then Reload the
bar (Tools)`), and an invalid
`launcher.toml` on the open launcher's help line. `theme.toml` is lenient: an unknown key or a bad value is ignored with a warning and
the rest applies; unknown keys in `colors*.toml` are ignored.

Where a warning appears: for `bar.toml`, `launcher.toml`, `theme.toml` and `displays.toml` it goes to
the daemon's standard error (run it from a terminal, or read its journal, to see it); for
`config.toml` it shows on the control center's status line.

When the files are read: `bar.toml` **once, when the daemon starts** (restart `alpheus-demon`
after editing it); the theme files (`theme.toml`, `colors.toml`, `colors-light.toml`) are
**watched and reloaded live**; `launcher.toml` is read **at each open** of the launcher;
`config.toml` once, when the control center starts (restart it to apply an edit); `displays.toml`
when the control center starts, and by the daemon at the end of each hotplug debounce.

Only one `alpheus-demon` runs per session: a second one refuses to start (it logs `alpheus-demon
is already running` and exits). To apply a `bar.toml` change, stop the running `alpheus-demon` (for
example with `kill` and its pid), then start it again.

| File | Configures | Read |
|---|---|---|
| `bar.toml` | the bar, its modules, and the other daemon features (notifications, OSD, quick panel, timer, hooks, Shield…) | once, at the daemon's start |
| `launcher.toml` | the launcher (terminal command, result rows, history size, mode prefixes, the focus command, command sources) and the Tools menu; nothing kept while the launcher is closed | at each open of the launcher |
| `theme.toml` | the theme (a preset or the wallpaper), light/dark mode, per-role overrides, the bar style and its opacity | watched, live |
| `colors.toml`, `colors-light.toml` | the wallpaper's colours, written by matugen | watched, live |
| `config.toml` | the control center (keys, tools opened for sound, network, Bluetooth, the Diagnostics tab) | once, at the control center's start |
| `displays.toml` | screen profiles, written by the Displays tab and applied by the daemon on hotplug (exact match of the connected screens, by `make model serial`, else description) | at the control center's start, and by the daemon at the end of each hotplug debounce |

The bar follows theme changes without a restart; the control center reads them when it opens.

Each file must be a regular file (a link to one is followed). Anything else (a directory, a named
pipe, a device such as `/dev/null`) is refused without waiting on it, and counts as unreadable:
a warning, then the defaults. A file over 1 MiB is refused the same way: no file is ever read in
part.

## Settable from the control center

The Settings tab of the control center (key `9`) sets the keys below and keeps them in a settings
file in the state directory (`$XDG_STATE_HOME/alpheus/settings.toml`), laid over `bar.toml`,
`launcher.toml` and `theme.toml`: the saved value wins, then your file's, then the default. Your files are
never written, so this works when they are read-only links; Reset on a row or a page goes back to
them. The daemon reads the settings file once at start and applies a change at once (a few keys restart
the daemon after a confirmation). A hand edit of `bar.toml` still needs a restart. The tab's rows are
also reachable from the command palette. Details: [features/settings.md](features/settings.md).

| Key | Page | Applies |
|---|---|---|
| `modules` | Bar | may restart |
| `height` | Bar | rebuilt |
| `font.family` | Bar | rebuilt |
| `font.size` | Bar | rebuilt |
| `font.fallback` | Bar | rebuilt |
| `clock.format` | Bar | in place |
| `clock.date` | Bar | in place |
| `clock.calendar` | Bar | in place |
| `clock.week_numbers` | Bar | in place |
| `resources.show` | Bar | may restart |
| `resources.disk_mounts` | Bar | rebuilt |
| `launcher.rows` | Launcher | in place |
| `launcher.search` | Launcher | in place |
| `launcher.history` | Launcher | in place |
| `launcher.query_history` | Launcher | in place |
| `launcher.recent_files` | Launcher | in place |
| `launcher.skin_tone` | Launcher | in place |
| `launcher.wallpaper.dir` | Launcher | rebuilt |
| `launcher.wallpaper.remember` | Launcher | in place |
| `notifications.timeout` | Notifications | in place |
| `notifications.timeout_min` | Notifications | in place |
| `notifications.timeout_max` | Notifications | in place |
| `notifications.max_visible` | Notifications | in place |
| `notifications.width` | Notifications | in place |
| `notifications.history` | Notifications | in place |
| `notifications.dnd_while_sharing` | Notifications | in place |
| `notifications.rules` | Notifications | in place |
| `failed.notify` | Notifications | in place |
| `osd.timeout_ms` | Notifications | in place |
| `osd.kinds` | Notifications | may restart |
| `auto.night_light` | Automations | in place |
| `auto.power_saver` | Automations | may restart |
| `auto.headset_pause` | Automations | may restart |
| `auto.shield.trusted_wifi` | Automations | may restart |
| `battery.charge_limit` | Automations | may restart |
| `displays.auto` | Automations | in place |
| `clipboard.enabled` | Automations | in place |
| `timer.work` | Automations | in place |
| `timer.short_break` | Automations | in place |
| `timer.long_break` | Automations | in place |
| `timer.rounds` | Automations | in place |
| `theme.opacity` | Appearance | in place |
| `theme.theme` | Appearance | in place |
| `theme.mode` | Appearance | in place |
| `theme.style` | Appearance | in place |
| `theme.module_colors` | Appearance | in place |

A key not in this list (commands, hooks, bindings, sources, `[colors]`) stays file-only. The
`Appearance` rows are on the Appearance tab, not the Settings tab; the `theme.*` keys other than
`opacity` are saved there only when `theme.toml` cannot be written.


Conventions in the tables below:

- A **command** is an argv list (`["program", "arg", …]`): the program, then its arguments, run as
  given, never through a shell (no `~` or `$VAR` expansion; a command that wants a shell says
  `["sh", "-c", "…"]`).
- "`[]` hides it" means an empty list removes the row or the action; "absent" means the key is not
  in the file.
- A bound is enforced by the code: a value outside it makes the file invalid (the whole file falls
  back to its defaults) unless the row says otherwise.
- Some defaults name commands alpheus does not ship (the tools of the session, `foot`, `wpctl`…); the workspace and focus commands are `alpheus-wm`, which it does.
  [compositors.md](compositors.md#external-commands) says what each should do, so that you can
  set your own. For example, `open_tab` can be
  `["foot", "--app-id", "alpheus-tui", "-e", "alpheus", "--tab", "{tab}"]`; for
  `[workspaces] command` and launcher.toml's `focus`, see the table of calls in compositors.md.

## `bar.toml`

Read once at the daemon's start. Unknown keys and unknown module names make the file invalid.

Sections: [top level](#top-level), [`[font]`](#font), [`[clock]`](#clock), [`[workspaces]`](#workspaces), [`[actions]`](#actions), [`[bindings.<module>]`](#bindingsmodule), [`[resources]`](#resources), [`[battery]`](#battery), [`[tray]`](#tray), [`[media]`](#media), [`[privacy]`](#privacy), [`[failed]`](#failed), [`[notifications]`](#notifications), [`[osd]`](#osd), [`[quick]`](#quick), [`[power]`](#power), [`[timer]`](#timer), [`[keyboard]`](#keyboard), [`[displays]`](#displays), [`[clipboard]`](#clipboard), [`[shield]`](#shield), [`[captures]`](#captures), [`[hooks]`](#hooks), [`[[custom]]`](#custom), [the example](#example).

### Top level

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `modules` | list of module names | `launcher`, `workspaces`, `window`, `clock`, `tray`, `media`, `timer`, `privacy`, `failed`, `peripherals`, `bluetooth`, `vpn`, `shield`, `resources`, `network`, `volume`, `battery`, `notifications`, `osd`, `quick`, `displays`, `power` | no duplicate; an unknown name is an error | The bar's modules, left to right, and which daemon features run at all. |
| `height` | integer (logical px) | `22` | 12 to 64 | The bar's height. |
| `tooltips` | bool | `true` | | A one-line tooltip after ½ s of hovering, on the modules and the tray items. `false`: no tooltip and no hover timer at all. |

The module names: `launcher`, `workspaces`, `window`, `keyboard`, `media`, `privacy`,
`shield`, `failed`, `volume`, `network`, `vpn`, `bluetooth`, `battery`, `peripherals`, `resources`,
`tray`, `notifications`, `osd`, `quick`, `displays`, `custom`, `timer`, `clock`, `power`. `vpn` is
the VPN count and `peripherals` the batteries of a mouse, headset or controller: without them in
the list, `network` draws the VPN badge and `battery` the peripherals. `osd`, `quick` and
`displays` draw nothing in the bar (they are features with their own surface or behaviour); a
module that has nothing to show (`privacy`, `shield`, `failed`, `custom`, `media` while idle) draws nothing.
`keyboard` and `custom` are opt-in: the default list leaves them out, a `modules` list of your own adds them.
On a narrow screen secondary modules disappear; workspaces and the clock remain. A `modules` list of
your own must name every module you want, including those added since you wrote it (`privacy` after
`media`, `shield` after `privacy`, `failed` after `shield`, `timer` before `clock`).

### `[font]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `family` | string | `"JetBrainsMono Nerd Font Mono"` | not blank | The monospace family; absent from the system: another monospace one. A name containing `Nerd Font`, or having `NF`, `NFM` or `NFP` as a whole word (`JetBrainsMono NF`), here or in `fallback`, any case, turns the Nerd glyphs of the launcher's `:` search on, read at each open. |
| `size` | float (logical px) | `14.0` | 6 to 48 | The font size. |
| `fallback` | list of strings | `["DejaVu Sans Mono"]` | none | Families tried, in order, for characters `family` lacks (symbols, emoji, CJK); setting the key replaces the default (list DejaVu to keep it), `[]` disables fallback. A character with no glyph anywhere is masked, never drawn as a box. |

### `[clock]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `format` | string (strftime) | `"%H:%M"` | not blank, valid | The time, in bold accent. |
| `date` | string (strftime) | `"%a %e %b"` | valid; `""` = no date | The date, muted, before the time. |
| `calendar` | bool | `true` | | A left click on the clock opens the month. |
| `week_numbers` | bool | `false` | | ISO week numbers in the calendar. |
| `center` | bool | `true` | | Centre the clock on the bar on any style when space permits (falls back to module order when narrow). |
| `zones` | list of strings | `[]` | at most 8; safe IANA zone name or `Label=Zone`, no control chars | World clocks shown under the calendar grid (`"UTC"`, `"America/New_York"`, `"NYC=America/New_York"`), read from the system zoneinfo database on open only. |
| `calendars` | list of strings (`path (~/ allowed)`) | `[]` | at most 8; absolute or `~/`, no control chars | Local `.ics` files or folders read when the calendar opens (read-only, no network, dropped on close). |

See [the calendar](features/calendar.md).

### `[workspaces]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `command` | command | `["alpheus-wm", "workspace", "{workspace}", "{output}"]` | non-empty, non-blank program, no NUL | Run to go to a workspace (a click or the wheel); `{workspace}` and `{output}` are replaced. `alpheus-wm` is a script alpheus ships (Sway and Mango run, Hyprland and niri unverified), see [compositors.md](compositors.md#external-commands). |
| `dots` | bool | `true` | | Show one `·` dot per open window after each workspace name; `false` keeps only the workspace numbers and the `!` urgent mark. |

### `[actions]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `open_tab` | command | `[]` (the managed window) | empty, or a non-blank program; no NUL | Opens the control center on a tab: a click on volume, network, Bluetooth, battery or `failed`; `{tab}` becomes `sound`, `network` (network and Shield), `bluetooth`, `power` (battery), `diagnostics` (`failed`) or `home` (the `quick` button's right click); no other module runs it. With the quick panel (`quick` in `modules`) a left click on volume, network, Bluetooth, Shield or the battery opens the panel instead, and `open_tab` runs on the right click. The Tools menu's control-center entries use it too. Empty (the default), they ask the daemon's managed window (see [the control center](features/control-center.md)); set, the command is run as given; a Journal preset entry always asks the managed window. |
| `resources` | command | `["foot", "-e", "btop"]` | non-empty, non-blank program, no NUL | A system monitor: the right click on the resources module, and the popup's `Monitor…` row (a left click opens the popup). |

### `[bindings.<module>]`

One table per module binds its buttons to a command or a built-in verb; a button left out keeps
today's behaviour, and no table at all changes nothing.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `left`, `middle`, `right` | command or verb | absent | The mouse button on the module. |
| `wheel_up`, `wheel_down` | command or verb | absent | One wheel notch over the module. |

- **Modules**: every module that draws a segment, except `workspaces` and `tray` (their zones are
  per item): `launcher`, `window`, `media`, `privacy`, `shield`, `failed`, `volume`, `network`,
  `bluetooth`, `battery`, `resources`, `notifications`, `timer`, `clock`, `power`. `osd`, `quick`,
  `displays`, `workspaces`, `tray` or an unknown name is an error. A table for a module not in
  `modules` is accepted and costs nothing.
- **A command** is an argument list run as written (no shell, no `~` or `$VAR` expansion): 1 to 16
  items, a non-blank program, no NUL. `{tab}` (the module's control-center tab; only on volume,
  network, Bluetooth, battery and `failed`) and `{output}` (the bar's connector, such as `DP-1`) are
  replaced, each a whole argument, at most once, never the program. `[]` is an error: use `"none"`.
  A best-effort list of sleep commands is refused: `suspend`, `hibernate`, `hybrid-sleep`,
  `rtcwake` or `zzz` as a whole word in any item, whatever its case (`SuspendThenHibernate` and
  `HybridSleep` included), and `systemctl` or `loginctl` followed by `sleep` (options and their
  values between them included). The values of `systemd-inhibit`'s `--what`, `--who` and `--why`
  are not read, so a keep-awake `["systemd-inhibit", "--what=handle-suspend-key", …]` is accepted;
  the command it runs is still checked. Beyond those checks a binding runs exactly what you wrote,
  and what it does is yours: alpheus does not vet it.
- **A verb** is a string:

| Verb | Does | Needs |
|---|---|---|
| `"none"` | Nothing: the button's default silenced. | |
| `"popup"` | The module's own popup, even one its settings otherwise leave off (the clock's month with `[clock] calendar = false`): the binding asks for it. | A module with a popup (`media`, `privacy`, `shield`, `volume`, `network`, `bluetooth`, `resources`, `notifications`, `timer`, `clock`, `power`); `quick` in `modules` when that popup is the quick panel (`shield`, volume, network, Bluetooth). |
| `"quick"` | The quick settings panel. | `quick` in `modules`. |
| `"open_tab"` | `[actions] open_tab` with the module's tab. | A module with a tab (volume, network, Bluetooth, battery, `failed`). |
| `"launcher"` | Toggles the launcher, as its button does. | |
| `"dnd"` | Toggles do not disturb. | `notifications` in `modules`. |
| `"mute"` | Toggles the default output's mute. | |

An invalid table makes the whole file fall back to the defaults, with one log line naming the key
(`bindings.volume.right`), never the command. Two mistakes are caught while the file is read,
before the key is known, so their line names neither the module nor the button: a string that is
no verb (`unknown verb`, with the verbs listed; a command is a list) and a list holding something
other than strings (`every argument must be a string`). Look for the binding in `[bindings.*]`.

```toml
[bindings.volume]
right = ["pavucontrol"]   # its left click still opens the quick panel
wheel_up = "none"
[bindings.clock]
middle = ["foot", "-e", "calcurse"]
```

### `[resources]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `interval` | integer (seconds) | `2` | 1 to 60 | Seconds between two readings of `/proc` (the popup's graph spans 60 × `interval`). |
| `sensor` | string | `""` | | An hwmon name or a thermal zone type for the temperature; `""`: automatic. |
| `show` | list | `["cpu", "memory", "temperature"]` | not empty, no repeat; items `cpu`, `memory`, `temperature`, `net`, `disk`, `gpu` | The figures shown, in this order. `net` is the IPv4 default route's interface, or `net_interface` (receive and send rates), `disk` is each `disk_mounts` path's filesystem, else `$HOME`'s (percent used, rounded up like `df`; the bar shows the fullest, the popup one block per path; `statvfs` on the event loop every `disk_interval` seconds; a listed path on a network filesystem is never read and shows `—`), `gpu` is the GPU's usage (amdgpu's busy share, with its VRAM in the popup; Intel's estimate from idle residency, `active` in the popup) or its hwmon temperature, per `gpu_metric`. Nothing is read for an item left out. |
| `display` | `"text"`, `"bars"` or `"auto"` | `"text"` | | How resources render in the bar: `text` (icon and figure), `bars` (flat 3 px inline horizontal micro-gauges, no text), or `auto` (micro-gauges at rest, plus the figure beside any metric crossing its alert threshold, e.g. `86°`). |
| `gpu_sensor` | string | `""` | | A GPU hwmon name (`amdgpu`, `nouveau`, `i915`, `xe`, `nvidia`); `""`: automatic. Also selects the card read for usage by its driver (`amdgpu`, `i915`, `xe`); `""`: among the cards driving the panel (`device/boot_vga` is 1), the first `amdgpu`, then `i915`, then `xe` (a DisplayLink `evdi` card or NVIDIA's proprietary driver is never picked); a hybrid laptop's discrete GPU is read only when named here. Reading a GPU's usage or hwmon marks it busy and can keep it from falling asleep: its usage files are never read unless it is awake (`runtime_status` active), and at most once per its autosuspend delay and a second, about every 11 s on Intel and 6 s on amdgpu (the last figures repeat in between; in `both` the temperature is that same card's own hwmon, read likewise, and in `temp` a secondary card named here is read likewise, even one plugged in after start; docs/decisions.md, "A GPU's usage is read without keeping it awake"). NVIDIA's proprietary driver offers neither: `gpu` shows `—` in the popup and nothing on the bar. |
| `gpu_metric` | string | `"auto"` | `auto`, `usage`, `temp`, `both` | What `gpu` shows: `usage` the card's busy percent (`󰢮 23%`; VRAM in use, dim, in the popup), `temp` its hwmon temperature (`󰢮 54°`), `both` the two (`󰢮 23% 54°`); `auto` reads usage when a card offering it is found at start, else the temperature. Decided at start; only what it names is read. Usage comes from sysfs: amdgpu's busy share, or on Intel (i915, xe) an estimate from idle residency, 100 minus the idle share since the previous reading, shown after a dim `active` in the popup: not engine load (time out of the idle state), and the first figure needs two readings, one autosuspend delay and a second apart. The xe path follows the kernel's driver; it is not checked on hardware. |
| `net_interface` | string | `""` | at most 15 bytes, no `/`, `:` or space | The interface `net` follows (`wlan0`, `enp3s0`…); `""`: the IPv4 default route's. Named, `/proc/net/route` is never read; absent from `/proc/net/dev`, `net` shows no figure. |
| `disk_mounts` | list of absolute paths | `[]` | at most 4, absolute, no repeat, no `..` | The paths whose filesystems `disk` measures, in order (`["/", "/fictional/data"]`); `[]`: `$HOME`'s. A path that cannot be read shows `—` in its block. Each is `statvfs`-ed on the event loop, except a path on a network filesystem (`nfs`, `nfs4`, `cifs`, `smb3`, `smbfs`, `sshfs`, `9p`, `ceph`, `glusterfs`, `davfs`, `afs`, `lustre`, an untyped `fuse`, and every `fuse.*` type but the local `fuse.gocryptfs`, `fuse.cryfs` and `fuse.encfs`) or on an automount point (`autofs`, which a `statvfs` would mount there and then), which is never read and shows `—`, so a server that went away can never block the bar; a local automount (systemd's `/boot`) shows `—` too. The type is read once at start from `/proc/self/mountinfo` (the mount with the longest mount point containing the path, matched by its text: a symlink to a network mount is not followed); a share mounted later is found at the next start. `$HOME` (an empty list) is read whatever it lies on. A config error names the entry's position, never its path. |
| `disk_interval` | integer (seconds) | `15` | 1 to 300 | Seconds between two readings of the disks: the first pass reads them, then once this long has passed; in between, every pass repeats the last figures (the graph has no gaps). |

See [the resources popup](features/resources.md).

### `[battery]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `peripherals` | `"always"`, `"low"` or `"never"` | `"always"` | | Peripherals that report a real percentage, drawn by the `peripherals` module (by `battery` without it). |
| `coarse` | `"always"`, `"low"` or `"never"` | `"low"` | | Peripherals that report only a coarse level (`"low"`: shown only when low, critical or action). |
| `warn` | list of integers (percent) | `[20, 10, 5]` | each 1 to 99; sorted descending and de-duplicated | A notification when the discharging laptop battery crosses one; the lowest is critical; `[]` turns it off. Needs `battery` and `notifications` in `modules`; read at start. |
| `charge_limit` | bool | unset | | UPower's charge limit. Unset: alpheus never changes it. `true`: turned on at start and on every reconnection to UPower (the quick panel then offers a one-shot full charge); `false`: turned off. Needs `battery` in `modules`; read at start. |

### `[volume]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `compact` | bool | `false` | | Draw only the volume/muted glyph, without the percentage or the word `muted`. |

### `[bluetooth]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `compact` | bool | `false` | | Draw only the connected glyph (plus the battery percentage below 25 %), without the device name. |

### `[tray]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `passive` | `"dim"`, `"show"` or `"hide"` | `"dim"` | | How an item that says it is idle is drawn. |

`[tray.icons]` (glyph overrides): a table of `name = "glyph"`. A key is matched, lower-cased, as a
substring of the item's id, icon name, title or process name; at most 128 entries, no blank key,
no blanks or control character in a key, no two keys that differ only by case, each glyph one or two cells wide
with no control character. See [the tray](features/tray.md).

### `[media]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `title_max` | integer (cells) | `30` | 8 to 80 | Width of the title in the bar, `…` included. |
| `ignore` | list of strings | `["kdeconnect"]` | | Substrings of a player's bus name: that player is never queried. `playerctld` is always ignored. |

See [the media module](features/media.md).

### `[privacy]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `ignore` | list of strings | `[]` | | App names (whole name, any case) never shown; an indicator left with no name and nothing unnamed goes off. |
| `dev_dir` | absolute path | `"/dev"` | absolute | Where video devices are listed (watched, never opened). |
| `proc_dir` | absolute path | `"/proc"` | absolute | Where processes are listed (the camera scan). |

Only with `privacy` in `modules`. See [the privacy indicators](features/privacy.md).

### `[failed]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `user_units` | bool | `true` | | Also count the user manager's failed units (the session bus); `false`: that bus is never touched. |
| `subscribe` | bool | `true` | | `true`: call `Subscribe()` on each manager so a change arrives at once (the cost lands on systemd and dbus-daemon, a signal per unit change); `false`: read at start, on resume, on a refresh and piggybacked on another domain's wake-up (at most once a minute). |
| `notify` | bool | `false` | | One notification when the total rises (needs `notifications` in `modules`); re-armed at 0. |

See [the failed-units count](features/failed.md).

### `[notifications]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `timeout` | integer (seconds) | `5` | `timeout_min` ≤ `timeout` ≤ `timeout_max` | How long a bubble stays when the app sends no timeout (−1). A critical notification stays until dismissed. |
| `timeout_min` | integer (seconds) | `2` | 1 ≤ `timeout_min` ≤ `timeout` | An app's own timeout is raised to at least this. |
| `timeout_max` | integer (seconds) | `20` | `timeout` ≤ `timeout_max` ≤ 600 | An app's own timeout is cut to at most this; an app asking 0 (never expire) gets `timeout_max`. |
| `max_visible` | integer | `4` | 1 to 8 | Bubbles shown at once; the others wait. |
| `width` | integer (cells) | `40` | 24 to 80 | A bubble's width. |
| `history` | integer | `50` | 0 to 200 | Entries kept in memory for the panel (0: none). |
| `dnd_while_sharing` | bool | `false` | | Do not disturb while a screen capture runs (needs `privacy` and `notifications` in `modules`); a change you make meanwhile wins. |

`[[notifications.rules]]`: per app, the first match wins, **at most 32**.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `app` | string | required | 1 to 64 bytes after trimming, no control or invisible character | The app's whole name, any case. |
| `action` | `"mute"` or `"drop"` | absent | | `mute`: no bubble, kept in the history and counted unread; `drop`: ignored entirely (the sender is answered as usual, nothing stored). |
| `urgency` | `"low"`, `"normal"` or `"critical"` | absent | not with `drop` | Replaces the app's own urgency. |

A rule needs `action`, `urgency` or both. See [notifications](features/notifications.md).

### `[osd]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `timeout_ms` | integer (ms) | `1300` | 600 to 5000 | How long the pill stays after the last change. |
| `width` | integer (cells) | `32` | 24 to 60 | The pill's row. |
| `margin` | integer (px) | `48` | 0 to 400 | Distance above the output's bottom edge. |
| `backlight` | string | `""` | a plain device name (no `/`, at most 64 bytes) | A device in `backlight_dir`; `""`: the first one, in sorted order. |
| `backlight_dir` | absolute path | `"/sys/class/backlight"` | absolute | Where backlight devices are listed; read only, on `alpheus-launch --osd brightness` and when the quick panel opens. |
| `kinds` | list of `"volume"`, `"mic"`, `"brightness"`, `"bluetooth"`, `"dnd"`, `"profile"`, `"layout"`, `"track"` | `["volume", "mic", "brightness"]` | each once; `"dnd"` needs `"notifications"` in `modules` | Which pills show. Each kind brings the source it reads with `osd` in `modules`: `volume` and `mic` `pw-dump`, `bluetooth` BlueZ, `profile` power-profiles-daemon, `track` the MPRIS players, `layout` the compositor's keyboard layout (without the `keyboard` module); without `volume` and `mic` the OSD starts no `pw-dump`, without `brightness` the verb shows nothing. `layout` shows the layout's full name; `track` shows the new title while playing, on screen only, never logged. |

See [the on-screen display](features/osd.md).

### `[quick]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `glyph` | string | `"\u{F062E}"` | at most one character, not a control character | The `quick` module's button in the bar: its left click opens the whole panel, its right click the control center. Empty draws no button. |
| `step` | integer (percent) | `5` | 1 to 25 | Percent per ←/→ or wheel notch on a slider. |
| `keep_awake` | inline table `{ toggle, state }` | `{ toggle = [], state = "" }` | see below | The keep-awake row, and the control center's Keep awake tile (hidden with no `toggle`). |
| `night_light` | inline table `{ toggle, state }` | `{ toggle = [], state = "" }` | see below | The night light row. |
| `lock` | command | `["alpheus-lock"]` | non-blank program, no NUL | The Lock button and the ⏻ menu's entry; `[]` hides it. |
| `logout` | command | `[]` | same | Log out; empty by default, so it shows only once you set it. |
| `reboot` | command | `["systemctl", "reboot"]` | same | Reboot (asks once more). |
| `poweroff` | command | `["systemctl", "poweroff"]` | same | Power off (asks once more). |
| `wifi_more` | command | absent: the managed window on the network tool | same | `More…` in the Wi-Fi detail; set: run as given; `[]` hides it. |
| `vpn_more` | command | absent: the managed window on the connection editor | same | `More…` in the VPN detail; set: run as given; `[]` hides it. |
| `mixer` | command | absent: the managed window on the mixer (`[commands] mixer`) | same | `Mixer…` under the microphone; set: run as given; `[]` hides it. |
| `dnd_until` | string `HH:MM` | `"08:00"` | a local time 0:00 to 23:59 | The do-not-disturb detail's "Until" entry (tomorrow if already past). |
| `kbd_backlight` | bool | `true` | | The keyboard backlight row; still hidden without a `*::kbd_backlight` LED. `false`: nothing is read when the panel opens. |
| `kbd_backlight_dir` | absolute path | `"/sys/class/leds"` | absolute | Where LEDs are listed; read when the panel opens (and 150 ms after its command), never written. |
| `airplane` | bool | `true` | | The airplane mode row; still hidden without a Wi-Fi, Bluetooth or WWAN radio. `false`: nothing is read when the panel opens. |
| `rfkill_dir` | absolute path | `"/sys/class/rfkill"` | absolute | Where rfkill switches are listed; read when the panel opens (and 300 ms after a radio command), never written. |

A toggle's `toggle` is a command run as given (`[]` hides the row); its `state` is `""` (unknown,
the row shows `·`), `"file:<path>"` (on while the file exists; the path starts with `/`, `~/` or
`$XDG_RUNTIME_DIR/`) or `"process:<name>"` (on while a process with that name runs; 1 to 15 bytes,
no `/`). A `state` without a `toggle` is refused. A row whose tool, device or command is missing
does not show. Nothing in `[quick]` handles sleep or screen-off. Reboot and power off ask once more;
the ⏻ menu, the quick panel and the control center's Power tab share `lock`, `logout`, `reboot` and
`poweroff` (the control center reads them from this file, once at its start; `[]` hides the button
there too, and a blank program or a NUL refuses the file there as in the bar). See
[the quick settings panel](features/quick-settings.md) and [the power menu](features/power.md).

### `[power]`

The ⏻ menu's own rows. Absent, the menu shows `[quick]`'s four session rows as before.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `countdown` | integer (seconds) | `0` | 0 to 30 | Seconds counted after the confirming activation of a row that asks (Reboot, Power off, a `confirm` row) before it runs; 0 is off. Esc, any key but Enter and Space, another row, or closing the menu cancels it; the quick panel's session row counts down the same way. |
| `builtins` | bool | `true` | | `false` hides the four fixed rows (Lock, Log out, Reboot, Power off) from the ⏻ menu and from the quick panel's session row; your `[[power.entry]]` rows stay in the menu only. |

`[[power.entry]]`: a row of your own, after the fixed ones in file order, **at most 8**.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `name` | string | required | 1 to 24 characters, not blank, no control character | The row's label. |
| `icon` | string | absent (`•`) | exactly one character | The row's glyph. |
| `run` | command | required | not empty, non-blank program, no NUL, no sleep word | Run as given, never through a shell, never waited for. |
| `confirm` | bool | `false` | | The row asks first, as Reboot and Power off do: a second activation 0.4 s to 3 s later runs it. |
| `countdown` | integer (seconds) | absent | 0 to 30 | This row's own countdown, over the global one, whether it asks or not (a row that does not ask counts from its activation); 0 turns it off for the row. |

A `run` holding `suspend`, `hibernate`, `hybrid-sleep`, `dpms`, niri's `power-off-monitors` or
`wlopm` anywhere in any argument, in any case, makes `bar.toml` invalid: alpheus never handles sleep
or the screens' power. The check reads the stem `dpm`, so any argument containing it is refused, a
path such as `~/dpm-notes/quit` too; the message then says `an argument of run contains "dpm"`.
Sway's `output … power off` is not refused (its words are too common to spot); keep such a row out
of `[power]` yourself. The ⏻ button and `alpheus-launch --power` exist when any row does, fixed or
yours. A message about a row names it by its position (`power.entry 2: …`) and the word found,
never by its name or command, and so does the log (`power: entry 2`). See [the power
menu](features/power.md).

### `[timer]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `countdown` | integer (minutes) | `10` | 1 to 180 | The popup's Timer row at start. |
| `work` | integer (minutes) | `25` | 1 to 180 | Pomodoro work length. |
| `short_break` | integer (minutes) | `5` | 1 to 180 | Pomodoro short break. |
| `long_break` | integer (minutes) | `15` | 1 to 180 | Pomodoro long break. |
| `rounds` | integer | `4` | 1 to 12 | Work sessions before the long break. |
| `sound` | command | `[]` | non-blank program, no NUL | Run at each end (not under do-not-disturb), for example `["pw-play", "/path/bell.oga"]`; `[]`: none. |
| `idle` | `"glyph"` or `"hidden"` | `"glyph"` | | The chip when nothing runs: a dim glyph, or nothing drawn. |
| `proc_dir` | absolute path | `"/proc"` | absolute | Where the scheduled shutdown lists processes to tell a locked session (a screen locker running). Only a test changes it. |

See [the focus timer](features/timer.md).

### `[keyboard]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `short` | bool | `true` | | The layout's short name: the 2 or 3 ASCII letters in its parentheses (`English (US)` → `us`), else its first two characters, lower case; `false`: the full name as the compositor gives it. |
| `show_mode` | bool | `true` | | The compositor's bind mode after the layout, in the accent, when it is not `default`. |

Read only with `keyboard` in `modules`. See [the keyboard module](features/keyboard.md).

### `[displays]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `auto` | bool | `true` | | Apply the `displays.toml` profile whose screens are exactly the connected ones, 500 ms after they change; `false` keeps the Displays tab and drops the hotplug behaviour. |
| `drm_dir` | absolute path | `"/sys/class/drm"` | absolute | Where DRM connectors are listed: a card driven by `evdi` marks a DisplayLink screen (120 Hz cap). Read, never watched. |

See [displays](features/displays.md) and [`displays.toml`](#displaystoml).

### `[clipboard]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `enabled` | bool | `false` | | `true`: follow the Wayland clipboard (data-control) and keep a text history in memory, 50 entries of at most 4,096 bytes, never on disk, never a copy with a password-manager hint. Read at start. |

The history is opened with `alpheus-launch --clipboard` or the `"` prefix; [Clipboard history](features/clipboard.md)
says more.

### `[shield]`

Shield mode: with none of `flag`, `on` and `off` set, no Shield exists anywhere (no watch, glyph or
row; every `--shield` verb exits 2). **Configured** means `flag`, `on` and `off` are all set. Read
at start.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `flag` | absolute path | `""` | absolute, a file (no trailing `/`), no NUL | The mode is on while this file exists; keep it in a directory of its own, not alpheus's config directory. |
| `on` | command | `[]` | non-blank program, no NUL | Switches the mode on; its program asks for authorization itself. |
| `off` | command | `[]` | same | Switches it off. |
| `allow` | command | `[]` | exactly one `{id}` element, whole | Allows a blocked USB device; `{id}` is replaced once, as a whole element. Absent: the blocked devices are listed only. |
| `blocked` | command | `["usbguard", "list-devices", "--blocked"]` | same program rules | Prints USBGuard's blocked-device lines; `[]`: no device list. |
| `on_text` | string | `"Protections for public networks are on."` | at most 256 bytes, no control or format character | The "on" notice's body. |
| `off_text` | string | `"Back to the usual settings."` | same | The "off" notice's body. |

See [Shield mode](features/shield.md).

### `[auto]`

Automatic behaviours of the desktop. Every key is absent by default, and an absent key costs nothing:
no source, watch, timer or wake-up. Read at start. A wrong value is an error naming the key. What
alpheus did is kept in memory only, and what you did by hand is never undone.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `power_saver` | integer | absent | 5 to 50 | On battery and at or under this percent, once: the `power-saver` profile and a dimmer screen; restored when the charger comes back. The bubble that says so needs the notifications server to be running already (the `notifications` module); the key does not start it. |
| `shield` | inline table | absent | needs a configured `[shield]` | `{ trusted_wifi = ["Home", …] }`: Shield turns on when the Wi-Fi is not in the list, and off again on a trusted Wi-Fi or Ethernet, only if alpheus turned it on (names compared exactly, case included; the list may be empty). |
| `headset_pause` | boolean | absent (`false`) | | Pause the players when a Bluetooth headset disconnects, resume within 10 minutes of its return. |
| `night_light` | inline table | absent | not together with `[quick] night_light` | Warm the screen at night through the compositor's gamma. Keys, all optional: `latitude`, `longitude` (both or neither; -90 to 90, -180 to 180; sunset and sunrise), or `from`, `to` (`HH:MM`, default `"21:00"` and `"07:00"`; they must differ, a night under an hour is allowed), not both; `temperature` in kelvin, 1000 to 6499, default 4000. `night_light = {}` is the defaults. A ramp lasts 30 minutes. |

See [Automatic behaviours](features/auto.md).

### `[network]`

The captive portal ([the network's extras](features/network.md)). Read at start. A wrong value is an error naming the key.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `portal` | command | `["xdg-open"]` | non-blank program, no NUL; `[]` turns it off | What opens the login page: this argv with the URL appended as the last argument (`["firefox", "--new-window"]` works). `[]`: no `Wi-Fi login needed` bubble and no `Log in…` row in the Wi-Fi detail (the tooltip's `login needed` stays). The bubble needs the notifications server to be running already; nothing opens without a click. |

### `[captures]`

Screenshots and recordings, driven by `alpheus-launch --capture` and the Tools menu's Captures category. Read at start. The copy command is `launcher.toml`'s `copy`.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `dir` | path (~/ allowed) | `""` | absolute or `~/…`, no NUL | Where `area-save` writes `%Y%m%d-%H%M%S.png`. Empty: `$XDG_PICTURES_DIR/screenshots` (else the pictures entry of `user-dirs.dirs`), else `~/Pictures/screenshots`. |
| `annotate` | command | `["satty", "--filename", "{file}", "--output-filename", "{out}", "--early-exit", "--copy-command", "cat >/dev/null", "--save-after-copy", "--disable-notifications"]` | non-blank program, no NUL; `{file}` and `{out}` once each, whole arguments, not the program; `[]` turns it off | The annotation tool of `--capture annotate`: `{file}` is the area's private PNG, `{out}` the private PNG it writes back, which alpheus copies (exit 0 with nothing written: a silent cancel; another exit: critical). The default flags make satty's own copy a save to `{out}` (its copy command reads the image and throws it away: a command that does not read its input breaks satty's pipe and nothing is saved), so only alpheus copies. |
| `ocr` | command | `["tesseract", "{file}", "-", "-l", "eng"]` | same rules; `{file}` once, no `{out}` | The text recognizer of `--capture ocr`: its standard output, trimmed, is copied as text (empty: a silent cancel; another exit than 0, or more than 256 KiB: critical). |
| `record` | command | `["wf-recorder", "-g", "{geometry}", "-f", "{out}"]` | same rules; `{out}` once, `{geometry}` at most once, no `{file}` | The recorder of `--capture record` and `record-area`: `{geometry}` is `x,y wxh` in the compositor's logical pixels (the whole focused output for `record`, the area for `record-area`), `{out}` a free `screenrecord-%Y%m%d-%H%M%S.mp4` in `$XDG_VIDEOS_DIR` (else `user-dirs.dirs`, else `~/Videos`). `--capture stop` sends SIGINT to its process group; exit 0 with a non-empty file is saved. The recorder must stay in that group (no `setsid`): a program that leaves it gets the signal alone, without what it started. Without `{geometry}` the area is not passed: `record-area` records whatever the tool picks (wf-recorder with several outputs and neither `-g` nor `-o` asks which output on its standard input, which is `/dev/null`). |
| `pick_format` | string | `"{hex}"` | at least one placeholder, only `{r}`, `{g}`, `{b}`, `{hex}` between braces, no control character, at most 256 bytes | The colour picker's copied text: `{r}`, `{g}`, `{b}` are 0 to 255, `{hex}` is `#RRGGBB` in upper case. Any other `{…}` is refused, so the text cannot hold a literal brace pair. |

### `[voice]` (removed)

The voice feature (read aloud and dictation) was removed. A `[voice]` section (or a `voice = { … }`
key) left in `bar.toml` is ignored, whatever it holds, and the rest of the file is kept and applied:
this is the one exception to "an unknown key discards the whole file", so a bar does not lose its
settings to a removed feature. One error is still reported, in the log (`bar.toml: the voice feature
was removed: delete the [voice] section, line N`) and in the bubble of a wrong file, under the title
`bar.toml: a section is ignored` instead of `bar.toml ignored, defaults in use`. Delete the section
to end the message. Any other unknown section (`[voices]`) is an error of the whole file as before,
and a real error elsewhere in the file still discards it, `[voice]` or not. A
`voice.max_seconds` saved in the settings file is counted with the unknown keys and ignored. See
"Voice was removed" in [decisions.md](decisions.md).

### `[hooks]`

A command per event, its data in `ALPHEUS_*` variables (never as arguments). Absent or `[]`: no
hook; with none set, nothing runs. Each value is a command with a non-blank program and no NUL.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `started` | command | `[]` | Once, when the daemon has started its sources. |
| `theme_mode` | command | `[]` | The mode in effect changes. |
| `dnd` | command | `[]` | Do-not-disturb turns on or off. |
| `battery_charge` | command | `[]` | The laptop battery's charge state changes. |
| `battery_level` | command | `[]` | The battery's whole percentage changes. |
| `power_profile` | command | `[]` | The power profile changes. |
| `network` | command | `[]` | The primary connection goes online or offline, or changes kind. |
| `vpn` | command | `[]` | A VPN becomes active, or the last one goes. |
| `bluetooth` | command | `[]` | The adapter powers on or off, or a device connects or disconnects. |
| `privacy` | command | `[]` | The microphone, camera or screen indicator turns on or off. |
| `shield` | command | `[]` | Shield mode turns on or off. |
| `failed_units` | command | `[]` | The failed-units total changes. |
| `displays` | command | `[]` | A `displays.toml` profile was applied on hotplug. |

The variables each event sets, the modules each needs in `modules`, the rate limit and the other
rules are in [event hooks](features/hooks.md).

### `[[custom]]`

Push-driven custom slots drawn by the opt-in `custom` module and updated with
`alpheus-launch --custom <id> …` (never polled by the daemon). **At most 8.**

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `id` | string | required | 1 to 24 lowercase ASCII letters, digits, `-` or `_`, unique | The slot's identifier for `--custom <id>`. |
| `ttl` | integer (seconds) | `0` | 0 to 86400 | Automatic clear after this many seconds; `0` never expires. Overridable per push with `--ttl`. |
| `left`, `middle`, `right`, `wheel_up`, `wheel_down` | command | `[]` | non-blank program when set | Run as given (never through a shell) when that pointer button or wheel notch lands on this slot; `{output}` is replaced by the bar's connector name. |

### Example

The default values, with the optional keys commented out (every key is optional; the example is
valid as written):

```toml
# bar.toml — default values
modules = ["launcher", "workspaces", "window", "clock", "tray", "media", "timer", "privacy", "failed",
           "peripherals", "bluetooth", "vpn", "shield", "resources", "network", "volume", "battery",
           "notifications", "osd", "quick", "displays", "power"]
height = 22
tooltips = true      # a one-line tooltip after ½ s of hovering, modules and tray; false: no hover timer at all

[font]
family = "JetBrainsMono Nerd Font Mono"
size = 14.0
fallback = ["DejaVu Sans Mono"]  # for symbols the font lacks (✳ ◐…); setting the key replaces this default, [] disables it

[clock]
format = "%H:%M"
date = "%a %e %b"   # empty = no date
calendar = true     # a left click on the clock opens the month
week_numbers = false  # ISO week numbers in the calendar

[workspaces]
command = ["alpheus-wm", "workspace", "{workspace}", "{output}"]

[actions]
# open_tab = ["alpheus-toggle", "{tab}"] # a click on volume, network, Bluetooth, battery or failed; absent or []: the managed window; {tab} becomes sound, network, bluetooth, home or diagnostics
resources = ["foot", "-e", "btop"]       # a right click on the resources module, and the popup's Monitor… row (a left click opens the popup)
# {tab} is "sound" for volume, "network" for network, "bluetooth" for Bluetooth, "home" for battery and "diagnostics" for failed; no other module runs open_tab.
# With the quick panel (`quick` in modules) a left click on volume, network, Bluetooth, Shield or the battery opens the panel instead, and open_tab runs on the right click.

# [bindings.volume]       # one table per module; a button left out keeps today's behaviour
# right = ["pavucontrol"] # left, middle, right, wheel_up, wheel_down: an argv ({tab}, {output} replaced) or a verb
# wheel_up = "none"       # verbs: none, popup, quick, open_tab, launcher, dnd, mute

[resources]
interval = 2         # seconds between two readings of /proc (1 to 60)
sensor = ""          # an hwmon name or a thermal zone type; "": automatic
show = ["cpu", "memory", "temperature"]   # in this order; also "net", "disk" (disk_mounts, else $HOME's filesystem; statvfs on the event loop), "gpu"
gpu_sensor = ""      # a GPU hwmon name (amdgpu, nouveau, i915, xe, nvidia), also the card's driver for usage; "": automatic. A discrete GPU's hwmon can wake it on a hybrid laptop: name the iGPU's driver
gpu_metric = "auto"  # "auto" | "usage" | "temp" | "both": auto shows usage when a card offers it (amdgpu, i915, xe), else the temperature; NVIDIA proprietary shows nothing
net_interface = ""   # the interface "net" follows (wlan0, enp3s0…); "": the IPv4 default route's
disk_mounts = []     # up to 4 absolute paths "disk" measures, in order; []: $HOME's filesystem; a path on a network filesystem (nfs, cifs, sshfs…) or an automount shows —
disk_interval = 15   # seconds between disk readings, 1 to 300; the last figures repeat in between

[battery]
peripherals = "always"   # "always" | "low" | "never": peripherals with a real percentage
coarse = "low"           # "always" | "low" | "never": peripherals with only a coarse level
warn = [20, 10, 5]       # a notification when the battery, discharging, crosses one (1 to 99); the lowest is critical; []: none

[tray]
passive = "dim"     # "dim" | "show" | "hide": items that say they are idle

[tray.icons]        # glyph overrides, keyed like the built-in table (id, icon name, title, process)
# keepassxc = "󰌋"

[media]
title_max = 30            # cells of the title in the bar (8 to 80)
ignore = ["kdeconnect"]   # bus-name substrings never queried; playerctld is always ignored

[privacy]
ignore = []               # app names (whole name, any case) never shown; an indicator left with no name and nothing unnamed goes off
# dev_dir = "/dev"        # where video devices are listed (watched, never opened)
# proc_dir = "/proc"      # where processes are listed (the camera scan)

[failed]                                     # the failed-units count (the `failed` module)
user_units = true    # also count the user manager's failed units (the session bus); false: that bus is never touched
subscribe = true     # true (default): call Subscribe() on each manager so a change arrives at once; false: read at start, on resume, on a refresh and piggybacked (at most once a minute)
notify = false       # one notification when the total rises (needs "notifications" in modules); re-armed at 0

[notifications]
timeout = 5          # seconds, when the app leaves it to the server
timeout_min = 2      # an app's own timeout is kept within these
timeout_max = 20
max_visible = 4      # bubbles shown at once; more wait
width = 40           # cells (24 to 80)
history = 50         # entries kept in memory (0 to 200)
dnd_while_sharing = false   # true: do not disturb while a screen is shared (needs "privacy" and "notifications" in modules)

# Per app, the first match wins, at most 32. The app name is the whole name, any case.
# [[notifications.rules]]
# app = "Chatty"
# action = "mute"      # "mute": no bubble, kept in the history and counted; "drop": ignored entirely
# urgency = "low"      # "low" | "normal" | "critical": replaces the app's own (not with "drop")

[osd]
timeout_ms = 1300    # how long the pill stays after the last change (600 to 5000)
width = 32           # cells of its row (24 to 60)
margin = 48          # px above the bottom edge (0 to 400)
backlight = ""       # a device in backlight_dir; "": the first one, in sorted order
backlight_dir = "/sys/class/backlight"   # read only: on `alpheus-launch --osd brightness` and when the quick panel opens
kinds = ["volume", "mic", "brightness"]  # also "bluetooth", "dnd" (needs "notifications"), "profile", "layout", "track"; each brings its source

[quick]
step = 5                                   # % per ←/→ or wheel notch on a slider (1 to 25)
keep_awake = { toggle = [], state = "" }   # toggle: a command, run as given; [] hides the row
night_light = { toggle = [], state = "" }  # state: "", "file:<path>" (on while it exists) or "process:<name>" (on while it runs)
lock = ["alpheus-lock"]                    # session buttons and the ⏻ menu's entries, run as given; [] hides one
logout = []
reboot = ["systemctl", "reboot"]           # reboot and power off ask once more
poweroff = ["systemctl", "poweroff"]
# wifi_more = ["foot", "-e", "nmtui"]      # More… in the Wi-Fi detail; absent (the default): the managed window on the network tool; [] hides it
# vpn_more = ["foot", "-e", "nmtui-edit"]  # More… in the VPN detail; absent (the default): the managed window on the connection editor; [] hides it
# mixer = ["foot", "-e", "wiremix"]        # Mixer… under the microphone; absent (the default): the managed window on the mixer; [] hides it
dnd_until = "08:00"                         # the do-not-disturb detail's "Until" entry, HH:MM (local time, tomorrow if past)
kbd_backlight = true                        # the keyboard backlight row (hidden without a *::kbd_backlight LED); false: nothing read
kbd_backlight_dir = "/sys/class/leds"       # where LEDs are listed (absolute); read when the panel opens, never written
airplane = true                             # the airplane mode row (hidden without a Wi-Fi, Bluetooth or WWAN radio); false: nothing read
rfkill_dir = "/sys/class/rfkill"            # where rfkill switches are listed (absolute); read when the panel opens, never written

[power]
countdown = 0        # seconds counted after a confirming activation (0 to 30); 0: off
builtins = true      # false hides the four [quick] rows from the ⏻ menu and the quick panel
# [[power.entry]]    # a row of your own after the fixed ones, at most 8; never suspend, hibernate, hybrid-sleep, dpms, power-off-monitors or wlopm
# name = "Quit session"            # 1 to 24 characters
# icon = "•"                       # one character; absent: •
# run = ["my-session-quit"]        # argv, run as given, never through a shell
# confirm = false                  # true: asks first, a second activation 0.4 s to 3 s later runs it

[timer]
countdown = 10       # minutes, the popup's Timer row at start (1 to 180)
work = 25            # Pomodoro, minutes (1 to 180)
short_break = 5
long_break = 15
rounds = 4           # work sessions before the long break (1 to 12)
sound = []           # an argv run at each end (not under do-not-disturb), e.g. ["pw-play", "/path/bell.oga"]; [] none
idle = "glyph"       # "glyph" | "hidden": the chip when nothing runs
proc_dir = "/proc"     # where the scheduled shutdown looks for a screen locker

[keyboard]           # with "keyboard" in modules (not in the default list)
short = true         # "English (US)" -> "us"; false: the full name
show_mode = true     # the bind mode after the layout when it is not "default"

[displays]
auto = true                          # apply the displays.toml profile that matches the connected screens, 500 ms after they change
# drm_dir = "/sys/class/drm"         # where connectors are listed: a card driven by evdi marks a DisplayLink screen (120 Hz cap)

[clipboard]
enabled = false           # true: follow the clipboard and keep a text history in memory (50 x 4 KiB, never a copy with a password-manager hint); read at start

# [[custom]]              # with "custom" in modules (not in the default list); at most 8 push-driven slots
# id = "weather"          # 1 to 24 lowercase ASCII letters, digits, '-' or '_'; updated via `alpheus-launch --custom weather …`
# ttl = 1800              # optional expiry in seconds (0 to 86400; 0 never expires)
# left = ["foot", "-e", "show-weather"]

# [captures]              # screenshots and recordings (see the table above); read at start
# dir = ""                # empty: $XDG_PICTURES_DIR/screenshots, else ~/Pictures/screenshots
# annotate = ["satty", "--filename", "{file}", "--output-filename", "{out}", "--early-exit", "--copy-command", "cat >/dev/null", "--save-after-copy", "--disable-notifications"]   # [] turns it off
# ocr = ["tesseract", "{file}", "-", "-l", "eng"]          # its standard output is copied; [] turns it off
# record = ["wf-recorder", "-g", "{geometry}", "-f", "{out}"]   # stopped by SIGINT to its group; [] turns it off
# pick_format = "{hex}"   # the colour picker's text: {r}, {g}, {b}, {hex}
# [shield]                # Shield mode: none set, no Shield anywhere; read at start (restart the daemon after a change)
# flag = "/var/lib/shield/on"      # absolute: the mode is on while this file exists (not in alpheus's config directory)
# on = ["pkexec", "/usr/local/bin/shield-root", "on"]     # argv, run as given; their program asks for authorization itself
# off = ["pkexec", "/usr/local/bin/shield-root", "off"]
# allow = ["pkexec", "/usr/local/bin/shield-root", "allow", "{id}"]   # {id}: one whole element, once; absent: devices are listed only
# blocked = ["usbguard", "list-devices", "--blocked"]   # the default; []: no device list
# on_text = "Protections for public networks are on."     # the notices' bodies, one line, 256 bytes at most
# off_text = "Back to the usual settings."

[hooks]            # a command per event, its data in ALPHEUS_* variables (see features/hooks.md); none set: nothing runs
# started = ["notify-send", "alpheus up"]   # an argv, run as given (no ~ or $VAR expansion); [] or absent: no hook
# theme_mode = []                           # also dnd, battery_charge, battery_level, power_profile, network, vpn, bluetooth, privacy, shield, failed_units, displays
```

An unknown module name in `modules` is an error that makes the whole `bar.toml` fall back to its
defaults (one warning in the log), like any other invalid key.

## `launcher.toml`

Read at each open of the launcher (nothing kept while it is closed). Unknown keys make the file
invalid. `terminal`, `terminal_hold` and `focus` are separate commands; switching terminal means
setting both of the first two. A command is a list `[program, argument, …]`: a blank program or a
NUL refuses the file, with the line. `terminal`, `terminal_hold`, `focus`, an entry's `run` and a
source's `list` and `run` must not be empty; `copy`, `open`, `type`, `tools.reload`,
`tools.builtin.usb_reset`, an entry's `state` and `choices_cmd` and `[wallpaper] then` are turned
off by `[]`.

### Top level

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `terminal` | command | `["foot", "-e"]` | non-empty, non-blank program | Runs `Terminal=true` apps, plain. |
| `terminal_hold` | command | `["foot", "--hold", "-e"]` | non-empty, non-blank program | A command or typed shell text on Enter: the terminal stays open to read the output (`Ctrl+Enter` runs detached instead). |
| `rows` | integer | `10` | 3 to 30 | The most results listed. It no longer sizes the box: every launcher mode opens in the command panel's box (about 106 cells wide, at most 90 % × 80 % of the output; a menu with one mode a line shorter), and `rows` caps how many results it lists. |
| `history` | integer | `200` | 0 to 1000 | Entries kept; 0: no history file (never read, never written). |
| `proc_dir` | absolute path | `"/proc"` | absolute | A testing seam for the kill list (`alpheus-launch --kill`): it decides only which pids are listed (a folder of links to `/proc/<pid>` narrows the list). Start times, ancestors and signals always use the real `/proc`. Leave it alone: the headless tests point it at a folder of their own so that they can never list a real process. |
| `focus` | command | `["alpheus-wm", "focus-window", "{window}"]` | non-empty, non-blank program that does not contain `{window}`; some element must contain `{window}` | Run to focus a window; `{window}` is `address:0x…` on Hyprland, `id:N` elsewhere. `alpheus-wm` is a script alpheus ships (Sway and Mango run, Hyprland and niri unverified), see [compositors.md](compositors.md#external-commands). |
| `copy` | command | `["wl-copy"]` | non-blank program when set | The calculator's Enter, the emoji copy, the notepad's Ctrl+C/X, and a file's Copy path and Copy name: the text on its standard input, never its argv; `[]` hides the action. |
| `search` | string (URL) | `"https://duckduckgo.com/?q={query}"` | `""`, or `<scheme>://…` holding `{query}` | The `?` prefix's default URL; `{query}` is percent-encoded; `""` turns the default search off (keeping `?` on only if `[search_shortcuts]` is non-empty). |
| `open` | command | `["xdg-open"]` | non-blank program when set | Opens that URL (appended as the last argument), and a recent file or folder (its path, the last argument); `[]` turns `?` off and hides a file's Open and the folder fallback of Open folder. |
| `type` | command | `[]` | non-blank program when set | Shift+Enter on a `:` symbol: the box closes, then the program is started with the symbol on its standard input (`["wtype", "-"]`). It works where the compositor offers virtual-keyboard (Mango, Sway), not on GNOME or KWin; there, leave it empty and Shift+Enter copies like Enter. Some Electron apps mishandle wtype's keymap: copy (Enter) remains. If the first characters are lost, give wtype a delay in the argv (`["wtype", "-s", "50", "-"]`): the daemon arms no timer. `[]` types nothing. |
| `skin_tone` | string | `"none"` | `none`, `light`, `medium-light`, `medium`, `medium-dark` or `dark` | The tone applied at copy or type time to a symbol that takes one (a hand, a person); two-person sequences stay neutral, and the history keeps the neutral symbol. |
| `recent_files` | integer | `500` | 0 to 2000 | Recent files and folders kept, newest first, read from GTK's `recently-used.xbel` at each open of the app launcher (nothing between opens). `0` turns the files off entirely: no read, no Files tab, no `~` jump, no file row. |
| `query_history` | integer | `0` | 0 to 200 | Searches kept for `Ctrl+R`, in `$XDG_STATE_HOME/alpheus/launcher-queries` (mode 0600). `0` (the default) is off: the file is never opened, read or written. Turning it back to `0` does not delete a file written earlier: it stays on disk unread, and you remove it by hand to forget it. |

The `?`, `:`, `$` and `"` prefixes of Mod+Space's All mode are fixed (`:` and `$` are always
claimed); [the launcher page](features/launcher.md) says what each does.

### `[prefixes]`

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `commands` | string | `">"` | non-empty, no leading whitespace | Switches to the `$PATH` commands mode. |
| `windows` | string | `"w "` | non-empty, no leading whitespace | Switches to the windows mode. |
| `tools` | string | `"/"` | may be empty (off); no leading whitespace | Jumps into the Tools menu (it swallows a path-like query); `""` turns it off. |
| `files` | string | `"~"` | may be empty (off); no leading whitespace | Jumps into the Files mode (the recent files); `""` turns it off. |

No prefix may be a prefix of another (equal included). A `tools` or `files` the file never sets that
clashes with your `commands` or `windows` (or `files` with `tools`) is turned off with a note in the
log; one the file sets is refused. With `recent_files = 0` the `files` prefix does nothing.

### `[search_shortcuts]`

Named URL templates matched by the first word of a `?` query (`?docs serde`). Empty by default
(`{}`). **At most 64 entries.**

| Part | Type | Bounds | Meaning |
|---|---|---|---|
| key | string | 1 to 24 lowercase ASCII letters, digits, `-` or `_` | The shortcut word typed after `?` (matched case-insensitively when followed by whitespace and a query). |
| value | string (URL) | `<scheme>://…` holding `{query}` | The URL opened through `open`; `{query}` is percent-encoded. |

```toml
[search_shortcuts]
docs = "https://docs.example.org/?q={query}"
pkg = "https://pkg.example.org/search?q={query}"
```

### `[[file_actions]]`

Programs run on the selected recent file, listed in the `Ctrl+K` action list after the built-in actions
and bound to `Alt+1` to `Alt+9` in this order (by the key's position, so on any layout). **At most 9.**

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `name` | string | required | 1 to 32 characters, unique | The action's label in the list. |
| `run` | command | required | non-blank program that is no placeholder; at least one of `{path}`, `{uri}`, `{name}`, `{dir}` as a whole element | Run on the file, with no shell, in a systemd scope like an app. Each placeholder, only as a whole element, becomes exactly one argument: the absolute path, its `file://` URI, the file name, the folder. |

A placeholder inside a longer argument (`--to={path}`) is not replaced and, with no whole-element
placeholder at all, the entry is refused. `{name}` and `{path}` can begin with `-` (a file called `-rf`),
so when the program reads options, put `--` before them: `run = ["rm-safe", "--", "{path}"]`.
[The launcher page](features/launcher.md) describes the list in use.

```toml
[[file_actions]]
name = "Send to phone"
run = ["kdeconnect-cli", "--share", "{path}", "-n", "phone"]
```

### `[[sources]]`

Menu scripts whose lines the launcher searches next to the apps. **At most 8.**

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `name` | string | required | 1 to 32 characters, not blank, unique, no control character or U+FFFD | The source's name (in logs and the history key). |
| `list` | command | required | non-empty, non-blank program | Run once per open on the scan thread, after the apps: 1 s at most, 2,000 lines, 256 KiB. |
| `run` | command | required | non-blank program without `{line}`; `{line}` exactly once, as a whole element | Run when an entry is chosen; `{line}` becomes the cleaned line, as one argument, never through a shell. |

A line longer than 512 bytes once cleaned is skipped. [The launcher page](features/launcher.md) describes command sources in use.

```toml
[[sources]]
name = "Tools"                     # 1 to 32 characters, unique, no control character (logs, history)
list = ["my-menu", "--list"]       # argv, no shell
run  = ["my-menu", "{line}"]       # "{line}": the chosen line, as one argument
```

### `[tools]`, `[[tools.category]]`, `[[tools.entry]]`

The Tools menu (`alpheus-launch --tools`); see [the Tools menu](features/tools-menu.md). Past a
bound the first ones are kept, with one log line of counts.

| Key of `[tools]` | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `builtins` | bool | `true` | | `false`: no built-in entry. |
| `hide` | list of ids | `[]` | | Built-in ids never shown (`"tab.power"`, `"quick.shield"`…); an unknown one is logged and ignored. |
| `root` | list of ids | `[]` | | Built-in ids also listed at the root, first, in this order (`"keep_awake"`): the command panel's Pinned section. |
| `panel` | bool | `true` | | `false`: Super+X opens on the category list instead of the command panel, with no letters. |
| `keys` | table of id to letter | `{}` | each letter one lowercase ASCII letter, `a` to `z` | The letter that runs a built-in from the command panel, for example `{ "quick.wifi" = "w" }`; an unknown id is logged and ignored. |
| `reload` | command | `[]` | non-blank program | The "Reload the bar" built-in's command, for example `["my-reload"]`; `[]`: the daemon starts itself again in place, reading `bar.toml` anew (`[tools] hide = ["reload"]` hides the row). |
| `binds_files` | list of paths (~/ allowed) | `[]` | at most 8, none blank, no control character, each absolute or starting with `~/` | The files the Keybindings level reads (each with the files it includes), a leading `~/` being your home folder; `[]`: the compositor's own config (Mango `mango/config.conf`, Sway `sway/config` else `/etc/sway/config`, Hyprland `hypr/hyprland.conf`, niri `niri/config.kdl` else `/etc/niri/config.kdl`, under `$XDG_CONFIG_HOME` else `~/.config`). Read only, when the level opens. |

`[tools.builtin]`:

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `usb_reset` | command | `["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"]` | non-blank program | The "Reset USB (xHCI)" built-in's command, run in `terminal_hold` after a second Enter (so `sudo` can ask there; alpheus never runs as root); `[]` hides the entry. |

`[[tools.category]]`, **at most 16**:

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `name` | string | required | 1 to 48 characters, unique, no `/`, no control character | May be a built-in category's name (`Quick settings` 10, `Control center` 20, `Utilities` 30, `Captures` 40, `Diagnostics` 70, `System` 80, `Session` 90): it then restyles it, its `icon` and `order` replacing the built-in ones. |
| `icon` | one character | a generic folder glyph | exactly 1 character | The row's glyph. |
| `order` | integer | `50` | 0 to 1000 | Root rows sort by `order`, then name. |

`[[tools.entry]]`, **at most 128**:

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `name` | string | required | 1 to 48 characters, no `/`, unique within its category | The entry's name. |
| `category` | string | the root | a `[[tools.category]]` or a built-in category | Where the entry lives. |
| `icon` | one character | none | exactly 1 character | The row's glyph. |
| `order` | integer | `50` | 0 to 1000 | Sort order among its siblings. |
| `run` | command | required | non-blank program; with choices, `{choice}` exactly once as a whole element (not the program); without choices, no `{choice}`; with `ask`, `{text}` exactly once as a whole element (not the program), and without `ask`, no `{text}`; `{text}` never in `state` or `choices_cmd` | What the entry runs (no shell). |
| `terminal` | bool | `false` | not with `hold` | `true`: the launcher's `terminal` is put in front. |
| `hold` | bool | `false` | not with `terminal` | `true`: `terminal_hold` instead (the output stays readable). |
| `confirm` | bool | `false` | not with `ask` | `true`: the first Enter asks `Name? ⏎`, a second one 0.4 s to 3 s later runs it. |
| `key` | one letter | none | one lowercase ASCII letter, `a` to `z` | The letter that runs the entry from the command panel. |
| `description` | string | none (the category's name shows) | 1 to 80 characters, not blank, no control character | One line on what the entry does, shown under its name in the command panel. |
| `ask` | string | none | 1 to 48 characters, not blank; `run` must hold `{text}` | A label: the entry asks for a text (after its choice, if it has choices) and runs with it as the one element `{text}`. Never logged, never kept in the history. |
| `state` | command | `[]` | not with choices; read for at most 16 entries | Run when the box opens: exit 0 shows the switch on, any other exit off; a hung one is killed at 1 s. |
| `choices` | list of strings | `[]` | at most 32, each 1 to 64 characters; not with `choices_cmd` | Fixed choices for `{choice}`. |
| `choices_cmd` | command | `[]` | non-blank program; not with `choices` | A command whose output lines are the choices, run when the entry is opened (1 s, 2,000 lines, 256 KiB). |

Names, commands and lines are never logged: a message names an entry by its position in the file.

```toml
# launcher.toml — default values
terminal = ["foot", "-e"]                        # Terminal=true apps, plain
terminal_hold = ["foot", "--hold", "-e"]         # a command or typed shell text on Enter: the terminal stays open
rows = 10                                        # most results listed (3 to 30)
history = 200                                    # entries kept (0 to 1000; 0: no history file)
recent_files = 500                               # recent files kept (0 to 2000; 0: files off entirely)
query_history = 0                                # searches kept for Ctrl+R (0 to 200; 0: off, the file is never read nor written)
proc_dir = "/proc"                               # testing seam: only narrows which pids the kill list shows; leave it
focus = ["alpheus-wm", "focus-window", "{window}"]   # run to focus a window; {window} is required (address:0x… on Hyprland, id:N elsewhere)
copy = ["wl-copy"]                               # the calculator's Enter, the emoji copy, the notepad's Ctrl+C/X: the text on its standard input; [] hides the action
search = "https://duckduckgo.com/?q={query}"    # the ? prefix's URL; {query} is required, percent-encoded; "" turns ? off
open = ["xdg-open"]                              # opens that URL (appended as the last argument); [] turns ? off
# type = ["wtype", "-"]                            # Shift+Enter on a : symbol types it after the box closes (needs virtual-keyboard: Mango, Sway); [] types nothing
skin_tone = "none"                               # none, light, medium-light, medium, medium-dark or dark: applied to hands and people at copy or type time

[prefixes]
commands = ">"       # non-empty, no leading space, neither a prefix of the other
windows = "w "
tools = "/"          # jumps into the Tools menu; "" turns it off
files = "~"          # jumps into the Files mode; "" turns it off

# [search_shortcuts] # at most 64; key 1..24 [a-z0-9_-], URL with <scheme>:// and {query}
# docs = "https://docs.example.org/?q={query}"

# [[file_actions]]   # at most 9, Alt+1 … Alt+9 in this order; a whole-element {path}, {uri}, {name} or {dir} is required
# name = "Send to phone"
# run = ["kdeconnect-cli", "--share", "{path}", "-n", "phone"]

[tools]              # the Tools menu (`alpheus-launch --tools`), see features/tools-menu.md
builtins = true      # false: no built-in entry
hide = []            # built-in ids never shown ("tab.power", "quick.shield", …); an unknown one is logged and ignored
root = []            # built-in ids also listed at the root, first, in this order ("keep_awake")
panel = true         # false: Super+X opens on the category list, with no letters
keys = {}            # built-in id to the letter that runs it from the panel, e.g. { "quick.wifi" = "w" }; an unknown id is logged and ignored
reload = []          # the "Reload the bar" built-in's argv, e.g. ["my-reload"]; []: the daemon restarts itself in place
binds_files = []     # the files Keybindings reads (at most 8, absolute or "~/…"); [] reads the compositor's own config

[tools.builtin]
usb_reset = ["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"]   # "Reset USB (xHCI)", in terminal_hold after a second Enter; [] hides it

# --- example, not a default: no category or entry exists unless you write one ---
[[tools.category]]   # at most 16
name = "Nix"         # 1 to 48 characters, unique; may be a built-in category's name (it then restyles it)
icon = "󰏖"           # one character; absent: a generic folder glyph
order = 50           # 0 to 1000, default 50; root rows sort by order, then name

[[tools.entry]]      # at most 128
name = "Update"      # 1 to 48 characters, unique within its category
category = "Nix"     # a [[tools.category]] or a built-in category; absent: at the root
icon = "󰚰"           # one character; absent: none
run = ["my-update", "--now"]   # argv, no shell; required
terminal = false     # true: `terminal` is put in front
hold = false         # true: `terminal_hold` instead (the output stays readable); not with `terminal`
confirm = false      # true: asks "Update? ⏎", runs on a second Enter 0.4 s to 3 s later
key = "u"            # one lowercase letter a to z: runs the entry from the command panel; default none
description = "Update the system now"   # 1 to 80 characters: one line under the name; absent: the category's name
# ask = "Host"       # instead of confirm: asks for a text (after the choice, if any); run then holds "{text}" once, as a whole element

[[tools.entry]]
name = "Generation"
category = "Nix"
run = ["my-switch", "{choice}"]      # with choices, `run` holds "{choice}" as a whole element
choices = ["boot", "test", "switch"] # at most 32 of 1 to 64 characters; or: choices_cmd = ["my-list"]

[[tools.entry]]
name = "Gaming mode"
run = ["my-gaming", "toggle"]
state = ["my-gaming", "status"]      # exit 0 = on (a switch is shown), else off; not with choices
```

### `[wallpaper]`

The wallpaper: alpheus draws it, one folder's images picked by name. All off by default: with `dir`
empty nothing is read, listed or drawn, and no surface exists. alpheus starts no setter.

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `dir` | path (~/ allowed) | `""` (feature absent) | absolute or `~/…`, no NUL | The folder; a leading `~/` is your home. Its images are listed by name: `png jpg jpeg` in any case, regular files and links to them, sorted, at most 2,000. With `dir` set, every output shows `color` from the start. |
| `color` | string | `"#000000"` | `#rrggbb` | The solid colour under the image (a transparent PNG shows it) or instead of it (nothing picked yet, or an image that cannot be drawn). Read again at each pick and at each `--wallpaper next`, repainted then; not watched. |
| `then` | command | `[]` | non-blank program that is not `{file}`; `{file}` at most once, as a whole element | Run after a successful set (matugen, so the bar's colours follow); `[]`: nothing. |
| `remember` | bool | `true` | | Keep the last choice's name in `$XDG_STATE_HOME/alpheus/wallpaper` and draw it again when the daemon starts. Off, nothing is written: `--wallpaper next` steps from the name the running daemon last drew. |

`set` and `restart` (the setter's command, until 0.4.x) are no longer accepted: a `launcher.toml`
that still holds one is refused like any unknown key, so the whole file falls back to the defaults,
with one log line naming the key and never its value. Remove them, and the line of your session
that starts a setter (swaybg, wbg, swww; in sway's config an `output * bg ...` line too): two
background layers would otherwise stack.

The file is not watched: removing `dir` while the daemon runs leaves the backdrops as they are until
it restarts.

A link in the folder may point to a file elsewhere: it is listed like the others, and its target is
drawn. A name holding a control or invisible formatting character (a right-to-left override, for
example) is not listed. File names, the folder and the commands are never logged. An image larger than
16384 x 16384 pixels or 64 MB decoded is refused, and so is a progressive JPEG whose coefficients
would pass 32 MB (counted with the file's chroma subsampling: 3840 x 2160 passes in 4:2:0, not in
4:4:4): the previous wallpaper or the colour stays.

```toml
[wallpaper]
dir = "~/Pictures/walls"
color = "#1e1e2e"                                # under and instead of the image

# matugen after each set, so theme.toml's wallpaper colours follow
# then = ["matugen", "image", "{file}"]
# remember = true                                # the default: the last choice comes back at start
```

## `theme.toml`

Watched and reloaded live. With no `theme.toml`, or no `theme` key in it, alpheus uses `wallpaper`
when `colors.toml` exists in the configuration directory, and
`catppuccin` otherwise. An unknown name falls back to `catppuccin`, with one line in the log. This
file is lenient: an unknown key, or a value of the wrong kind, is ignored with one warning and the
rest applies. The Appearance tab of the control center edits the same keys. If the configuration
directory is itself a symlink (home-manager), the watch follows it to its target, so replacing the
link is not seen until the bar restarts (the bar logs it once at start).

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `theme` | string | `"catppuccin"` (`"wallpaper"` when no `theme` key and `colors.toml` exists) | a preset below, or `"wallpaper"` | The colours. |
| `mode` | `"auto"`, `"dark"` or `"light"` | `"auto"` | | `auto` follows the desktop (the portal's `org.freedesktop.appearance` `color-scheme`, read by the bar, which passes it on to the control center); the others fix it. |
| `module_colors` | `"none"`, `"icons"`, `"full"` or `"pills"` | `"none"` | | How much of each module takes its hue (see [`module_colors`](#module_colors)). |
| `style` | `"calm"`, `"flat"`, `"underline"`, `"powerline"`, `"powerline-round"`, `"scrim"`, `"veil"`, `"floating"`, `"ghost"`, `"gradient"`, `"stripe"`, `"halo"`, `"fade"`, `"raised"`, `"capsules"`, `"rails"`, `"wells"`, `"chips"`, `"dots"`, `"brackets"`, `"dividers"`, `"islands"`, `"float-islands"`, `"wings"`, `"tab"` or `"notch"` | `"calm"` | an unknown value warns once and gives `calm`; `"translucent"`, the old name of `"ghost"`, is an unknown value since 0.4.6 | The bar's look, one of 26 (see [`style`](#style)). |
| `opacity` | float | `0.8` | 0.3 to 1.0, clamped with one log line | `ghost`, `scrim` and `veil` (`ghost` and `veil` use half of it, `scrim` fades from `0.72 × opacity` at row 0 to 0 at the bottom); a value out of range still logs its warning under any other style. Set in the file only. |
| `[colors]` | table of role or hue = `"#rrggbb"` | empty | a role or hue name; a bad name or colour is ignored with a warning | Overrides one role or hue, whatever the theme and mode. |

```toml
# ~/.config/alpheus/theme.toml — every key optional
theme = "catppuccin"   # a preset below, or "wallpaper"
mode  = "auto"         # "auto" (follow the desktop), "dark", "light"
module_colors = "none"  # "none" (default), "icons", "full", "pills": see the `module_colors` section
style   = "calm"        # one of 26 names, "flat", "powerline", "floating", "ghost", "notch"...: see the `style` section
opacity = 0.8           # ghost only

[colors]               # override any role, whatever the theme and mode
# accent = "#ff9e64"
```

### Presets

| `theme` | Dark | Light |
|---|---|---|
| `catppuccin` | Mocha | Latte |
| `gruvbox` | dark | light |
| `tokyo-night` | Night | Day |
| `rose-pine` | main | Dawn |
| `everforest` | dark medium | light medium |
| `kanagawa` | Wave | Lotus |
| `solarized` | dark | light |
| `nord` | Nord | dark only |
| `dracula` | Dracula | dark only |
| `ember` | Ember | Ember |
| `glacier` | Glacier | Glacier |
| `ink` | Ink | Ink |
| `hicon` | High contrast | High contrast |
| `sorbet` | Sorbet | Sorbet |
| `phosphor` | Phosphor | dark only |

A preset with no light variant stays dark in light mode.

### Roles

A theme is 16 colours, named by use (the keys of `[colors]` and of a colour file):

| Role | Used for |
|---|---|
| `bar_bg` | the bar's background |
| `pill_bg` | raised cells of the bar (a visible workspace); the blocks of the block styles |
| `popup_bg` | menus, calendar, tooltip, launcher |
| `raised` | reserved for hover; powerline's alternate blocks; a visible workspace inside a block |
| `selection` | the selected row |
| `fg`, `fg_dim` | text, secondary text (frames are `fg_dim` at 40 %) |
| `on_accent` | text on an accent |
| `accent`, `accent_container` | the clock, the active workspace |
| `accent2` | checks and radios in menus |
| `accent2_container` | reserved: no surface uses it |
| `ok`, `warn`, `error`, `urgent` | states: low battery is `warn`, critical `error`, an urgent workspace `urgent` |

A theme also carries seven hues, `red`, `orange`, `yellow`, `green`, `cyan`, `blue` and `purple`;
`[colors]` can override a hue like any role.

### `module_colors`

| `module_colors` | Look |
|---|---|
| `none` (default) | no hue: icons and text keep the module's own style (states such as low battery still show) |
| `icons` | each module's icon takes its hue |
| `full` | the icon and the module's text |
| `pills` | each block filled with its hue (block styles, see below) |

### `style`

The 26 values, by family; the look of each, its sizes and its clicks are in
[Bar styles](features/themes.md#bar-styles).

| `style` | Look |
|---|---|
| `calm` (default) | one line on the bar colour, no separator: two blank cells inside a zone, three between zones, the active workspace underlined |
| `flat` | one line on the bar colour, modules separated by a dim dot |
| `underline` | flat, no separators; each group underlined in its hue with a faint glow, the active workspace in the accent |
| `powerline` | full-height blocks in two alternating tones, joined by arrows pointing to the centre |
| `powerline-round` | blocks filled with their hue, joined by round caps |
| `floating` | one rounded band, 6 px from the top and sides of the screen, with a light shadow |
| `ghost` | `floating` with no solid fill: an accent outline and a veil at half of `opacity` |
| `gradient` | `floating` with a 2 px outline from purple through blue to cyan |
| `stripe` | `floating` with a 2 px accent line along its bottom edge |
| `halo` | `floating` with a soft accent glow around it |
| `fade` | `floating`, its ends tinted purple (left) and blue (right) |
| `raised` | `floating` with a top highlight and a deeper shadow |
| `capsules` | `floating`, each group in a capsule tinted with its hue |
| `rails` | `floating`, a thin line in its hue before each group |
| `wells` | `floating` one step lighter, each group in a darker recessed well |
| `chips` | `floating`, each group a chip, its icon in a square of its hue |
| `dots` | `floating`, a dot in the module's hue in place of its icon |
| `brackets` | `floating`, each group between two brackets in its hue |
| `dividers` | `floating`, a hairline between groups, the group under the pointer highlighted |
| `islands` | each group of modules in its own rounded block; the bar between them is transparent |
| `float-islands` | two floating bands, left and right, the wallpaper between them |
| `wings` | two bands attached to the top corners of the screen |
| `tab` | one band hanging from the top edge, inset 48 px from the sides (0 under 296 px) |
| `notch` | the clock in a tab hanging from the top edge, centred; two floating bands on each side |

### Wallpaper colours (matugen)

`theme = "wallpaper"` reads `colors.toml` (dark) and `colors-light.toml` (light). If only the dark
file exists, light mode uses it too. A file gives the 16 roles above, all of them. The 7 keys of
earlier versions (`bg fg accent muted surface error ok`) have been refused since 0.4.6, like any
colour file with a role missing: the theme falls back to the default, with one warning naming the
first missing role. Write the 16 roles.

A colour file may carry the seven hues as optional keys (`red = "#f38ba8"`, and so on); a hue that
is absent is derived from Catppuccin's (Mocha for dark, Latte for light) mixed 30 % toward the
accent, so it stays in tune with the theme.

A matugen template for the 16 roles, `~/.config/matugen/templates/alpheus.toml`:

```toml
bar_bg            = "{{colors.surface_container_lowest.default.hex}}"
pill_bg           = "{{colors.surface_container_high.default.hex}}"
popup_bg          = "{{colors.surface_container.default.hex}}"
raised            = "{{colors.surface_container_highest.default.hex}}"
selection         = "{{colors.secondary_container.default.hex}}"
fg                = "{{colors.on_surface.default.hex}}"
fg_dim            = "{{colors.on_surface_variant.default.hex}}"
on_accent         = "{{colors.on_primary.default.hex}}"
accent            = "{{colors.primary.default.hex}}"
accent_container  = "{{colors.primary_container.default.hex}}"
accent2           = "{{colors.tertiary.default.hex}}"
accent2_container = "{{colors.tertiary_container.default.hex}}"
ok                = "{{colors.tertiary.default.hex}}"
warn              = "{{colors.amber.default.hex}}"
error             = "{{colors.error.default.hex}}"
urgent            = "{{colors.error_container.default.hex}}"
```

`amber` is a custom colour, tinted toward the wallpaper. The seven hues are custom colours too,
harmonized with the wallpaper: add these lines to the template, in the same way (the keys are
optional; without them alpheus derives the hues from the accent):

```toml
red    = "{{colors.red.default.hex}}"
orange = "{{colors.orange.default.hex}}"
yellow = "{{colors.yellow.default.hex}}"
green  = "{{colors.green.default.hex}}"
cyan   = "{{colors.cyan.default.hex}}"
blue   = "{{colors.blue.default.hex}}"
purple = "{{colors.purple.default.hex}}"
```

One matugen configuration per mode, each writing its own file.
`~/.config/matugen/alpheus-dark.toml`:

```toml
[config.custom_colors]
amber  = { color = "#f9a825", blend = true }
red    = { color = "#f38ba8", blend = true }
orange = { color = "#fab387", blend = true }
yellow = { color = "#f9e2af", blend = true }
green  = { color = "#a6e3a1", blend = true }
cyan   = { color = "#94e2d5", blend = true }
blue   = { color = "#89b4fa", blend = true }
purple = { color = "#cba6f7", blend = true }

[templates.alpheus]
input_path = "~/.config/matugen/templates/alpheus.toml"
output_path = "~/.config/alpheus/colors.toml"
```

`alpheus-light.toml` is the same with `output_path = "~/.config/alpheus/colors-light.toml"`. Then,
at each wallpaper change:

```sh
matugen -c ~/.config/matugen/alpheus-dark.toml  image "$WALLPAPER" -m dark  -t scheme-vibrant
matugen -c ~/.config/matugen/alpheus-light.toml image "$WALLPAPER" -m light -t scheme-vibrant
```

`-t scheme-vibrant` gives livelier colours than matugen's default (`scheme-tonal-spot`). The bar
follows the new files on its own. Run from a script with no terminal (a wallpaper hook), matugen
cannot ask which of a picture's dominant colours to use: add `--source-color-index 0` to pick the
first.

## `config.toml`

Read once, when the control center starts. Unknown keys make the file invalid, except that an
out-of-range `[diagnostics]` number is put back to its default with a warning (the other keys keep
their values).

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `[keys] dvorak_nav` | bool | `false` | | `true`: `d`/`h`/`t`/`n` also move left/down/up/right, beside the arrow keys (their hjkl positions on a Dvorak layout). |
| `[keys.bindings]` | table, action = list of chords | empty | see below | Replaces that action's keys. |
| `[commands] mixer` | command | `["wiremix"]` | not empty, non-blank program, no NUL | Opened in alpheus's own window. |
| `[commands] network` | command | `["nmtui"]` | not empty, non-blank program, no NUL | Opened in alpheus's own window. |
| `[commands] bluetooth` | command | `["bluetui"]` | not empty, non-blank program, no NUL | Opened in alpheus's own window. |
| `[commands] connections` | command | `["nmtui-edit"]` | not empty, non-blank program, no NUL | The Network tab's "Edit connections" button; opened in alpheus's own window. |
| `[diagnostics] copy` | command | `["wl-copy"]` | non-blank program, no NUL | The bug report's clipboard program (the text on its standard input); `[]` disables Copy. |
| `[diagnostics] system_actions` | bool | `true` | | Restart and reset-failed on system units, in the control center's own window (polkit asks there); `false` hides both keys on system units. |
| `[diagnostics] restart_loop` | integer | `3` | 1 to 1000 | `NRestarts` at or above this is "restarting in a loop". |
| `[diagnostics] journal_lines` | integer | `500` | 1 to 5000 | Entries read when the journal view opens. |
| `[[diagnostics.checks]]` | table | none | **at most 8**; a bad one is dropped with a warning | Checks of your own, run on showing the Diagnostics tab and on F5. |

`[[diagnostics.checks]]` keys: `name` (required, 1 to 40 characters, no control or invisible
character), `run` (required, a command with a non-blank program and no NUL, otherwise the check alone is dropped; exit 0 is fine), `fix` (optional, at most 200
characters, no control or invisible character; shown as text, never run).

Action names for `[keys.bindings]`: `quit`, `back`, `help`, `palette`, `search`, `next_tab`,
`prev_tab`, `tab_1`…`tab_9`, `unit_restart`, `unit_reset`, `refresh`, `left`, `right`, `up`,
`down`, `page_up`, `page_down`, `home`, `end`, `toggle`, `activate`, `decrease`, `increase`, `mute`
(Sound tab: mute the focused node; `m` by default). A
chord is optional modifiers joined by `+` (`ctrl`, `alt`, `shift`) then a key: a single character
(`?`, `-`, `+`, `k`…), or `esc`, `enter`, `space`, `tab`, `backspace`, `up`, `down`, `left`,
`right`, `pageup`, `pagedown`, `home`, `end`, `f1`…; case does not matter (`ctrl+p`,
`shift+tab`). A key given to one action is taken away from the others; an unknown action, modifier
or key resets all key bindings to their defaults (one warning on the status line); the rest of the
file still applies.

See [the control center](features/control-center.md).

```toml
[keys]
dvorak_nav = false   # true: d/h/t/n also move left/down/up/right, beside the arrow keys

[keys.bindings]      # optional: action = ["chord", …], replaces that action's keys
# palette = ["ctrl+k"]

[commands]           # opened in alpheus's own window (program, then arguments)
mixer = ["wiremix"]
network = ["nmtui"]
bluetooth = ["bluetui"]
connections = ["nmtui-edit"]

[diagnostics]        # the Diagnostics tab
copy = ["wl-copy"]           # the bug report's clipboard program, the text on its standard input; [] disables Copy
system_actions = true        # restart / reset-failed on system units, in the control center's own window (polkit asks there)
restart_loop = 3             # NRestarts at or above this is "restarting in a loop" (1 to 1000)
journal_lines = 500          # entries read when the journal view opens (1 to 5000)

# At most 8 checks of your own, run on showing the tab and on F5; exit 0 is fine, `fix` is shown, never run.
# [[diagnostics.checks]]
# name = "One hypridle"
# run = ["sh", "-c", "[ \"$(pgrep -cx hypridle)\" -le 1 ]"]
# fix = "pkill -x hypridle && systemctl --user restart hypridle"
```

## `displays.toml`

Screen profiles. Normally written by the Displays tab, not by hand; read by the control center
when it starts and by the daemon at the end of each hotplug debounce (read capped, from a regular
file only). With `[displays] auto = true` (the default), the profile whose screens are exactly the
connected ones is applied after the debounce, never during a trial. A screen is matched by
identity (`make model serial`, else its `description`); the saved connector is only a hint between
two identical screens. An invalid file means no profile and a warning. Unknown keys make it
invalid. See [displays](features/displays.md).

`[[profile]]`:

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `name` | string | required | | The profile's name. |
| `[[profile.display]]` | table | none | | One entry per screen of the profile. |

`[[profile.display]]`:

| Key | Type | Default | Bounds | Meaning |
|---|---|---|---|---|
| `description` | string | required | | The screen's identity (`make model serial`, or an older compositor description). |
| `connector` | string | absent | | A connector hint, only to tell identical screens apart. |
| `enabled` | bool | `true` | | A disabled screen is switched off. |
| `mode` | string `"WxH@Hz"` | absent | required when `enabled`; width and height above 0 | For example `"1920x1080@60"`; a refresh of 0 means one the compositor does not know. |
| `scale` | float | `1.0` | above 0 and at most 10 | The output's scale (rounded to 1/1000). |
| `rotation` | integer | `0` | 0 to 7 | `wl_output_transform`. |
| `placement` | inline table | origin (0, 0) | one of the two forms below | Where the screen sits. |

`placement` is either `{ relation, reference, align }` (`relation` one of `right_of`, `left_of`,
`above`, `below`; `reference` the identity of the screen it is placed against; `align` one of
`start` (default), `center`, `end`) or `{ x, y }` (absolute integer coordinates).
