# Settings in the control center — design

Source: the owner's request of 2026-12-18 (decided; restated below, not reopened). Read before
writing: `crates/alpheus-daemon/src/config.rs` (`BarConfig::load`, `from_text`, the `check_*`
functions), `startup.rs` (`settings`, `wanted`), `watch.rs` (the theme's inotify instance),
`state_file.rs` and `features/voice/settings.rs` (the voice override, the precedent),
`features/launcher/host.rs` (`read_config`), `alpheus-common/src/launcher_ipc.rs` (the socket),
`alpheus-center/src/app/tab.rs`, `item.rs`, `theme_file.rs`, `alpheus-common/src/theme/settings.rs`
(`parse_settings`, `resolve_dir`). Choices the owner did not state are marked **(my call)**; his
answers to the product questions are in "Decisions (owner, 2026-12-18)" at the end, cited as
**(Dn)**.

## Intent

Today a user changes the bar's height, the clock's format, a notification timeout or the night
light's hours by editing `bar.toml` or `launcher.toml` by hand and restarting the daemon. On the
owner's machines those files are read-only links into the Nix store, written by home-manager: a
quick change means a rebuild. The control center (Super+A) should offer the everyday settings as
menus, apply them to the running bar at once, and keep them across restarts, without ever writing
the user's own files.

## Owner's decisions (2026-12-18, not reopened)

- **Storage:** a separate settings file that the control center's changes go to, in the state
  directory (as `$XDG_STATE_HOME/alpheus/voice` today), layered over `bar.toml` and
  `launcher.toml`. A Reset per setting and per page goes back to the user's files. It works when
  `bar.toml` is a read-only symlink. The bar picks up a change at once, without a restart.
- **Scope**, four groups:
  1. Bar: `modules` (shown and order), `height`, `[font]`, `[clock]` `format`, `date`, `calendar`,
     `week_numbers`, `[resources]` `show` and `disk_mounts`.
  2. Launcher: `rows`, `search`, `history`, `query_history`, `recent_files`, `skin_tone`.
  3. Notifications and OSD: `timeout`, `timeout_min`, `timeout_max`, `max_visible`, `width`,
     `history`, `dnd_while_sharing`, `[[notifications.rules]]` (`app`, `action`, `urgency`),
     `[osd]` `kinds` and `timeout_ms`.
  4. Automations and the rest: `[auto] night_light` (`from`/`to` or `latitude`/`longitude`,
     `temperature`), `power_saver`, `headset_pause`, `shield.trusted_wifi`, `[battery]
     charge_limit`, theme `opacity`, `[displays] auto`, `[clipboard] enabled`, `[timer]` `work`,
     `short_break`, `long_break`, `rounds`, `[wallpaper]` `dir` and `remember`, `[voice]
     max_seconds`.
  5. Added by the owner's answer **(D3)**: the Appearance tab's `theme`, `mode` and `style` (and
     `module_colors`, written by the same Enter) go to the settings file when `theme.toml` cannot be
     written.
- **Not in scope** (file only): commands of external tools, hooks, bindings and actions, the
  launcher's sources, file actions and tools, Shield's commands, the voice engines' commands,
  `[colors]`.

## Goals

- One settings file, owner-only, in the state directory; nothing written in `~/.config/alpheus`.
- Every key above settable from the control center, each with a Reset, and a Reset per page.
- Each row says where its value comes from: the center, the user's file, or the default.
- A change reaches the running daemon at once: in place where the code allows it, otherwise by the
  daemon restarting itself after a confirmation (D2), never by asking the user to restart anything.
- The Appearance tab works when `theme.toml` is a read-only link: its choices then go to the
  settings file, with the same precedence (D3).
- A value is validated by the same code that validates `bar.toml` and `launcher.toml`: same
  bounds, same words in the error.

## Non-goals

- Writing `bar.toml`, `launcher.toml` or any file the user owns; a migration that folds saved
  settings into them (D6 offers a read-only view to copy from).
- The keys listed as out of scope, and every key not listed above (they stay file-only; the
  settings file refuses them).
- Watching `bar.toml` for edits: a hand edit of `bar.toml` still needs a restart, as today.
- Moving the voice page's own file (`voice`) into the new file: it keeps working as it does.
- A settings GUI outside the terminal, or a D-Bus settings service.

## Anti-goals

- A second validator in the control center that can drift from the daemon's.
- A file watch, a timer, a thread or a poll for the settings, while no change is made.
- A whole-config fallback to the defaults because one saved value is bad: a bad saved value is
  dropped alone.
- A log line carrying a value: an SSID, an app name, a path, a format string, a font name.

## Prior art

| Project | What it does | What we take |
|---|---|---|
| **GNOME** (GSettings over dconf) | Defaults in compiled schemas (vendor `.gschema.override` above them); the user's changes in one binary database (`~/.config/dconf/user`); `gsettings reset` removes the user's key and the default shows again; dconf-service signals each change so every reader applies it live. home-manager's `dconf.settings` writes into that same user database, so a rebuild and a user change overwrite each other. | A user layer apart from the declared one; Reset = remove the key; one writer that notifies. Not taken: one store shared with the declarative tool (that is the fight we avoid). |
| **KDE** (KConfig cascade) | The same file name at several levels (`/etc/xdg`, then `~/.config`), the user's level winning key by key; `[$i]` marks a key immutable; `KConfigWatcher` tells running programs over D-Bus. plasma-manager can make the user file immutable, which then breaks System Settings' writes. | Key-by-key precedence across layers, and a layer that the declarative tool never touches. |
| **COSMIC** (`cosmic-config`) | One file per key under `~/.config/cosmic/<id>/v<N>/`, RON values, system defaults in `/usr/share/cosmic`; each program watches its directory and applies a change live. | Granular per-key storage (we keep it per key inside one file); a versioned, typed value. Not taken: a watch per program, a file per key. |
| **Hyprland** | `hyprctl keyword <key> <value>` changes a value in the running compositor; the change lasts until the config is reloaded, which (auto-reload on save) silently drops it. | A runtime command checked by the same parser as the file. Not taken: a runtime value that a reload discards. |
| **waybar** | JSON config read at start, `SIGUSR2` reloads everything; no settings UI. | Nothing; it is today's alpheus. |
| **ironbar** | Its stylesheet is hot-reloaded on save; `ironbar reload` over its IPC socket reloads the config. **ashell**'s developer guide documents a hot-reload of its config file by watching it. | A reload asked over the socket we already have, rather than a watch. |

What we take overall: a user layer outside the declared files, key-by-key precedence, Reset that
removes the key, one writer that validates with the file's own parser and applies at once. The
home-manager experience adds one rule: a saved setting masks a later change of the same key in
`bar.toml`, so the center shows the file's value next to the saved one, and the daemon logs at start
how many saved settings are in use.

## What the code does today

- `bar.toml`: read once in `startup::settings` (`BarConfig::load` → `from_text`: `DeTable::parse`,
  one `Deserialize` per section through the `raw!` macro, then the `check_*` functions). Any error
  makes the whole file fall back to `BarConfig::default()` with one log line. The result lives in
  `App.bar.config`; most features read `self.bar.config` at use time (the bubbles, the OSD, the
  timer, the auto machines, the popups), a few decide at start: the sources (`startup::wanted`,
  from `needs_of(modules, osd) | auto.needs()`), the fonts (`Fonts`), the bar's surfaces and
  height, the clipboard's binding (`App.clipboard` is `None` when off), the GPU card and the mounts
  of `[resources]`, the wallpaper's backdrops.
- `launcher.toml`: read at each open (`host::read_config`), also by `features/center/app.rs` and
  `features/wallpaper/app.rs` through `LauncherConfig::load`; its `[wallpaper]` read at start too.
- `theme.toml`: watched by the one inotify instance of `watch.rs` (which also carries the Shield
  flag's descriptor) and re-resolved live; the Appearance tab writes it in place
  (`theme_file::write_settings`), following a symlink to its target, so a read-only target is an
  error today.
- The voice override: `$XDG_STATE_HOME/alpheus/voice`, written and read **by the daemon only**
  (`state_file::write_private`, `read_private` with a cap), changed by the center through the
  socket verbs `voice-settings` and `voice-set`, held in `VoiceApp`, applied at the next reading.
  This is the shape this spec generalises.
- The center talks to the daemon over `$XDG_RUNTIME_DIR/alpheus-launcher.sock` (`launcher_ipc`:
  std only, one header line, length-prefixed bodies, every size bounded, owner-only socket; an
  older daemon refuses an unknown verb and the client says "the alpheus daemon is older than the
  control center").

## Constraints

- **Lightness.** No new thread, timer, poll, watch or dependency (`toml` and `serde` are already
  in the daemon and `alpheus-common`). The settings file is read once at the daemon's start, and
  only if it exists; never on a hot path: the launcher's open applies the saved launcher values
  from memory, it does not read the file. With no settings file, nothing new is resident.
- **A disabled feature costs nothing**, also after a change: turning a feature off from the center
  must free what it held, and a change that would leave a source running for nothing restarts the
  daemon (D2), so `startup::wanted` stays the truth.
- **Ratchets and layout.** A new feature directory `crates/alpheus-daemon/src/features/settings/`;
  `App` gains exactly one field, `settings: crate::features::settings::SettingsApp`, and no method
  (free functions in `features/settings/app.rs`, as `voice/app.rs`); `APP_FIELDS` goes up by one
  with that reason. `config.rs` (763 lines) does not grow: what the feature needs from it moves out
  first, a move in its own commit.
- **Private data.** Values cross the owner-only socket to the user's own program (as voice names
  do) and are never logged on either side. Log lines are fixed words, at most with a count or a
  key name (`settings: 3 saved settings in use`, `settings: a saved setting was not applied:
  clock.format`). A key name is not private; a value is. A new `guardrails_settings.rs` pins it.
- **Session safety.** Tests use a temporary `XDG_STATE_HOME`, `FakeExecutor`, and the headless
  harness for the restart; never the user's daemon.

## Approaches

### The file

**A. One TOML file, keyed like the user's files (recommended).** `settings.toml`, its bar keys
spelled exactly as in `bar.toml`, its launcher keys under a `[launcher]` table spelled as in
`launcher.toml`, the theme's keys under `[theme]` spelled as in `theme.toml`. A user who reads it recognises every line;
the daemon parses each value with the section types it already has; a line can be pasted back into
a Nix configuration. Cost: the `[launcher]` and `[theme]` prefixes are a small mapping.

**B. One file per feature** (`settings-bar`, `settings-launcher`, ... as `voice`). Matches the
voice file, but scatters a page's Reset over several files and grows the state directory with each
feature.

**C. Flat `key=value` lines** (as `voice`). Trivial to parse for numbers, but lists
(`modules`, `kinds`, `show`, rules, trusted Wi-Fi) need a second syntax; it would reinvent TOML.

### Live apply

**1. The daemon owns the file; the center asks over the socket (recommended).** Verbs `settings`,
`settings check`, `settings set`, `settings reset` (below). The daemon validates with its own
checks, writes the file through `state_file`, and applies the change in memory. One writer, one
validator, no watch, and the center needs no copy of the rules. Without a running daemon the page
cannot change anything (it says so, as Displays does); that is acceptable, since every setting is
the daemon's.

**2. The center writes the file; the daemon watches the state directory** with a third descriptor
in the theme's inotify instance. Works with no daemon and with hand edits of the state file, at
the price of the validation rules moving into `alpheus-common` (or a center that writes values the
daemon later refuses), and of a reload whose diff the daemon must work out from a whole file.

**3. Write and restart the daemon every time.** Simple and always right, but the bar blinks and
loses its in-memory state (notification and clipboard histories) for a timeout change. Kept only
for the changes that start or stop a source (D2).

## Design

### The file

`$XDG_STATE_HOME/alpheus/settings.toml`, written and read **by the daemon only**, through
`state_file` (owner-only directory, a fresh temporary file, atomic rename, never a link followed),
read with a 16 KiB cap (`read_private`; `NotOurs` or too large: ignored, one fixed log line, the
file kept). Example:

```toml
height = 26
modules = ["launcher", "workspaces", "window", "media", "volume", "network", "battery", "clock"]

[clock]
format = "%H:%M:%S"
week_numbers = true

[notifications]
timeout = 8

[[notifications.rules]]
app = "Fictional Chat"
action = "mute"

[auto.night_light]
from = "22:00"
to = "06:30"

[launcher]
rows = 12
skin_tone = "medium"

[theme]
opacity = 0.6
style = "ghost"
```

- **Only the settable keys** (the table below) are accepted; any other key in the file is ignored
  with one log line naming the key (never its value). A hand-edited file thus cannot reach a
  command or a hook.
- **Granularity:** a scalar key replaces the file's key; a list (`modules`, `show`, `disk_mounts`,
  `kinds`, `rules`, `trusted_wifi`) replaces the whole list; `[auto.night_light]` is one value (its
  keys go together, since `from`/`to` and `latitude`/`longitude` exclude each other), and so is
  `[font]`'s `fallback`. Tables merge key by key.
- **Written** only when a value changes, the whole file printed in a fixed order (the table's
  order) so a diff of it stays readable; removed when its last key is reset.

### The settable keys

One `const` table in `alpheus-common` (`settings/keys.rs`, **my call**), used by both sides: the
key's dotted path, its page, its widget kind and bounds (for the center's sliders and choosers),
and its apply class. The daemon refuses a key not in it; the center draws its pages from it. A test
proves that each bound of the table is the bound of the daemon's check (min−1, min, max, max+1
through `settings set` and through a `bar.toml` text give the same verdict and words).

Apply classes: **L** in place, at the next use or at once (no surface rebuilt); **R** the bar's
surfaces or a reader are rebuilt in place (no restart); **S** the daemon restarts itself when the
change starts or stops a source (`needs` differ), else as L or R.

| Key | Widget | Class | How it applies |
|---|---|---|---|
| `modules` | module list (switch + order) | R / S | Order or a cell shown/hidden with the same sources: layout rebuilt on every output. A module whose `needs` are not running, or the last user of a source gone: S. |
| `height` | slider 12–64 | R | Each bar surface gets the new size and exclusive zone, then repaints. |
| `font.family` | text box | R | `Fonts` rebuilt, glyph caches dropped, every open surface repainted. |
| `font.size` | slider 6–48 by 0.5 | R | Same. |
| `font.fallback` | list of text | R | Same. |
| `clock.format`, `clock.date` | text box | L | Next clock tick; the tick's period re-chosen (seconds or minutes). |
| `clock.calendar`, `clock.week_numbers` | switch | L | Next click, next calendar open. |
| `resources.show` | item list (switch + order) | R / S | The resources reader rebuilt on the loop (same timer): GPU card and mount types read again (cold). S if `resources` gains or loses its last item reader that `needs` count. |
| `resources.disk_mounts` | list of paths, at most 4 | R | Same rebuild; mount types read again from `/proc/self/mountinfo`. |
| `launcher.rows`, `search`, `history`, `query_history`, `recent_files` | slider / text / slider | L | Next launcher open (the saved values are laid over the file's at each read, from memory). `query_history` to 0 deletes nothing, as today. |
| `launcher.skin_tone` | chooser (six words) | L | Next copy or type of a symbol. |
| `notifications.timeout`, `timeout_min`, `timeout_max` | sliders | L | Next bubble. The three are checked together (min ≤ timeout ≤ max). |
| `notifications.max_visible`, `width` | sliders | L | Bubbles re-laid out at the next change of the stack. |
| `notifications.history` | slider 0–200 | L | The history trimmed at once to the new size. |
| `notifications.dnd_while_sharing` | switch | L | Next capture start or end. |
| `notifications.rules` | rules list | L | Next notification. |
| `osd.timeout_ms` | slider 600–5000 by 100 | L | Next pill. |
| `osd.kinds` | kinds list (switches) | L / S | S when a kind brings a source not running (or the last user of one goes). |
| `auto.night_light` | night light group | L | The machine created, replaced or dropped; the gamma manager bound or released. A ramp in progress restarts from the current temperature. |
| `auto.power_saver` | slider off/5–50 | L / S | Machine created or dropped; S if UPower or the profile source must start or stop. |
| `auto.headset_pause` | switch | L / S | Same, with the sound and media sources. |
| `auto.shield.trusted_wifi` | list of names | L / S | Same, with the network domain. Needs a configured `[shield]` (the row is hidden otherwise). |
| `battery.charge_limit` | chooser on / off | S | The battery thread reads the limit once, when it starts, and no channel carries a new one to it: a change restarts the daemon (confirmed). "Leave it alone" (unset) is the Reset. |
| `theme.opacity` | slider 0.3–1.0 by 0.05 (Appearance) | L | Laid over theme.toml's value in every theme resolve; the bar repaints. Always saved here, never in `theme.toml` (D3). |
| `theme.theme`, `theme.mode`, `theme.style`, `theme.module_colors` | Appearance's own rows | L | Saved here only when `theme.toml` cannot be written (D3; "The theme keys" below); laid over `theme.toml` in every resolve; the daemon re-resolves at once. |
| `displays.auto` | switch | L | Next hotplug. |
| `clipboard.enabled` | switch | L | On: data-control bound, history starts empty. Off: `ClipboardApp` dropped, history freed. |
| `timer.work`, `short_break`, `long_break`, `rounds` | sliders | L | Next Pomodoro start; a running one keeps its lengths. |
| `launcher.wallpaper.dir` | text box (path, `~/` allowed) | R | Backdrops created (with `color`) or dropped; with `remember`, the remembered name is looked up in the new folder. |
| `launcher.wallpaper.remember` | switch | L | Next pick. Off deletes nothing. |
| `voice.max_seconds` | slider 5–300 by 5 | L | Next recording. |

The builder may move a key from L/R to S when applying it in place proves unsafe; never the
reverse without a test that frees what the old value held.

### Precedence and what a row shows

For each key: the saved value if any, else the user's file's value, else the default. A row's tag
follows the Voice page's words **(my call)**: `saved` when the saved value is in effect, `bar.toml`
(or `launcher.toml`, `theme.toml`) when the file's value differs from the default, nothing for the
default. The hint line under the selected row says what Reset goes back to: `Reset: 22 from
bar.toml` or `Reset: 22, the default`. A saved value that masks a different value in the file
says it in the hint (`bar.toml says 24`): after a home-manager switch the user sees why the bar did
not follow.

"From the file" is decided by comparing with the default, not by the key's presence in the file:
`BarConfig` does not keep presence, and a file that writes the default is the default for the
user.

### The theme keys (D3)

`opacity` always goes to the settings file. `theme`, `mode`, `style` and `module_colors` go to
`theme.toml` as today when it can be written, and to the settings file's `[theme]` table when it
cannot.

- **How Appearance decides it cannot write `theme.toml`** **(my call)**: when the tab is shown,
  `theme_file::writable(dir)` resolves `theme.toml` as the write does (the link's target), then
  asks `access(2)` with `W_OK` on the target, or on the directory when the file does not exist. A
  store link fails there (`EACCES` on a `0444` file, `EROFS` on a read-only mount), with no open
  and so no inotify event for the daemon. The write itself keeps a second check: a write that fails
  with `PermissionDenied` or `ReadOnlyFilesystem` falls back to the settings file the same way
  (the file can change between the tab's open and Enter). Any other error stays an error, as today.
- **Read-only:** Enter sends one `settings set theme.<key>` per changed key (the dirty keys
  Appearance already computes); the status line says `Saved in alpheus's settings: theme.toml is
  read-only`. The rows' tag reads `saved`; `r` on a row resets it; with no daemon the tab says the
  daemon is not running and changes nothing.
- **Writable:** Enter writes `theme.toml` as today, then resets each written key that is also
  saved (`settings reset theme.<key>`), so the choice just made is the one in effect and a stale
  saved value never masks the user's own file. Without a daemon and with a saved key, the file is
  written and the status line says the saved value still applies until the bar runs.
- **Precedence**, the same rule as the other keys: saved, else `theme.toml`, else the default; key
  by key (a saved `mode` with `theme.toml`'s `theme` and `style`).
- **One resolver:** `alpheus_common::theme::settings::resolve_dir` gains the saved values as an
  argument (`&ThemeSaved`), applied after `load_settings` and before the colours resolve, each key
  through the same code as `parse_settings` (one function per key, shared), so the words and the
  clamping are `theme.toml`'s. Every reader of the theme goes through it: the daemon (from the
  values it holds: no read on a reload), and the control center, the cards and the lock screen,
  which read the settings file's `[theme]` table once when they load their theme, read-only,
  through one capped reader in `alpheus-common` (`O_NOFOLLOW`, regular file, 16 KiB, only the
  `[theme]` table kept; any fault reads as nothing saved, no log line beyond a fixed word).
- **How the daemon applies a theme key:** `settings set theme.*` validates the value with that
  shared code (a value `parse_settings` would warn about is refused with the same words), writes
  the file, updates the held values and calls `theme_changed` itself: the daemon is the file's
  only writer, so no watch is needed. The theme watch (`watch.rs`) is unchanged: a hand edit of
  `theme.toml` re-resolves with the held values laid over it. The mode file the daemon publishes
  for the control center follows the resolved mode, saved or not.
- The control center reloads its own theme after each set or reset (`Theme::load`, which reads the
  `[theme]` table again).

### Validation and bad values

- **A change from the center** builds a candidate configuration (the effective one with the new
  value) and runs the same checks `bar.toml` goes through, including the cross-key ones
  (`timeout_min ≤ timeout ≤ timeout_max`, `auto.night_light` not with `[quick] night_light`, `dnd`
  in `kinds` needs `notifications` in `modules`, `auto.shield` needs a configured `[shield]`).
  Refused: nothing is written, the reply is `Error` with the check's own words, which the center
  shows in the status line (and, for a text box, inside the box, which stays open).
- **At start**, the daemon reads `bar.toml` as today, then lays the saved values over it **one key
  at a time, in the table's order**, keeping each only if the configuration still passes the
  checks. A key dropped there stays in the file, is marked `stale` in the reply, logged once
  (`settings: a saved setting was not applied: <key>`), and its row reads `not applied` with the
  check's words in the hint; Reset removes it. One bad value never sends the whole file to the
  defaults.
- **One validator:** how the candidate is checked is the builder's (refactor the `check_*`
  functions to take the assembled `BarConfig`, or keep the start text of `bar.toml` and re-run
  `from_text` on a merged table), with two rules: the user's file is **not** read again on a
  change (a half-edited `bar.toml` must never half-apply), and the words of an error are the
  file's words.
- The launcher's keys are checked by `LauncherConfig`'s own checks, on the file read at each open
  with the saved values laid over it; a saved value that no longer passes is dropped for that open
  and reported as `stale` the next time the page asks.

### Socket verbs

Line-based, bounded, decoded in `alpheus-common` (`wire/settings.rs`, beside `wire/voice.rs`).
Exact spelling is the builder's.

| Verb | Reply | Notes |
|---|---|---|
| `settings` | `Reply::Settings(body)`: one line per settable key: `<key>\t<origin>\t<value>[\t<file value>]`, origin `saved`, `file`, `default` or `stale`; values as one-line TOML | From memory. At most the table's length of lines, body at most 32 KiB (rules and trusted Wi-Fi are the long ones). |
| `settings check <key> <len>\n<toml value>` | Done, `Reply::Restart`, or Error | Would this value pass, and would it restart the daemon? Nothing changes. |
| `settings set <key> <len>\n<toml value>` | Done or Error | Validates, writes, applies; for a class S change, answers Done, then restarts. |
| `settings reset <key>` / `settings reset-page <page>` | Done or Error | Removes the key(s); the file's value or the default applies, by the same path as a set. |
| `settings apps` | `Reply::Settings(body)`: one app name per line, newest first, each once, at most 32 | From the notification history in memory (D5); empty with history 0. Never logged. |
| `settings toml <page>` | `Reply::Settings(body)`: the page's saved lines in the user file's words | For Show as TOML (D6); printed by the file's own printer. |

The value travels as TOML text, parsed by the key's own type: the center needs no encoder of its
own beyond quoting a string and joining a list.

### The daemon's side

- `features/settings/` (new): `mod.rs` (the held overrides, typed: one `Option` per settable key,
  bar and launcher apart), `file.rs` (parse, print, read and write through `state_file`),
  `apply.rs` (one function per key group that carries a change to the feature that owns it, each a
  call into that feature's existing code: `bubbles` re-layout, `auto` machines rebuilt, the bar's
  surfaces resized, `Fonts` rebuilt), `app.rs` (the verbs).
- **Launcher:** every read of `launcher.toml` goes through one function that lays the held values
  over the file's (`host::read_config`; `center/app.rs` and `wallpaper/app.rs` call it instead of
  `LauncherConfig::load`), pinned by a guardrail (`LauncherConfig::load` called only there).
- **Theme keys:** laid over `theme.toml` inside the one resolver (`resolve_dir`, "The theme keys"
  below), at start and in every `theme_changed`, so a hand edit of `theme.toml` and a saved value
  combine the same way every time.
- **The restart (class S, D2):** after the reply is sent and the file written, the daemon runs its
  `shut_down` (the notepad saved, a displays trial restored, its commands stopped), then re-executes
  itself (`execv` of `/proc/self/exe` with its own argv and environment): same pid, so a systemd
  unit or a compositor's `exec` sees nothing end. Every descriptor is close-on-exec, the instance
  lock included, so the new process takes the lock and rebinds the socket as at any start. Lost:
  the notification history, the clipboard history, an open launcher or popup, a reading aloud; the
  do-not-disturb state, the timer and the wallpaper are already in state files and come back.
- **At start:** one line, `settings: <n> saved settings in use`, when the file holds any.

### The control center's side

**Where (D1):** a tenth tab, **Settings**, slug `settings` (aliases
`prefs`, `preferences`), key `0` (free today; `tab::digit` gains it for the tenth index only), its hue chosen by the
builder in the rail's palette. It holds four pages, listed
in a sub-rail on its left (or a first row of page chips below 84 columns): **Bar**, **Launcher**,
**Notifications**, **Automations**. `←`/`→` on the page list, or `Ctrl+PageUp`/`Ctrl+PageDown`
anywhere in the tab, change page **(my call)**. The palette lists every setting by its label
(`Bar height`, `Clock format`, ...) and lands on its row. `alpheus --tab settings` opens it;
`--tab settings --page notifications` opens a page.

Theme `opacity` is drawn on the **Appearance** tab under Style (D1; it only acts on `ghost`, so the
row shows only then), through the same verbs: it is the bar's look.

**Rows, keys and widgets** follow the existing tabs and `docs/keys.md`; no new `Action` except the
move of D4:

- Switch (`Item::Toggle` kind): Enter or Space.
- Slider (`Item::Slider` kind): `−`/`+` or `←`/`→`, the table's step; each step is one `settings
  set` (one small write per step, as the Voice page's speed).
- Chooser (as `Item::DisplayProfiles`): `‹ medium ›`, `←`/`→` chooses, Enter saves.
- Text box: Enter opens an edit overlay of the `SaveProfile` kind (one line, `Ctrl+U` clears, Enter
  saves, Esc cancels); a refusal keeps the box open with the check's words under it.
- A list (`modules`, `show`, `kinds`, `disk_mounts`, `fallback`, trusted Wi-Fi, rules): a sub-list
  of rows; a switch per row for the fixed-word lists, an `Add…` row and `Delete` (the `Delete` key
  or `x`) for the free ones; `Shift+↑`/`Shift+↓` moves the selected row (D4; `docs/keys.md`
  states it for every ordered list). A list is saved whole after each change.
- `Reset` on a row: `r` resets the selected row's saved value (hint shown only when the row has
  one); each page ends with a `Reset this page` button that asks first (`Reset the bar's settings?`,
  the existing `Confirm` overlay).
- A class S change: `settings check` first; on `Reply::Restart`, a `Confirm` that says why: `The
  bar restarts to start the Bluetooth reader. Notification and clipboard histories are cleared.`
  Yes sends the set; the tab then reads `the alpheus daemon is not running` for the moment it
  takes, and reads `settings` again on the next refresh.

**The pages** (labels are the docs' words):

- **Bar**: Modules (the list: each module's name, a switch, the order; features without a cell,
  `osd`, `quick`, `displays`, are in the same list, after a dim `features without a cell` line,
  their order not movable), Height, Font, Size, Fallback fonts, Clock format, Date format, Calendar
  on click, Week numbers, Resources shown (the list), Disks measured (the list).
- **Launcher**: Results listed, Web search URL, History size, Search history (`0` reads `off`),
  Recent files (`0` reads `off`), Skin tone, Wallpaper folder, Remember the wallpaper.
- **Notifications**: Bubble time, Shortest, Longest, Bubbles at once, Bubble width, History size,
  Do not disturb while sharing, Per-app rules; then the OSD: Pills shown (the kinds), Pill
  time. **Per-app rules (D5):** `Add a rule…` opens a picker of the apps in the notification
  history, newest first, each once (at most 32), then `Other…`, which opens the text box; the
  chosen name is stored as the rule's `app` in the form the matcher compares; then the action and
  the urgency are chosen on the new rule's row. The daemon answers the list from memory (a verb
  below); an empty history shows only `Other…`.
- **Automations**: Night light (a group: `off`, `hours`, `sun`; then From/To or Latitude/Longitude,
  and Temperature), Power saver at (off or a percent), Pause on headset loss, Trusted Wi-Fi (Shield;
  hidden without a configured `[shield]`), Charge limit, Displays: apply profiles, Clipboard
  history, Pomodoro work / short break / long break / rounds, Dictation limit.

A row whose feature is off for a reason the center cannot change (the module not in `modules`, no
`[shield]`, `[voice] stt` unset) is drawn dim with the reason in the hint, never hidden, except
Trusted Wi-Fi and Opacity as said.

**Show as TOML (D6):** each page ends with `Show as TOML` beside `Reset this page`. It opens a
read-only overlay with that page's saved lines, printed in `bar.toml`'s (or `launcher.toml`'s)
own words and tables, ready to copy into a home-manager configuration, in the Diagnostics
report's view (`report_views`: `[ Copy ]` on Enter through `[diagnostics] copy`, Esc closes); with nothing saved the button is dim and
says `nothing saved on this page`. The Appearance tab gets the same button when a theme key is
saved, in `theme.toml`'s words **(my call)**. The lines come from the daemon (`settings toml
<page>`), printed by the same printer as the file, so what is shown is what is saved.

The tab reads `settings` when shown and after each change, never on a period (`TabSpec.refresh:
None`); a new `Domain::Settings` in the worker. Without the daemon, the tab shows
`backends::displays::NOT_RUNNING`'s line and nothing else.

## Tests the builder must write

Each mutated once to prove it bites (CONTRIBUTING.md):

- The file: parse and print round-trip; an unknown key ignored and named in the log, never its
  value; a 16 KiB+1 file refused; a link refused (`NotOurs`).
- Precedence: saved over file over default, per key, for each kind of value; a list replaces the
  file's list; a table merges key by key.
- One bad value at start drops that key only and keeps the file; the rest applies.
- Every bound of the table equals the daemon's check (min−1, min, max, max+1), through `settings
  set` and through `bar.toml` text, same words.
- Cross-key checks refuse through `settings set` (timeouts, night light vs `[quick]`, `dnd` kind).
- Class decision: a change that keeps `needs` is never a restart; one that changes them always is
  (a table-driven test over modules, kinds and `[auto]`).
- Apply: for each L and R key, the effect is visible after the set without a restart (unit tests
  on the feature's state; the headless suite for height, font and modules order).
- Turning off frees: `clipboard.enabled = false` drops `ClipboardApp`; `auto.night_light` removed
  drops its machine and the gamma objects; the memory suite measures both against a fresh start.
- The restart: headless, the daemon re-executes with the same pid, takes the lock, answers on the
  socket, and the new `modules` are in effect; nothing of the old process remains (`pgrep`).
- The launcher's saved values apply at each open, and `LauncherConfig::load` is called only through
  the overlaying function (guardrail).
- Guardrails (`guardrails_settings.rs`): the settings file is written only through `state_file`;
  no log line in `features/settings/` formats a value; the wire decoder refuses a body over its cap
  and a line too long.
- The center: snapshots of each page at 87×26 and in the classic layout; the text box keeps its
  text and shows the refusal; Reset and Reset this page; the restart confirmation; the
  not-running line; `tab::digit(9) == Some("0")`; `Shift+↑`/`Shift+↓` moves a row and saves the
  list once; the rule picker lists the history's apps newest first and `Other…` last; Show as TOML
  prints exactly the saved lines and they parse back as `bar.toml` text to the same values.
- The theme keys: a read-only `theme.toml` (a `0444` target behind a link, a read-only directory)
  sends the change to the settings verbs and leaves the file untouched; a writable one is written
  and the saved key reset; a write failing with `PermissionDenied` falls back; precedence saved
  over `theme.toml` over default, key by key, in the daemon, the center, the card and the lock
  (one test per reader that it passes the saved values); an invalid saved value is dropped with
  `theme.toml`'s words; a set re-resolves without any watch event.

## Cost

- **Daemon, no settings file:** one failed `open` at start; nothing held. Measured: startup PSS and
  at-rest wake-ups unchanged against `main`.
- **With a file:** the held values (a few hundred bytes; rules and trusted Wi-Fi lists at most a
  few KiB) and whatever the validation keeps (the builder measures the chosen way, budget 16 KiB
  resident at most). The launcher's open: no new read. Measured back to back against `main`
  (`docs/measurements.md`): startup PSS with an empty file and with a full one; the launcher's
  open time; a font change's peak (two `Fonts` alive for a moment) and the PSS after it, which
  must come back within the noise of a fresh start with that font.
- **Theme readers:** the center, the cards and the lock read one more small file (16 KiB cap) when
  they load their theme; nothing when it is absent beyond a failed `open`.
- **Control center:** one tab more, read on show only. Measured: its PSS on the Settings tab, its
  open time on the X230t.
- **Restart:** a class S change costs one daemon start (about the startup time in
  `docs/measurements.md`).

## Docs to update

- `docs/configuration.md`: "Where the files are and when they are read" gains the settings file,
  its precedence and Reset; each settable row says "also settable from the control center
  (Settings › <page>)".
- `docs/features/control-center.md`: the Settings tab (pages, widgets, keys), tab count `0`…`9`;
  Appearance's Opacity row.
- `docs/features/settings.md` (new feature page): what, use, the file, precedence, validation,
  classes, the restart, rules its tests enforce, cost.
- `docs/keys.md`: `0` for the tenth tab, `r` reset, `Shift+↑`/`Shift+↓` moves a row in any ordered
  list (D4), `Ctrl+PageUp/PageDown`.
- `docs/features/themes.md`: the saved theme keys, when they are used, their precedence, Reset.
- `docs/cli.md`: `--tab settings`, `--page`; the new socket verbs.
- `docs/decisions.md`: "Saved settings live in the state directory and are written by the daemon
  only"; "A bad saved value is dropped alone"; "A change that starts or stops a source restarts
  the daemon".
- `CHANGELOG.md` (*Added*, with the measured cost), `README.md` if it lists the tabs.

## Left to the builder

- How a candidate configuration is validated (refactor of the `check_*` functions vs a kept start
  text), within the two rules above.
- The printed file's exact form (a hand-written printer in the table's order, or `toml`'s
  serializer with the keys sorted to it).
- How each R change is carried out (resizing the layer surfaces vs recreating them; rebuilding
  `Fonts`), and the clipboard's late bind; moving a key to class S if in-place is unsafe.
- The verbs' spelling and body framing; `Reply::Restart` vs a word in `Done`.
- The sub-rail's drawing and the classic layout's page chips; the Settings tab's hue.
- The order of lots: `docs/superpowers/plans/2026-12-18-center-settings.md`.

## Decisions (owner, 2026-12-18)

The owner answered the six open questions on 2026-12-18; the text above follows these answers.

1. **Where:** option A. A tenth tab, **Settings**, on key `0`, with four pages (Bar, Launcher,
   Notifications, Automations); theme `opacity` on the Appearance tab.
2. **A change that starts or stops a source:** option A. The daemon restarts itself after a
   confirmation: same pid; the notification and clipboard histories are cleared, an open launcher
   closes.
3. **Opacity and a read-only `theme.toml`:** opacity goes in the settings file (`[theme] opacity`),
   **and** the Appearance tab's theme, mode and style also go to the settings file when
   `theme.toml` cannot be written (a read-only store link), with the same precedence rule. This is
   part of this work, not a later lead ("The theme keys (D3)").
4. **Moving a row:** `Shift+↑`/`Shift+↓`, written in `docs/keys.md` for any ordered list.
5. **Per-app notification rules:** option B. The app is picked from the notification history,
   newest first; `Other…` opens a text box.
6. **Back to the Nix configuration:** option A. A `Show as TOML` button per page shows that page's
   saved lines in `bar.toml`'s own words, read-only, to copy into the Nix configuration.
