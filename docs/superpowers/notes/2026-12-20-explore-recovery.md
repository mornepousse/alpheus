# Explore: recovery

Axis 2 of `docs/superpowers/specs/2026-12-20-explore-existing-design.md`, read on branch
`docs/explore` at `906412cc` (after v0.4.11). One row per failure: what a person sees, whether
alpheus comes back on its own, the test that pins it, the code that decides it.

**Method.** Existing tests first (unit, `*_private_bus`, `headless_session`, `headless_lock`), found
by name; where none exists, the code path read and cited `file:line`. Nothing was broken for real
on any session. Seven headless tests were run again here, through the isolated harness, at
`nice -n 19` (debug build, P16): `compositor_crash_is_an_end_of_session_exit_code_0`,
`one_bar_per_output_and_hot_plugging`, `only_one_daemon_at_a_time`,
`output_unplugged_while_the_launcher_is_open`, `osd_the_pills_own_output_going_away_drops_it`,
`an_unplugged_output_holding_the_bubbles_brings_them_back_elsewhere`,
`a_closed_session_bus_empties_the_tray_once`: 7 passed in 8.7 s; afterwards no `sway` of ours
was left (`pgrep -u $USER -x sway` empty).

**Columns.** *Back*: `yes` (alone, with nothing lost that matters), `partly` (alone but something
is lost or frozen, or only under one way of starting the daemon), `no`. *Tested*: the test that
pins the behaviour, or `no`. *Verdict*: `ok`, `weak`, `broken`. *Cost* of a remedy: `static`
(code that runs only when the failure happens), `config` (a doc line, a default, a key),
`resident` (memory, thread, timer or wake-up), `test` (a test only).

Paths are under `crates/alpheus-daemon/src/` unless they name a crate.

**How the daemon is started matters to every "back" below.** A panic that escapes the loop ends
the process with Rust's code 101, a failed loop with 1, the compositor going away with 0
(`startup.rs:288-299`, `startup.rs:751-781`, `main.rs:10`). Under the systemd unit sketched in
`docs/install.md:172-185` (`Restart=on-failure`) 101 and 1 are restarted; under the compositor's
autostart, which `docs/install.md:160-165` calls "the easiest way", nothing restarts the daemon
before the next login.

## Panics

| Failure | What a person sees | Back | Tested | Evidence | Verdict | Remedy idea (cost) |
|---|---|---|---|---|---|---|
| The compositor source thread panics | Workspaces show "–" for 1 s, then come back; one log line `compositor source down: panic` | yes | `panic_in_session_handled_like_an_outage_then_retried` (`sources/tests.rs:192`) | `catch_unwind` around each session, same backoff as an outage (`sources/mod.rs:95-160`) | ok | — |
| A source thread panics outside its session (in `supervise` itself) | The module shows "–" for the rest of the session: the thread is gone and never restarted | no | `guard_publishes_dash_if_thread_panics` (`sources/tests.rs:243`) | `SourceGuard` publishes `None` on unwind, nothing respawns (`sources/mod.rs:170-183`, `194-209`) | ok (only `supervise`'s own few lines can get there) | — |
| The sound thread panics (`pw-dump` reader) | Volume shows "–" for 1 s, the OSD and the panel's sliders stop for that second, then come back | yes | generic `panic_in_session_handled_like_an_outage_then_retried`; restart shape `pw_dump_exit_dash_then_restart` (`sources/sound.rs:109`) | `spawn_source("sound", …)` (`sources/sound.rs:114`); the shared `SoundTap` takes a poisoned lock over (`pipewire/tap.rs:9,30`) | ok | — |
| The system D-Bus thread panics (one domain's reader) | Network, Bluetooth, battery, VPN and failed-units all blank for the backoff (1 s), then read again | yes | `a_panic_in_the_session_is_logged_as_the_word_panic` (`sources/dbus/tests.rs:1044`) | `run_supervised` catches it like an outage (`sources/dbus/run.rs:20-60`); taps' locks recover from poison (`sources/dbus/tap.rs:55,63,178`) | ok | — |
| The resources reader panics | The whole daemon ends (bar, launcher, notifications, wallpaper all gone): the reader runs on the loop, not on a thread | partly (systemd unit only) | no (only static no-`unwrap` lists, `NO_THREAD_NOR_COMMAND` names `sources/resources/` for another rule: `tests/guardrails.rs:1762`) | ARCHITECTURE "the resources reader (no thread: it runs on the loop)"; no guard around its tick; its parsers are careful (`sources/resources/mod.rs:70-76`, `net.rs:82`) | weak | see "a panic in the main loop" (static) |
| A panic drawing or handling the launcher (and the Tools box, clipboard, windows, kill list, which are launcher modes) | The box closes, a waiting `--dmenu` client gets an error, the bar goes on; one line `launcher error in <what>` | yes | `a_panic_inside_guarded_returns_none_and_is_logged`, `the_release_profile_unwinds_so_guarded_can_catch` (`features/launcher/host/tests.rs:275,289`) | `guarded`/`launcher_guarded` on every entry point: key, pointer, scale, output, deferred draw (`features/launcher/host.rs:56-70,344-350,361`; `wayland/layer.rs:12-14`; `startup.rs:768`) | ok | — |
| A panic in the notes pad, the capture selector or the colour picker | The surface closes, the bar goes on | yes | panic hook test `the_installed_hook_logs_the_place_never_the_payload` (`tests/panic_hook.rs`) for the log; the guards mirror the launcher's | `notes_guarded` (`features/notes/app.rs:181,213`), `select_guarded`, `pick_guarded` (`features/captures/select_app.rs:193,292`, `pick_app.rs:299`) | ok | — |
| A panic drawing the quick panel, a bar popup (calendar, media, power, timer…), a notification bubble or the OSD | The whole daemon ends: these run unguarded inside the calloop dispatch | partly (systemd unit only) | no runtime test; static guardrails forbid `.unwrap()`/`.expect(`/`panic!(` in their files (`the_quick_panel_has_no_panicking_path`, `the_notification_server_has_no_panicking_path`, `the_osd_has_no_panicking_path`, `tests/guardrails.rs:2718,2423,2501`), but not indexing or slicing (`panicking_index` is applied only to launcher, notes, Tools and Shield files: `tests/guardrails_launcher.rs:185`, `guardrails_notes.rs:101`, `guardrails_tools.rs:176`, `guardrails_shield.rs:143`) | no guard on `popup.rs`, `features/notify/bubbles_surface.rs`, `features/osd/`; the bar's own draw (`wayland/surfaces.rs:93-101`) indexes `surfaces[i]` | weak | extend `panicking_index` to the quick, popup, notify and OSD lists (test); and the loop-level remedy below (static) |
| A panic in the main loop (bar draw, `on_bar_message`, a Wayland handler) | Bar, wallpaper, notifications (the server is the daemon), tray, OSD and every key bind's surface vanish at once; a key bound to `alpheus-launch` then does nothing visible (exit 3 on stderr) | partly: yes under `Restart=on-failure`, no under compositor autostart | no | nothing catches around `event_loop.dispatch` (`startup.rs:755`); the panic unwinds out of `run` and `main` exits 101 (`main.rs:10`); the release profile unwinds (`Cargo.toml:60-63`, pinned by `the_release_profile_unwinds_so_guarded_can_catch`) | weak | catch the unwind around `dispatch` and restart in place with the existing `exec_self` (`startup/stop.rs:79`, same pid, what "Reload the bar" already does), at most once a minute, else exit 101 as today (static, plus one headless test with a test-only panic verb) |

## The compositor and outputs

| Failure | What a person sees | Back | Tested | Evidence | Verdict | Remedy idea (cost) |
|---|---|---|---|---|---|---|
| The compositor crashes or restarts (Wayland connection drops) | The bar ends with the compositor, exit 0, line `end of session` | yes under compositor autostart (the new compositor runs it); no under the systemd unit (`Restart=on-failure` ignores 0) when the compositor restarts inside a living session | `compositor_crash_is_an_end_of_session_exit_code_0` (`tests/headless_session.rs:209`) | EPIPE/ECONNRESET read as end of session (`startup.rs:288-299`), decided 2026-10-04 (comment in the test) | ok (by decision); the systemd case is a doc gap | `docs/install.md`: say that a compositor restarted without ending `graphical-session.target` needs `Restart=always` or the compositor's autostart (config) |
| A Wayland protocol error or other loop failure | The bar ends, exit 1 | partly (systemd unit only) | `only_one_daemon_at_a_time` shows exit 1 for the lock; no test for a loop failure | `startup.rs:759-762` | ok | — |
| The compositor IPC socket drops while Wayland lives (Hyprland/niri/Mango/Sway IPC) | Workspaces "–", then back within the backoff (1 s doubling to 30 s) | yes | `hyprland_flapper_backs_off`, `sway_flapper_backs_off`, `niri_flapper_backs_off`, `mango_flapper_backs_off`, `the_mango_path_is_read_again_at_each_session` (`sources/tests.rs:316-399`) | `sources/mod.rs:57,95-160` | ok | — |
| An output unplugged (bar only) | Its bar goes, the others stay; it comes back with the screen | yes | `one_bar_per_output_and_hot_plugging` (`tests/headless_session.rs:172`) | `wayland/outputs.rs:42-66`, `wayland/surfaces.rs:42-64` (pool shrunk) | ok | — |
| An output unplugged with the launcher or Tools open on it | The box closes | yes | `output_unplugged_while_the_launcher_is_open` (`headless_session/launcher.rs:470`) | `wayland/outputs.rs:44` | ok | — |
| An output unplugged with a bar popup open (calendar, tray menu, media, quick panel) | The popup closes with its bar | yes | `an_output_going_away_closes_the_calendar`, `the_menu_closes_when_its_output_goes` (`headless_session/menus.rs:632,286`); the quick panel shares the path but has no test of its own | `popup_output_gone` (`popup.rs:709-719`) from `remove` (`wayland/surfaces.rs:48`) | ok | quick panel unplug in `headless_session/quick.rs` (test) |
| An output unplugged with the OSD or bubbles on it | The OSD pill is dropped; bubbles move to another output | yes | `osd_the_pills_own_output_going_away_drops_it`, `osd_another_output_going_away_leaves_the_pill` (`headless_session/osd.rs:332,315`), `an_unplugged_output_holding_the_bubbles_brings_them_back_elsewhere` (`headless_session/notifications.rs:479`) | `wayland/outputs.rs:50-51` | ok | — |
| An output unplugged with the notes pad, the capture selector, the picker or the voice pill on it | The surface closes (the pad saves first, as any close does) | yes | no headless test; code only | `features/notes/surface.rs:518-525`, `features/captures/select_app.rs:393`, `pick_app.rs:390`, `wayland/outputs.rs:45-52` | ok (code) / weak (untested) | one headless unplug test for the pad (test) |
| A new output plugged | It gets a bar, the wallpaper, and a scrim if the launcher or pad is open | yes | `one_bar_per_output_and_hot_plugging`, `hot_plugged_output_gets_the_wallpaper` (`headless_session/wallpaper.rs:243`), `hotplug_applies_the_matching_profile_once` (`headless_session/displays_hooks.rs:97`) | `wayland/outputs.rs:14-22` | ok | — |
| A scale or resolution change while a surface is open | Redrawn at the new scale | yes | `a_bubble_follows_the_scale_from_1_to_2_and_back` (`headless_session/notifications.rs:526`), `a_resolution_or_scale_change_redraws_it` (`headless_session/wallpaper.rs:279`); launcher, pad, popups: no headless test | every surface kind routed (`wayland/layer.rs:9-34`, `popup.rs:722`) | ok (code) / weak (only bubbles and wallpaper tested) | a scale flip with the launcher and a popup open (test) |

## Buses and services

| Failure | What a person sees | Back | Tested | Evidence | Verdict | Remedy idea (cost) |
|---|---|---|---|---|---|---|
| The session bus goes away and comes back | The tray empties for good; media and the notification server (on the same connection) stop: new notifications fail at the sender, the media module keeps what it had | no (until the daemon restarts) | `a_closed_session_bus_empties_the_tray_once` (`headless_session/tray.rs:81`), `the_bus_going_away_is_closed_once` (`tests/tray_private_bus.rs`) | decided: "A closed session bus is never reconnected" (`docs/decisions.md:723`); `features/tray/bridge.rs:275-290` drops the tray object | ok by decision (a session bus restart ends the session in practice) | — (a reconnect would need a timer; not worth it) |
| The system bus goes away and comes back | All system modules "–"; read again within the backoff (at most 30 s after a long outage) | yes | unit, fake bus: `the_bus_going_away_during_the_wifi_read_is_a_bus_outage`, `an_outage_blanks_only_what_it_covers_during_the_backoff` (`sources/dbus/tests.rs:310,960`); private bus: `a_disconnect_mid_call_is_an_outage_never_an_absence` (`tests/dbus_private_bus.rs:362`); no test restarts a private bus at the same address and sees the thread reconnect | `sources/dbus/run.rs:20-80` | ok (weak test) | a private-bus test that kills and restarts the bus and waits for the Wi-Fi row (test) |
| NetworkManager restarts | Network shows "–" (Wi-Fi and VPN dropped, never shown stale), read again after 1 s | yes | `an_outage_in_one_domain_is_published_then_retried`, `a_domain_outage_resends_no_wifi`, `a_network_outage_resends_no_vpn` (`sources/dbus/tests.rs:149,1063,1114`); no private-bus NM restart | `sources/dbus/run.rs:60-70` | ok | — |
| UPower appears late or restarts | Battery appears when UPower does | yes | `upower_absent_is_asked_for_once_and_the_battery_comes_in_when_it_appears` (`tests/dbus_private_bus.rs:245`) | `NameOwnerChanged` match (`sources/dbus/tests.rs:93`) | ok | — |
| BlueZ restarts | Bluetooth re-read from the new owner; the panel's Bluetooth view dropped until then | yes | `bluez_restarting_reads_the_new_owner` (`tests/bluetooth_private_bus.rs:91`), `a_bluetooth_outage_resends_no_bt_view` (`sources/dbus/tests.rs:654`) | `sources/dbus/run.rs:70-78` | ok | — |
| systemd (system or user manager) restarts | Failed-units count resubscribes | yes | `a_systemd_restart_resubscribes` (`tests/dbus_private_bus.rs:750`), `a_user_manager_restart_resubscribes` (`tests/failed_private_bus.rs:55`) | — | ok | — |
| PipeWire restarts | Volume "–", back within 1 to 30 s (`pw-dump` exits with PipeWire and is started again) | yes | `pw_dump_exit_dash_then_restart` (`sources/sound.rs:109`), `a_restarted_stream_keeps_publishing_the_sinks_while_the_panel_is_open` (`pipewire/tests.rs:577`) | the initial dump alone is not a success, so a PipeWire that crash-loops backs off to 30 s (`sources/mod.rs:136-143`) | ok | — |

## State files

| Failure | What a person sees | Back | Tested | Evidence | Verdict | Remedy idea (cost) |
|---|---|---|---|---|---|---|
| Disk full or read-only when the notes pad saves | The pad's title row says `not saved`; a close that fails keeps the text in memory and shows it at the next open; lost if the daemon stops meanwhile | yes | `notes_a_failed_close_save_is_kept_for_the_next_open`, `notes_a_kept_text_never_overwrites_a_newer_file` (`headless_session/notes.rs:141,200`), switch refused: `headless_session/notes_tabs.rs:160` (all with a 0500 directory, the same `write_private` error path as ENOSPC) | `state_file.rs:82-95` (temporary removed on failure); `docs/features/notes.md:34-40` | ok | — |
| Disk full or read-only when the control center saves a setting | The center shows `settings were not saved`; nothing changes | yes | `a_write_that_fails_changes_nothing` (`features/settings/app/tests.rs:86`) | the saved value is rolled back on a failed write (`features/settings/app.rs:130-139`, `167-170`) | ok | — |
| Disk full when the launcher history, the timer, the wallpaper choice or the voice state is written | Nothing on screen; one log line each (`launcher history not saved`, `timer: state could not be saved`, `wallpaper: not saved`, `voice: state not saved`); the next write tries again | yes | `a_failed_write_is_an_error_never_a_panic` (`state_file.rs:374`) | `features/launcher/run.rs:173-177`, `features/timer/app.rs:504-508`, `features/voice/app/state.rs:59-60` | ok | — |
| Disk full when the center saves a display profile | `Profile "X" not saved: <error>` toast | yes | `tests.rs:817` in `alpheus-center/src/app/displays/` (no directory case) | `alpheus-common/src/displays/profiles.rs:203-212`: a failed write leaves `displays.toml.tmp` behind (not removed, unlike `write_private`) | ok (minor litter) | remove the temporary on failure, as `state_file::write_private` does (static) |
| Clipboard history on a daemon restart | Empty history | — | — | kept in memory only, by design (`docs/features/clipboard.md:16-17`) | ok | — |
| A malformed `settings.toml` (the center's overlay) at start | The bar starts on `bar.toml`'s values with no word on screen (one log line `settings: file not read`); the first change made in the center then **replaces the unreadable file** with that one key: every other saved setting is lost | no | `a_file_that_is_not_toml_is_ignored_and_kept` (`features/settings/tests.rs:95`) pins "kept" only until the next write | `features/settings/mod.rs:118-121` starts from an empty `SettingsApp`; `app.rs:129-130` writes `saved` whole. Contrast: the display profiles refuse to save over an invalid file (`alpheus-center/src/app/displays.rs:754-760`), and an invalid `bar.toml` gets a bubble (`features/config_errors/mod.rs:1-3`) | weak | say it in a bubble through `config_errors` as for `bar.toml`, and refuse writes (or move the bad file aside to `settings.toml.bad`) until it is fixed or reset (static) |
| A `settings.toml` cut to zero bytes (a crash right after the rename: `write_private` does not `fsync`, `state_file.rs:15`) | All saved settings silently gone: an empty file parses as an empty overlay | no | no | `features/settings/file.rs:142-160` (empty text is valid TOML) | weak (rare: ext4 and btrfs flush a rename over an existing file) | `fsync` the temporary before the rename for this one file, written only on a change in the center (static) |
| A malformed timer, DND, wallpaper or history file at start | Timer: dropped, one line, idle; DND: off; wallpaper: none re-applied; history: bad lines skipped | yes | `loading_reads_a_good_file_drops_a_bad_one_and_ends_silently` (`features/timer/app/tests.rs:119`), `parse_saved_refuses_what_is_out_of_bounds` (`features/timer/tests.rs:312`), `read_dnd_returns_the_text_capped` (`state_file.rs:433`), `parse_and_to_text_round_trip`, `load_absent_is_empty_and_unreadable_says_so` (`features/launcher/history/tests.rs:109,201`) | `features/timer/app.rs:513-530`, `features/launcher/history.rs:81-115` | ok | — |
| A notes file that is not UTF-8 or over 64 KiB | Shown read-only with the invalid bytes as `�` | yes | `opening_model` tests (`features/notes/app.rs:468-495`) | `features/notes/store.rs:30-52`; `docs/features/notes.md:30` | ok | — |
| A `settings.toml` written by a newer alpheus (rollback) | Unknown keys ignored, counted in the log; the first change in the older center rewrites the file without them: the newer keys are lost | no | no | `features/settings/file.rs:138-160` ("None of them is kept"), `print` writes only known keys (`file.rs:184`) | weak | keep unknown tables verbatim when rewriting (static) |
| A timer file written by a newer alpheus | The running timer is dropped at start (one line) | no | `parse_saved_refuses_what_is_out_of_bounds` covers unknown forms | `features/timer/mod.rs:455-520` | ok (a timer is short-lived) | — |
| A DND file written by a newer alpheus | Read as plain on, documented | yes | `read_dnd_returns_the_text_capped` | `docs/cli.md:145` | ok | — |

## Processes and clients

| Failure | What a person sees | Back | Tested | Evidence | Verdict | Remedy idea (cost) |
|---|---|---|---|---|---|---|
| The control center's terminal closed while it saves a setting | Either the daemon saved it (atomic rename) or nothing changed; the reply to a gone client is only logged | yes | `a_client_closing_early_fails`, `a_reply_to_a_vanished_client_is_only_logged` (`tests/launcher_socket.rs:277,364`), `a_write_that_fails_changes_nothing` | the daemon writes, not the center (`features/settings/app.rs:129-146`); `state_file.rs:82-95` | ok | — |
| `alpheus-launch` (any bound key: launcher, Tools, quick panel, notes…) with the daemon not running | Nothing on screen; the key seems dead. `alpheus-demon is not running` goes to stderr (the compositor's log), exit 3 | no | `an_unreachable_daemon_exits_3_not_running` (`alpheus-launch/tests/client.rs:342`) | `alpheus-launch/src/lib.rs:309-320,361` | weak (after a main-loop panic under compositor autostart, every key is dead) | `docs/install.md`: show the `alpheus-launch --toggle \|\| <fallback>` bind pattern that `docs/cli.md:244` already gives for scripts (config); the control center already falls back to its terminal (`docs/cli.md:25-29`) |
| `alpheus` (control center, Super+A) with the daemon not running | The center opens in `launcher.toml`'s terminal | yes | `tests.rs` around `alpheus-center/src/app/run.rs:577` | `docs/cli.md:25-29` | ok | — |
| Two daemons started | The second exits 1 with `alpheus-demon is already running (pid N)` | yes | `only_one_daemon_at_a_time` (`tests/headless_session.rs:229`, `lock.rs:66`) | `lock.rs:39-60` (`flock`) | ok | — |
| The daemon killed (SIGKILL) and started again | Clean start: the stale socket replaced, capture leftovers removed, `pw-dump` gone with the old daemon | yes | `a_stale_socket_left_by_a_dead_listener_is_replaced` (`tests/launcher_socket.rs:153`), `a_start_clears_the_capture_files_a_killed_daemon_left` (`headless_session/captures.rs:521`), `pw_dump_dies_with_the_daemon` (`tests/headless_session.rs:242`) | `features/launcher/socket.rs:114-120`; `PR_SET_PDEATHSIG` on the one stream (`alpheus-common/src/exec/system.rs:430-436`) | ok | — |
| The lock screen when the daemon that started it dies | Nothing: the locker runs in its own session | yes | no direct test | every command is double-forked and `setsid` (`alpheus-common/src/exec/system.rs:181-196,259-263`) | ok | — |
| The lock screen itself crashes | The session stays locked on the compositor's fallback (red on sway); the way out is a second TTY | no | `killing_the_locker_leaves_sway_locked` (`alpheus-lock/tests/headless_lock.rs:76`); no test that a second `alpheus-lock` can take the abandoned lock over | `docs/features/lock.md:22-23,33-35` | ok for security / weak for recovery | test that a new locker relocks an abandoned session on sway, and document the TTY command (`WAYLAND_DISPLAY=… alpheus-lock`) in `lock.md` (test, config) |
| The polkit resident ends cleanly with a prompt open | The card goes | yes | `dropping_a_running_prompt_ends_it` (`alpheus-polkit/src/prompt/tests.rs:148`) | `alpheus-polkit/src/prompt.rs:75-80` | ok | — |
| The polkit resident crashes (SIGKILL, abort) with a prompt open | The card stays on screen and keeps the keyboard; the password typed into it reaches a request polkitd has already dropped; the card also holds the one-card turn, so a keyring or pinentry card asked meanwhile waits until Escape | partly (Escape clears it) | `a_crashed_prompt_answers_cancelled_and_the_agent_stays` (`tests/polkit_private_bus.rs:87`) covers the other way round only | the prompt gets its request on stdin, which is closed at once (`alpheus-polkit/src/prompt.rs:28-43`), no `PR_SET_PDEATHSIG`, no watch on the parent; the turn: `alpheus-card/src/turn.rs:1-10` | weak | set `PR_SET_PDEATHSIG` (SIGTERM) in the existing `pre_exec` of `Prompt::start` (static) |
| gcr's caller (gnome-keyring) dies with the keyring card open | The card is withdrawn | yes | `In::Vanished` path (`alpheus-keyring-prompt/src/bus.rs:11-12,223-231`) | `NameOwnerChanged` match plus `GetNameOwner` | ok | — |
| gpg-agent dies with the PIN card open | The card goes, exit 0 | yes | `crates/alpheus-pinentry` tests (stdin closed) | `alpheus-pinentry/src/app.rs:12-13` | ok | — |

## Weak and broken, in one place

No row is `broken`. The weak ones, most valuable first:

1. **A panic outside the guarded surfaces ends the daemon** (main loop, resources reader, quick
   panel, popups, bubbles, OSD), and under the compositor autostart `install.md` recommends,
   nothing brings it back: no bar, no notifications, and every bound key dead. Remedy: catch
   around `dispatch` and `exec_self`, rate-limited (static).
2. **An unreadable `settings.toml` is silent and then overwritten** by the first change in the
   center, losing every other saved setting. Remedy: a `config_errors` bubble and no write over an
   unreadable file (static).
3. **An orphaned polkit card** after the resident crashes holds the keyboard and the one-card turn.
   Remedy: `PR_SET_PDEATHSIG` in `Prompt::start` (static).
4. **A rollback loses the newer keys of `settings.toml`** at the first change (static).
5. **A zero-length `settings.toml` after a crash** (no `fsync`) reverts every setting (static).
6. **`alpheus-launch` with no daemon is invisible** (config: a fallback bind pattern in
   `install.md`).
7. Test gaps where the code is right: quick panel, notes pad and capture unplug; scale change with
   the launcher or a popup open; a private system bus restarted at the same address; a second
   locker taking over an abandoned lock; `panicking_index` on the quick/popup/notify/OSD lists (test).
8. `displays.toml.tmp` left behind on a failed profile save (static).
