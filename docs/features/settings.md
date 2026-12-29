# Settings in the control center

The control center's **Settings** tab (key `9`) changes the everyday settings of the bar, the launcher,
the notifications and the automations from menus. A change reaches the running bar at once and is kept
across restarts, and **no file of yours is written**: it goes to one settings file of its own in the
state directory, laid over `bar.toml`, `launcher.toml` and `theme.toml`. That is what makes it work
when those files are read-only links into the Nix store: a quick change no longer costs a rebuild.
Reset takes a value back to what your files say, one row or one page at a time.

This page says what exists, how to use it, what the file holds, how a value is chosen and checked,
what applies how, how it is built, what the tests enforce and what it costs. The decisions are in
[../decisions.md](../decisions.md); the tab as one of the program's tabs is in
[control-center.md](control-center.md#settings); the keys are in [../keys.md](../keys.md).

## Use

`alpheus --tab settings` opens the tab (aliases `prefs` and `preferences`; `--page bar|launcher|notifications|automations`
opens a page). It has four pages, in a rail on the left of a body 80 columns wide or more, as chips on
top below that: **Bar**, **Launcher**, **Notifications** (with the on-screen display) and
**Automations**. The command palette (`Ctrl+P`) lists every setting by its label and lands on its row.
The theme's `opacity` and, when `theme.toml` cannot be written, its theme, mode and style are on the
Appearance tab, through the same verbs ([themes.md](themes.md#saved-theme-keys)).

| Key | What it does |
|---|---|
| `↑` `↓` | move between rows |
| `←` `→`, `-` `+` | step a slider or a chooser; on a row that does not use them, `←` `→` change page |
| `Enter`, `Space` | flip a switch, edit a text, open or close a list, run `[ Reset this page ]` or `[ Show as TOML ]` |
| `r` | reset the selected row (only when it holds a saved value) |
| `Shift+↑` `Shift+↓` | move an entry of an ordered list (modules, fonts, resources, rules) one place |
| `Ctrl+PageUp` `Ctrl+PageDown` | previous and next page, from anywhere in the tab |
| `x` | delete the selected entry of a list or a rule |

Rows: a switch (`[■] on`), a slider (a bar and its number, `off` at its low end where that means off),
a chooser (`‹ word ›`), a text or a path (Enter opens a box that stays open on a refusal and shows the
check's own words), and lists that open under their row (the modules and the resources to show and
their order, the fonts, the disks, the trusted Wi-Fi names, the on-screen display's pills, the
per-app notification rules). A rule's app is picked from the notification history, newest first, with
`Other…` for a text box. The night light is one group (hours, or a place, and the temperature).

Each row ends in a tag: `saved` (a value from this tab is in effect), `bar.toml`, `launcher.toml` or
`theme.toml` (your file's value differs from the default), `not applied` (a saved value that no longer
passes the checks), nothing for the default. A row that cannot act now (a timer row without the `timer` module, a notification row without `notifications` in
`modules`) is dim and says `inactive`; the line under the list gives the reason and what to add.
That line also says what Reset goes back to: `Reset: 22 from bar.toml` or `Reset: 22, the default`, and,
when a saved value hides a different one in your file, what your file says (`bar.toml says 24`): after a
home-manager switch it tells why the bar did not follow.

**Show as TOML** shows the page's saved lines in the words of your own file, read-only, with a
`[ Copy ]`, to copy into your Nix configuration.

**Restart.** A change that starts or stops a source the daemon reads (a module that needs the
network, the sound or the battery reader, the on-screen display's pills, the power saver, the
headset pause, the trusted Wi-Fi list, the charge limit) is asked first: the daemon restarts itself
after you confirm, with the same pid, so a systemd unit or a compositor's `exec` sees nothing end.
Lost on a restart: the notification history, the clipboard history, an open launcher or popup.
The do-not-disturb state, the timer and the wallpaper come back from their own files.
The trusted Wi-Fi list and the charge limit restart too because the thread that holds them keeps what
it read at start.

## Configuration

There is nothing to configure: the tab and the file exist as soon as the daemon runs. Which keys can
be set, and where, is the table in [../configuration.md](../configuration.md#settable-from-the-control-center).
Keys that stay file-only (never settable here): commands of external tools, hooks, bindings and
actions, the launcher's sources, file actions and tools, Shield's commands, `[colors]`.

## The file

`$XDG_STATE_HOME/alpheus/settings.toml` (`~/.local/state/alpheus/` when the variable is unset), written
and read **by the daemon only**, owner-only, through `state_file` (a fresh temporary file, an atomic
rename, never a link followed), read once at start with a 16 KiB cap. Example:

```toml
height = 26

[clock]
format = "%H:%M:%S"

[[notifications.rules]]
app = "Fictional Chat"
action = "mute"

[auto.night_light]
from = "22:00"
to = "06:30"

[theme]
opacity = 0.6
```

- **Only the settable keys** are accepted: any other key is ignored with one log line naming the key
  (never its value), so a hand-edited file cannot reach a command or a hook.
- A scalar replaces the file's key; a list (`modules`, `show`, `disk_mounts`, `kinds`, `rules`,
  `trusted_wifi`) replaces the whole list; `[auto.night_light]` and `[font]`'s `fallback` are one value;
  other tables merge key by key.
- The file is rewritten only when a value changes, whole, in the keys' fixed order, and removed when its
  last key is reset. You may edit it by hand while the daemon is stopped; the daemon does not watch it.
- A file that is not ours (a link, another owner), over 16 KiB or not TOML is ignored with one fixed log
  line and kept: until the daemon restarts, a change or a reset writes nothing and answers `settings
  file unreadable: fix it, then reload the bar`.

## Precedence and checks

For each key: the saved value, else your file's value, else the default. "From your file" is decided by
comparing with the default, not by the key being present: a file that writes the default is the default.

A change from the tab builds a candidate configuration (the effective one with the new value) and runs
the checks `bar.toml` goes through, the cross-key ones included (`timeout_min` ≤ `timeout` ≤
`timeout_max`; `auto.night_light` not with `[quick] night_light`; `dnd` in `kinds` needs
`notifications` in `modules`; the trusted Wi-Fi list needs a `[shield]`). A refused value writes
nothing, and its error, in the file's own words, shows in the status line or in the open box. Your
`bar.toml` is never read again on a change, so a half-edited file cannot half-apply.

At start the saved values are laid over `bar.toml` **one key at a time**, each kept only if the
configuration still passes the checks. One that does not stays in the file, reads `not applied`, is
logged once by key name, and Reset removes it: one bad saved value never sends the whole
configuration back to its defaults. The launcher's keys are laid over `launcher.toml` at each open,
from memory.

## How a change applies

| Class | Keys | How |
|---|---|---|
| In place | the clock's formats and switches, the launcher's keys, the notification and on-screen display timings and sizes, rules, the night light, `displays.auto`, the clipboard, the timer, `launcher.wallpaper.remember`, the theme keys | at the next use or at once: the next bubble, the next launcher open, the next hotplug; the clipboard is bound or released, the night light's machine created, replaced or dropped |
| Rebuilt | `height`, the font, `resources.disk_mounts`, `launcher.wallpaper.dir` | the bar's surfaces resized, `Fonts` rebuilt and every surface repainted, the resources reader rebuilt, the backdrops created or dropped |
| May restart | `modules`, `resources.show`, `osd.kinds`, the power saver, the headset pause, the trusted Wi-Fi, the charge limit | in place when no source starts or stops; otherwise the confirmed restart above |

Turning the power saver off leaves the power profile as it is.

## Theme keys

`opacity` is always saved in the settings file. `theme`, `mode`, `style` and `module_colors` go to
`theme.toml` as before when it can be written, and to the file's `[theme]` table when it cannot (see
[themes.md](themes.md#saved-theme-keys)). One resolver lays the saved values over `theme.toml` in
every theme resolve, so the daemon, the control center, the cards and the lock screen agree.

## How it is built

- `alpheus-common/src/settings/keys/mod.rs`: the table of settable keys (path, page, label, widget and
  bounds, class, the file whose words it is in), shared by both sides; `wire/settings/mod.rs` the verbs'
  bodies; `theme/saved.rs` the capped, `O_NOFOLLOW` reader of the `[theme]` table.
- `alpheus-settings/src/settings/`, the pure half: `saved.rs` (the saved values), `file.rs` (parse, print, read, write), `overlay.rs`
  (laid over `bar.toml` at start), `class.rs` (does this change start or stop a source),
  `launcher.rs` and `theme.rs` (the launcher's and the theme's keys).
- `alpheus-daemon/src/features/settings/`, the glue: `mod.rs` (the held values and where each came
  from), `apply/` (one function per page that carries a change to the feature owning it),
  `app/mod.rs` (the verbs).
- `alpheus-center/src/app/center/tabs/settings/` and `views/settings/mod.rs`: the pages' rows from the table, the
  widgets, the boxes and questions; the center holds no validator of its own, it asks the daemon.
- The verbs (`alpheus-launch` is not involved; the control center speaks to the daemon's socket):
  `settings`, `settings check|set <key> <len>`, `settings reset <key>`, `settings reset-page <page>`, `settings check-reset <key>`, `settings check-reset-page <page>` (a dry run: would it restart?),
  `settings apps`, `settings toml <page>`. See [../cli.md](../cli.md#the-settings-verbs).

## Rules it keeps

- `slider_bounds_match_the_spec`, `each_page_has_its_keys_in_the_spec_order`, `no_out_of_scope_key`
  (`alpheus-common/src/settings/tests/keys.rs`): the table is the spec's, and each bound is the bound
  of the daemon's check.
- `one_bad_saved_value_is_dropped_alone_and_kept_in_the_file`, `saved_over_file_over_default_per_key`,
  `an_unknown_key_is_ignored_and_counted_never_named`, `a_link_is_not_ours`,
  `a_file_over_16_kib_is_refused_and_kept` (`features/settings/tests/settings_app.rs`): precedence and the file.
- `a_module_wired_at_start_restarts_the_bar`, `a_trusted_wifi_list_is_read_by_the_network_thread_so_a_change_restarts`,
  `the_charge_limit_is_kept_by_the_battery_thread_so_a_change_restarts` (`alpheus-settings`, `settings/tests/class.rs`):
  what restarts.
- `settings_logs_are_fixed_words_a_key_name_or_a_count`, `the_settings_file_is_written_only_through_state_file`,
  `launcher_config_is_loaded_only_through_the_overlay`, `apps_never_logged`,
  `the_theme_reader_opens_with_o_nofollow`, `every_settable_key_is_documented_with_its_page`
  (`crates/shell/alpheus-daemon/tests/guardrails_settings.rs`): no value in a log, one writer, one reader.
- Headless, in `headless_settings.rs`: a restart keeps the pid and applies the saved modules once;
  the height and the font apply without a restart; a saved theme key is in effect at once.

## What it costs

No settings file: one failed `open` at start, nothing held. With one, a few hundred bytes (rules and
the trusted Wi-Fi list at most a few KiB). No watch, no timer, no thread, no poll for the settings.
The control center reads the settings only when its Settings tab is shown; the center, the cards and
the lock screen read one more small file (16 KiB cap) when they load their theme. A restart costs one
daemon start. Measured figures: [../measurements.md](../measurements.md#settings-in-the-control-center-2026-12-18).

## Known limits

- The app picker, the Appearance tab's Opacity row and its Show as TOML line have no mouse target:
  they are keyboard-only. The tab's other rows take clicks.
- Switching the night light to a place seeds it at 0.00, 0.00 until you edit it.
- On the Appearance tab, `theme.theme` is compared with `catppuccin` to decide its tag, so a
  `colors.toml` alone reads as `theme.toml`.
- A wallpaper image still decoding when the folder changes can land after the change (the decode job
  has no cancel); rare, and the next pick replaces it.
