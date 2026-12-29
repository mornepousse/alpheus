# Measurements

What alpheus costs in memory and wake-ups, how it is measured, and how it
compares with other shells. Updated with every delivery that costs anything
(see [CONTRIBUTING](../CONTRIBUTING.md#documentation)).

## Method

- **Release builds only.** The budget tests refuse a debug build: it inflates
  PSS by roughly 2x (measured 2026-10-05: startup with every module 17.4 MB
  in debug against 7.8 MB in release), which would either fail a budget tuned
  for release or pass one loosened to fit debug (header of
  `crates/shell/alpheus-daemon/tests/memory.rs`).
- **Back to back against a base commit.** A delivery is measured against the
  commit just before it, usually three runs each (a row says when it was not), each build in its own target
  directory, on the same machine in the same sitting.
- **Trust the deltas, not the absolutes.** PSS drifts by about ±0.5–1 MB
  between boots (shared libraries are counted proportionally, the page cache
  moves), so a figure is compared with the base's figure from the same
  session, never with an older absolute.
- **Leak bounds are on anonymous memory.** The tests that bound growth over
  cycles read `Anonymous:` (heap, thread arenas, stacks, written data) from
  `smaps_rollup`, and print total PSS and the shm pools instead of asserting
  them: file-backed pages (code, fonts) and the compositor's mapping of the
  pools move by ±200 KB or more with whatever else ran before.
- **PSS, not RSS.** `/proc/<pid>/smaps_rollup`, which splits shared pages
  between the processes that map them.
- **Wake-ups are counted on the event loop at rest.** A test lets the
  daemon idle for a window (typically 5 s) after the scenario it checks and
  counts the loop's wake-ups; the target is zero, apart from planned timers
  (the clock's minute tick, the resources interval). Tests also count the
  D-Bus and sound threads' wake-ups and the whole daemon's.
- **Startup budget.** PSS at start must stay under 15 MB (firm), and the
  steady state under 15 MB too (the resident budget of
  [`decisions.md`](decisions.md#everything-alpheus-keeps-resident-fits-in-15-mb-at-rest)), without growth, under a busy compositor and a busy
  PipeWire (`STARTUP_MAX_KB` and the header of `tests/memory.rs`).
- **No session involved.** The tests run a headless Sway with virtual
  outputs, a private D-Bus daemon replaying recorded NetworkManager, UPower
  and BlueZ replies, and a script standing in for `pw-dump`; nothing touches
  a real session.
- **Where the figures come from.** alpheus's own rows are release builds
  measured by `tests/memory.rs` on a headless Sway, as described above. Only
  the rows marked live, and the other shells' rows, were read on a real
  session (one laptop, Hyprland, three outputs). Each row names the test that
  produced it; most pages under `docs/features/` give the base commit and the
  run count of their delivery's measurement, and the rest are in the
  project's history.

## How to run

```sh
cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1
```

`--include-ignored` runs the budget tests, which are marked `#[ignore]` so
that a plain `cargo test` skips them, together with the few ordinary tests of
the file; the header of `tests/memory.rs` gives the same command with
`--ignored`, which runs the budget tests alone.

The file is a root and ten modules (`tests/memory.rs`, `tests/memory/*.rs`); a test of a module is
named by its path, so a rerun alone reads `--exact startup_tray::pss_under_budget_and_stable`, and
`-- --list` prints every path (a plain filter still matches the bare name). The root keeps the
shared helpers, the power menu and the timer tests (the scheduled-shutdown ones included: a guardrail
scans the root for them); the modules are `startup_tray` (launcher cycles, the startup budget,
resources, the tray, popups), `bar_modules` (theme, styles, media, notifications, OSD), `quick` (the
quick panel, the Wi-Fi, VPN and Bluetooth details, OSD kinds), `backends` (Sway and Mango reads, the
keyboard module), `res_priv_disp` (the resources popup, privacy and camera, displays),
`small_features` (small features, calculator, prefixes, notes, windows, hooks), `launcher_files` (the
recent files and Quick Look: the rows' and the preview's cost, nothing left behind, rest), `failed_clip`
(failed units, clipboard), `tools` (the Tools menu, wallpaper) and `shield_kill` (Shield, the kill
list, captures and recordings).

On the Nix setup, prefix it with `nix develop -c`. The tests need a headless
Sway, a `dbus-daemon` and the other tools of the dev shell; they never run
against the live session.

## Memory

How much RAM a desktop shell keeps resident, measured as PSS
(`/proc/<pid>/smaps_rollup`). [Method](#method) says which figures come from
the tests and which from a real session. Updated with every delivery; the per-task and per-delivery
logs are in [history/measurements-log.md](history/measurements-log.md).

### Compared with other shells

| Shell | Toolkit | Resident memory | What it covers |
|---|---|---:|---|
| **alpheus** | Rust, no toolkit | **≈ 12 MB** (re-measured 2026-11-26) | bar, notifications, OSD, launcher, sound source: the release memory suite's daemon (busy compositor and PipeWire, 5 plug cycles), 10.5 MB at startup, 11.3 to 11.9 MB at steady state (3 runs of `pss_under_budget_and_stable`, bound 15 MB); the figure is the test harness's, not a live session's |
| **alpheus** (target, everything replaced) | Rust, no toolkit | **≤ 15 MB budget at rest** | bar, launcher, notifications, OSD, wallpaper |
| waybar + mako + swayosd | GTK / C | ≈ 53 MB (see the note below) | bar, notifications, OSD |
| HyprPanel | GJS | ≈ 151 MB | bar, notifications, OSD (Hyprland only) |
| Wayle | Rust, GTK4 | ≈ 168 MB | bar, panels |
| ashell + swaync | Rust, iced | ≈ 194 MB | bar, notifications |
| Noctalia 4.7 | Quickshell (QML) | ≈ 517 MB | full shell (v5, a native C++ rewrite released in September 2026, not measured yet) |
| DankMaterialShell (trimmed) | Quickshell (QML) | ≈ 512 MB | full shell, sound/visualizer/weather/temperatures off |
| DankMaterialShell | Quickshell (QML) | ≈ 537 MB | full shell |
| Caelestia | Quickshell (QML) | ≈ 730 MB | full shell |

### alpheus, component by component

| Component | Memory | Notes |
|---|---:|---|
| Bar daemon, all modules + launcher, 3 outputs — at start | ≈ 8.0 MB | headless sway test, `tests/memory.rs`, recorded D-Bus services on a private bus; libdbus shared with the session; tray unused: `startup_pss_per_source` ("everything", 3 runs: 8,144–8,246 KB); ≈ 8.4–8.5 MB with the tray and 10 fake items (`startup_pss_with_the_tray_under_15_mb`, 3 runs: 8,614–8,701 KB, without the launcher module) |
| Bar daemon — after 8,300 events and 5 plug cycles | ≈ 9.6–9.7 MB | stable, 0 wake-ups at rest, the theme watch adds no wake-up, 6 threads (D-Bus through dbus-rs/libdbus: one thread; the launcher and the tray add none) |
| Tray, module present, no item | ≈ 0.4 MB | watcher + session connection only, no thread (376–392 KB) |
| Tray, 10 fake items (5 KDE-, 2 Qt-, 2 Chromium-style, 1 Steam-like) | ≈ 0.5 MB | 488–496 KB, ≤ 2 MB budget, `ten_fake_items_cost_at_most_2_mb`; menu and calendar popups freed on close (20 cycles: +32 KB in each of 3 runs) |
| Themes, 50 reloads (3 outputs repainted each time) | +0–444 KB | `theme_reloads_no_growth`: 0 KB in four of five runs, 444 KB in the first run after a build; 0 loop wake-ups at rest after a reload |
| Bar shapes, per style at start (all modules, 3 outputs), 23 styles | flat ≈ 8.0 MB in the older rows, 10.1–10.2 MB on this machine; every other style +0…+314 KB over flat | `startup_pss_per_style` over `BarStyle::ALL`, pc-simu, release, 3 runs (flat 10,241 / 10,132 / 10,136 KB). Over flat, min…max of the 3 runs: underline and powerline +0…+4, islands +4…+10, dots −12…−2, tab +68…+78, brackets +112…+126, floating, ghost, gradient, stripe, fade, capsules, rails, wells, dividers, float-islands +116…+126, wings +124…+130, powerline-round +138…+142, raised +176…+190, chips +258…+264, halo +276…+282, notch +292…+314. Each within the 512 KB bound and under the 15 MB budget; the larger ones are the styles with more masks, a taller or narrower buffer (floating family, notch) or extra shapes per module (halo, chips); masks are created on first use |
| Bar shapes, 69 style switches after 46 warm-up (3 outputs, all 23 styles cycled three times; floating reconfigures every bar) | +6 / +22 / +2 KB | `style_switches_no_growth`, 3 runs (9,510 → 9,516, 9,510 → 9,532, 9,544 → 9,546 KB; bound 768 KB); 0 whole-daemon and 0 loop-thread wake-ups in 5 s at rest under each of the 23 styles, 3 outputs (`at_rest_no_wakeups_under_each_style`, 1 run, bound 4) |
| Bar shapes, 23 styles linked in (17 added since the six-style row above) | within noise, slightly lower: `default_bar_at_start` −158…−146 KB (base 10,023 / 9,984 / 9,953 → 9,865 / 9,829 / 9,807 KB), `startup_pss_per_source` `everything` −100…−80 KB (base 10,377 / 10,326 / 10,290 → 10,277 / 10,233 / 10,210 KB) | stripped release binaries, bytes: `alpheus-demon` 8,561,592 → 8,614,840 (+52,248, +51 KiB), `alpheus` (control center) 2,094,080 → 2,102,272 (+8,192, +8 KiB); pc-simu, release, `nice -n 19`, under the memory lock, 3 alternating pairings against the merge-base with main (a3a15b39) in its own worktree and target directory. `Pss_File` of the daemon's `r--p` mapping 1,236 → 1,180 KB; `Pss_Anon` unchanged (1,132–1,148 KB both sides). `flat` pays only the style match; the base reads high on this machine, the sign is not a saving of the branch |
| Media module, no player (on the bar's own session connection, tray off) | 0–4 KB in mode `auto`; 286–395 KB in a fixed mode | `media_module_pss_without_and_with_players`, 3 runs (7.2–7.3 MB with it, 1 output): in mode `auto` that connection is the light/dark portal's, already open; in a fixed mode (`dark`) the module opens it, and the figure includes the connection itself; with the tray on it shares the tray's connection |
| Media, 3 fake players | 85–112 KB | same test, 3 runs; at most 16 players, strings capped at 256 characters, 8 artists |
| Media, 100 track changes | +0 KB | `track_changes_no_growth`, +0 KB in each of 3 runs (the titles reuse glyphs already drawn: the glyph cache's own bound is measured by the 8,300-events row); 0 loop wake-ups at rest with a player playing and the popup closed, tray on and off (`at_rest_no_wakeups_with_a_playing_player`); the popup's 1 s tick runs only while it is open and the track plays |
| Notifications server and bell, serving with nothing (own session connection, tray off) | 0–4 KB | `notifications_pss_idle_history_and_bubbles`, 3 runs (10.9 MB with it, 1 output): in mode `auto` that connection is the light/dark portal's, already open, as for the media row; with the tray on, it shares the tray's connection |
| Notifications, 50-entry history | 192–198 KB | same test; capped: app 64 B, summary 256 B, body 1 KiB, 6 actions; history in memory only |
| Notifications, 4 bubbles shown | 326–774 KB, −84…+76 KB once closed | same test; their surface and pool exist only while a bubble shows; 0 loop wake-ups at rest with a sticky bubble shown and once every bubble went (`at_rest_no_wakeups_with_notifications`) |
| OSD, module on, nothing shown | 0–96 KB | `osd_pss_idle_shown_and_gone`, 3 runs (10.9–11.0 MB with it, 1 output): the last sound state and three instants; no surface, no timer, no sysfs read until `alpheus-launch --osd brightness` |
| OSD, one pill shown | 4–30 KB, −38…−12 KB once gone | same test; its surface and pool exist only while it shows (1.3 s after the last change); a held key keeps one surface; 0 loop wake-ups at rest once it went (`at_rest_no_wakeups_after_the_osd`) |
| Keyboard module on (Mango) | anonymous +4 KB (each of 3 runs), PSS +68 KB over the same bar without it | `keyboard_module_pss_under_mango`, release, 3 runs under the build machine's exclusive measurement lock (8.9 MB with it, 1 output, the fake Mango): two short strings; no thread, timer, connection or child. The anonymous column is the figure that counts (PSS moves with the shared pages). 0 loop and 0 compositor-thread wake-ups in a 5 s window once a layout change is drawn, 3 runs (`at_rest_no_wakeups_with_the_keyboard_module`) |
| Keyboard module, layout changes (Mango) | anonymous +40 KB over the first 100, +0 KB over the next 100 (bound 8 KB), each of 3 runs | same test: monitors snapshots alternating two that differ only by the layout and the mode, 20 ms apart, each one drawn (the bar's redraw check reads both since this delivery). A longer run stays flat from 100 to 500 changes: the first 100 are the new letters' first rasterization (`fr resize`) and the allocator settling, not a cost per change |
| Keyboard module on (Sway) | anonymous +4 KB (each of 3 runs), PSS +68 KB over the same bar without it | `keyboard_module_pss_under_sway`, release, 3 runs under the build machine's exclusive measurement lock (9.0 MB with it, 1 output, the isolated Sway read as the compositor, with a two-layout virtual keyboard): the subscription adds the `input` and `mode` events and one `GET_INPUTS` per session, read and dropped. 0 loop and 0 compositor-thread wake-ups in a 5 s window once a layout switch is drawn, 3 runs (`at_rest_no_wakeups_with_the_keyboard_module`). Module off, the Sway source sends what it sent before (`keyboard_off_subscribes_to_two_events_and_never_asks_inputs`); `at_rest_no_wakeups_under_sway_and_mango`: 0 compositor-thread wake-ups in 3 runs, base and this one. `startup_pss_per_backend` (module off), each run alone, back to back against 25a11f09 in its own worktree and target directory: Sway 10,170 / 10,170 / 10,170 KB → 10,378 / 10,378 / 10,382 KB, but the fake Hyprland, whose code this delivery does not touch, moved the same way (10,034 / 10,042 / 10,042 → 10,186 KB ×3) and Mango too (10,098–10,102 → 10,242–10,246 KB): a shift of the whole binary (stripped 8,766,392 → 8,778,680 bytes, +12 KiB), not a Sway cost. Those pairings left a steady +56 KB with the module off on Sway alone (+52…+60 KB, each run within ±4 KB), unexplained. Split by `smaps_rollup` in a re-run, 3 pairings 25a11f09 → ecfe676a under the exclusive lock: Sway PSS +148…+152 KB, of which file-backed (`Pss_File`) +140…+148 KB and anonymous +0…+12 KB; the fake Hyprland +148…+199 KB (file +144…+195, anonymous +4…+8) and Mango +148…+156 KB (file +144…+148, anonymous +4…+8) the same: the whole step is the binary's pages, and this re-run shows no Sway-only remainder |
| 100 layout switches (Sway) | anonymous +16 KB over the first 100, +0 KB over the next 100 (bound 8 KB), each of 3 runs | same test: `input type:keyboard xkb_switch_layout next` by the harness on its private socket, 20 ms apart (English (US), French, alternated); each switch is one `input` event, published without a read of the tree or of the inputs |
| OSD kinds, linked in (default kinds) | within noise: `everything` −40…−48 KB (10,213 / 10,217 / 10,217 → 10,173 / 10,169 / 10,173 KB), `osd_pss_idle_shown_and_gone` module cost 0 KB before and after | stripped binary 8,778,680 → 8,795,064 bytes (+16 KiB); `startup_pss_per_source` and `osd_pss_idle_shown_and_gone`, release, back to back against ecfe676a in its own worktree and target directory on the build machine, 3 pairings, each under the exclusive measurement lock. The default `[osd] kinds` reads what the module read before |
| OSD kinds on: `bluetooth`, `dnd`, `profile` (modules `bluetooth`, `notifications`, `osd`, `quick`) | anonymous 0, +4, −4 KB; PSS −4…+0 KB in two runs, −168 KB in one (a shared-page shift) | `osd_kinds_pss_off_and_on`, release, 3 runs under the exclusive lock (9.3 MB, 1 output, fake BlueZ on a private system bus): three `Passive` values, a few words each. One Bluetooth pill: +34…+128 KB shown, −12…+86 KB once gone in PSS (the run whose on figure dropped 168 KB), anonymous +0…+8 KB; its surface and timer are the OSD's own |
| OSD kind `bluetooth` alone, no `bluetooth` module | `+ osd kinds` 9,212 / 9,216 / 9,096 KB vs. `bar only` 9,175 / 8,839 / 8,839 KB (+37…+377 KB): the BlueZ domain and the D-Bus thread it needs, under `+ D-Bus` (9,628 KB ×3) | `startup_pss_per_source`, same pairings (the base does not know the key). No `pw-dump`: a list without `volume` and `mic` starts none (`osd_without_sound_kinds_needs_no_sound`). 0 loop wake-ups in 10 s after a volume pill and then a Bluetooth pill went, 3 runs (`at_rest_no_wakeups_after_the_osd`, base 0 in 3 runs too) |
| OSD kinds `layout` and `track`, linked in (default kinds) | `everything` +72…+80 KB, steady (9,985 / 9,981 / 9,985 → 10,061 / 10,057 / 10,061 KB); `bar only` 8,827 / 9,175 / 8,843 → 8,919 KB ×3 | stripped binary 8,807,352 → 8,811,448 bytes (+4 KiB); `startup_pss_per_source`, release, back to back against 4498fb38 in its own worktree and target directory on the build machine, 3 pairings under the exclusive measurement lock. The default kinds take no new path (no layout read, no player). Split by `smaps_rollup` (a later run, 3 pairings, same base, exclusive lock): `everything` `Pss_File` 8,228 ×3 → 8,296 ×3 KB (+68), `Pss_Anon` 1,136 / 1,132 / 1,132 → 1,132 / 1,136 / 1,132 KB (−4…+4), `Pss_Shmem` 660 → 660 KB: the step lives in the binary's file pages, not in anything the daemon keeps |
| The OSD kinds and keyboard branch as a whole, linked in (default kinds, `keyboard` not in `modules`) | `everything` +40…+48 KB (10,048 / 10,044 / 10,048 → 10,088 / 10,092 / 10,088 KB), all of it `Pss_File` (8,252 ×3 → 8,296 ×3 KB; `Pss_Anon` 1,136 / 1,132 / 1,136 → 1,132 / 1,136 / 1,132 KB); `bar only` +172 KB (8,790 → 8,962 KB ×3), again all file pages (`Pss_File` 7,570 → 7,742, `Pss_Anon` 1,000 → 1,000 KB); `+ keyboard` 10,092 KB ×3 (+0…+4 over `everything`), `+ osd kinds` 9,335 / 9,331 / 9,335 KB | stripped binary 8,766,392 → 8,811,448 bytes (+44 KiB); `startup_pss_per_source` with a temporary `smaps_rollup` print, release, back to back against main (51ced748) in its own worktree and target directory on the build machine, 3 pairings under the exclusive measurement lock. `pss_under_budget_and_stable`: 10,560 / 10,548 / 10,595 KB at start, 11,968 / 11,984 / 11,952 KB after about 8,270 events (under 15 MB). `at_rest_no_wakeups_under_sway_and_mango`: compositor thread 0 in all 3 runs under both; whole daemon 0 / 0 / 2 under Sway (bound 4 in 5 s) and 0 ×3 under Mango |
| OSD kinds on: the five passive kinds (modules `bluetooth`, `notifications`, `osd`, `quick`) | anonymous +4, 0, 0 KB; PSS +4, +172, +172 KB (the default-kinds figure moved, the on figure held at 9,401–9,405 KB) | `osd_kinds_pss_off_and_on` with `layout` and `track` added, release, 3 runs under the exclusive lock (fake BlueZ, no session bus: `track` finds no player). One Bluetooth pill: +102…+106 KB shown, +124…+128 KB once gone in PSS, anonymous +0…+4 KB |
| OSD layout and track pills (fake Mango, a fake player on a private session bus) | anonymous +36, +40, +44 KB over 100 layout changes and 100 new titles, each showing a pill (bound 64 KB); PSS 8.3–8.4 MB | `osd_layout_and_track_pills_no_growth`, release, 3 runs under the exclusive lock, measured after one pill of each kind (the glyphs' and the surface's first use). The titles bring digits the first pill had not drawn (the glyph cache's own bound holds them); each kind keeps one short string. 0 loop wake-ups in 5 s once the last pill went, 3 runs. The base cannot show these pills (the test skips it) |
| Quick settings, module on, panel closed | 96–108 KB | `quick_pss_idle_open_and_closed`, 3 runs (8.0 MB with it, 1 output): the power profile's state, read once from the system bus (no daemon: one GetNameOwner), and the sound tap; no surface, no timer, no sink list. With `quick` alone in `modules`, the D-Bus source thread may start for that profile (the default modules already run it) |
| Quick settings panel, open | 444–448 KB, +340–344 KB over idle once closed | same test; the closed figure is the first open's one-time warm-up, not a leak: `/proc/<pid>/smaps` shows the binary's code pages (≈ +320 KB) and the font file's (≈ +64 KB) now resident, the heap and the shm pool back to idle's; 20 more open/close cycles −18…+36 KB over closed; its surface and pool exist only while it shows; 0 loop wake-ups at rest once it closed (`at_rest_no_wakeups_after_the_quick_panel`) |
| Quick settings, Wi-Fi detail open (40 access points, 32 listed) | 1,018–1,034 KB over the panel's module at rest, +656…+672 KB of the daemon's own once closed (+84…+100 KB of it anonymous) | `quick_wifi_pss_detail_open_and_closed`, 3 runs (8.0–8.1 MB at rest, 1 output; re-measured with the VPN row in the panel, VPN delivery's final fix wave): the D-Bus thread reads the access points and saved profiles only while the detail is open (five match rules, removed with it; a socket pair wakes it, no thread, no timer). Once closed, smaps: the binary's code pages +192 KB and the font file's +384 KB touched by the first open (file-backed, clean, one-time; how many depends on page-cache fault-around and the tests run before), the main heap (most likely the painter's glyph caches, bounded), the shm pools −56 KB; the D-Bus thread's arena back to idle's. The test bounds anonymous memory only (heap, thread arenas, stacks, the binary's written data; pools apart): closed ≤ rest + 256 KB, 10 more cycles ≤ closed + 128 KB (measured +0…+40); total PSS and the file-backed share are printed, not asserted. 0 loop and 0 D-Bus-thread wake-ups at rest after (`at_rest_no_wakeups_after_the_wifi_detail`) |
| Quick settings, Bluetooth detail open (20 devices) | +1.1–1.8 MB over the panel's module at rest, +412…+516 KB once closed | `bluetooth_detail_pss_with_20_devices_and_after`, 8 runs (8.3–8.4 MB at rest, 1 output): the D-Bus thread reads the devices only while the detail is open (no rule added). Open, the daemon's own memory +436…+540 KB and the shm pools +774…+1,240 KB (4 runs), the moving part (most likely the detail growing one row per device found while it is open, its buffers re-made at each height), all gone with the popup; the closed figure is the daemon's own (the first open's code, font and glyph-cache pages, as for the Wi-Fi detail), the pools back to idle's. 10 more cycles +40…+64 KB; 0 loop, 0 D-Bus-thread and 0 whole-daemon wake-ups at rest after (`bluetooth_at_rest_no_wakeups_after_the_detail`, 5 runs) |
| Quick settings, Bluetooth acting connection | +54…+116 KB | `bluetooth_acting_connection_cost`, 5 runs (the detail with it against the rows without it): a second system-bus connection with the pairing agent, open only while the detail is open or a call is in flight; no thread (6 either way); 0 loop wake-ups in 5 s while it idles |
| Quick settings, Bluetooth headset row | +12…+20 KB | `bluetooth_headset_row_cost`, 5 runs (the rows on a Bluetooth headset against a wired sink): the bluez5 device and its profiles kept from `pw-dump` (≤ 8 devices × 32 profiles), one row more |
| Quick settings, VPN detail open (10 profiles) | 846–854 KB over the panel's module at rest, +696…+704 KB of the daemon's own once closed (+60…+68 KB of it anonymous) | `quick_vpn_pss_detail_open_with_10_profiles_and_after`, 3 runs (8.0–8.1 MB at rest, 1 output; final fix wave): the D-Bus thread lists the profiles and reads their settings (no secret) only while the panel is open. Closed, the figure is the first open's one-time warm-up (smaps: the binary's code pages +192, the font file's +384…+448, the main heap), not a leak: the test bounds anonymous memory only, closed ≤ rest + 256 KB and 10 more cycles ≤ closed + 128 KB (measured +4…+72), the pools back to idle's; 0 loop, 0 D-Bus-thread and 0 whole-daemon wake-ups at rest after (`at_rest_no_wakeups_after_the_vpn_detail`, which also checks that a VPN change after the close is read by the network domain alone) |
| Quick settings, keyboard backlight row shown | +8…+20 KB anonymous over the same panel without it (open minus rest, the two daemons' own); in total PSS, the panel's open-minus-rest cost +3…+74 KB higher with the row than without it (a difference of each daemon's own open-minus-rest, not of the two open figures: the two daemons' absolutes drift ±0.1–0.5 MB) | `quick_pss_with_the_radio_rows`, release, 3 runs (8.3–9.3 MB at rest, 1 output): a fake `fake::kbd_backlight` LED (1 of 2) against `kbd_backlight = false`. The row is one line, a short `String` and three bytes, read at open and dropped at close: anonymous memory closed −4…+12 KB from rest and 20 more cycles +16…+56 KB over closed, on both sides; no fd, thread or timer; no command without a key |
| Quick settings' airplane mode, linked in (airplane mode delivery) | within noise at start (`everything` −120…+113 KB, `bar only` +28…+114, `+ launcher` −231…+32, both sides alternated) | binary 8,745,912 → 8,770,488 bytes (+24 KiB with the keyboard backlight row; this row +8 KiB over it); measured on pc-simu (quiet, load 0.1) against 07227887 in its own worktree and target directory, release, back to back, 3 alternated runs each, on `startup_pss_per_source`. `quick_pss_idle_open_and_closed` with no radio row shown (the harness's LED and rfkill folders empty): open costs 444–450 KB over rest against 334–390 on the base (paired +58…+116), closed +314…+320 against +250…+260, 20 more cycles flat on both: about +60…+80 KB the first open takes once and keeps, never growing. This compares both rows (the branch) against main, and it is the same figure as the one already seen with the keyboard backlight row alone (+426…+462 against +362…+398, row above): the airplane mode row adds nothing to it. Attributed with smaps at the headless proof (the row after next). The base's cycle bound failed once in three runs (+853 KB, 9,817 vs 8,964), the new side passed all three. `rfkill` is an external system tool the tests never run: no figure for it |
| Quick settings, airplane row shown (with the keyboard backlight row) | +0…+12 KB anonymous over the same panel without both rows (each daemon's own open minus rest); in total PSS the open-minus-rest cost is +26…+40 KB higher with them (+470…+482 against +440…+450) | `quick_pss_with_the_radio_rows`, release, pc-simu, 3 runs (9.6–9.7 MB at rest, 1 output): a fake `fake::kbd_backlight` LED and a fake rfkill folder (`rfkill0` wlan, `rfkill1` bluetooth, both on) against `kbd_backlight = false`, `airplane = false`. Two lines, a short `String` and a byte, read at open and dropped at close: anonymous memory closed +4…+12 KB from rest and 20 more cycles +48…+64 KB over closed, on both sides alike; no fd, thread or timer; no command without a key |
| Quick settings, both radio rows, headless proof (re-measured against main) | shown, +28…+34 KB PSS more open-minus-rest than without them (+474…+480 against +440…+452), +0…+8 KB anonymous (one run −4); the first open keeps +58…+72 KB more than main's whether the rows show or not; 0 wake-ups at rest, whole daemon and loop | pc-simu (quiet, load 0.0), release, against 07227887 (main where the branch starts) in its own worktree and target directory, 3 alternated runs, each under the exclusive memory lock. `quick_pss_idle_open_and_closed`: panel cost 444–458 KB over rest against 380–382 on the base (paired +62…+76), closed +314…+328 against +254…+256 (+58…+72), 20 more cycles +52…+56 over closed on both. `at_rest_no_wakeups_after_the_quick_panel`: 0 whole-daemon and 0 loop wake-ups in 10 s on both, 3/3. `quick_pss_with_the_radio_rows`: anonymous closed +12…+32 KB over rest with the rows (+4…+12 without), 20 more cycles +28…+56 over closed (without +48…+56). **smaps attribution of the first-open extra** (a temporary test, not kept, printing PSS by kind of mapping at rest, open and closed, 3 runs per build): the binary's code pages grow +256 KB at the first open against +192 on the base, every run, and stay once closed: that is the whole extra (64 KB = 16 pages of 4 KiB). The font file +128 KB on both, the main heap +16…+32 KB open against +16…+20 and back within +0…+24 once closed (base −8…0), the shm pools +36…+42 open and −68…−74 closed on both, libraries unchanged. The same +256 KB shows with `kbd_backlight = false` and `airplane = false`, where nothing is read and neither row's code runs, so it is not the rows' reads: the open path's code sits on 16 more pages in a binary 24 KiB larger (how the linker lays the functions out), paid once per daemon. `rfkill` and `brightnessctl` are external tools the tests never run: no figure |
| UI refresh, quick panel | module at rest 0–104 KB (base 0–100); open 316–338 KB over rest (base 256–274); closed +208…+210 KB over rest (base +126…+148, the first open's one-time warm-up); 20 more cycles −28…−4 KB over closed (base −2…+44) | `quick_pss_idle_open_and_closed`, 3 runs each (the 0–100 KB "module at rest" is not a cost of the module: an anonymous-memory step of ~110 KB that flips on both trees, smaps-attributed by the final review of the resources items delivery): the panel costs +60…+80 KB more open and after its first open than before (most likely the switch and labelled-button drawing's code and glyph pages, not attributed with smaps); within the test's bounds (closed ≤ idle + 512 KB, 20 cycles ≤ closed + 128 KB); 0 loop and 0 whole-daemon wake-ups at rest after (`at_rest_no_wakeups_after_the_quick_panel`) |
| UX passes (`docs/ux-passes`: config errors on screen, dim Tools rows, Reload by default, the launcher's right click, the notes and notifications help rows) | startup +76…+84 KB PSS on every backend and style, all of it the binary's file pages (anonymous unchanged); quick panel closed: anonymous +4 KB over rest (main +36), total PSS +576 (main +344) | pc-simu, release, the whole memory suite back to back against main (f5479a8d), each in its own worktree and target directory under the exclusive lock, one run each: 127 passed and the same 5 failed on both (`launcher_calc`, `launcher_prefixes`, the two `launcher_symbols` open costs over 1,536 KB, and `at_rest_no_wakeups_after_the_resources_popup` with 1 wake-up), so none is the branch's; open costs on the branch within −244…+124 KB of main's. `quick_pss_idle_open_and_closed` failed 5 of 5 on its old total-PSS closed bound: smaps put the whole step in the binary's code pages (+448 KB at the first open against +256, rodata +64), the open path unchanged in a binary 20 KiB larger, the font, heap and pools as on main. The bound now reads anonymous memory (closed ≤ rest + 128 KB; owner's go, 2026-12-20); a mutation keeping 512 KB per open fails it (1,640 KB against 1,120). No thread, timer, poll or dependency added |
| Typed launcher boxes, open (calculator `6*7`, `:face`, `:fleche` with and without a Nerd Font, `~report`) | over the warmed closed box: anonymous +168…+504 KB (bound 768), shm pools +1,824…+1,830 KB (bound 2,048), whole PSS +1,904…+2,246 KB | pc-simu, release, one run each, 2026-12-20. The whole-PSS bound of 1,536 KB, set for the 60 × 15 box, failed on every run since every mode took the Tools menu's box (106 × 30 cells): the step is the box's pixel buffers, gone with it. The open bound now reads the daemon's anonymous memory and the pools apart (owner's go, 2026-12-20); `~report` keeps its 3,072 KB whole-PSS bound. A mutation keeping 1 MB per open reads +1,448 KB anonymous and fails. `at_rest_no_wakeups_after_the_resources_popup` read 1 loop wake-up in about one run of three: strace showed the loop's clock armed for the wall clock's next minute (it ticks every minute with or without the clock module, for the timed do-not-disturb, the focus timer and the night light), inside the 10 s window when the run started late in a minute; the run now starts near a minute's start, 0 wake-ups in 6 of 6 runs |
| Captures, one cycle (a whole screen, or an area picked with a drag; copy command `cat`) | anonymous memory +8…+16 KB over 10 more captures (1,040–1,080 KB after two, 1,052–1,096 KB after twelve, 3 runs; limit 64 KB); PSS at rest 9.2–9.4 MB | `at_rest_no_wakeups_after_a_screen_capture`, release, headless sway, 1 output (1280 × 720): the frame (3.6 MB), the image and the PNG are gone with each capture: each has its own mapping since the mmap threshold is pinned at 128 KiB (decisions.md, "Large blocks are always mapped on their own"); without the pin one frame's worth stayed from the third capture on (1,080 → 4,740 KB, 3 runs of 3); threads 5 before and after (the `alpheus-capture` thread lives only while it encodes and copies); 0 loop wake-ups in 5 s at rest after; the frame deadline's timer is armed only while a frame is awaited. The `png` crate costs ≈ 78 KB in the stripped binary (see decisions.md) |
| Colour picker, one pick (the frozen output, a click; copy command `cat`) | PSS +7.6 MB while open (9.35–9.46 → 17.00–17.10 MB, of which the surface's shm pool 3.7 MB); anonymous memory −12…+12 KB over 10 more picks (1,056–1,080 KB after two, 1,064–1,068 KB after twelve, 3 runs back to back; limit 64 KB) | `at_rest_no_wakeups_after_a_colour_pick`, release, headless sway, 1 output (1280 × 720): the frame (3.6 MB) belongs to the open picker and goes with it, the pool with its surface; threads 5 before and after (the `alpheus-capture` thread lives only while it copies the value); 0 loop wake-ups in 5 s at rest after. No new dependency, thread or timer; +32 KB in the stripped daemon (8,471,480 → 8,504,248 bytes, release, back to back against the commit before) |
| Annotate, OCR and recording through external tools (the tools and the recorder as watched children, the privacy source) | stripped daemon +36 KiB (8,508,344 → 8,545,208 bytes, release, against 815f2c7 in its own target directory). Recording: PSS +227…+231 KB while the recorder runs (9,360–9,364 → 9,587–9,595 KB), anonymous memory +0…+4 KB over 10 more recordings (1,056–1,064 KB after two, 1,060–1,064 KB after twelve, 3 runs; limit 64 KB); 2 daemon wake-ups in 5 s while it records (bound 4), none of them the recording's: traced per thread every 50 ms over the same timing as the test (release, 3 windows plus a 12 s one), the recorder's pidfd and every other thread stay quiet while it records, and the only wake-ups are the loop thread's, two at the first 0.1 s of a minute when a window crosses one (the `clock` module of the test's bar: its minute tick and the redraw it makes) and one 0.5 s after a stop (the privacy indicator's off-delay, `OFF_DELAY`); a window that crosses no minute shows 0, 0 at rest after. Screenshots, area selector and picker within noise of the base: PSS at rest 9,248–9,364 KB against 9,344–9,456, anonymous after 10 more captures 1,068 KB against 1,108, picker open +7,839…+7,853 KB against +7,653…+7,663 (3 runs each side, back to back) | `at_rest_no_wakeups_after_a_recording` (fake recorder: a shell loop until SIGINT), `at_rest_no_wakeups_after_a_screen_capture`, `at_rest_no_wakeups_after_an_area_capture`, `at_rest_no_wakeups_after_a_colour_pick`, release, headless sway, 1 output (1280 × 720); threads 5 before, during and after (no thread waits for a tool or the recorder: one pidfd on the loop while it runs). An annotation editor or recognizer costs the daemon the same: one pidfd while it runs, and the worker thread for the copy |
| mmap threshold pinned at 128 KiB (daemon-wide, decisions.md "Large blocks are always mapped on their own") | launcher: open +1791…+1951 KB (base +1927…+1995), after one cycle −56…−120 KB and after 50 more −136…−148 KB vs base (10,325–10,333 against 10,461–10,473); launcher sources and quick panel within noise | back to back against a40bacb in its own target directory, release, 3 runs each side: `launcher_open_close_cycles_no_growth`; `launcher_sources_pss_latency_and_rest` (after 21 opens 9,961–10,039 KB against 9,975–10,077, open latency median 1.19–1.28 ms against 1.20–1.34 ms); `quick_pss_idle_open_and_closed` (open +380…+394 KB against +380…+390, closed 9,598–9,604 against 9,594–9,600, 20 cycles 9,650–9,656 on both); `startup_pss_per_source` the same on both sides |
| Kill list (`alpheus-launch --kill`), open and closed | PSS 9,368–9,472 KB cold; first open +990…+994 KB; closed +418…+422 KB over cold (the first open's code and glyph pages, paid once); open again +564…+692 KB over closed; 20 more cycles −44…+12 KB over closed again. Anonymous memory: closed +44…+48 KB over cold, closed again +4…+24 KB, 20 more cycles −8…+20 KB (bounds 256 and 128 KB) | `kill_list_pss_open_and_closed`, release, headless sway, 1 output, 3 runs on 6dbb78b (no back-to-back base: the kill list is new code); threads 5 before and after (the list reads `/proc` on the loop, twice per open); 0 whole-daemon and 0 loop wake-ups in 5 s at rest after (`at_rest_no_wakeups_after_a_kill_list`, 3 runs): its timer goes with the list |
| Scheduled shutdown, pending | 0 loop wake-ups in 5 s away from the minute, 4 in 65 s (bound 6: the chip's minute and the test bar's clock), 3 runs | `at_rest_no_wakeups_with_a_shutdown_scheduled`, release, headless sway, 1 output, on 6dbb78b: the shutdown's one timer is armed at the chip's next minute, its warning and its end, never faster; no thread. Its memory is one state line and a chip text: not measured on its own |
| Control center (TUI), first render of the dashboard | 0.43–0.75 ms | `first_render_of_the_dashboard_under_100_ms_even_with_slow_tools`, release, 3 runs (120×36, tools answering after 500 ms); budget 100 ms |
| Bar daemon, live on the author's laptop (3 outputs) | ≈ 11.3 MB | real session, all modules; measured before the move to dbus-rs, the launcher and the tray, not re-measured since (see the note below) |
| `pw-dump` child (sound source) | ≈ 2.5 MB | silent at rest |
| **alpheus resident total, live** | **≈ 14 MB** | bar + sound source; measured before the move to dbus-rs, the launcher and the tray, not re-measured since (see the note below) |
| Launcher, closed (socket only, nothing else resident) on top of that | +0 MB | no thread, timer or keyboard exists while closed |
| Launcher, open (typed query, keyboard bound) | ≈ +2.0–2.1 MB over closed | headless sway, 300 synthetic apps, `tests/memory.rs`, with dbus-rs |
| Launcher, open latency | ≈ 0.8–1.3 ms median (max 1.7–2.9 ms) | request accepted → first frame committed, 20 opens, with dbus-rs |
| Launcher, 50 open/close cycles | ≈ +0.1–0.2 MB vs. the post-warm-up baseline | 17 of them closed by a typed Esc, the rest by toggle, with dbus-rs |
| Launcher, 100,000-line dmenu | ≈ +6.6–6.8 MB open, back to +0.5 MB 1 s after cancel | worst-case dmenu size; memory released promptly on cancel; with dbus-rs |
| Launcher 2 (prefixes `?` `:` `$`, window switcher, 1,906 emoji), linked in | −91…+106 KB at start (`everything` of `startup_pss_per_source`, 3 pairings, the harness drifts: trust the deltas) | binary 6.63 → 6.70 MiB stripped (+64 KiB: the emoji table's text is 43 KiB of read-only data, paged in only when `:` is used, the rest code); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| Launcher, open with `:face` typed | +1.2–1.3 MB over closed | `launcher_prefixes_pss_open_and_closed`, 3 runs (9.4–9.6 MB closed, 1 output, 300 synthetic apps); closed again +32…+49 KB; the first open warms code and font pages once (+0.53–0.58 MB), so closed is read after one warm-up cycle |
| Window switcher, open after 20 paced and 20 back-to-back steps (three windows) | +1.0–1.2 MB over closed: the daemon's own memory +144…+296 KB, the box's shm pool +878 KB (its two frames, mapped 1,756 KB, shared with the compositor) | `windows_switcher_pss_and_rest`, 3 runs under headless sway (8.1–9.2 MB closed); paced and back to back read the same (a draw with both buffers busy waits for a release instead of allocating; before the final review a burst grew the pool to ≈ +4 MB); closing frees it all (closed again +7…+21 KB) |
| Window switcher, after a cycle | 0 loop wake-ups in 5 s | same test, 3 runs: `--windows`, 20 steps, Esc |
| Launcher, open with a 300-line command source | ≈ +2.4–2.5 MB over closed (≈ +1.9–2.4 MB with no source) | headless sway, 300 synthetic apps, `tests/memory.rs` `launcher_sources_pss_latency_and_rest`, 3 runs |
| Launcher, a 300-line source's entries | ≈ 15–17 ms after the request (median of 21 opens) | the box shows first: open latency ≈ 1.7–2.2 ms median against 1.6–1.9 ms with no source; 0 wake-ups at rest after; the harness drifts between runs: trust the deltas |
| Control center (TUI) while open | ≈ 2 MB + its terminal | 0 at rest (not resident); the terminal dominates: alacritty ≈ 93 MB |
| Bar daemon under Sway and under Mango, all modules, 3 outputs — at start | Sway 8.9–9.0 MB, Mango 8.9 MB (the fake Hyprland 8.9–9.0 MB in the same runs; Sway −16…+68 KB, Mango −136…−44 KB against it) | `startup_pss_per_backend`, 3 runs: Sway is the headless sway itself, read through its i3 IPC (two connections on the existing compositor thread), Mango a fake socket serving the real 0.18 captures (two watch connections, one `poll`); 6 threads under each; 0 compositor-thread wake-ups at rest under both (`at_rest_no_wakeups_under_sway_and_mango`; 0 whole-daemon wake-ups in 5 runs of 6; 2 once under Mango, in run 1, the full memory suite, cause not investigated, the compositor thread at 0 throughout) |
| Power button, menu closed | 184–192 KB | `power_menu_pss_idle_open_and_closed`, 3 runs (7.4 MB with it, 1 output): a one-cell segment; no surface, no timer; of those, ≈ +128 KB are new pages of the same Nerd Font file already mapped (⏻ U+23FB is in it, no other face is loaded; the kernel's fault-around adds to it) and ≈ +64 KB the module's code pages: file-backed, clean, paid once |
| Power menu, open | 432 KB, +280 KB over idle once closed | same test; the closed figure is the first open's code and font pages; 20 more open/close cycles +12 KB over closed; its surface and pool exist only while it shows, its timer only while reboot or power off asks; 0 loop wake-ups at rest once it closed, a pending question included (`at_rest_no_wakeups_after_the_power_menu`) |
| Power menu with rows of your own, digits and a countdown, the session-binds branch back to back against its merge-base with main (529a0bc6) | button at rest 192 KB (base 128); open 506–518 KB over it with two user rows (base 492–496 with none); closed +352…+356 KB over rest (base +344…+348); 20 more cycles +12…+16 KB | `power_menu_pss_idle_open_and_closed`, 3 runs each, alternated (8,697 KB without the module against 8,641: the branch's code); a countdown wakes the loop 11 times in 5 s and leaves no timer behind (`power_countdown_wakes_once_a_second`, `at_rest_no_wakeups_after_the_power_menu`); 2026-11-27, see "Session menu and keybindings" |
| Privacy indicators, module on at start | −88…+120 KB over the same bar without it (8.79–8.90 MB) | same test, 6 runs; the fake `pw-dump` serves a full-size initial graph (the sound fixture's dump), so this is the "large graph" figure: the capture model keeps only the nodes and links that matter (≤ 1,024 nodes, 4,096 links) |
| Privacy indicators, a capture shown | −60…+26 KB, −50…−28 KB once it ended | `privacy_pss_with_a_capture_and_after`, 3 runs (8.0–8.1 MB idle, 1 output); no surface unless the popup opens; 20 more capture cycles +16…+30 KB; 0 loop wake-ups at rest after a capture and 0 for the whole daemon (`at_rest_no_wakeups_after_a_capture`): the 0.5 s off-delay timer is armed only while an indicator is going off |
| Displays (output protocol), linked in but off | one-time cost +4…+168 KB (`everything` of `startup_pss_per_source`, nine pairings; no `displays` in that case) | binary 6.25 → 6.49 MiB (+244 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories. `+ sound`, `+ D-Bus` and `+ resources` read about +124…+504 KB higher on the new build with no code change on those paths and `displays` absent from those cases: base-side harness spread (the base's `+ resources` read below its `bar only` in run 1), not a cost |
| Displays, module on at start | +56…+204 KB with 1 output, −36…+36 KB with 3 | `displays_pss_at_start`, 3 runs (8.8–9.0 MB with 1 output, 9.3 MB with 3): heads and modes read at bind; bound base + 512 KB; 0 loop and 0 whole-daemon wake-ups at rest |
| Displays, trials and plug/unplug | trial open −46…+8 KB over idle; 20 more trials +0 KB; 20 plug and unplug cycles (no apply) +40…+44 KB, then **+8 KB** between cycles 21 and 41 and +0…+8 KB to 61 | `displays_pss_after_trials`, `displays_pss_after_plug_unplug_cycles`, 3 runs each, the daemon's own memory (PSS without the shm pools; checkpoint bound 32 KB). The pools are printed only: the bar's SCTK `RawPool` remaps on a resize (84…220 KB, also with the module off). 0 loop and 0 whole-daemon wake-ups after a trial (16 s) and after the cycles (10 s). A 64 KiB `displays.toml` raises the heap ≈ 2.8 MB once (the parse peaks ≈ 44× the file's size), re-parsed at each debounce end; a real file of a few profiles costs 20–60 KB |
| 32 notification rules, four battery thresholds and `dnd_while_sharing` configured | −420…+64 KB at start | `small_features_cost_nothing_at_start`, 3 runs, 3 outputs, both bars with `notifications`, `battery` and `privacy` (8.6–8.8 MB; one base run read 9.1 MB, a boot shift: trust the −56…+64 KB of the other two): bounded at 128 KB; the rules are 32 short strings and the thresholds four numbers |
| Timed do-not-disturb on | 0 loop wake-ups in 10 s | `at_rest_no_wakeups_with_a_timed_dnd`, 3 runs: one timer armed at the end, nothing before it (a 1 s timer reads 10 wake-ups in 10 s: the test bites) |
| Calculator, open with `6*7` typed | +778–790 KB over closed | `launcher_calc_pss_open_and_closed`, 3 runs (9.4–9.5 MB closed, 1 output, 300 synthetic apps); closed again 0…+16 KB; the first open of any launcher box also warms code and font pages once (+390…+422 KB, the same with a plain toggle), so closed is read after one warm-up cycle |
| Calculator, after a cycle | 0 loop wake-ups in 5 s | `at_rest_no_wakeups_after_a_calc_cycle`, 3 runs: open with `--calc`, `6*7` typed, Esc |
| Resources with every item (`cpu`, `memory`, `temperature`, `net`, `disk`, `gpu`) | +140…+248 KB over the default three | `resources_pss_default_and_every_item`, 3 runs, 1 output, interval 1 (8.1–8.2 MB with the default items, 8.34 MB with all six; smaps splits the one-time part into the binary's code pages +64 KB, the font file's pages +64 KB for the new glyphs and the heap +16…+20 KB; the test bounds it at +384 KB, and bounds what ~60 more passes keep at +64 KB of the daemon's own memory, pools left out); same tick: 14, 15 and 17 loop wake-ups in 5 s at interval = 1 (`resources_every_item_ticks_at_the_same_rate`, bound 4..=20; halving the period reads 24), no timer, thread or watch added |
| Every hook set (all eleven, one stub command) | +0…+64 KB of anonymous memory at start (PSS without the shm pools −15…+64 KB) | `hooks_pss_at_start_and_after_fires`, 3 runs (8.0–8.1 MB own memory, default modules, 1 output) against the same bar without `[hooks]` on the same build, one daemon at a time; the bound is on anonymous memory because the font file's and the binary's pages in the PSS moved ±200 KB between two identical daemons (a first run of the test on PSS read +289 KB after the burst, +163 KB of it the font file's) |
| Hooks, after a burst of 25 do-not-disturb changes | +20…+32 KB of anonymous memory over start (PSS +45…+96 KB, file pages) | same test: five paced runs, then twenty back to back (some run, the rest throttled, one `hook: dnd throttled` line); the test bites (a 16 KB leak per event reads +416 KB) |
| Hooks, at rest after a burst | 0 loop and 0 whole-daemon wake-ups in 5 s | `at_rest_no_wakeups_with_hooks`, 3 runs: no timer, watch or thread: the bucket and the quiet window are timestamps compared when an event comes, and a hook's process is the executor's detached child (a 1 s repeating timer in the event path reads 5 wake-ups: the test bites) |
| Resources `net_interface` (a named interface instead of the default route) | `Pss_Anon` −8…+4 KB over every item alone (1,008–1,012 KB both sides); ~60 more passes +28…+40 KB of `Pss_Anon` (bound 64) | `resources_pss_every_key`, 3 solo runs, 1 output, interval 1, `EVERY_ITEM` versus `EVERY_ITEM` plus `net_interface = "lo"`: no read of `/proc/net/route`, one name kept. Both bounds read `Pss_Anon`: total PSS moved −12…+346 KB between the two daemons of one run, in both directions, with other agents' headless daemons up on the machine (8,167–8,884 KB with every item, 8,189–8,876 with the key; on the branch's first back-to-back run a PSS bound failed in 1 of 3 runs, and in 2 of 3 solo reruns, each time with `Pss_Anon` flat). Against `main` back to back (3 runs, separate target directories): `main`'s six items read 7,535–8,356 KB, the branch's 7,802–8,696 (same code path with the key unset; harness spread). Same tick: 12, 15, 15 loop wake-ups in 5 s at interval = 1 on `main`, 15, 17, 15 on the branch (`resources_every_item_ticks_at_the_same_rate`, bound 4..=20); no timer, thread or file watch added |
| Resources `disk_mounts` and `disk_interval` (up to four disks, read every 15 s; `Sample` 48 → 56 bytes, the ring about 3.3 KB) | `Pss_Anon` with every key (`net_interface = "lo"`, `disk_mounts = ["/", "/tmp"]`) −12…−4 KB over every item alone (1,008 KB; 996–1,004 with the keys), ~60 more passes +28…+36 KB (bound 64); total PSS 9,145 KB against 9,025–9,033 KB (whether other agents' heavy runs overlapped: not checked); history ring full and wrapped: `Pss_Anon` 896 KB on the branch against 888–892 on the base, flat between 30 s and 70 s on both sides | pc-simu, release, headless sway, 3 rounds back to back under the shared memory lock, base = the branch's fork point on `main` (07227887) in its own worktree and target directory: `resources_pss_every_key` (branch only: the test is this branch's), `resources_history_full_keeps_nothing_more`, `resources_popup_pss_idle_open_and_closed` (open +778…+782 KB over rest on the branch, +778 on the base; closed `Pss_Anon` +116…+128 KB over rest against +116; 20 more cycles +176…+180 against +176) and `resources_every_item_ticks_at_the_same_rate` (10, 10, 9 loop wake-ups in 5 s on the branch, 10, 10, 10 on the base): the disks add no timer, thread or wake-up, and their reads sit inside the existing tick |
| Resources `gpu_metric` (GPU usage and VRAM from amdgpu's sysfs, the card pick, the suspend guard; `Sample` stays 56 bytes, the ring 3,376 B) | `Pss_Anon` with every key (`net_interface = "lo"`, `disk_mounts = ["/", "/tmp"]`, `gpu_metric = "both"`) −4 KB over every item alone (1,008 KB; 1,004 with the keys) in 3 of 3 runs, ~60 more passes +32…+36 KB (bound 64); total PSS 9,173–9,281 KB with every key against 9,285 with every item; history ring full and wrapped: `Pss_Anon` 896–900 KB on the branch against 888–892 on the base, flat between 30 s and 70 s on both sides (+4 KB once on the branch) | pc-simu, release, headless sway, 3 rounds back to back, each round (base then branch) under the exclusive memory lock, so no other agent's heavy run overlapped; base = the branch's fork point on `main` (07227887) in its own worktree and target directory. The machine's only card is NVIDIA's proprietary one: what is measured is the pick (a `read_link` per `card<N>`, none taken, picked again every 30 ticks) and the hwmon fallback, as on any machine without amdgpu. `resources_pss_every_key` (branch only), `resources_history_full_keeps_nothing_more`, `resources_popup_pss_idle_open_and_closed` (open +778…+782 KB over rest on the branch, +778…+832 on the base; closed `Pss_Anon` +116…+128 KB over rest against +112…+132; 20 more cycles +176 against +176…+196) and `resources_every_item_ticks_at_the_same_rate` (9, 12, 10 loop wake-ups in 5 s on the branch, 10, 9, 10 on the base): no timer, thread or wake-up added. Binary 8,745,912 → 8,774,584 B stripped (+28 KiB, Tasks 1 to 4 of this branch together against the fork point) |
| Resources GPU without keeping it awake, Intel idle-residency estimate, network `disk_mounts` skipped (the `boot_vga` pick, the awake check, one usage read per autosuspend delay and a second, RC6/xe idle residency, `/proc/self/mountinfo` read once at start when `disk_mounts` is set) | `Pss_Anon` with every key (`net_interface = "lo"`, `disk_mounts = ["/", "/tmp"]`, `gpu_metric = "both"`) −4 KB over every item alone (1,008 KB; 1,004 with the keys) in 3 of 3 runs, ~60 more passes +28…+36 KB (bound 64); total PSS 9,171–9,291 KB with every key against 9,283–9,295 with every item; history ring full and wrapped: `Pss_Anon` 884–896 KB on the branch against 884–888 on the base, flat between 30 s and 70 s on both sides | pc-simu, release, headless sway, 3 rounds back to back, each round (base then branch) under the exclusive memory lock; base = the branch's fork point on `main` (07227887) in its own worktree and target directory. The machine's only card is NVIDIA's proprietary one, so no i915 is read there: what is measured is the pick (now also a `boot_vga` read per candidate card, none taken) and the hwmon fallback; on an i915 machine a pass reads `runtime_status`, and once per 11 s one `rc6_residency_ms`. `resources_pss_every_key` (branch only), `resources_history_full_keeps_nothing_more`, `resources_popup_pss_idle_open_and_closed` (open +754…+832 KB over rest on the branch, +778 on the base; closed `Pss_Anon` +116 KB over rest against +112…+116; 20 more cycles +176 against +176) and `resources_every_item_ticks_at_the_same_rate` (12, 9, 10 loop wake-ups in 5 s on the branch, 10, 10, 10 on the base): no timer, thread or wake-up added |
| Resources popup, linked in (the history ring is always kept while the module is on) | one-time cost −1,041…+197 KB (`everything` of `startup_pss_per_source`, 3 pairings; `+ resources` −961…+338): within the harness spread of this run, which was shared with other sessions (the same base binary read 8.5–9.4 MB across runs) | binary 6.71 → 6.74 MiB (+24 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories. The ring is about 3 KB (pinned by a test), so its cost at rest is below what PSS can show: `resources_history_full_keeps_nothing_more` bounds `Pss_Anon` (smaps_rollup: no file pages, no shm pools) at +64 KB between 30 s and 70 s at interval = 1 (ring full and wrapped; measured 0 KB in 3 runs, 1,388–1,396 KB; 4 KiB per push reads +160 KB) |
| Resources history ring bound 3 KiB → 4 KiB (guardrail raised, owner-approved 2026-11-27; no code moved) | `Pss_Anon` 884…888 KB on this branch (own memory 8,410…8,414 KB), 880…892 KB on `main` (own memory 8,590…8,602 KB), identical at 30 s and 70 s on both sides: the ring's bound costs nothing at rest | `resources_history_full_keeps_nothing_more`, release, headless sway, 3 runs each side back to back on pc-simu, separate worktrees; the figures are the same within the harness spread, as expected |
| Resources popup, open / closed / 20 more cycles | open +532…+544 KB over rest (bound 1,024); once closed `Pss_Anon` (smaps_rollup: heap and caches, no file pages, no shm pools) is +40…+44 KB over rest (1,380–1,396 KB at rest; bound 256), 20 more cycles +44…+60 KB (bound 128, each cycle open across two ticks; the mutation of 16 KiB per repaint reads +732…+744 KB, red in 5 of 5 runs); the shm pools closed −110 KB vs rest (bound +128) | `resources_popup_pss_idle_open_and_closed`, 3 runs, 1 output; 0 loop and 0 whole-daemon wake-ups in 10 s at rest after three cycles (`at_rest_no_wakeups_after_the_resources_popup`, interval = 60); the module's tick unchanged: 12–15 loop wake-ups in 5 s at interval = 1 (`resources_tick_at_the_configured_interval`, base 12–15) |
| Timer, idle chip | +24…+48 KB over the same bar without it | `timer_pss_idle_running_and_popup`, 3 runs (7.0–7.9 MB, 1 output; the shm pools 112 KB apart from the module): one glyph and a cell, nothing resident, no timer, no file read while idle |
| Timer running / popup open | running +0…+4 KB of the daemon's own memory over idle; popup closed +88…+92 KB over running (the first open's code and font pages), 20 more cycles +16…+27 KB (bound 64 KB) | same test; one run's reading dropped by ≈ 0.5 MB between the running and closed readings (a harness shift, printed, not counted). Wake-ups: 0 idle and paused (`at_rest_no_wakeups_with_the_timer_idle_or_paused`); 4 in 65 s with a countdown running (two repaints, the chip's and the clock's, each a tick and a buffer release) (`timer_running_wakes_about_once_a_minute`, a one-second tick reads 68); 10 in 5 s with the popup open (the one-second tick and the previous buffer's release: two per repaint, traced), 0 in 5 s right after it closed by a click, a barrier verb having waited for the close's replies (`timer_popup_ticks_each_second_only_while_open`; closed by the verb, 1 in two of three runs when the window opens before the flush: the close's own round trip, the buffer destroys and the keyboard release answered by `delete_id` and `leave`) |
| Quick notepad, open with 2,000 characters typed | +794…+985 KB PSS over closed (3 runs) | `notes_pss_open_and_closed` (7.4–7.6 MB cold, 1 output; the pool, the text and the data device exist only while it shows); the first open also warms code and font pages once (+0.3–1.5 MB of file-backed PSS, the same as any box), so closed is read after one warm-up cycle |
| Quick notepad, closed again | +0…+92 KB of anonymous memory over the warmed closed figure (3 runs); anonymous memory 1.40–1.41 MB cold, 1.48–1.50 MB warmed | the same test; its bounds are on `Anonymous:` (smaps_rollup), because total PSS moves ±1 MB with what other processes share and with the page cache; total PSS and the file-backed share are printed |
| Quick notepad, at rest | 0 loop wake-ups in 5 s after a close, and 0 in 5 s with the pad open and saved | `at_rest_no_wakeups_after_notes`: the first window opens 1.1 s after the close (past SCTK's one key-repeat firing), the open-and-saved one is closed by the verb after it (never a scheduled key, which could land inside it); a save timer left re-arming every second makes the open-and-saved window read 5 |
| Quick notepad, nine tabs | open +949…+1,101 KB PSS over warmed closed, closed again within +256 KB anonymous in 3 runs; first open 1,971-2,153 µs against 1,427-1,508 µs with one tab (+0.5…+0.65 ms) | `notes_tabs_pss_open_and_closed` (nine 2,000-character tabs on disk, `notes-tab` on 9), pc-simu, 3 runs back to back with `main`; the tab list lives only in `OpenNotes`, dropped with the pad; [Notes tabs](#notes-tabs-2026-12-15) |
| Quick notepad, linked in by the tabs | `alpheus-demon` release binary 9,073,592 → 9,106,360 B (+32 KiB); one-tab open and closed figures within the base's spread | the same section; at rest 0 loop wake-ups after a close, as before |
| Tools menu, one release run on the branch (no back-to-back base comparison) | PSS cold 9,549 KB; first open 11,711; closed 10,087; open 11,731 (+1,644 over closed); closed again 10,099; after 20 more cycles 10,217 | `tools_pss_open_and_closed`, a single run: the daemon's own anonymous memory cold 1,568 KB, closed 1,704, open 2,040 (+336), closed again 1,716 (+12), after 20 more cycles 1,780 (+64); the shm pools closed 56 KB, open 1,372 (+1,316), closed again 56; 6 threads before and after (the reader thread `alpheus-tools` lives only while the box is open). Not measured against a base |
| Tools menu, a `choices_cmd` of 2,000 lines | anonymous memory +1,880 KB open over closed (1,704 → 3,584), +144 KB closed again (1,848), +64 KB after 5 more cycles (1,912); PSS open +2,656 KB over closed | `tools_choices_2000_lines`, a single run: the list is read on the short-lived thread under the 2,000-line, 256 KiB bound and dropped at close |
| Tools menu, at rest | 0 loop wake-ups in 5 s after a cycle, with a confirmation question pending and closed, and after one left to expire | `at_rest_no_wakeups_after_tools` (the assertion is `delta == 0`); the full memory suite passed 86 of 87 in that run: `pss_under_30mb_and_stable` read a growth of 10,883 → 11,929 KB (a low warm-up reading) and passed 3 of 3 alone (+483…+545 KB, bound 1,024) |
| Tools menu on the command panel (Super+X), open and closed, back to back against main (c2f53bdd), the same workload on both sides | PSS cold 9,397–9,722 KB against 9,299–9,422 (median +254: the panel's code and descriptions in the binary); open +2,005…+2,209 KB over closed against +1,115…+1,235; closed 10,025–10,387 against 10,099–10,203; after 20 more cycles 10,373–10,557 against 10,237–10,377. The shm pools +1,792 KB open against +878 (the box about 106 × 30 cells), back to 56 KB closed on both. Anonymous memory: open +304…+504 KB over closed against +328…+448; closed again +20…+104 against +0…+152 (bound 256); after 20 more cycles +16…+156 against −68…+88 (bound 128: 1 run of 6 read +156 and failed while another build was running on the machine, a cause not verified; the other 5 read +16…+104; rerun alone 3 times on an idle machine: +96, +120, +60, all passing). 60 cycles, one run on the branch: anonymous memory 1,368 KB closed again, then 1,452 / 1,472 / 1,484 / 1,516 / 1,512 / 1,524 KB after cycles 12, 22, 32, 42, 52 and 62: +84 KB in the first ten, +8 KB over the last twenty, a plateau and not a per-cycle leak | `tools_pss_open_and_closed`, release, headless sway, 1 output, 6 runs each side (runs 1–3: main three times, then the branch three times; runs 4–6 alternated), main built in its own target directory with the branch's `tools_cycle` copied in (four moves per cycle, Down Right Down Left, on both sides: main's category list drills into a level and comes back; its pools read +878 KB open where the earlier no-move run read +1,316, the reading most likely taken on a smaller box after the moves, not verified); 5 threads before and after on both. An earlier comparison mixed workloads (the branch typed four moves per cycle, main none) and is replaced by this one. The 20-cycle growth sits close to its bound: watch it |
| Tools menu, the Super+X visual pass, back to back against its base (1dfba3eb) | PSS cold 9,661 / 9,705 KB (reruns 9,705 / 9,737 / 9,637) against 9,501 / 9,573 / 9,597: +50…+100 KB, consistent with the code size. Anonymous memory after 20 cycles 1,712 / 1,736 KB (reruns 1,740 / 1,748 / 1,680) against 1,628 / 1,684 / 1,680: within noise. 5 threads and the same shm pools on both | `tools_pss_open_and_closed`, release, one machine, alternated; no new thread, timer or dependency, allocations only on events |
| Tools menu on the command panel, a `choices_cmd` of 2,000 lines | anonymous memory open +1,444…+1,812 KB over closed against +1,396…+1,700; closed again +164…+256 against +144…+256 (bound 384); after 5 more cycles +16…+72 against +4…+52 (bound 128) | `tools_choices_2000_lines`, 3 runs each side alternated, from the first comparison (its cycle is the same on both sides) |
| Tools menu on the command panel, at rest | 0 loop wake-ups in 5 s after a question closed with the box, after one left to expire, and after moves and a letter that ran its tool (3 runs; main 0 and 0 on its two windows) | `at_rest_no_wakeups_after_tools`; the steady state once on the branch: 10,670 KB at startup, 11,062 KB after 8,215 events and 5 plug cycles (`pss_under_30mb_and_stable`, bound 15 MB) |
| Keybinding cheatsheet (Tools › Keybindings, `--binds`), the session-binds branch back to back against its merge-base with main (529a0bc6) | open +1,964…+1,980 KB PSS over closed, almost all the box's shm pools (1,934–1,970 KB); anonymous +256…+272 KB open, −88…−80 KB closed again, +48…+52 after 10 more cycles and +72…+84 after 20 (a plateau); 3 → 3 threads; nothing read or held while the level is closed | `binds_pss_open_and_closed`, 3 runs on the branch (Mango through a FakeMango, an invented 100-bind file in 5 groups); the base has no level. Whole branch: stripped daemon 8,807,352 → 8,938,424 B (+128 KiB); `pss_under_budget_and_stable` +48…+93 KB at start, +52…+114 KB after 8,270 events; `tools_pss_open_and_closed` open over closed +2,202…+2,226 KB against +2,098…+2,206; `at_rest_no_wakeups` 0 in all three runs (base 0, 2, 0); 2026-11-27, see "Session menu and keybindings" |
| Clipboard history, linked in but off (no `[clipboard] enabled`) | −256…+80 KB at start (`everything` −140, −140, −52; `bar only` +80, +78, −256, 3 pairings: the harness drifts, trust the deltas) | binary 7,390,128 → 7,533,488 bytes stripped (+140 KiB: code, no allocation); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories; off, no protocol object is bound and nothing is allocated |
| Clipboard history, on, nothing copied (`+ clipboard`) | +160, +64, −24 KB over `everything` | `startup_pss_per_source`, 3 runs (bound 256 KB); the data-control manager and device, no timer, no thread |
| Clipboard history, full (50 × 4,000 bytes) | +164…+188 KB of anonymous memory over rest; 100 more copies +4 KB; cleared back to about rest | `clipboard_full_history`, 3 runs (bounds 384 / 64 KB on `Anonymous:`; PSS printed: +290…+430 KB); the history, its previews and the one read buffer, all wiped when removed |
| Clipboard history, launcher open on 50 entries | +1.0–1.14 MB PSS over closed; after 2 warm-up and 4 more cycles −112…+12 KB of anonymous memory | `clipboard_launcher_open_and_closed`, 3 runs (bound 128 KB); the first open warms code and font pages once |
| Clipboard history, at rest | 0 loop wake-ups in 5 s after copies and after a `--clipboard` cycle | `at_rest_no_wakeups_after_copies`, 3 runs; the 1 s read deadline is armed only while a read is pending |
| Shield mode, linked in (unconfigured: no `[shield]`) | −4…+214 KB at start (`everything` of `startup_pss_per_source`: 9,178 / 9,933 / 9,070 KB base against 9,174 / 9,181 / 9,284 on this side; `bar only` −504…+437: the harness drifts, trust the deltas) | binary 7,541,680 → 7,590,864 bytes stripped (+48 KiB: code, no allocation); measured against the merge of the clipboard into the Shield branch, so the figures are the Shield's alone), release, back to back, 3 runs each, separate target directories; unconfigured: no watch descriptor, no segment, no row, nothing allocated |
| Shield mode, configured, at rest | `Anonymous:` +0…+8 KB with the mode off, +28 KB with it on, over unconfigured (1,416 KB; bound 64); PSS −422…+72 KB off and +162…+732 KB on (file pages: the glyph's font and the code, file-backed) | `shield_pss_at_rest_unconfigured_and_configured`, 3 runs (7.5–8.9 MB, 1 output, the Shield row first): one inotify watch in the theme watch's instance, no thread, no timer |
| Shield detail open on 10 blocked devices | ≈ +0.6 MB PSS over rest (+551…+690 KB in 3 runs: spread, the page cache moves it); once closed `Anonymous:` +64…+68 KB over rest (1,440–1,444 KB; bound 256), the pools back below rest's; 10 more cycles +64…+68 KB (bound 128); in a 40-cycle run (release, once) `Anonymous:` read 1,448 KB at rest, 1,512 closed, then 1,564 / 1,588 / 1,584 / 1,588 after 10 / 20 / 30 / 40 cycles: it plateaus after about 20 cycles (+76 KB over closed), no creep | `shield_pss_detail_open_and_closed`, 3 runs; the first open's code and font file pages (file-backed, one-time) are in the PSS figures only; the bounds are on anonymous memory; a 16 KiB leak per listing reads +236 KB of `Anonymous:` and turns it red |
| Shield mode, at rest | 0 loop and 0 whole-daemon wake-ups in 5 s with the mode off, with it on, and after a detail cycle (the window starts within a second of the close); 6 threads before and after a switch and a listing | `at_rest_no_wakeups_with_shield` and `shield_threads_back_to_baseline`, 3 runs; the worker threads live only while a command or a read runs; a 1 s timer left armed reads 5 wake-ups and turns it red |
| The `failed` module on, at start (both managers at 0) | Measured before the default became `true` (2026-11-24), `subscribe` stated each way. With `subscribe = false`: +28…+36 KB of anonymous memory over the same bar without it (1,440 → 1,476 / 1,468 / 1,472 KB; PSS +228, +220, +224); with `subscribe = true`: +12…+16 KB (1,452 / 1,452 / 1,456 KB; PSS +204…+208); bound 256 (3 runs, `subscribe` stated each way) | `failed_module_pss_at_start`, 3 runs (8.6–8.9 MB, 1 output): one more thread, the D-Bus thread, which every default bar has anyway (a bar with no D-Bus domain has none), and one read of the system manager's count at start (the user manager's `Get` is called twice: once after the owner is found, once after the system read); no `Subscribe` call with `false` (asserted), one on each manager with `true` (asserted), one on each manager with `true` (asserted). With no session bus: +8 KB (run 1). The `+ failed` case of `startup_pss_per_source`, which ran the default (then `false`): over `everything` +36, −8, +96 KB (bound 256) |
| The `failed` module with two managers failing, then 20 more changes | `subscribe = true`: `Pss_Anon` +20 / +24 / +24 KB shown, +32 / +32 / +32 KB after 20 changes (bound 64); PSS +128…+132 KB shown, +140…+144 after (file pages the repaint touches, not growth) | `failed_module_shown_pss`, 3 runs; with `subscribe = false` and a refresh after each change: `Pss_Anon` +20 / +20 / 0 KB shown, +16 / +28 / 0 KB after, PSS +128 / +128 / 0 shown, +236 / +248 / +220 after. Prove-it-bites: a 16 KiB `black_box(Vec::leak(…))` per system read reads +360 KB and turns it red |
| The default `subscribe = true`, at start (one run, 2026-11-24, `failed_module_pss_at_start`) | Anonymous memory 1,492 KB with `subscribe` true and 1,492 KB with false (1,460 KB without the module); PSS 7,930 vs 8,042 KB (file pages, run to run noise); one `Subscribe` on each manager, none with false | the same run: `failed_module_shown_pss` `Pss_Anon` 1,492 → 1,492 → 1,512 KB with true, 1,492 → 1,472 → 1,492 KB with false; 0 whole-daemon, 0 loop and 0 D-Bus-thread wake-ups in 5 s with both |
| The `failed` module, at rest | 0 loop, 0 D-Bus-thread and 0 whole-daemon wake-ups in 5 s, with `subscribe` true and false (3 runs each); 0 after a piggybacked read (3 runs: a real 61 s wait, one battery change, one read, then 5 s; `subscribe = false`, the only mode with a piggyback) | `at_rest_no_wakeups_with_failed_units`, `piggyback_costs_no_wakeup` (slow: run it with `--exact`); no timer, no polling: the count rides the D-Bus thread's own blocking wait and the session link's fd. A D-Bus thread whose poll times out each second reads `(5, 0, 5)` and turns the test red; a change inside the first minute reads nothing (asserted) |
| Wallpaper picker, `[wallpaper]` configuration and its pure module, linked in (off: `dir` empty) | Within noise at start: `everything` 8,580 / 8,364 / 8,257 KB on main (07227887) against 8,295 / 8,493 / 8,449 on this side (median +85); `bar only` 7,324 / 7,149 / 7,130 against 6,993 / 7,301 / 7,162 (median +13); `small_features_cost_nothing_at_start`'s base case 7,792 / 7,883 / 7,842 against 7,627 / 7,960 / 7,973, anonymous 1,060–1,068 against 1,064–1,136 KB | `startup_pss_per_source` and `small_features_cost_nothing_at_start`, release, back to back against main built in its own target directory, alternated, 3 runs each (other headless suites ran on the machine at the same time: trust the deltas). The field is one default struct in `LauncherConfig`, read when `launcher.toml` is; nothing is listed or started while `dir` is empty. One main run failed `startup_pss_per_source`'s `+ privacy` bound (+699 KB, main's own case; its two other runs +4 and +91 KB) |
| Retired with the setter (2026-12-03): Wallpaper picker, the setter (`Setter` on `App`, its glue, `state_file`'s wallpaper file), nothing configured | Within noise at start: `small_features_cost_nothing_at_start`'s base case 9,559 / 9,575 / 9,575 KB on main (51ced748) against 9,471 / 9,467 / 9,467 on this side, anonymous 1,072 / 1,072 / 1,072 against 1,072 / 1,068 / 1,068 KB; `size_of::<Setter>()` = 112 bytes, two empty options on the state, no allocation (128 bytes and three options since the last applied name is kept for `remember = false`) | release, back to back against main built in its own target directory (pc-simu), alternated, 3 runs each, under the exclusive memory lock (nothing else ran). Nothing is started or read until a wallpaper is applied. The "setter running" row (one handle, one pidfd, one calloop source) is deferred to Task 5's harness, with its fake setter |
| Wallpaper picker, the Tools menu's Wallpaper entry, `[wallpaper]` set (20 images, never listed: the menu opened and moved through, the entry not entered) | Within noise against main without it: the daemon's anonymous memory +364 / +488 / +496 KB open over closed on this side against +436 / +480 / +500 on main (51ced748), +44 / +32 / +56 closed again against +188 / +68 / +60 (bound 256), +76 / +104 / +84 after 20 more cycles against −20 / +92 / +88 (bound 128); cold anonymous 1,100 / 1,112 / 1,124 against 1,092 / 1,088 / 1,112 KB; the shm pools +1,824 KB open on both sides; 5 threads before and after. Cold PSS 9,828 / 9,948 / 9,852 against 9,649 / 9,580 / 9,669 KB (+180…+370: file pages, the branch's binary holds the whole picker so far; anonymous within noise) | `tools_pss_open_and_closed` (its launcher.toml gains `[wallpaper]` for a daemon that knows the table), release, back to back against main built in its own worktree on pc-simu, alternated, 3 runs each, each under the exclusive memory lock. Off, the folder is not even stat'ed (`the_wallpaper_folder_is_a_set_directory`); on, it is not stat'ed on the event loop either since Task 3's review (the reader thread finds a missing folder), so the open costs one syscall less than these figures measured |
| Wallpaper picker, the Wallpaper level on a folder of 2,000 images (the listing's bound) | The daemon's anonymous memory +820 / +948 / +812 KB with the names drawn, +20 / +140 / +28 KB closed again (bound 384, the `choices_cmd` test's), +44 / +52 / +28 KB after 5 more cycles (bound 128); PSS +2,529 / +2,657 / +2,521 KB open (the box's pools and the names), back within +20…+140 KB closed; no thread left (the reader thread is gone once its one `read_dir` is delivered) | `tools_wallpaper_2000_files`, release, 3 runs on this branch (new code, no base; the `choices_cmd` of 2,000 lines it mirrors costs +1,444…+1,812 KB open: names are shorter than its 200-byte lines), pc-simu, exclusive memory lock |
| Retired with the setter (2026-12-03): Wallpaper picker, the remembered wallpaper applied at start (`[wallpaper]` on, `b.png` remembered, a fake setter that sleeps as swaybg would; every module) | Within noise: the daemon's PSS 10,260 / 10,324 / 10,260 KB against 10,285 / 10,285 / 10,381 for `everything` in the same runs (−25 / +39 / −121), anonymous 1,148 / 1,212 / 1,148 against 1,144 / 1,144 / 1,240 KB (+4 / +68 / −92); `everything` on the base (34a9968a, the picker without the re-apply) 10,493 / 10,401 / 10,401 KB. The fake setter's own memory is its process's, not the daemon's, and is not counted | `startup_pss_per_source`'s `+ wallpaper` case (a daemon that knows the table only), release, back to back against 34a9968a built in its own worktree on pc-simu, alternated, 3 runs each, each under the exclusive memory lock. What stays resident is one setter handle, its pidfd and one calloop source, silent until the setter ends; off or with `remember = false` nothing is read at start (`nothing_is_read_at_start_when_off`). `launcher.toml` and the folder are read once per `--wallpaper next`, on the loop. A folder on a hung mount (an NFS or sshfs server gone) blocks the bar for as long as the kernel waits: one `stat` at the start re-apply and at every apply, one `read_dir` per `--wallpaper next`, all on the event loop (accepted for v1, the spec says so) |
| Wallpaper picker, `[wallpaper]` on an empty folder, nothing remembered (every other module as `small_features_cost_nothing_at_start`'s base case) | Nothing: anonymous 1,076 / 1,080 / 1,080 KB against 1,076 / 1,080 / 1,076 for the base case in the same runs (0 / 0 / +4), PSS 9,662 / 9,666 / 9,666 against 9,662 / 9,666 / 9,662; the base case on main (529a0bc6) 9,495 / 9,550 / 9,546 KB PSS, 1,076 / 1,080 / 1,076 anonymous; no `wallpaper:` line logged | `small_features_cost_nothing_at_start`'s third case (bound 128 KB anonymous, unchanged), release, back to back against main 529a0bc6 (the branch's merge base) built in its own worktree, alternated, 3 runs each, each under the exclusive memory lock (nothing else ran). Nothing is listed, read or started until a pick or `next` |
| The wallpaper drawn by the daemon, linked in, `[wallpaper]` on an empty folder (`jpeg-decoder`, the scaler, one background surface per output showing the colour) | Anonymous 1,156 KB against 1,156 KB without it (bound +128 KB); PSS 9,337 against 9,487 KB (file pages: noise) | `small_features_cost_nothing_at_start`, release, 1 run in the full filter and 2 alone (see the page); binary (not stripped, `nix build`) `alpheus-demon` 9,812,096 bytes on the base 15ce0e99, 10,127,968 after Lot 2 (+315,872) |
| The wallpaper drawn, a 4K PNG on a 1920 x 1080 output, at rest | Anonymous +72 / +72 / +96 KB over the same session without `[wallpaper]` (bound +512 KB); 0 loop and 0 whole-daemon wake-ups in 5 s, 3 threads | `anonymous_at_rest_with_a_wallpaper`, `at_rest_no_wakeups_with_a_wallpaper_drawn`, release, 3 runs, under the memory lock |
| The wallpaper drawn, ten 4K JPEG sets then at rest (the owner's condition for `jpeg-decoder`'s detached per-component threads, 2026-12-03) | Anonymous +348 / +240 / +356 KB over the same session without `[wallpaper]` (bound +512 KB); no `alpheus-wallpaper` thread left | `anonymous_at_rest_after_jpeg_sets`, release, 3 runs |
| The wallpaper drawn, twenty sets alternating a 4K PNG and a 4K JPEG | +80 / +80 / +80 KB after the twentieth over the reading after one of each (bound +128 KB), flat from the tenth set (+20 / 0 / 0 KB over it, bound +64); the first JPEG settles the thread arenas (+172 KB, then +56 and +24) | `twenty_sets_do_not_grow`, release, 3 runs. The reference is taken after one set of each format, not after the first set: the first run read +252 KB over the first set, a PNG, because the first JPEG had not run yet |
| The wallpaper drawn, 50 `--wallpaper next` on small PNGs | Anonymous +48 / +44 / +32 KB after the 50 over the reading after two (bound +128 KB), PSS +48 / +44 / +32; 3 threads before and after | `wallpaper_replaced_50_times_no_growth`, release, 3 runs |
| The wallpaper drawn, peak while setting (growth of `VmHWM` over `VmRSS` before the set, the largest shm frame taken off: one pool is mapped at a time) | 4K PNG on 1920 x 1080: 31,336 / 31,460 / 31,496 KB (bound 36,496: decoded + one frame + 4 MB); on 1920 x 1080 and 1366 x 768: 31,360 / 32,028 / 31,776 KB (same bound). 4K baseline JPEG, decoded at half scale: 13,372 / 13,796 / 13,424 KB and, on two sizes, 13,628 / 13,728 / 13,476 KB (bound 24,346: twice decoded + one frame + 4 MB). Progressive JPEG 3072 x 1728, full scale (full-size chroma; the largest the 32 MB coefficient budget admits in three components): 53,432 / 57,876 / 53,952 KB (bound 74,404: twice decoded + coefficients + one frame + 4 MB) | `peak_while_setting_one_output`, `peak_while_setting_two_sizes`, `peak_while_setting_a_progressive_jpeg`, release, 3 runs; `clear_refs` 5 on the daemon's own PID resets the peak. A 16 MB spare held through a JPEG decode fails the baseline bound (30,484 KB) and passes the progressive one (57,564 KB). Swaybg's figure (64 to 65 MB) is the prototype's, see the comparison row below |
| The wallpaper drawn against swaybg, the real build (a8445e1d against main 87a97c10, swaybg 1.2.2, 1920 x 1080, a generated 4K image, 3 runs, mean) | Stack PSS, drawn against main + swaybg: X230t PNG 10,986 against 14,122 KB (−3,136), JPEG 11,131 against 14,380 (−3,249); P16 PNG 10,477 against 13,689 (−3,212), JPEG 10,458 against 14,102 (−3,644). The feature's own cost over the same build without `[wallpaper]`: +230 to +375 KB PSS, +90 to +184 KB anonymous. CPU to set, drawn against swaybg's whole run: X230t PNG 170 against 190 ms, JPEG 110 against 87 ms; P16 PNG 87 against 133 ms, JPEG 37 against 37 ms | [features/wallpaper.md](features/wallpaper.md#against-swaybg); `docs/history/superpowers/specs/2026-12-03-wallpaper-drawn-design.md`, "The measurement that justifies it" |
| Diagnostics tab, first render | 209–491 µs median over 20 renders (max 0.66–1.27 ms), 3 runs, 120×36, the tools made 500 ms slow: the tab renders its "reading" state at once | `first_render_medians_of_20_runs`; the Home tab's 218–300 µs on the same runs; budget 100 ms. Nothing is read while another tab shows |
| Bar bindings and module tooltips, the whole branch (`[bindings]` absent, `tooltips` at its default: on) | within noise, nothing grew: `everything` 10,205 / 10,209 / 10,209 KB on main against 10,133 / 10,137 / 10,133 on the branch (−72, −72, −76; `bar only` 8,939 / 8,939 / 8,939 → 8,923 / 8,935 / 8,931); steady state 12,097 / 12,101 / 12,093 → 11,984 / 11,957 / 11,957 KB after about 8,260 events and 5 plug cycles (startup 10,781 / 10,814 / 10,816 → 10,605 / 10,585 / 10,642). The per-task runs agreed (each within noise against 07227887, main before the branch was rebased onto 51ced748; Task 3's +60 KB of binary pages did not repeat in Task 4's or these runs). The clock's tooltip, measured in Task 4: +248 KB once at the first show (its glyphs and the popup's first pool), +16 KB while shown, anonymous memory +0…+4 KB over 20 cycles; 0 wake-ups at rest, after a tooltip too | binary 8,766,392 → 8,827,832 bytes stripped (+60 KiB: the bindings' deserializer, checks and dispatch, the nine tooltip texts and the module hover); an empty `bindings` map (24 B) and one bool in `BarConfig`; no allocation unless a binding exists or a tooltip shows; the hover timer armed only while the pointer rests on a zone with a tooltip. `startup_pss_per_source`, `pss_under_budget_and_stable`, release, back to back against main (51ced748) built in its own worktree and target directory on pc-simu, 3 runs each side alternated, under the exclusive memory lock; `module_tooltips_free_everything_on_close` and `at_rest_no_wakeups_after_a_module_tooltip` on the branch, 3 runs (Task 4) |
| mako, replaced by the notifications above | 6.7 MB | measured on the author's session (2026-10-08, 19.5 MB RSS); alpheus takes `org.freedesktop.Notifications` as soon as mako lets it go, ≈ 6.7 MB (the module serving costs 0–4 KB here; a live figure against a headless one) won back |
| swayosd, replaced by the OSD above | 7.6 MB | PSS on the author's session (2026-10-09): GTK4, libpulse, zbus, async-std; ≈ 7.6 MB won back once `swayosd-server` is no longer started (the module at rest costs 0–96 KB here; a live figure against a headless one) |
| Swaybg, replaced by the wallpaper above | 3.5 to 4.0 MB | the prototype's own measurement against swaybg 1.2.2 (PSS at rest, P16, disposable sway; the spec's table); an estimate until the last lot of the wallpaper plan measures the real build on pc-simu and the X230t. The older 1.4 MB figure (2026-10-05) was swaybg on another session |
| cosmic-text 0.12 → 0.19 (the painter's shaping and rasterizing library) | −0.5…−0.6 MB at start (`everything` −0.6 MB: 10,418 / 10,386 / 10,450 KB before, 9,786 / 9,688 / 9,934 after; `bar only` 8,975 / 8,975 / 9,014 → 8,391 / 8,300 / 8,430); the launcher open/close cycle test reads −0.6 MB closed (9,999 / 10,128 / 10,046 → 9,352 / 9,362 / 9,496 KB) and 50 cycles add the same as before (+0…+80 KB); `fallback_font_pss_cost` −0.5 MB at start, the glyph render adds the same | stripped daemon 7,869,392 → 8,156,088 bytes (+280 KiB, +3.6 %: harfrust and the 0.19 swash are bigger than rustybuzz and the 0.12 swash, and rayon left the tree); measured against the base just before (main b7e3bb0), release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source`, `fallback_font_pss_cost` and `launcher_open_close_cycles_no_growth`; default features are the same as before minus `rayon` (no thread pool is built). The pixel tests are unchanged. `small_features_cost_nothing_at_start` read PSS and failed in about 3 runs out of 10 on 0.19 (+172 KB against +64…+72 KB) because the bar's shm pool (`memfd:smithay-client-toolkit`) reads 112 KB or 220 KB at the same point, depending on whether a second frame buffer was drawn when the reading is taken (main shows the same 220 KB once in 20 readings); `Anonymous:` is 1,032…1,060 KB without the rules and 1,036…1,040 KB with them, so the bound now reads it (the configuration's real cost, ≤ 128 KB, 18 runs green) and prints PSS |
| smithay-client-toolkit 0.20 → 0.21 (Wayland client toolkit: layer-shell, seats, shm pools) | Within noise at start (`everything` 9,930 / 9,787 / 9,930 KB before, 9,886 / 9,882 / 9,882 after; `bar only` 8,674 / 8,473 / 8,674 → 8,630 / 8,626 / 8,626); launcher closed 9,504 / 9,496 / 9,500 → 9,339 / 9,580 / 9,572 KB, 50 cycles add +108 / +32 / +104 KB before and +32 / +32 / +20 KB after; `popups_free_everything_on_close` 9,150 / 9,150 / 9,146 → 8,938 / 9,162 / 9,162 KB baseline, +72…+80 KB after 20 cycles in both | stripped daemon 8,156,088 bytes before and after (identical size, different content) | measured against main 744d30d, release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source`, `launcher_open_close_cycles_no_growth`, `popups_free_everything_on_close`; wake-ups at rest (`at_rest_no_wakeups`, `..._after_a_launcher_cycle`, `..._with_a_populated_tray`, 3 runs each): 0 on both, except one 5 s reading of 2 whole-daemon wake-ups on each side (a minute tick falling in the window). The full release memory suite passes (87 of 87, one run, no rerun needed). The lockfile moves only sctk and `wayland-protocols-experimental`; default features are the same (`calloop`, `xkbcommon`), `libc` and `wayland-backend` left sctk's direct dependencies |
| Launcher open on the command panel's box (every mode sized like the Tools menu's, 106 × 30 cells at most, instead of 60 × 15; match marks for the visible page) | Open costs about +1.0…+1.4 MB more PSS than the list view, all of it the larger box's pixel buffers, gone after the first cycle: `launcher_open_close_cycles_no_growth` open +2,865 / +2,943 / +2,754 KB against +1,781 / +1,753 / +1,953 on main, closed 9,698 / 9,692 / 9,757 against 9,808 / 9,813 / 9,808, after 50 more cycles 10,566 / 10,569 / 10,578 against 10,578 / 10,574 / 10,581 (no growth, equal); `launcher_prefixes_pss_open_and_closed` first open 12,695 / 12,695 / 12,691 against 11,789 / 11,705 / 11,789, closed again 10,795 / 10,890 / 10,789 against 10,805 / 10,797 / 10,906; `launcher_sources_pss_latency_and_rest` open +3,557 / +3,445 / +3,559 against +2,094 / +2,112 / +2,204, after 21 opens 10,233 / 10,050 / 9,990 against 10,227 / 10,137 / 10,054, open latency median 1.6–2.2 ms against 1.0–1.1 ms (the bigger box is painted), 0 wake-ups at rest on both sides but one reading of 2 on the branch. Closed and at start: anonymous 1,136…1,140 KB against 1,128…1,136 (+4…+8 KB, the code), `startup_pss_per_source` `everything` 9,906 against 9,981…10,121 on main | back to back against main (8b447fee) built in its own worktree and target directory on pc-simu, release, alternated, 3 runs each, memory lock; the machine was shared (another session's builds ran meanwhile: trust the deltas). One branch run of `startup_pss_per_source` failed its `+ keyboard` bound (8,907 against `everything` 8,632 KB, its `bar only` reading 7,315 KB was a harness drift); rerun alone, it passed twice (the third rerun was not waited for). The growth is justified: the box is now the panel's size, so its two shm buffers hold about four times the pixels; nothing stays after the box closes (the 50-cycle readings equal main's), and the anonymous memory at rest does not move. The wake-up and clipboard launcher tests were not re-run |

> **Memory note:** absolute PSS shifts with machine state, by about ±0.5 MB
> between boots, because shared libraries are counted proportionally; the
> per-component deltas are the stable figures. Ranges are over 2–3 release runs
> (KB/1024, one decimal; 2 runs for the themes rows). The launcher rows come
> from the tray-delivery measurement (three runs); the themes rows from two
> alternated runs against the delivery before; the bar shapes rows likewise
> (three alternated runs, HEAD and base built in separate target directories); the media rows likewise; the notifications rows likewise; the OSD rows likewise; the quick settings rows likewise. The privacy rows: 6 runs for the module on at start, 9 pairings (three harness variants) for the linked-in cost.
>
> **The control center's binary** grew 1,627,064 → 1,995,776 bytes stripped (+360 KiB) with the
> Diagnostics tab. Where it went, from the symbol sizes of two unstripped release builds of the same
> two commits (`nm --size-sort`, grouped by name; LTO inlines across crates, so the split is
> approximate and about 40 KiB of the growth belongs to no symbol): ≈ 180 KiB in the alpheus
> crates' own code (the tab, the journal and report views, the backend's parsers, the health
> checks, the redaction, the config), ≈ 30 KiB in `serde_json` (new to this binary: it joined
> `alpheus-common` for `journalctl -o json` and `systemctl --output=json`), ≈ 70 KiB in generic
> std and dependency code instantiated for the new types, ≈ 15 KiB in `toml` and `serde` derive
> code. It is code, not a new connection or a new library: the TUI still links no D-Bus. The design
> estimated 0.3–0.5 MiB for linking D-Bus into the TUI and chose to spawn the tools instead; the
> binary grew by +0.35 MiB all the same, and the control center is not resident.
>
> **Note:** the "live" row above (≈ 11.3 MB) and the resident total it
> feeds into (≈ 14 MB) were measured on a real session before the move from
> zbus to dbus-rs, the launcher and the tray, and have not been measured
> since. The headless sway rows above are measured with all of them.
> The shells table's alpheus row is the release memory suite's daemon, not
> that live total.
>
> **The wallpaper is counted on no row.** The daemon now draws it itself
> (its cost is in the wallpaper rows below and in
> [features/wallpaper.md](features/wallpaper.md#what-it-costs)); the shells
> table counts neither it nor swaybg. Earlier versions of the table added
> swaybg's 1.4 MB (2026-10-05) to both the alpheus row and the waybar
> stack's; it is out of both now.
>
> **The waybar stack's row** (≈ 53 MB) adds PSS figures from different
> days: waybar 39 MB (the author's DMS trial, 2026-09-30), mako
> 6.7 MB, swayosd 7.6 MB (the rows above). The ≈ 120 MB first
> recorded for this stack on 2026-09-30 (waybar 39, swayosd 48, swaybg 31,
> hypridle 2 MB, also given as PSS) is not borne out by the later swayosd
> and swaybg measurements, and why they differ is not known; waybar's own
> 39 MB has not been measured again. The stack is to be measured again side
> by side.

The control center (`alpheus`, TUI) is not resident: it opens on demand
and exits.

### Settings in the control center (2026-12-18)

pc-simu, release, `nice -n 19`, under the memory lock (`flock -o /tmp/alpheus-memory.lock`), three
alternating pairings against the merge-base with main (24155621) in its own worktree and target
directory; tests `default_bar_at_start`, `startup_pss_per_source` and `clipboard_full_history`.

| What | Base | Settings branch | Delta |
|---|---:|---:|---:|
| Default bar at start, PSS (KB), 3 runs | 10,571 / 10,527 / 10,527 | 10,619 / 10,615 / 10,619 | +48 … +92 |
| Default bar at start, `Pss_Anon` (KB) | 1,224 / 1,180 / 1,180 | 1,104 / 1,108 / 1,104 | −120 … −76 |
| `startup_pss_per_source` "everything" (KB) | 10,941 / 10,941 / 10,941 | 10,973 / 10,973 / 10,973 | +32 |
| Same, anonymous (KB) | 1,172 | 1,100 | −72 |
| Clipboard module, history rest → full → cleared, PSS (KB) | 10,016 → 10,332 → 10,176 | 10,240 → 10,428 → 10,448 | +224 rest (file-backed), same +188 KB anonymous growth for a full history |
| `alpheus-demon` release binary (bytes) | 10,236,856 | 10,474,424 | +237,568 (+232 KiB, +2.3 %) |

The anonymous memory is lower (the daemon holds no extra state without a settings file); the
resident total is a little higher, all of it file-backed: the binary's code is 232 KiB larger. The
startup stays under the 15 MB budget at 10.6 MB. The figure of the startup with a settings file (an
empty one, a full one with every key) was not measured separately: the full file's values are a few
hundred bytes of anonymous memory, within the noise of the rows above. The night light's on and off states were not measured apart: no test of the memory suite arms one (a row for it would need a new test); the clipboard row above is the on-state's cost.

At rest: the CPU suite (`--test cpu`, release) ran once on the branch: 19 of 21 tests pass and every
at-rest wake-up count is unchanged. The two that fail, `tools::wallpaper_set_4k_jpeg` and
`wallpaper_set_4k_png` (the loop thread's burst, 5.2 to 6.0 ms over a 5 ms line), fail the same way on
the base (4.7 to 6.2 ms over three runs each, two of the base's six also under 5 ms): this machine's
figure, not a change of the branch. The control center holds its settings tab's rows only after the tab is shown and reads
them once from the daemon; its own binary and open time on the X230t were not re-measured for this delivery.

### Wallpaper frame drawn on the decode thread (2026-12-21)

The decode thread now makes the shm pool and scales the image straight into its pages (`cover_into`); the loop thread only attaches and commits the buffer. pc-simu-vpn, release, `nice -n 19`, under `flock -o /tmp/alpheus-memory.lock`, base `4bdcab79` and the branch each built in its own worktree and target directory, run alternately, 3 runs each (`--exact`).

| Test | Total ms (base) | Total ms (P6) | Loop thread burst ms (base) | Loop thread burst ms (P6) | Loop thread CPU ms (base / P6) |
|---|---|---|---|---|---|
| `tools::wallpaper_set_4k_png` | 70.0 / 70.7 / 70.6 | 69.4 / 71.4 / 69.6 | 5.8 / 6.2 / 6.0 (fails) | 0.0 / 0.0 / 0.0 (passes) | 6.4 / 6.5 / 6.4 / 0.7 / 0.7 / 0.7 |
| `tools::wallpaper_set_4k_jpeg` | 45.8 / 49.0 / 47.1 | 41.0 / 44.7 / 45.0 | 5.6 / 6.1 / 5.9 (fails) | 0.0 / 0.0 / 0.0 (passes) | 6.1 / 6.4 / 6.3 / 0.7 / 0.7 / 0.7 |

The decode thread's burst grows by the 6 ms the loop gave up (PNG 61.9 / 62.2 / 63.3 to 68.0 / 70.4 / 68.1 ms, JPEG 30.6 / 33.6 / 32.6 to 31.8 / 36.1 / 35.5 ms), the total is within noise. The memory suite's ten wallpaper tests (`wallpaper` filter, 2 runs each side): at rest and after 20 sets unchanged (anonymous 1,104 against 1,012 KB without a wallpaper; twenty sets 1,356 to 1,372 KB), the peak while setting lower by one frame: 4K PNG on one output 31,892 to 32,128 down to 23,892 to 24,080 KB, on two sizes 31,264 to 31,736 down to 23,816 to 24,008 KB, 4K baseline JPEG 13,628 to 13,892 down to 5,660 to 5,700 KB, progressive JPEG unchanged within noise (53,888 to 54,216 against 53,772 to 53,888 KB). The four non-progressive peak bounds and the progressive one lost their second frame (8,100 KB).

### Latest delivery

The one place a figure may be given against the delivery before it; older deliveries' rows are in
[history/measurements-log.md](history/measurements-log.md).

| Component | Memory | Notes |
|---|---:|---|
| Clean architecture, lots 2 and 3 (the battery moved into `src/features/battery/`, one object for the alerts and the tap), a pure refactor | −4…+4 KB anonymous at start, within the base's own 4 KB spread, vs. the base just before the move (after lot 1, which added only tests and guides) (`everything` of `startup_pss_per_source`, 3 pairings: `Pss_Anon` 1,148 → 1,148, 1,148 → 1,144, 1,144 → 1,148 KB; the base's own spread 4 KB); total PSS 10,060 → 10,250, 10,394 → 10,390, 10,390 → 10,394 KB, the first pairing's +190 KB a step of file pages alone (the base's first run read low; anon unchanged) | `startup_tray::pss_under_budget_and_stable` end of run 11,990 / 12,283 / 12,283 → 12,270 / 12,278 / 12,324 KB; `quick::quick_pss_idle_open_and_closed` idle 9,578 / 9,784 / 9,784 → 9,784 / 9,784 / 9,792 KB, open 9,890 / 10,190 / 10,184 → 10,190 / 10,190 / 10,152 KB, after 20 cycles 9,998 / 10,236 / 10,222 → 10,228 / 10,228 / 10,198 KB. Binary, stripped, bytes: daemon 8,967,096 → 8,967,096 (+0). Measured 2026-12-14, base `a7fc51ca` and tip `10704a13` on the build machine, each in a throwaway worktree with its own target directory, 3 alternated pairings under `flock -o`, `nice -n 19`, back to back |
| The launcher's move (`src/launcher/` to `src/features/launcher/`, `config.rs` split into a folder), a pure move | Stripped binary 9,073,592 bytes, equal to the base to the byte; `Pss_Anon` 1,020 → 1,020 KB (`bar only`, `+ launcher`) and 1,160 → 1,160 KB (`everything`) in 3 pairings; total PSS `bar only` 9,384 → 9,384 KB, `everything` 10,581…10,593 → 10,593…10,622 KB (the base's own spread, 12 KB) | `startup_tray::startup_pss_per_source`, 3 alternated pairings on pc-simu, release, `flock -o`, `nice -n 19`, base `284f6fd5` against `9277782b` (the last commit of the move), each in its own worktree and target directory |

### Control center: night light row and paired Bluetooth devices (2026-12-16)

Measured on pc-simu, release builds, the base `5eaa3ca7` and the branch tip (`1d019a1a` plus the memory
suite's fake line), each unpacked from a `git archive` into one scratch directory with a target
directory of its own, under `flock -o /tmp/alpheus-memory.lock`, `nice -n 19`. The machine was busy with
another lot's release build (load average 6 on 24 threads).

| Measure | Base | Branch |
|---|---:|---:|
| `alpheus` PSS at start / every tab visited / after 20 more cycles, 3 alternated pairings (KB) | 3,645 / 3,869 / 3,977; 3,641 / 3,869 / 3,981; 3,645 / 3,873 / 3,977 | 3,717 / 3,953 / 4,061 (all three runs; 4,065 once) |
| `alpheus` anonymous memory at the same three points (KB) | 720-724 / 884-888 / 992-996 | 720 / 892 / 1,000-1,004 |
| `alpheus` peak RSS (KB) | 5,556-5,560 | 5,640-5,644 |
| Stripped binaries, bytes: `alpheus` / `alpheus-demon` | 2,221,056 / 10,150,840 | 2,245,632 / 10,159,032 (+24,576 / +8,192) |
| Daemon at rest, `auto_costs_no_thread_and_no_wakeup`, 3 runs | n/a | 5 threads, 0 loop wake-ups, 0 in all over 5 s, both bars |

The control center is not resident and the Displays and Bluetooth tabs add one daemon read (`night-light`) and
one `bluetoothctl devices Paired` to the 2-second read of their tab: +72 to +84 KB of file pages, anonymous
memory within +8 KB. The daemon gains no thread, timer or poll: `night-light` is answered from memory and the
clock when asked. Not measured: the daemon's wake-ups with the center open on each tab (no harness drives
the real center against a real daemon); each request is one connection accepted by the loop already
there. A first set of runs read the base 400-500 KB lower at start in another session (2,709 / 3,198 KB),
the file-page noise of a shared machine: the figures above are back to back.

### The symbol picker (2026-12-15)

Measured on pc-simu, release builds, each in a throwaway worktree with its own target directory, under
`flock -o`, `nice -n 19`: the base is `284f6fd5` (the merge base with `main`), the tip is the branch
`feat/symbols` after the Nerd aliases (`778ff553` for the binary: later commits touch tests and docs
only). The pairings alternate, base then tip, tip then base, base then tip. The tip includes the
launcher's move, which on its own changed no byte of the binary (the row above). The tables are
`.txt` files in `.rodata`: emoji 116,268 bytes (English) and 144,241 (French), Unicode 56,628 and
29,221, Nerd 304,595 (10,615 rows, with the dropped ids kept as aliases).

| Measure | Base | Tip |
|---|---:|---:|
| Binary, stripped, bytes | 9,073,592 | 9,749,432 (+675,840, +660 KiB) |
| `Pss_Anon` at start, `bar only`, 3 runs (KB) | 1,020 / 1,020 / 1,024 | 1,020 / 1,020 / 1,020 |
| `Pss_Anon` at start, `+ launcher` (module in the bar), 3 runs (KB) | 1,020 / 1,020 / 1,020 | 1,020 / 1,020 / 1,020 |
| `Pss_Anon` at start, `everything`, 3 runs (KB) | 1,152 / 1,160 / 1,160 | 1,156 / 1,160 / 1,248 |
| Total PSS at start, `bar only`, 3 runs (KB) | 9,422 / 9,422 / 9,758 | 9,506 / 9,506 / 9,408 |
| Total PSS at start, `everything`, 3 runs (KB) | 10,614 / 10,622 / 10,622 | 10,702 / 10,706 / 10,710 |
| `:face` open over closed, 3 runs (KB) | +1,996 / +2,000 / +2,236 | +2,204 / +1,900 / +2,092 |
| `:face`, closed again over closed (KB) | −76 / −76 / +100 | +116 / +36 / +36 |
| First open (warm-up) over cold, `:face` (KB) | +1,361 / +1,345 / +1,149 | +1,865 / +2,053 / +1,915 |
| `:smile` typed, total CPU / longest burst (ms) | 6.3 / 2.5, 6.0 / 2.9, 6.3 / 3.0 | 8.8 / 2.6, 8.7 / 3.0, 9.2 / 3.2 (21.8 / 3.9, 21.2 / 4.2, 23.0 / 4.7 before the ranking was made lighter, below) |

| `:fleche` over the tip | Without a Nerd Font (`DejaVu Sans Mono`, no fallback) | With one (the default family) |
|---|---:|---:|
| Open over closed, 3 runs (KB) | +1,930 / +2,004 / +2,025 | +2,081 / +2,015 / +2,175 |
| Warm-up of the first open over cold (KB) | +1,597 / +1,588 / +1,477 | +2,037 / +1,937 / +2,049 |
| Closed again over closed (KB) | −76 / +44 / +148 | −288 / +36 / −185 |

- **At rest, nothing changes.** The binary grew by 660 KiB, of which the tables are 636 KiB (346 KB
  without Nerd, 305 KB for Nerd), and the anonymous memory at start is the base's, so the tables are
  not read until `:` is typed (`nothing_resident_while_the_launcher_is_closed` still holds). Total PSS
  at start reads +80…+96 KB over the base on `everything` and −14…+84 KB on `bar only`, inside the
  harness's own spread (the base alone moves 336 KB between two runs of `bar only`). One tip run reads
  1,248 KB of `Pss_Anon` on `everything` where its other runs read 1,156 and 1,160; the same run's
  next case reads 1,160, so it is a read of the heap at a bad moment, not a cost. The harness prints
  `Pss_Anon` and total PSS, not `Pss_File`; the file-backed share is their difference.
- **A binary estimate without Nerd** is the tip's minus the Nerd table: about 9,444,837 bytes, +371 KB
  over the base. It is arithmetic, not a build: the table is one `.rodata` string.
- **The first `:` costs the pages it touches, and they stay mapped.** The warm-up of the first open
  reads +0.5…+0.8 MB more than the base's (+1,865…+2,053 against +1,149…+1,361 KB for `:face`), which
  is the table pages the search walked: clean, file-backed, reclaimable, and not given back when the
  box closes (closed again equals closed within ±0.15 MB). A Nerd Font adds about +0.4…+0.5 MB to that
  warm-up (+1,937…+2,049 against +1,477…+1,597 KB), as many pages as the Nerd table is. The open itself
  reads +1.9…+2.2 MB over closed in every case, the same as the base's own `:face` (+2.0…+2.2 MB).
- **The open bound of `typed_box_pss` (1,536 KB) fails in every run, the base's included**
  (`launcher_prefixes_pss_open_and_closed` reads +1,996…+2,236 KB on the base on this machine today:
  the delivery that set it read +1.2…+1.3 MB). A failing bound is reported, never raised: the owner
  decides whether to raise it, since the base alone fails it. The anonymous bounds hold.
- **CPU: `:smile` costs 1.4 times the base's total** (8.7…9.2 ms against 6 ms for six keystrokes) and
  its longest burst is 2.6…3.2 ms against 2.5…3.0 ms, under `SPIKE` (5.3 ms on pc-simu) and under the
  test's 27 ms total (`launcher_emoji_typing_cpu` passes). The first measure of the branch read
  21…23 ms and 3.9…4.7 ms, because each key parsed and ranked about 13,000 rows.
- **The time to rank one keystroke fits its budget since the ranking was made lighter.**
  `symbol_timing::ranking_one_symbol_keystroke` (every prefix of `fleche`, `arrow`, `nf heart` and `c`,
  Nerd on, 10 rows, the median of 21) read a worst keystroke of 2.86 ms on pc-simu against a budget of
  1.33 ms (4 ms on the X230t, factor 3), the one-letter needle `c` the worst and every other needle
  2.5…2.8 ms. It now reads 0.97, 1.20 and 1.04 ms (one-letter needles `c` and `f`; the other needles
  0.57…0.75 ms), so about 3.1…3.6 ms on the X230t by the factor, under its 4 ms. Same hits in the same
  order (the ranking tests are unchanged, and a test compares a small `limit` with the head of the whole
  list). Three changes, none keeps anything between keystrokes: the longest needle word must occur in a
  row's raw line, else the row is not parsed; the word-prefix test is a substring search; and a row with
  `limit` rows of an earlier (Nerd, tier) group ahead is not scored, the Nerd table not even read once
  the emoji and Unicode tables fill the list. The extra memory is none while the launcher is open: no
  allocation was added per row, and the warm-up reads fewer table pages (+1,477 KB without Nerd and
  +1,762 KB with, against +1,477…+1,597 and +1,937…+2,049 KB). The open still reads +2,121 / +2,138 KB
  over closed, over the 1,536 KB bound that the base's own `:face` fails too (reported, not raised).
- **The X230t was not reachable** (`No route to host` from the build machine's network, 2026-12-15),
  so its figure is the factor's estimate above, not a measurement.

### Launcher files (2026-12-16)

Measured on pc-simu, release builds, `main` (`09f5c57a`) and the branch `feat/launcher-files`
(`41c5f55c` for the binary; the commit after it moves one private function between two files of the
daemon and changes nothing else), each unpacked from a `git archive` into one scratch directory with a
target directory of its own, under `flock -o /tmp/alpheus-memory.lock`, `nice -n 19`, three runs back to
back per test. The machine was busy with another project's release build during the whole session
(load average 5 to 11 on 24 threads), so the latency figures may be a little high; trust the deltas.
Fixtures are written at run time in the harness's temporary directories: a synthetic xbel of 500
entries, the 500 empty files it names, a 256 px thumbnail for `report-1.pdf`, and stubs of `gdbus`
(exits 1) and `xdg-open`.

| Measure | `main` | Branch |
|---|---:|---:|
| Total PSS at start, `bar only`, 3 runs (KB) | 9,542 / 9,566 / 9,562 | 9,602 / 9,602 / 9,602 |
| Total PSS at start, `everything`, 3 runs (KB) | 10,818 / 10,822 / 10,822 | 10,862 / 10,862 / 10,866 |
| `Pss_Anon` at start, `bar only`, 3 runs (KB) | 1,040 / 1,044 / 1,040 | 1,044 / 1,044 / 1,044 |
| `Pss_Anon` at start, `everything`, 3 runs (KB) | 1,176 / 1,176 / 1,176 | 1,180 / 1,184 / 1,184 |
| `pss_under_budget_and_stable`: at start / steady (KB) | 11,331 / 12,634, 11,370 / 12,676, 11,363 / 12,626 | 11,412 / 12,750, 11,419 / 12,746, 11,378 / 12,742 |
| Open latency, median / max of 20 (µs) | 1,685 / 2,775, 1,719 / 2,829, 1,743 / 2,781 | 1,749 / 2,836, 1,731 / 2,920, 1,742 / 3,089 |
| 50 open and close cycles: open over closed, typed `synth` (KB) | +3,297 / +3,289 / +3,265 | +3,481 / +3,485 / +3,481 |
| 50 cycles: after 50 more over the baseline (KB) | +64 / +60 / +68 | +64 / −60 / +96 |

What it shows. Nothing changes when the box is closed: the start's `Pss_Anon` is one page more than
`main`'s at most (+4 to +8 KB), and the total PSS at start is +40 to +60 KB, the size of the harness's
spread between two `main` runs (−24 / +4); the steady figure of `pss_under_budget_and_stable` reads
+100 KB over `main`'s (12,742 to 12,750 against 12,626 to 12,676), a bigger binary's file-backed pages.
The open latency moves by +20 µs at the median. The cycles test runs with the xbel present: the open
reads +190 KB over `main`'s, with 500 recent files in the All tab's reach, and the 50 cycles still add
nothing (the bound is 1 MB).

| Launcher files, branch only (KB) | Run 1 | Run 2 | Run 3 |
|---|---:|---:|---:|
| `~report` typed, open over closed (`launcher_files_pss_open_and_closed`) | +2,320 | +2,404 | +2,284 |
| Same, three more runs alone | +2,272 | +2,288 | +2,256 |
| Warm-up of the first open over cold | +1,213 | +1,105 | +1,221 |
| Closed again over closed | +56 | +264 | +164 |
| Same, three more runs alone | +28 | +260 | +36 |
| Preview shown (`~report-1`, Ctrl+Space), open over closed (`launcher_preview_pss_open_and_closed`) | +2,492 | +2,540 | +2,692 |
| Same, closed again over closed | −92 | +28 | +160 |
| `Anonymous` before / after 20 previews left early (closed during the load, or the selection moved off the thumbnail) | 1,488 / 1,572 | 1,492 / 1,704 | 1,524 / 1,688 |
| Loop-thread wake-ups in 5 s after file opens, an Open folder and a preview | 0 | 0 | 0 |

The files' open bound is the owner's, 3,072 KB (set 2026-12-16); the preview's, 4,096 KB. The box open
is about 1.5 MB of those: `~report` costs about +1 MB over a `:face` open (+1.2 to +1.3 MB) with the
rows of 500 `stat`ed entries, and the thumbnail's 256 KB of pixels (decoded on the loader thread, drawn,
dropped when the selection leaves) adds about +0.2 to +0.3 MB while it shows. The `closed again` bound of 256 KB
failed in one of the six runs of `launcher_files_pss_open_and_closed` (+264 KB, the warmed `closed`
read 120 KB under its usual 11.78 MB) and in one of its three reruns alone (+260 KB); it did not repeat
three times, so it is not a regression: `closed again` itself stays at 11.8 to 11.9 MB in every run.
The thumbnail does not stay behind: 20 previews left early (the box closed during the load, or the
selection moved off) add +84 to +212 KB of anonymous memory, against the 5 MB that 20 kept thumbnails
would be, and no thread is left (5 at rest before and after; the loader is short-lived, and the test's 2 ms
sampling saw it once on the local machine and not on pc-simu).
At rest after file opens, an Open folder (where `gdbus` fails and the parent is opened by the fallback)
and a preview, the loop sleeps (0 wake-ups in 5 s, three runs) with 3 threads before and after.

### Notes tabs (2026-12-15)

Measured on pc-simu, release builds, `main` at `284f6fd5` (the base) and the branch, each in a throwaway
worktree with its own target directory, under `flock -o` and `nice -n 19`, three runs each, alternated and
back to back (base, branch, 9 tabs). The 9-tab test (`notes_tabs_pss_open_and_closed`) seeds `notes.txt`
and `notes-2.txt` to `notes-9.txt` of 2,000 characters (0600, directory 0700) and `notes-tab = "9\n"`
before the daemon starts, then runs the one-tab test's cycles and bounds. Open time is the
`notes shown on … in N µs` line, first and second open; pc-simu, not the X230t (not measured there).

| What | Base (`main`) | Branch, 1 tab | Branch, 9 tabs |
|---|---:|---:|---:|
| Open with 2,000 characters over warmed closed (PSS, 3 runs) | +989…+1,059 KB | +925…+1,162 KB | +949…+1,101 KB |
| Anonymous memory, cold / warmed closed | 1,032 / 1,248-1,252 KB | 1,032-1,036 / 1,252-1,256 KB | 1,032-1,036 / 1,124-1,248 KB |
| Closed again, anonymous over warmed closed | −112 KB (3 runs) | −116…−120 KB | −112, −112, +104 KB (bound +256) |
| Loop wake-ups in 5 s after a close (`at_rest_no_wakeups_after_notes`) | 0, 0, 0 | 0, 0, 0 | not run (the test opens one tab) |
| First open, `notes shown on` | not printed by the base test | 1,427-1,508 µs | 1,971-2,153 µs |
| Second open | not printed | 987-1,279 µs | 1,226-1,319 µs |
| `alpheus-demon` release binary | 9,073,592 B | 9,106,360 B (+32,768 B, +32 KiB) | the same binary |

Reading it: total PSS moves ±0.3 MB between runs of the same binary (the cold figure alone read 9,291
to 9,778 KB), so the open and closed figures of the three columns overlap; the branch's one-tab column is
within the base's spread. Nine tabs cost about 0.5 to 0.65 ms on the first open (nine files listed and
read for their names, 2,000 characters each) and under 0.25 ms on the second, which is under the 2 ms
budget and not visible. The list is dropped with the pad: closed again stays within the +256 KB bound in
every run, the shm pools return to 56 KB (110 KB once in each column, the harness's own variance), and
nothing is added at rest. The one 9-tab run that read +104 KB anonymous had a low warmed-closed figure
(1,124 KB) rather than a high closed-again one (1,228 KB, below every other column's warmed closed).

### The `[auto]` table (2026-12-15)

Measured on pc-simu, release builds, the base `4ccf272c` (the commit the branch started from) and the
branch tip, each in a throwaway worktree with its own target directory, under `flock -o`,
`nice -n 19`, alternated and back to back. The bar has every source up (`workspaces`, `window`,
`volume`, `network`, `bluetooth`, `battery`, `clock`, a configured `[shield]` whose commands are
`true`), the private bus replays NetworkManager, UPower and BlueZ, three headless outputs. The keys-on
config is `power_saver = 20`, `shield = { trusted_wifi = ["Elsewhere"] }`, `headset_pause = true`,
`night_light = { from = "05:00", to = "23:00", temperature = 3500 }` (the measure ran at 10:00 to
11:00, so the screen is in the warm steady state, no ramp). Headless sway's outputs refuse a gamma
control (the log says `night light: a gamma control failed` once per output): the night light's
tables are therefore not held, and this measures the gamma manager's binding, the schedule and the
three failed controls, not the held memfds. The measuring test is a throwaway case, never committed;
`startup_tray::auto_costs_no_thread_and_no_wakeup` is the committed one: the same bar with and
without an `[auto]` table, equal threads, no extra wake-up.

| Measure | Base | Branch, no `[auto]` | Branch, four keys on |
|---|---:|---:|---:|
| PSS at start, 3 runs (KB) | 10,248 / 10,252 / 10,360 | 10,420 / 10,528 / 10,416 | 10,556 / 10,556 / 10,556 |
| `Pss_Anon` at start, 3 runs (KB) | 1,128 / 1,132 / 1,132 | 1,140 / 1,144 / 1,140 | 1,148 / 1,148 / 1,148 |
| Threads | 5 | 5 | 5 |
| Wake-ups in 600 s at rest, whole daemon / loop thread | 20 / 20 | 20 / 20 | 20 / 20 |
| CPU ticks in 600 s | 0 | 0 | 0 |
| Binary, stripped, bytes | 8,967,096 | 9,069,496 (+102,400) | same binary |

- The wake-ups are the bar's two a minute (20 in 600 s), identical in the three: no timer and no
  wake-up of its own from any key, the night light riding the clock's tick. The hour the plan asks
  for was not run: 600 s is a sixth of it, so 120 an hour for each, and no ramp falls inside.
- Without the table the branch reads +60…+280 KB of PSS and +8…+16 KB of anonymous memory over the
  base. The mean over the three runs is +168 KB of PSS (10,287 to 10,455 KB) against a binary
  that grew by 100 KiB: the file-backed part is larger than the binary's growth, which is
  attributed to text layout (the added code moves hot pages across the 4 KiB pages it shares with
  other code), and the anonymous part (+11 KB on average) is within the run-to-run spread of the
  measure. The branch's other work is in the binary too (the night light's code, the quick panel's
  row). Threads and wake-ups are equal; that the `[auto]` keys add none is what
  `auto_costs_no_thread_and_no_wakeup` pins, by comparing the same bar with and without the table.
- The four keys add +30…+140 KB of PSS and +4…+8 KB of anonymous memory over the same branch with the
  table absent, no thread, no timer. No figure is near 15 MB.
- `auto_costs_no_thread_and_no_wakeup` was proven to bite (pc-simu, release): a sleeping thread spawned only when `night_light` is set reads 6 threads against the base's 5 and fails. Unmutated: 5 and 5, 0 loop wake-ups and 0 in all over 5 s, both bars.

### The charge limit

Measured 2026-12-07 on pc-simu, release builds, `startup_pss_per_source` of the memory suite
(headless Sway, 3 s settle), 3 runs each, back to back, the base (`1dfba3eb`, the commit this
branch was cut from) built in its own worktree and target directory. The harness has no UPower, so
the with-key run registers its idle poll entry and finds no battery to act on: it measures
the linked-in code and that entry, not a real charge limit. The with-key figures come from a
throwaway case (`battery` shown, `[battery] charge_limit = true`), never committed.

| Case | Base PSS (KB) | Branch, no key (KB) | Branch, `charge_limit = true` (KB) |
|---|---:|---:|---:|
| `+ D-Bus` (`battery` shown), PSS | 9,794 / 9,794 / 10,126 | 10,230 / 10,230 / 10,230 | 9,946 / 10,306 / 9,946 |
| `+ D-Bus`, `Pss_Anon` | 1,072 / 1,072 / 1,072 | 1,076 / 1,076 / 1,076 | 1,060 / 1,088 / 1,060 |
| `everything`, PSS | 10,595 / 10,595 / 10,591 | 10,635 / 10,631 / 10,399 | not run |

- Without the key, anonymous memory is +4 KB (1,072 → 1,076) and the daemon binary grows by 40 KiB
  (8,922,040 → 8,963,000 bytes, release build). `everything` reads +40, +36 and −192 KB of PSS.
- The `+ D-Bus` PSS reads +436 KB on two of three pairings (the base's third run, 10,126, closes to
  +104), against +96…+100 KB for `bar only` on the same pairings: a file-backed step of the larger
  binary and of the shared libraries' proportional counting, not heap, so the anonymous column is
  the one to read.
- With the key, anonymous memory is −12…+16 KB around the branch without it (the same noise as
  the harness's own); no figure is above 15 MB (the budget).
- The control center and `alpheus-launch` are untouched by this branch: nothing to measure.

### Parts that are not resident

Every change measures every part it touches (decisions.md, "Every part is measured, resident or
not"). The control center and `alpheus-launch` run on demand and exit; their memory is read by two
release-only tests, each in its own isolated environment (cleared environment, temporary XDG
directories, no session tool, no session bus):

```sh
nix develop -c cargo test -q --release -p alpheus --test memory -- --include-ignored --test-threads=1
nix develop -c cargo test -q --release -p alpheus-daemon --test launch_memory -- --include-ignored --test-threads=1
```

First figures, 2026-11-27, release, three runs each on the base of the feature batch (07227887),
while other worktrees' headless suites ran on the same machine:

| Part | Memory | Notes |
|---|---:|---|
| Control center (`alpheus`), at start | PSS 2.5–2.6 MB (2,511–2,561 KB) | `the_control_center_stays_light_through_every_tab`: the real binary in a 120 × 36 pseudo-terminal, the Home tab's first refresh drawn; the tabs' tools are fakes printing the anonymized fixtures |
| Control center, every tab visited once | PSS 2.7–2.8 MB (2,767–2,781 KB) | Tab eight times, 400 ms each: every tab's refresh asked its fakes (the test checks that the Diagnostics tab's did) |
| Control center, after 20 more cycles through the tabs | PSS 2.8–2.9 MB (2,809–2,885 KB); anonymous 972–984 KB, against 868 KB after every tab was visited (708–712 KB at start) | 160 more tab changes; the growth bound reads anonymous memory from the after-every-tab reading: +104…+116 KB, bound +1 MB |
| Control center, peak resident size | 5.2 MB (5,292–5,304 KB `VmHWM`) | read just before `q`; the quit is clean (exit 0, the terminal restored) |
| `alpheus-launch --toggle` | PSS 597–602 KB; peak resident size 2,296 KB | `alpheus_launch_stays_light`, headless sway: sampled every 10 ms while the daemon, stopped for 300 ms, keeps the client waiting for its reply; exit 0 once continued |
| `alpheus-launch --dmenu`, 300 lines | PSS 643–648 KB; peak resident size 2,276 KB | sampled every 10 ms while it waits on the open menu; exit 1 (cancelled) once `--close` closes it |

The bounds are first bounds, about twice the highest figure rounded up to the megabyte: PSS 8 MB
and peak 11 MB for the control center (its PSS read 3.6 MB once, in an earlier run of the same
test while more builds shared the machine), PSS 2 MB and peak 5 MB for `alpheus-launch`. They
catch a doubling, not a drift; a change to these parts is still compared back to back against its
base, as for the daemon. The peak is `VmHWM` of the child's own `/proc/<pid>/status`, never
`ru_maxrss` from wait4, which carries the resident size of the forked copy of the test from
before the exec. The control center's figures include the Diagnostics tab's journal check, which only
tries to open `/var/log/journal/*/system.journal` and reads nothing from it; no other session
state, tool or bus is touched. The test also asserts that every call the tabs made was one a
fake answers, so a changed argv cannot measure error screens.

### The control center's refresh, per domain (2026-12-20)

What an open control center on Home costs in process spawns, counted through the fake executor
(never a real tool): `an_open_home_tab_spawns_few_processes_a_minute` ticks once a second for a
simulated minute and runs every read the tick asks for; the fake answers both `nmcli` reads, so the
network status runs its two commands as it does on a machine. Base `03c57549` (the same test copied
onto it, its own target directory on pc-simu) against the tip:

| per minute | base (Home read every second) | per-domain periods |
|---|---|---|
| `wpctl get-volume` | 60 | 60 |
| `brightnessctl` | 60 | 30 |
| `nmcli` (two commands per network read) | 120 | 24 |
| `bluetoothctl show` | 60 | 12 |
| `powerprofilesctl list` (a Python start) | 60 | 6 |
| total | 360 | 132 |

The two heavy ones (`powerprofilesctl`, an interpreter start, and `nmcli`) fall by 10 and 5 times,
the total by 63 percent. Not counted: the daemon-socket and file reads (do not disturb, keep awake,
keyboard backlight, night light), which spawn nothing here. The Network tab goes from 2 s to 5 s and the
Bluetooth tab from 2 s to 3 s; every one of these also reads at once after an action and on entering
the tab. Out of focus every period is five times longer (the test `an_unfocused_terminal_reads_at_five_times_the_period`).
No real run: the figures are call counts, not CPU time. An earlier draft of this section counted 300
and 120: its fake answered nothing, so the network read stopped after its first command.

### The control center's Shield section (2026-12-16)

Release, back to back against the base of the delivery (5eaa3ca7, its own target directory), three
runs each of `the_control_center_stays_light_through_every_tab` (the real binary in a pseudo-terminal,
every tab visited; no daemon runs in this test, so the Network tab's Shield section is the
`the alpheus daemon is not running` row, the path every user without a running daemon sees), while
other worktrees' builds ran on the same machine (load about 11):

| | Base | With the section |
|---|---:|---:|
| PSS at start | 2,637 / 2,716 / 2,801 KB | 2,805 / 2,865 / 2,883 KB |
| PSS, every tab visited | 2,948 / 2,973 / 2,998 KB | 3,018 / 3,037 / 3,041 KB |
| PSS, after 20 more cycles | 3,081 / 3,144 / 3,265 KB | 3,145 / 3,175 / 3,209 KB |
| Anonymous (start / visited / after cycles) | 724 / 880–888 / 996–1,004 KB | 720–724 / 888–892 / 992–1,000 KB |
| Peak resident size | 5,496–5,504 KB | 5,560–5,568 KB |

The deltas are inside the harness's drift (the base's own runs span 164 KB at start); the anonymous
memory, the figure the leak bound reads, is unchanged within 8 KB, and the peak is +64 KB (the new
code). The path with Shield on holds one `ShieldBody` of at most 32 devices (names at most 64
characters) in the tab's data, replaced at each read, and was not measured on its own: the test has no
daemon to answer it. On the daemon's side the two verbs add no thread, timer or watch: `shield devices`
joins the one read of the blocked devices that `status` and the panel already share, and the daemon
keeps the ids and names of the last listing (at most 32 entries) beside the model. At rest with the
control center open, the daemon is not asked on the tab's 2 s period (Shield is read on entry, after a
request and on F5 only); `shield_at_rest_no_wakeups` (the loop's own wake-ups, headless) is unchanged.

### Home and Sound in the control center (2026-12-16)

Do-not-disturb durations, the keyboard backlight, the `[quick]` night light switch, `m` to mute.
Base `5eaa3ca7` (the plan's branch after Lot 0), tip `39911736`; pc-simu, release, each in its own
extracted tree and target directory, `nice -n 19 flock -o /tmp/alpheus-memory.lock`, three
alternated pairings, the real binary in the memory suite's pseudo-terminal with its fake tools.

| What | Base | Tip | Reading |
|---|---|---|---|
| `alpheus` PSS at start (Home) | 2,929 (first run, reads low) / 3,496 / 3,496 KB | 3,580 / 3,580 / 3,576 KB | +80…+84 KB against the settled base runs |
| after every tab (Sound included) | 3,157 / 3,720 / 3,720 KB | 3,804 / 3,808 / 3,812 KB | +84…+92 KB |
| after 20 more cycles | 3,265 / 3,836 / 3,820 KB | 3,928 / 3,924 / 3,928 KB; anonymous 1,016 / 1,012 / 1,016 against 996 / 1,000 / 984 KB | +92…+108 KB total, +16…+32 KB anonymous; bound unchanged |
| peak RSS | 5,560 / 5,564 / 5,548 KB | 5,656 / 5,652 / 5,656 KB | +92…+108 KB |
| open: spawn to first full frame (`cpu`, the real binary in a pty) | 2.1 / 2.4 / 2.6 ms | 2.4 / 2.3 / 2.2 ms | within noise (budget: under 2 ms more) |
| Tab walk | 6.1 / 6.1 / 6.2 ms | 6.3 / 6.1 / 6.0 ms | unchanged |
| first render of the Home dashboard (`first_render`, 120 x 36) | 323 / 311 / 309 us (median of 20: 219 / 214 / 210 us) | 372 / 494 / 310 us (median of 20: 212 / 213 / 212 us) | the medians are equal; the tip's second sample is one outlier |

The daemon is not involved: every new Home read is a file (the do-not-disturb state, which the tile
already read) or a sysfs LED, and the new actions run `brightnessctl`, `wpctl` or the user's own
toggle, or send a `dnd on` request the bar already answers; the control center sends the daemon
nothing at rest, so its idle wake-ups are those of the base (no daemon run was needed for this
delivery). **The X230t figure of Home's open time is pending**: `192.168.1.20` did not answer
(`No route to host`) on 2026-12-16; the pc-simu and P16-class figures above stand in until it is
back. The binary's growth is code (the durations list, the gauges, the night light's reader), no new
dependency, thread or timer.

### The control center's Network tab (2026-12-16)

Airplane mode, the Wi-Fi list and the VPN profiles in the Network tab (Lot N of the control center
parity plan). Release builds on the P16 (pc-simu was not used: the lot's measurements were run locally,
`nice -n 19`), the lot's branch back to back with its base (5eaa3ca7), each in its own worktree and
target directory. The memory test's `nmcli` fake answers 32 networks (16 with a saved profile) and 16
VPN profiles, so the Network tab is visited with both lists full.

| Measure | base | branch | Notes |
|---|---:|---:|---|
| Control center PSS, start / every tab / after 20 cycles (3 runs) | 2,885 / 3,190 / 3,202; 2,878 / 3,078 / 3,278; 3,089 / 3,301 / 3,417 KB | 3,120 / 3,148 / 3,228; 2,982 / 3,390 / 3,311; 3,121 / 3,277 / 3,429 KB | `-p alpheus --test memory`: the same range on both sides, the run-to-run drift is larger than the difference |
| Control center, anonymous memory, after the cycles | 984, 984, 988 KB | 1,076, 1,088, 1,028 KB | +40 to +100 KB: the two lists and their fixtures' strings |
| Control center, peak RSS | 5,484 / 5,484 / 5,488 KB | 5,580 / 5,560 / 5,500 KB | +12 to +96 KB |
| Daemon, release binary | 10,150,840 B | 10,154,936 B | +4,096 B: the `portal login` answer and the moved helpers |
| Daemon at rest, wake-ups | | | unchanged by construction: the only daemon change is one verb answered on the existing socket, no timer, thread or poll |
| One refresh of the Network tab on its period | 2 `nmcli` runs | 3 `nmcli` runs | the VPN list is the one run more; the Wi-Fi list (one run, plus one per saved profile, 16 at most) and the rescan run when the tab is shown and after an action only, never on the period |

Not measured: the time of a Network refresh on the X230t (the machine was not reached from this session);
the budget (no slower than today's by more than one `nmcli` run on the period) holds by count, as the
last row says.

### Network extras (2026-12-15)

The captive portal and `alpheus-wifi-qr` ([the page](features/network.md)). Release builds on pc-simu,
the feature (`feat/network-extras`) back to back with its base (`main`, 284f6fd5), each in its own
worktree and target directory, every run `nice -n 19 flock -o /tmp/alpheus-memory.lock nix develop -c ...`.
The machine was shared with other sessions' builds and suites (load average up to 35 during the first
full run): the full daemon suite ran once on each side (about 48 minutes each), not three times; a test
that failed in it counts only if it failed three `--exact` reruns alone.

| Measure | `main` | feature | Notes |
|---|---:|---:|---|
| Daemon, startup PSS, default `[network]` (portal key on, no portal) | Hyprland 10,597 / Sway 10,713 / Mango 10,737 KB | 10,644 / 10,761 / 10,703 KB | `backends::startup_pss_per_backend`: +47, +48, -34 KB, inside the drift; `portal = []` adds nothing resident (the key is read at start, the machine holds an argv) |
| Daemon, release binary | 9,073,592 B | 9,094,072 B | +20,480 B (+0.23 %): the portal machine, the share tag and the Tools entry |
| `alpheus-wifi-qr`, release binary | | 3,572,608 B | with the encoder |
| `alpheus-wifi-qr`, with `code::encode` stubbed (scratch, never committed) | | 3,548,032 B | the encoder's own cost: 24,576 B (24 KB) |
| `alpheus-wifi-qr`, PSS while shown | | 5,563–5,566 KB (3 runs; 5,263–5,339 KB on a refused network, no code) | `wifi_qr_memory::pss_while_shown_is_bounded`, sampled every 10 ms for 2 s after the start; bound 7 MB |
| `alpheus-wifi-qr`, peak resident size | | 7,960 KB (7,364 KB refused) | `VmHWM`; bound 10 MB |
| `alpheus-wifi-qr`, start to a card on screen | | 150–208 ms (5 runs) | headless sway, up to the first screenshot that shows the dim, which includes the screenshot's own polling: an upper bound; the three fake `nmcli` steps are in it |
| `alpheus-launch` (`launch_memory`) | `--toggle` 797 KB, `--dmenu` 799 KB | 793 KB, 819 KB | PSS; peak 2,316 / 2,300 KB both |
| Control center (`-p alpheus --test memory`) | start 3,243 KB, 3,527 KB after every tab, 3,631 KB after 20 cycles; peak 5,452 KB | 3,323 / 3,611 / 3,727 KB; peak 5,468 KB | PSS; the same +80 to +100 KB at every point is the shared libraries' drift: the control center's code did not change |
| Idle wake-ups, the daemon's whole suite | 0 everywhere | 0 everywhere | the tests of the suite that count wake-ups at rest; the keyboard module's, one bluetooth's and the resources popup's failed once under the load of the first run and passed alone, see below |

The card's process holds nothing after it closes: `nothing_is_left_after_the_close` finds the process
gone and its group empty after Esc and after a refusal. The test's bounds are the first
measurement plus 25 %, rounded up to the half megabyte.

Failures of the full run, rerun alone with `--exact`, three times on each side:

- Passed alone every time on both sides (the keyboard module's wake-up and PSS tests, the bluetooth detail's
  wake-up test, the OSD pills' two tests, the resources popup's wake-up test): the failures of the full run
  came from the machine's load. One of them failed once alone on `main`
  (`at_rest_no_wakeups_with_the_keyboard_module`), once of three, and passed the other two.
- Failed identically on `main` and on the feature, three of three each: `launcher_calc_pss_open_and_closed`
  (open costs 1,968 to 2,114 KB on the feature, 1,972 to 2,096 KB on `main`, bound 1,536 KB),
  `launcher_prefixes_pss_open_and_closed` (2,120 / 2,308 / 2,196 KB on the feature, 2,096 / 2,076 / 2,012 KB on
  `main`) and `shield_kill::at_rest_no_wakeups_after_a_recording`. They are not a regression of this delivery;
  they fail on this machine at this base, and the figures of the launcher's two tests are what they read
  there ("report, never raise").

### The polkit agent

`alpheus-polkit` (the resident) and `alpheus-polkit-prompt` (started per request, exits when the
card closes) are measured by `crates/guard/alpheus-guard-tests/tests/polkit_memory.rs`, release only. The
resident runs against a private `dbus-daemon` with a fake polkitd (`tests/support/polkit.rs`) and,
for the request, a fake prompt (`exit 0`); the prompt runs on the isolated headless sway with a fake
helper script. No real polkitd, helper, password or session is touched.

```sh
nice -n 19 nix develop -c cargo test -q --release -p alpheus-guard-tests --test polkit_memory -- --ignored --test-threads=1
```

Method: `Anonymous:` and `Pss:` of `/proc/<pid>/smaps_rollup`, `Threads:` and the context switches of
`/proc/<pid>/status`, `utime + stime` of `/proc/<pid>/stat`, all read from the test on the child it
started. At rest: 1 s after registration, then over 10 s the switches (voluntary plus involuntary)
and the CPU ticks must not move at all. The prompt's `Pss:` and `VmHWM:` are sampled every 10 ms
for 2 s from the spawn, then Esc ends it (the card's drawing is checked by `polkit_prompt_headless.rs`).

2026-12-03, release, the full test run three times (binaries: 816 KB resident, 3.45 MB prompt):

| Measure | Run 1 / 2 / 3 | Bound |
|---|---|---|
| Resident at rest, `Anonymous` | 228 / 228 / 228 KB | 2,048 KB |
| Resident at rest, PSS | 1,071 / 1,121 / 1,130 KB | 5,120 KB |
| Resident at rest, threads | 1 / 1 / 1 | exactly 1 |
| Resident, switches and CPU ticks over 10 s | 0 and 0 in every run | no change |
| Resident, `Anonymous` before / after 200 answered requests (one warm-up first) | 228 / 232 KB in each of three runs (+4 KB, one page) | +64 KB |
| Prompt, highest PSS while the card is up | 5,014 / 4,771 / 4,680 KB | 10 MB (twice the highest, rounded up) |
| Prompt, peak resident size (`VmHWM`) | 7,920 / 7,780 / 7,684 KB | 16 MB (twice the highest, rounded up) |

Two more runs of the prompt test alone read 4,767 KB PSS and 7,680 KB peak, both times. The prompt's
5 MB is paid only while a card is up.

**On the X230t, against polkit-gnome, 2026-12-03.** The real comparison, in the owner's Mango session
with the real polkitd (owner's go). The package was built from the branch and copied with `nix copy`.
polkit-gnome was read as it ran, about 3 h 20 min after login. It was then stopped with
`systemctl --user stop`, and `alpheus-polkit` was started from the store as a transient user unit
(`systemd-run --user`, so it found its session through logind, as the packaged unit does). `pkexec true`
was started from another transient unit and cancelled by stopping that unit; no password was typed.
polkit-gnome was started again afterwards. Same reads as above, on the running process:

| Measure | polkit-gnome 0.105 | alpheus-polkit |
|---|---|---|
| `Anonymous` | 7,360 KB | 236 KB (244 KB after 5 prompts) |
| PSS | 17,811 KB | 3,496 KB |
| RSS | 28,856 KB | 3,512 KB |
| Threads | 6 | 1 |
| Shared libraries mapped | 71 | 5 |
| CPU ticks and context switches over 10 min at rest | 1 tick, 11 switches | 0 ticks, 0 switches |

The resident's PSS is higher here than under the test (3.5 MB against 1.1 MB): from the Nix store its
libraries are shared with no other process of the session, so it pays all of them alone.

Time from `pkexec true` to the card's first committed frame, read from `WAYLAND_DEBUG=1` timestamps
against a `date +%s%N` taken just before `exec pkexec`: 61, 58, 60, 55, 67 and 62 ms over six warm runs
(the prompt connects to Wayland 41 to 47 ms after the start, and draws 14 to 20 ms later). A run
with `strace` on the resident alone placed the prompt's spawn 41 to 63 ms after the start: most of
that time is pkexec and polkitd, which any agent pays. The very first run, with the freshly copied
binaries and fonts not yet in the page cache, took 384 ms; a cold first prompt after boot may be as
slow.

A first try of this comparison found a real bug that the fake polkitd had let through: the resident
sent its object path as a D-Bus path (`o`) where polkit wants a string (`s`), and polkitd refused the
registration. The fake now checks polkit's exact signatures. The shipped bounds are first bounds: they catch a doubling,
never a boot's drift. Mutations: an idle thread in the resident's `main` fails
`resident_at_rest_is_small_and_asleep` on the thread count (2, not 1); `poll(…, 1000)` for `poll(…, -1)` fails
it on the context switches (18 against 8); a leaked 512-byte box per `BeginAuthentication` fails the
200-request test (336 KB after, 108 KB of growth against 64 KB).

### The keyring prompt and the pinentry

`alpheus-keyring-prompt` and `alpheus-pinentry` (neither resident) are measured by
`crates/guard/alpheus-guard-tests/tests/keyring_memory.rs` and `pinentry_memory.rs`, release only, on the
isolated headless sway. The keyring prompt runs against a private `dbus-daemon` with a fake gcr
client, the pinentry against a fake gpg-agent on pipes; no real keyring, gpg-agent, card or session
is touched. Each program runs in its own user namespace (`harden` makes its `smaps_rollup`
unreadable to the test otherwise).

```sh
nice -n 19 nix develop -c cargo test -q --release -p alpheus-guard-tests --test pinentry_memory --test keyring_memory -- --include-ignored --test-threads=1
```

Method: as the polkit prompt's, `Pss:` and `VmHWM:` sampled every 10 ms for 2 s with the card up. The
keyring prompt is then sent `StopPrompting`: its CPU ticks and context switches must not move over
the idle window and the process must exit by itself within the idle delay (5 s).

2026-12-05, P16, release (binaries, stripped by the workspace profile: pinentry 3,482,552 B,
keyring prompt 3,933,672 B, polkit prompt 3,519,416 B):

| Measure | Runs | Bound |
|---|---|---|
| Pinentry, highest PSS with the card up | 5,406 KB, three runs the same (5,403 KB after the lot-2 fixes) | 7 MB |
| Pinentry, peak resident size | 7,660 KB (7,664 KB after the fixes) | 9.5 MB |
| Keyring prompt, highest PSS | 6,050 / 5,786 / 5,834 KB | 7.5 MB |
| Keyring prompt, peak resident size | 8,836 / 8,572 / 8,620 KB | 11 MB |
| Keyring prompt, ticks and switches after `StopPrompting` | unchanged; gone within the idle delay | no change |

The bounds are the first measurement plus 25 %, rounded up to the half megabyte: they catch a
doubling, not drift. The `sx-aes-1` exchange costs +90,720 B of stripped binary
([decisions.md](decisions.md#the-keyring-prompts-crypto-crypto-bigint-sha2-and-aes-the-rest-by-hand)).

**On the X230t, against gcr-prompter and pinentry-gnome3, 2026-12-05.** The design's acceptance,
in a disposable session set up by `scripts/measure/keyring-x230t.sh`, never the owner's: a headless
sway, a private `dbus-daemon` whose only services are the two prompter names, a throwaway
gnome-keyring 50.0 (its own `HOME`, a `login` collection with one item, then locked) and a
throwaway `GNUPGHOME` (gpg 2.4.9, an ed25519 test key, no passphrase cache). The tools and the
branch's packages were built on pc-simu and copied with `nix copy`: gcr 3.41.2's `gcr-prompter`,
pinentry-gnome3 1.3.2. The keyring request is `secret-tool lookup` on the locked collection
(gnome-keyring then asks `org.gnome.keyring.SystemPrompter`); the gpg request is `gpg --clearsign`
(gpg-agent starts its `pinentry-program`). pinentry-gnome3 draws nothing itself: it asks the same
system prompter over D-Bus, and `gcr-prompter` draws its dialog (its `WAYLAND_DEBUG` log is
empty), so its row counts both processes.

Method: each prompt process's `Pss:` and `VmHWM:` and its thread count, sampled every 10 ms from
the request until the card has been up for 2 s, then the shared libraries in its `maps`; the time
from the request to its first committed frame, from `WAYLAND_DEBUG=1` timestamps against
`$EPOCHREALTIME` read just before the request; then how long the process takes to go. The alpheus
programs are started through `unshare --user --map-current-user` (their `harden` makes `/proc`
unreadable otherwise), which puts an extra exec in their time. Seven runs per series, the first
after trial runs of the script; the six warm runs are given. The first start of each program after
the copy is given apart: gcr-prompter's first log was lost to a bug of the script's first version,
so its second start is given, and pinentry-gnome3's first start drew nothing (the prompter was still
busy with a dialog the trial left up).

| Per prompt | gcr-prompter | alpheus-keyring-prompt | pinentry-gnome3 + gcr-prompter | alpheus-pinentry |
|---|---|---|---|---|
| Highest PSS | 25,287 to 25,793 KB | 6,008 to 6,060 KB | 3,410 to 3,574 + 25,095 to 25,562 KB | 5,495 to 5,527 KB |
| Peak resident size (`VmHWM`) | 36,328 to 36,720 KB | 8,572 to 8,692 KB | 9,532 to 9,656 + 36,552 to 36,876 KB | 7,580 to 7,660 KB |
| Threads | 8 | 1 | 5 + 8 (9 once) | 1 |
| Shared libraries mapped | 74 | 7 | 21 + 74 | 5 |
| Request to first frame, warm | 155 to 162 ms | 50 to 61 ms | 172 to 188 ms | 21 to 23 ms |
| Request to connection | 47 to 51 ms | 45 to 55 ms | 46 to 53 ms (the prompter) | 16 to 18 ms |
| First start after the copy | 168 ms (its second start) | 48 ms | not read | 25 ms |
| Gone after the prompt | about 10 s (its own idle exit) | 4.5 s (the idle delay) | at once + about 10 s | at once |

Both keyring prompters are D-Bus activated: about 47 ms pass before either connects to Wayland,
mostly the bus and gnome-keyring. gcr-prompter then takes 110 ms more to its first frame, the card
5 ms. The first start after the copy is not a cold start (the copy leaves the files in the page cache,
and gcr's GTK libraries may be shared with the owner's session); a cold prompt after boot is slower
on both sides.

Interoperability, the check of `sx-aes-1` against the real gnome-keyring: in each of the 14 alpheus
runs (and in the trial runs before them), the password typed into the card unlocked the collection and
the lookup returned the stored item, and the passphrase typed into the pinentry's card gave a
signature that `gpg --verify` accepts.

Limits of the baseline. gcr-prompter could not be answered: GTK 3 takes the text typed through
`wtype`'s virtual keyboard but ignores its Return, Esc and BackSpace (tried with Return on its
usual keycode, with a second keyboard and with either IM module). Its prompts were cancelled
instead, which does not change the figures above, read while the dialog is up: pinentry-gnome3 was
stopped (gcr-prompter then left by itself about 10 s later), and for the keyring gcr-prompter itself
was stopped, as nothing else closes that dialog (gnome-keyring keeps it up when its client goes).
gcr-prompter also ran without the accessibility bus and dconf a desktop session gives it, so a real
session's figure for it is, if anything, higher.

The polkit prompt, rerun on pc-simu with the branch's `polkit_memory` and each binary passed through
`ALPHEUS_POLKIT_PROMPT_UNDER_TEST` (both built by Nix, release, stripped), two runs each, the same
both times: the merge base's prompt reads 5,672 KB PSS and 7,712 KB peak, the branch's 6,144 KB and
8,184 KB (+472 KB, +8 %); its stripped binary grew from 3,923,944 to 4,025,448 B (+101,504 B, the
card's confirmation and new-password fields). The resident is unchanged (228 KB anonymous, one
thread). The 472 KB were one card's worth of pixels: taking the keyboard at the first frame brings a
second configure at the same size, and the card drew on it into a second shared buffer while sway
still held the first. A configure at the drawn size now only commits (6d21e892). Rerun on pc-simu
(cargo release build, two runs, the same both times): the polkit prompt 5,646 KB PSS and 7,788 KB
peak (it read 6,220 / 8,260 KB from the same kind of build before the fix), the keyring prompt
5,979 / 8,712 KB, the pinentry 5,233 / 7,388 KB. The X230t figures above were taken before this
fix: they are upper bounds.

Verdict against the acceptance: PSS and peak resident size are clearly below (a quarter of
gcr-prompter's PSS for the keyring prompt; the pinentry is a fifth of the pair it replaces), time to
the card warm is three times shorter for the keyring and eight times for gpg, and nothing remains
after the card closes (the keyring prompt exits 4.5 s after the answer, the pinentry at once; the
script's final `pgrep` on its marker found nothing). The polkit prompt's figures moved by
472 KB at first and are back to the base's after the fix above.

### The control center's Power tab: Battery section and menu rows (2026-12-16)

Release, pc-simu, base `5eaa3ca7` against the tip of the Power lot, each in a throwaway directory with
its own target directory, three alternated pairings under `flock -o /tmp/alpheus-memory.lock`,
`nice -n 19`, `the_control_center_stays_light_through_every_tab` (the Power tab is visited, its battery
read goes to a socket that does not exist, so the section shows the daemon's error):

| Part | Base | Tip |
|---|---:|---:|
| `alpheus` PSS at start | 3,620–3,624 KB | 3,692 KB (+68…+72) |
| every tab visited | 3,848 KB | 3,920–3,924 KB (+72…+76) |
| after 20 more cycles | 3,952–3,960 KB | 4,028 KB (+68…+76) |
| anonymous (start / every tab / after cycles) | 720–724 / 884 / 988–996 KB | 724 / 888–892 / 996 KB (+0…+8) |
| peak resident size | 5,552–5,560 KB | 5,628 KB (+68…+76) |
| stripped binary, bytes | `alpheus` 2,221,056; `alpheus-demon` 10,154,936 | 2,225,152; 10,159,032 (+4,096 each) |

The growth is file-backed pages (the code of the section and the rows); the anonymous memory, which
the leak bound reads, moves within 8 KB. The daemon only gained two routes answered from memory
(`battery`, `battery full|keep`): no thread, timer or resident state was added, so its wake-ups at
rest are unchanged by construction; its own start and steady PSS were not re-measured. The headless
`battery_verb_round_trip` checks the round trip on a real daemon.

## A command run without polling (2026-12-20)

`SystemExecutor::run` (the control center runs about 8 a second on its Home tab) used two drain threads
and a 5 ms sleep loop on `waitid`; it now waits in the calling thread on one `poll(2)` over the pidfd and
the two pipes (a 5 ms cut on the pipes alone where `pidfd_open` fails). Measured on pc-simu, release,
3 runs back to back with `main` (a scratch test: 200 runs of `true`, then 10 runs of `sleep 0.3`,
`getrusage(RUSAGE_SELF)`):

| | `main` | after |
|---|---|---|
| 200 x `true`, wall | 1.12-1.13 s | 0.18-0.22 s |
| 200 x `true`, CPU | 70-76 ms | 43-45 ms |
| 200 x `true`, voluntary switches | 805-810 | 565-601 |
| 10 x `sleep 0.3`, CPU | 7.5-13 ms | 3.0-3.3 ms |
| 10 x `sleep 0.3`, voluntary switches | 614-630 | 30 |

A test counts the calling thread's wake-ups for one 300 ms command (`waiting_does_not_poll`).

## `App`'s fields and timers moved home (2026-12-21)

Seven commits of the architecture pass move state without adding any: `dnd` is one object (the bool
and the timed model were two copies), and the tray, media, power, privacy and hover timers, with the
flags that go with them, are fields of their own objects instead of fields of `App`. Measured on
pc-simu-vpn, release builds, the base `be2d6127` and the tip `70be5607`, each in its own worktree and
target directory, under `flock -o`, `nice -n 19`, alternated, three runs each (the figures of each
run, base then tip).

| Measure (KB) | Base | Tip |
|---|---:|---:|
| `startup_tray::pss_under_budget_and_stable`, PSS at startup | 11,579 / 11,563 / 11,563 | 11,616 / 11,563 / 11,563 |
| the same, after 8,270 events and 5 plug cycles | 12,855 / 12,575 / 12,843 | 12,831 / 12,835 / 12,839 |
| `startup_pss_per_source`, `everything` | 11,107 / 11,107 / 11,107 | 11,107 / 11,111 / 11,107 |
| `quick_pss_idle_open_and_closed`, panel open | 11,085 / 11,089 / 11,085 | 11,099 / 11,089 / 11,095 |
| the same, anonymous at rest | 1,116 / 1,120 / 1,120 | 1,120 / 1,120 / 1,120 |
| `alpheus-launch` (`launch_memory`), `--toggle` / `--dmenu` PSS | 766 / 869 in all three | 766 / 869 in all three |

Nothing moved beyond the ±0.1 MB the boots drift by. The headless suite (405 scenarios) passes on the
tip. The `cpu` suite shows the same rows on both sides (no wake-up at rest, the same totals: the
twenty notifications 7.2 to 8.5 ms against 8.5 ms, the startup with three outputs 4.7 to 5.1 ms), apart from
one budget that fails on both: `tools::super_x_panel_reopen_cpu`'s burst limit of 5 ms. It failed once in the
suite on each side (5.8 ms base, 7.4 ms tip). Run alone, eight alternated runs each: bursts 3.7 to 7.2 ms
on the base (median 5.05, over the limit in five runs) and 4.6 to 5.7 ms on the tip (median 5.4, over in
six), totals 15.3 to 16.1 ms against 14.7 to 15.9 ms. The machine was noisy at the time and the code on that path (the
Tools menu) changed by one call, `self.dnd.on()`. Not a regression; the budget is left as it is.
Each object's test proves its own rule (and that nothing is armed at rest), and
`nothing_resident_while_the_launcher_is_closed` still counts every `DeadlineTimer` at its new place.

## CPU cost of the exec / control center batch (2026-12-21)

Base `03c57549` against `18f4929b` (the poll(2) executor, per-domain Home refresh at its own period and
five times slower when the terminal is unfocused, `alpheus-wm`). pc-simu (Ryzen 9 5900X), release, each
commit built in its own worktree and target directory, `nice -n 19`, under the memory lock, machine
quiet (no other build, 1-minute load under 1.0 before each block). Base and now alternated back to back,
3 rounds each; median, then range.

**The control center, idle on the Home tab, 60 s** (a throwaway pty harness over the cpu suite's fake
tools; its own threads from `/proc/<pid>/stat`, its reaped children from `cutime + cstime`, spawns counted
by the fakes; unfocused = `ESC [ O` sent to the pty, window starting 8 s later):

| | base | now | delta |
|---|---|---|---|
| Focused, TUI process (ms per minute) | 360 (350-360) | 220 (220-220) | -39 % |
| Focused, forked children (ms per minute) | 990 (980-1000) | 360 (350-360) | -64 % |
| Focused, spawns per minute | 420 | 144 | -66 % |
| Unfocused, TUI process (ms per minute) | 340 (330-350) | 170 (160-170) | -50 % |
| Unfocused, forked children (ms per minute) | 980 (970-990) | 70 (70-70) | -93 % |
| Unfocused, spawns per minute | 413 | 27 | -93 % |
| Focused, TUI plus children, share of one core | 2.25 % | 0.97 % | -57 % |
| Unfocused, TUI plus children, share of one core | 2.20 % | 0.40 % | -82 % |

Children's CPU is read in 10 ms ticks over 60 s: read it to about +-10 ms per minute. The spawn counts
include every fake call, not only the Home tab's domains.

**One command run** (`SystemExecutor::run`, caller's `getrusage(RUSAGE_SELF)`, user plus system):

| | base | now | delta |
|---|---|---|---|
| 200 x `true`, wall | 1.13 s | 0.20 s | -82 % |
| 200 x `true`, CPU | 74.8 ms (74.6-75.0) | 40.9 ms (40.8-41.3) | -45 % |
| 200 x `true`, voluntary switches | 805 | 600 | -25 % |
| 10 x `sleep 0.3`, CPU | 13.4 ms (13.2-13.4) | 3.6 ms (3.4-3.6) | -73 % |
| 10 x `sleep 0.3`, voluntary switches | 611-613 | 30 | -95 % |

**The cpu suites.** The control center's Tab walk (`cargo test -p alpheus --test cpu`): 13.4 ms (13.2-13.6)
on base, 11.7 ms (11.2-11.8) now, 3 threads seen instead of 59 (the per-run reader threads are gone). The
daemon suite is unchanged within noise; totals in ms, median of 3 (base / now): dmenu open 3.3 / 3.3,
dmenu typing 6.6 / 6.6, emoji typing 8.7 / 8.7, quick panel open 2.0 / 2.1, startup 5.1 / 5.0, Super+X
open 17.0 / 17.3, Super+X reopen 15.3 / 15.4 (8 runs each), twenty notifications 7.6 / 7.4, volume held
3.7 / 3.7, Wi-Fi detail 3.7 / 3.8, wallpaper 4K JPEG 47.2 / 45.9, 4K PNG 69.4 / 70.4, theme change 0.3 / 0.3.
The three tests that exceed the 5 ms burst budget on pc-simu fail on both commits, as before:
`wallpaper_set_4k_png` and `wallpaper_set_4k_jpeg` (loop thread 5.3-6.0 ms, 6 of 6 on each commit) and
`super_x_panel_reopen_cpu` (crosses 5 ms intermittently on both: 4 of 8 runs on base, 2 of 8 now).
`alpheus-wm` runs only on a workspace click: no cost at rest, not measured.

## Where the CPU goes (profile, 2026-12-21)

Where the processor time of each gesture is spent, from a profile of `main` 18f4929b on pc-simu, release build, 3 runs per gesture.

Method: `perf record -F 20000 -g --user-callchains`, on a build with frame pointers and symbols (`CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only RUSTFLAGS="-C force-frame-pointers=yes"`), event `cycles:u`. With `perf_event_paranoid=2` kernel time is invisible: it is about 20 to 25 % on the gestures that spawn processes, so their totals are low by that much.

At rest the daemon costs nothing: 0 wake-ups in 10 s, the minute clock about 0.3 ms per minute. Every gesture is 0.2 to 17 ms except the wallpaper decodes, which run on their own thread.

| Gesture | Total ms (median) | Burst ms |
|---|---|---|
| Wallpaper, 4K PNG | 70.9 | 62.7 own thread; 5.4 loop thread |
| Wallpaper, 4K JPEG | 45.4 | 30.4 own thread; 5.7 loop thread |
| Super+X open | 16.9 | 5.1 |
| Super+X reopen | 15.2 | 4.7 |
| TUI Tab walk | 12.0 | |
| Emoji typing | 8.9 | 3.1 |
| 20 notifications | 7.1 | 0.9 |
| dmenu typing, 2000 lines | 6.5 | 2.6 |
| Daemon start, 3 outputs | 4.9 | 4.3 |
| Volume key held | 3.8 | |
| Wi-Fi detail, 40 APs | 3.8 | 1.5 |
| dmenu open | 3.4 | 1.9 |
| TUI open | 2.3 | 1.8 |
| Quick panel open | 2.2 | 1.3 |
| `alpheus-launch --dmenu` client | 0.8 | |
| Output plug / unplug | 0.5 / 0.3 | |
| Theme change | 0.3 | |

Outside alpheus, for reference: `swaybg` takes 86.0 ms for the same PNG and 54.9 ms for the JPEG.

Hot spots, per gesture:

- Super+X open: process spawns 20 %, glyph painting 14 %, config and theme re-read about 1.6 ms, ranking 0.4 ms.
- Super+X reopen: spawns 2.4 ms, ranking 1.2 ms, rows 1.1 ms, `malloc` 12.6 %.
- First launcher open: `App::keyboard_acquire` 3.0 to 3.4 ms, SCTK compiling the xkb keymap on the first keyboard grab. This, not cold glyph caches, is the larger part of the 5 to 7 ms first-open burst (the `KNOWN_SPIKES` comment says otherwise).
- Emoji typing: `symbol_hits` 1.5 ms (a walk and a parse per keystroke), the `PATH` rescan 0.9 ms of `statx`.
- Notifications: glyph 34 %, blend 15 %, painting 44 % in all, Wayland 28 %.
- TUI: exec 44 % (`run_within` 4.9 ms), drawing 15 %, ratatui not visible.
- Wallpaper PNG: decode 41 ms (unfilter, Paeth), `cover` 11.3 ms, both on the decode thread. The 5.4 to 6.1 ms burst of the loop thread was not `cover` but `Frame::new`: the pool's creation, a copy of the 8 MB pixel `Vec` into freshly mapped shm (about 2,000 page faults) and the `Vec`'s free. Fixed by P6 (see "Wallpaper frame drawn on the decode thread" above).

Across all of them almost no hot code is `impl App` bookkeeping: it is painting (`Fonts::glyph`, `shaped_at`, blend, `paint_boxed`: 25 to 45 % of any panel), process spawning (`NonBlocking<SystemExecutor>`, which forks instead of `posix_spawn`), the keymap compile, ranking, and config and theme re-reads.

## Launcher: config parsed once, rows and symbols (Lot P, 2026-12-21)

Three of the profile's launcher hot spots, none kept, each measured back to back against its base on pc-simu-vpn,
release, the `cpu` suite, three runs per commit alternated (base `be2d6127`, then each task), medians of the
total CPU in ms. A change under about 0.3 ms is inside the noise of these runs (a repeat of one commit moves
by that much) and is not kept.

| Gesture | base | P2 config | P3 rows | P5 symbols |
|---|---|---|---|---|
| Super+X open | 17.1 | 16.7 | 16.8 | 16.9 |
| Super+X reopen | 15.9 | 15.4 | 15.3 | 15.1 |
| `:smile` emoji typing | 8.6 | 8.8 | 8.6 | 8.8 |
| dmenu open, 2000 lines | 3.3 | 3.5 | 3.5 | 3.4 |
| dmenu typing, 2000 lines | 6.3 | 6.5 | 6.7 | 6.3 |

Each column is that task on top of the previous ones.

- **P2, not kept: `launcher.toml` parsed once per edit.** `read_config` answers from one cached entry keyed by the
  file's stamp (modified time, length, inode, or its absence) and the saved values; a file touched in the last
  two seconds is never kept, so an edit in the same clock tick is not missed. Gain: open -0.4 ms, reopen -0.5 ms, near the spread of the runs (dmenu moved +0.2 ms the other way), for a
  resident cache and a stamp rule to maintain: not kept, the code is not in the tree.
  The profile's 1.6 ms "config and theme re-read" was not all this: no theme file is read at an open (the watch
  fires on a change only), and the `read_capped` in that profile is the states reader's walk of `/proc/*/comm`
  (`toggle_state::scan`), on its own thread, a state that must be read fresh. Memory, two runs each in the
  `memory` suite: `tools_pss_open_and_closed`, closed 11,687-11,707 KB on base against 11,791-11,803 KB, closed
  again 11,767-11,775 against 11,855-11,901; `launcher_prefixes_pss_open_and_closed`, closed again 12,533-12,583
  against 12,543-12,659 (cold start differs by as much between two runs of one commit). The cached configuration
  is resident between opens, at most 0.1 MB.
- **P3, not kept: a Tools state delivery no longer ranks the rows again.** The 16 states of a `--tools` open
  each re-ranked the level; the rows are now rebuilt and the results kept. Reopen -0.1 ms: under the line. The
  profile's 1.2 ms of ranking on reopen is therefore not the state deliveries.
- **P5, not kept: the emoji and Unicode rows parsed once per open.** A lazy index in the launcher's ranker (about
  3,400 rows, an estimated few hundred KB while the `:` prefix is in use, not measured since it was not kept,
  dropped with the launcher) took the parse out of a
  keystroke. Emoji typing +0.2 ms, no gain. A release micro-benchmark of the ranking on the development machine
  (not pc-simu): `s` 1.5 ms, `sm` 0.4 ms, then
  0.33 ms each, with the substring scan of the lines alone at 0.29 ms: the floor is that scan, not the parse.

## CPU

What a heavy gesture costs in processor time, and the longest burst of computation inside it. A
burst is what a person sees as a stutter, a total is only a regression guard.

- **What is read.** The run time (nanoseconds on a CPU) of every thread of the measured process,
  from `/proc/<pid>/task/*/schedstat`. Run time, never wall time: a loaded machine that deschedules
  the daemon adds nothing. A child that exits during a gesture will be read from the parent's
  `cutime` and `cstime` (clock ticks, 10 ms); the probe has the parser, the gesture that needs it
  (the wallpaper setter) comes later in the plan.
- **The sampler.** A test thread (`crates/shell/alpheus-daemon/tests/common/cpu.rs`) reads every thread
  every millisecond (`SAMPLE_EVERY`, a test asserts it stays at most a quarter of `SPIKE`, so a
  burst just over `SPIKE` is seen even when it straddles a read). An interval is busy when the thread's run time grew by at least half of the wall time
  between the two reads; a burst is a run of busy intervals and its length the run time over them.
  A burst under about 0.5 ms never fills half an interval and is not seen, far under the limit.
  A thread that exits during the gesture keeps its run time up to its last read (at most 1 ms is
  lost); a thread born during it counts from zero. For a process just spawned (the start) every
  thread counts from zero, so exec and the dynamic linker are inside the total.
- **`SPIKE`.** One 60 Hz frame (16 ms) on the X230t, divided by `X230T_FACTOR` to be read on
  pc-simu: 5 ms with the factor 3, measured on 2026-12-03 on every gesture ("X230t factor, every
  gesture" below; Ryzen 9 5900X against an i5-3320M). A gesture whose burst is over the line
  fails, unless it is listed in `KNOWN_SPIKES` with the burst recorded (a ceiling of that figure
  plus 20 %) and the owner's decision written next to it. One entry today: the Super+X panel's
  first open.
- **Total CPU** of a gesture is budgeted at `max(2 x median, median + 20 ms)` of three release
  runs on pc-simu, the reason written next to the constant.
- **Run it** (release only, headless, heavy: `nice -n 19`, alone, under the memory suite's lock on
  pc-simu):

  ```sh
  nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1
  ```

  Each test prints one line, `cpu <gesture>: total X ms, burst Y ms, threads N`
  (`--nocapture`). A failing test is rerun alone, three times, with `--exact`
  (`--exact startup_theme::startup_cpu_on_three_outputs`); only a failure that repeats is a
  regression.

Measured on pc-simu, release, one row per gesture of the CPU spikes spec (a dash: not measured
yet):

| # | Gesture | Total (ms) | Burst (ms) | Date |
|---|---|---|---|---|
| 1 | Daemon start, 3 outputs | 8.1-8.9 | 6.3-8.6 (over `SPIKE`, in `KNOWN_SPIKES`) | 2026-12-01 |
| 2 | Launcher: open 2,000 lines (wait 3.2-3.4 ms) | 3.3-3.7 (median 3.3) | 2.5-2.9 | 2026-12-01 |
|   | Launcher: typing `entry-1999` | 6.8-7.5 (median 7.3) | 2.6-3.0 | 2026-12-01 |
|   | `alpheus-launch --dmenu` client, 2,000 lines | 0.7-0.8 (median 0.7) | 0.7-0.8 | 2026-12-01 |
|   | Launcher: `:smile` emoji typing | 6.2-6.4 (median 6.3) | 2.5-3.0 | 2026-12-01 |
| 3 | Volume key held, daemon (wait 1.1-1.4 ms) | 4.2-4.6 (median 4.3) | 0.0-0.6 | 2026-12-01 |
|   | Volume key held, fake `pw-dump` | 0.2 | 0.0 | 2026-12-01 |
| 4 | Theme change, 3 outputs | 0.3-0.4 | 0.0 (none over 0.5 ms) | 2026-12-01 |
| 5 | Output plugged (wait 6.1-6.5 ms) | 0.5-0.6 (median 0.5) | 0.0 | 2026-12-01 |
|   | Output unplugged (wait 2.6-3.1 ms) | 0.2-0.3 (median 0.3) | 0.0 | 2026-12-01 |
| 6 | Burst of 20 notifications (wait 1.4 ms) | 7.6-8.0 (median 7.9) | 0.9-1.2 | 2026-12-01 |
| 7 | Quick settings panel open (wait 0.4-0.5 ms) | 1.9-2.5 (median 2.0) | 1.2-2.1 | 2026-12-01 |
|   | Wi-Fi detail, 40 access points (wait 6.6-6.7 ms) | 4.1-4.3 (median 4.1) | 0.9-1.0 | 2026-12-01 |
| 8 | Super+X panel open, daemon (wait 8.6-9.8 ms; fifteen runs) | 16.3-17.9 (median 17.0) | 5.0-9.7 (median 7.3 over the first twelve; a few runs over `SPIKE`, in `KNOWN_SPIKES`, recorded at 9.7) | 2026-12-01 |
|   | The control center TUI, spawn to the first full frame, `alpheus --managed` in a pty (wait 2.9-3.1 ms; its own threads, the forked fakes not counted) | 2.3-2.4 (median 2.4) | 1.2-1.7 (median 1.5) | 2026-12-01 |
|   | The control center TUI, one Tab walk Home to Diagnostics, to the Diagnostics heading plus 500 ms (wait 7.5-7.6 ms; the Home tab's first refresh after the first frame is not counted) | 6.2-6.3 (median 6.3) | 0.0 | 2026-12-01 |
| 9 | Wallpaper change, daemon side, fake setter on an empty file that spins about 300k shell iterations before it sleeps (wait 2.4-2.5 ms; the replaced setter 60 ticks in the daemon's `cutime + cstime`) | 0.6-0.7 (median 0.6) | 0.0 | 2026-12-01 |
|   | Wallpaper set, drawn by the daemon, 4K PNG / 4K JPEG on 1920 x 1080 (wait 65.5-68.2 / 32.2-36.4 ms; the loop thread's burst 3.0-3.6 / 3.2-3.3 ms, the decode burst on `alpheus-wallpap`) | 63.8-65.5 (median 65.2) / 38.1-43.4 (median 39.6) | 58.4-60.5 / 14.5-27.7 (on the decode thread; the loop thread's own is under `SPIKE`) | 2026-12-04 |
| 10 | hyprlock, lock and unlock | - | - | |

### X230t factor, first measure (2026-12-01)

The two gestures of Lot 1, release, three runs each, the same commit (d5736cd8), run on the
X230t (i5-3320M, its own clone, test binary built there, isolated harness) and on pc-simu (Ryzen 9
5900X). Median, then range, in ms:

| Gesture | Measure | pc-simu | X230t | Ratio |
|---|---|---|---|---|
| Start, 3 outputs | total | 8.6 (8.4-8.7) | 14.1 (13.9-19.5) | 1.6 |
| Start, 3 outputs | burst | 6.5 (6.3-7.7) | 7.3 (7.2-10.1) | 1.1 |
| Theme change | total | 0.4 (0.3-0.4) | 1.1 (0.6-1.5) | 2.8 |
| Theme change | burst | 0.0 | 0.9 (0.0-1.1) | - |

`X230T_FACTOR` = the lowest whole number at or above the median of the three ratios (1.1, 1.6,
2.8), so 2. The theme change is under 2 ms, so its ratio is noisy; the start's burst, the figure
that matters, is only 1.1 times slower on the X230t (it is mostly waiting and memory, not
arithmetic). On the X230t the start's burst (7.2-10.1 ms) is under one 16 ms frame. Lot 6 measures
every gesture before the factor is final.

### X230t factor, every gesture (2026-12-03)

The whole daemon suite and the control center's, release, three runs on the X230t (its own clone,
test binary built there, isolated harness) on `08d3961a`, against pc-simu's medians after Lot 5
(the budget table below, the Task 17 rows for the start and the Super+X panel). Burst, median then
range, in ms; a ratio only where pc-simu's burst is not zero.

| Gesture | pc-simu burst | X230t burst | Ratio | X230t total |
|---|---|---|---|---|
| Daemon start, 3 outputs | 3.9 | 4.8 (4.6-5.8) | 1.2 | 9.9 (9.1-10.0) |
| Theme change, 3 outputs | 0.0 | 1.4 (0.9-1.5) | - | 1.4 (1.4-1.9) |
| Launcher: open 2,000 lines | 2.9 | 3.9 (3.3-4.2) | 1.3 | 7.5 (7.0-7.9) |
| Launcher: typing `entry-1999` | 2.6 | 5.0 (4.6-6.8) | 1.9 | 23.5 (22.7-24.5) |
| `alpheus-launch --dmenu` client | 0.8 | 2.0 (1.6-2.6) | 2.5 | 2.5 (1.6-2.6) |
| Launcher: `:smile` emoji typing | 3.0 | 12.0 (5.0-13.4) | 4.0 | 26.6 (23.1-28.6) |
| Volume key held, daemon | 0.0 | 1.8 (1.7-1.9) | - | 16.1 (15.6-16.2) |
| Volume key held, fake `pw-dump` | 0.0 | 0.0 | - | 0.9 (0.8-0.9) |
| Output plugged | 0.0 | 0.6 (0.0-0.7) | - | 1.7 (1.7-1.8) |
| Output unplugged | 0.0 | 0.0 | - | 0.9 |
| Twenty notifications | 0.9 | 4.2 (3.0-4.7) | 4.7 | 33.3 (32.3-34.5) |
| Quick panel open | 1.7 | 7.0 (6.5-7.4) | 4.1 | 9.5 (7.9-10.8) |
| Wi-Fi detail, 40 access points | 1.0 | 2.9 (2.8-4.8) | 2.9 | 12.5 (12.3-13.2) |
| Super+X panel open | 6.3 | 15.1 (5.9-17.1) | 2.4 | 34.6 (27.9-36.5) |
| Super+X panel reopen | 5.0 | 7.4 (6.0-7.7) | 1.5 | 25.1 (24.7-29.3) |
| Wallpaper change, fake setter | 0.6 | 1.1 (0.8-1.2) | 1.8 | 1.5 (1.2-1.7) |
| Control center TUI, first frame | 1.7 | 3.5 (3.1-3.6) | 2.1 | 4.3 (4.2-4.4) |
| Control center TUI, Tab walk | 0.0 | 1.9 (1.9-2.5) | - | 16.2 (15.5-17.5) |

`X230T_FACTOR` = the lowest whole number at or above the median of the twelve burst ratios
(1.2 to 4.7, median 2.2), so 3, and `SPIKE` = 16 / 3 = 5 ms. The start and the reopen scale least
(mostly waiting and memory); the notifications, the quick panel and the emoji search most (text
shaping and rasterizing, arithmetic the Ryzen does far faster). The one gesture that crosses a
16 ms frame on the X230t is the Super+X panel's first open (17.1 ms in one run of three; bimodal,
see the audit's "the first open on the X230t"), in `KNOWN_SPIKES` by the owner's decision. The
emoji search comes nearest after it (13.4 ms). Totals: the budgets are read on pc-simu; the
X230t's totals are about three to four times theirs (its twenty notifications, 33 ms, are over the
28 ms pc-simu budget, as expected). Each budget's comment carries the X230t's median.

pc-simu figures are from before this change (Lot 5, 2026-12-02); pc-simu was unreachable when the
factor was set, so the rerun with the factor 3 was made on the P16 instead (below), and a rerun on
pc-simu is still due before the budgets are read again.

### The factor 3 on the P16 (2026-12-03)

Both CPU suites on `a27d60d2`, release, on the P16 (i7-12850HX, 24 threads), isolated harness,
`flock -o` of the memory lock, `nice -n 19`; another worktree's headless tests ran on the same
machine at the same time. Six runs of the daemon suite (three with output captured, then three with
`--nocapture`, which feed the table): five passed; one captured run failed on the Super+X reopen
(burst 5.1 ms), which then passed three times alone with `--exact` (3.6-4.8 ms), so no
regression by the rerun rule. The control center's suite passed six times. Burst and total from
the three runs with output shown, median then range, in ms.

| Gesture | P16 burst | P16 total |
|---|---|---|
| Daemon start, 3 outputs | 2.9 (2.7-2.9) | 5.0 (4.8-5.0) |
| Theme change, 3 outputs | 0.0 | 0.3 (0.2-0.4) |
| Launcher: open 2,000 lines | 2.3 (2.2-3.0) | 3.0 (2.8-3.1) |
| Launcher: typing `entry-1999` | 3.8 (3.7-4.1) | 9.7 (8.4-9.8) |
| `alpheus-launch --dmenu` client | 0.8 (0.6-0.8) | 0.9 (0.9-1.2) |
| Launcher: `:smile` emoji typing | 2.8 (2.6-3.8) | 8.6 (6.5-8.8) |
| Volume key held, daemon | 0.6 (0.0-0.7) | 6.4 (5.5-7.1) |
| Volume key held, fake `pw-dump` | 0.0 | 0.4 (0.3-0.5) |
| Output plugged | 0.0 (0.0-0.9) | 0.7 (0.7-1.7) |
| Output unplugged | 0.0 | 0.4 (0.3-0.6) |
| Twenty notifications | 0.9 (0.9-1.0) | 7.9 (7.2-10.0) |
| Quick panel open | 1.5 (0.7-1.7) | 2.1 (1.8-2.2) |
| Wi-Fi detail, 40 access points | 1.3 (0.6-1.9) | 3.8 (3.2-5.3) |
| Super+X panel open | 3.5 (3.0-5.5) | 12.4 (11.8-13.1) |
| Super+X panel reopen | 3.7 (2.6-4.6) | 11.6 (10.7-13.2) |
| Wallpaper change, fake setter | 0.0 | 0.6 (0.5-0.9) |
| Control center TUI, first frame | 0.8 (0.0-1.9) | 2.8 (2.4-3.2) |
| Control center TUI, Tab walk | 0.0 (0.0-0.6) | 8.4 (7.7-8.6) |

Every median burst is under the 5 ms line. The Super+X first open crossed it once (5.5 ms), under
its `KNOWN_SPIKES` ceiling; the reopen is the gesture nearest the line, as on pc-simu.

The memory suite on the same machine, three runs: `launcher_calc_pss_open_and_closed` and
`launcher_prefixes_pss_open_and_closed` (open costs 1.9-2.2 MB against 1.5 MB) and
`resources_pss_default_and_every_item` (growth 76-222 KB) failed in every run, and fail the same way
on the branch's base `a3a15b39` built in its own target directory (2.0-2.2 MB, 80-132 KB, three
runs alone with `--exact`): a property of this machine, not of the branch. Three other tests
failed in one run each and passed in the other two; the remaining 108 passed in all three.

### CPU budgets (2026-12-01)

This table is the reference; the rows of the section above are earlier runs.

Three back-to-back release runs of each suite on pc-simu (Ryzen 9 5900X, isolated harness, `nice -n
19`, under the memory lock), the commit that adds these budgets. Median,
then range, in ms. The budget is `max(2 x median, median + 20 ms)` of the total, rounded up to the
ms; it catches a doubling, not noise. No gesture has a median burst over `SPIKE` except the Super+X
panel (median 8.1 here, burst 5.0-9.7 over fifteen runs), already in `KNOWN_SPIKES`, as is the start
(median burst 6.5, under the line but recorded because one run in the first twelve crossed it).
That was with `SPIKE` at 8 ms. Rows marked "was" carry the Lot 5 figures (Task 17 sections
below); since 2026-12-03 `SPIKE` is 5 ms and `KNOWN_SPIKES` holds the Super+X first open only.

| Gesture | Total | Burst | Wait | Budget |
|---|---|---|---|---|
| Daemon start, 3 outputs | 4.9 (4.9-5.2), 2026-12-02 (was 8.5) | 3.9 (3.8-4.5) (was 6.5) | - | 25 (was 29) |
| Theme change, 3 outputs | 0.3 (0.3-0.3) | 0.0 | - | 21 |
| Launcher: open 2,000 lines | 3.5 (3.3-3.5) | 2.9 (2.7-3.0) | 3.2 | 24 |
| Launcher: typing `entry-1999` | 7.2 (7.0-7.9) | 2.6 (2.5-3.1) | - | 28 |
| `alpheus-launch --dmenu` client | 0.8 (0.8-0.8) | 0.8 | 3.3 (3.3-3.4) | 21 |
| Launcher: `:smile` emoji typing | 6.3 (6.2-6.4) | 3.0 (2.8-3.2) | - | 27 |
| Volume key held, daemon | 4.4 (4.2-4.6) | 0.0 (0.0-0.7) | 1.1 (1.1-1.4) | 25 |
| Volume key held, fake `pw-dump` | 0.2 (0.2-0.2) | 0.0 | - | 21 |
| Output plugged | 0.6 (0.5-0.6) | 0.0 | 6.3 (6.1-7.2) | 21 |
| Output unplugged | 0.2 (0.2-0.3) | 0.0 | 2.5 (2.3-2.9) | 21 |
| Twenty notifications | 7.6 (7.5-7.8) | 0.9 (0.7-1.0) | 1.4 (1.4-2.6) | 28 |
| Quick panel open | 2.0 (2.0-2.1) | 1.7 (1.3-1.8) | 0.5 (0.4-0.5) | 22 |
| Wi-Fi detail, 40 access points | 4.5 (4.4-4.6) | 1.0 (1.0-1.2) | 6.7 (6.7-6.9) | 25 |
| Super+X panel open | 15.9 (15.6-16.4), 2026-12-02 (was 16.8) | 6.3 (6.2-6.8) (was 8.1); in `KNOWN_SPIKES` | 8.7 | 37 |
| Super+X panel reopen (2026-12-02) | 14.2 (13.4-14.3) | 5.0 (4.5-5.4) | - | 29 |
| Wallpaper set 4K PNG, drawn (2026-12-04; replaces the fake setter row, 0.6 ms) | 65.2 (63.8-65.5) | 58.6 (58.4-60.5) on `alpheus-wallpap`, loop thread 3.5 (3.0-3.6) | 67.4 (65.5-68.2) | 131 |
| Wallpaper set 4K JPEG, drawn (2026-12-04) | 39.6 (38.1-43.4) | 19.0 (14.5-27.7) on `alpheus-wallpap`, loop thread 3.2 (3.2-3.3) | 32.8 (32.2-36.4) | 80 |
| Control center TUI, first frame | 2.3 (2.3-2.4) | 1.7 (1.1-1.8) | 2.9 | 23 |
| Control center TUI, Tab walk (to `FAILED UNITS` plus 500 ms) | 6.3 (6.2-6.3) | 0.0 | 7.5 (7.5-7.6) | 27 |

Each budget was proven to bite on a scratch copy of the tree (never committed): a 15 ms spin in
the theme reload handler fails the theme test on its burst, and 85 pieces of 0.3 ms spin with a
1 ms sleep between (a burst under `SPIKE`, a total of 25.9 ms) fails it on its total.

## The lock screen (`alpheus-lock`, 2026-12-03)

The lock screen is a separate program, measured back to back with hyprlock on the same headless sway
harness, one 1280x720 output, release build, three rounds alternating, medians, on the X230t (no GPU:
hyprlock renders in software there). Lock at `d2308d8d`, hyprlock through
`outside::hyprlock_lock_and_unlock` at `a27d60d2`. Full table, per-round values and caveats in
[the audit](history/superpowers/audits/2026-12-03-lock-screen.md).

| Measure | alpheus-lock | hyprlock |
|---|---|---|
| PSS locked, 1 output (KB) | 5 327 | 112 631 |
| PSS locked, 3 outputs, with the authentication children (KB) | 5 843 | not measured |
| PSS per extra output (KB) | 260 | not measured |
| CPU to lock (ms) | 13.7 | 204.5 |
| Time to lock (ms) | 808 | 2 213 |
| CPU locked, per 2 s after locking (ms) | 2.5 | 1 928.4 |
| Wake-ups idle, 40 s between minute ticks | 0 (0 ns of CPU) | not measured |
| 20 wrong attempts, anonymous growth (KB) | +4 | not measured |
| CPU of the unlock (ms) | 33.7 | 740.2 |

The lock's unlock time is not comparable with hyprlock's (its clock starts after the typing), so only
the CPU is compared. The acceptance bounds are the tests of `crates/guard/alpheus-lock/tests/memory.rs`.

### The lock without the daemon crate (2026-12-21)

`alpheus-lock` stopped linking `alpheus-daemon` as a library: its grid, painting, keys, deadline
timer and retired keyboards come from the new `alpheus-surface`. Build machine (pc-simu-vpn),
release, each side in its own worktree and target directory (base 4bdcab79, tip f6fb0f84), three
rounds back to back (base then tip), `nice -n 19` under the exclusive memory lock, headless sway.

| Measure | Base | Tip |
|---|---|---|
| PSS locked, 1 output (`an_output_costs_its_content_only`) | 5,410 / 5,410 / 5,410 KB | 5,401 / 5,401 / 5,401 KB (−9) |
| PSS locked, 3 outputs, with the two authentication children | 5,942 / 5,942 / 5,942 KB | 5,933 / 5,933 / 5,933 KB (−9) |
| per extra output | 266 KB | 266 KB |
| 20 wrong attempts (`twenty_wrong_attempts_do_not_grow`) | 5,932 → 5,932, 5,932 → 5,932, 5,928 → 5,928 KB | 5,919 → 5,943, 5,919 → 5,919, 5,923 → 5,963 KB (passes: the test's bound reads anonymous memory, 256 KB) |
| stripped `alpheus-lock` (cargo release) | 3,662,592 B | 3,650,304 B (−12,288, −0.34 %) |
| `alpheus-lock` from `nix build` | 4,143,976 B | 4,134,688 B (−9,288, −0.22 %); store references unchanged (fonts, glibc, libpam, libgcc, libxkbcommon) |
| cold `cargo build --release -p alpheus-lock --features fake-auth`, one run each | 121.6 s | 50.0 s (−59 %): the lock no longer compiles the bar, dbus-rs, the launcher or the features |
| Build inputs of the Nix package | libdbus, libxkbcommon, libpam | libxkbcommon, libpam |

The lock's anonymous memory is not split here (its tests read PSS); the figures are within the
noise of the file-page shifts the rest of this file records. The suites: `headless_lock`
(`--features fake-auth --include-ignored`) 31 passed on the base and on the tip, `headless_session`
405 passed on the tip.

The daemon, at rest, over the same pairings: stripped `alpheus-demon` 10,552,248 B on both sides
(the generic grid costs no bytes), `startup_pss_per_source` anonymous memory unchanged (`bar only`
1,016–1,024 → 1,016–1,024 KB, `everything` 1,156–1,164 → 1,152–1,156 KB), total PSS +56…+72 KB
(`bar only` 9,840–9,848 → 9,904–9,912) and +120…+128 KB (`everything` 10,975–10,983 → 11,103), all
of it file pages by the anonymous column (the binary's layout moved with the code, as in the entries
above); `pss_under_budget_and_stable` 11,375–11,394 → 11,703–11,707 KB at start and 12,655–12,700 →
12,967–12,987 KB after about 8,270 events (this test's build links the `testing` feature; not split by
`smaps_rollup`), under its 15 MB budget.

The daemon's +0.3 MB of total PSS, split (same method, `pss_under_budget_and_stable` at start, the
test daemon's own `/proc/<pid>/smaps` and `smaps_rollup` read by the test, two rounds each, base then
tip; a temporary read, not kept):

| `smaps_rollup` at start | Base (round 1 / 2) | Tip (round 1 / 2) |
|---|---|---|
| Pss | 11,379 / 11,367 KB | 11,701 / 11,734 KB |
| Pss_Anon | 1,228 / 1,216 KB | 1,228 / 1,220 KB |
| Pss_File | 9,159 / 9,159 KB | 9,481 / 9,522 KB |
| Pss_Shmem | 992 / 992 KB | 992 / 992 KB |

Per mapping, the whole rise is one: the daemon's own executable segment (`r-xp`), 7,668 KB of
address space on both sides, resident 6,324 KB on the base and 6,644 KB on the tip (+320 KB, 80
pages, in both rounds); its `r--p`, `rw-p`, the heap, the anonymous maps and the font and shared
libraries move by 0 to 48 KB (heap and libc noise). So it is file pages, not heap. `size -A` of the
two test binaries (release, `testing` feature) shows the same sections within a few hundred bytes:
`.text` 7,851,322 to 7,850,730 B (−592), `.rodata` 1,343,352 to 1,343,480 (+128), `.eh_frame` 508,612
to 509,252 (+640), total 10,540,524 to 10,540,880 (+356); the file is 10,548,152 B on the base and
10,552,248 B on the tip (one page more of padding). The plain release binaries are both 10,552,248 B
with different content. The text did not grow: the same bytes are laid out differently, and the
kernel maps file pages around a fault in blocks, so a different order of functions makes a different
number of pages resident at the same point of the run. That is an inference (the layout, not a
mapping's size, changes); the anonymous column, which a leak would move, did not.

## Painting: fills, corners, frame and glyphs of a panel (Lot P, P8, 2026-12-21)

Question: do the opaque and translucent fills and the rounded corners of `paint_boxed` (`fill`, `rect`,
`round_block`, `draw_frame`) cost enough, next to the glyph `blend`, for a row-wise fill or a corner cache to
pay? Method: a throwaway `#[ignore]` test over the real painters (`Fonts::paint_boxed`, `alpheus-daemon`'s
painter fixtures, release), pc-simu-vpn, 400 timed paints after 20 warm-ups. Each panel is painted whole, then
without text, without shapes, and without both; the frame and the base `fill` are also timed alone. Sizes are
the panels' own (3-row bubble 40 columns; Super+X 60 x 14 with a ringed field, a band, six tiles and a card;
quick panel 40 x 14 with a band, four switches, a card and a chip), at scale 1 and 2. The test is not kept.

| Panel (scale) | Pixels | Whole paint | Base fill | Frame and corners | Shapes | Glyphs |
|---|---|---|---|---|---|---|
| Bubble (1) | 345 x 80 | 26.2 us | 1.5 | 1.6 | 0 | 22.8 |
| Bubble (2) | 689 x 163 | 75.8 us | 6.3 | 5.6 | 0 | 62.9 |
| Super+X (1) | 513 x 322 | 173.6 us | 9.2 | 2.4 | 12.9 | 141.9 |
| Super+X (2) | 1025 x 647 | 502.9 us | 36.2 | 7.9 | 48.5 | 396.9 |
| Quick (1) | 345 x 322 | 125.6 us | 6.1 | 2.8 | 6.4 | 106.0 |
| Quick (2) | 689 x 647 | 354.2 us | 24.4 | 7.6 | 23.3 | 293.5 |

Glyphs (shaping, cache, `blend`) are 80 to 90 % of a panel's paint; the opaque base fill 5 to 7 %; the frame
and its anti-aliased corners 1.5 to 4 %; the shapes (their fills and corner masks, which are cached per radius
and scale already) 0 to 10 %. No fill is translucent in these panels: the surface is painted opaque, the
corners are mixed onto the pixel under them, and the only per-pixel alpha blend is the glyph's.

Share of a gesture: one paint is 0.03 to 0.5 ms against 7.1 ms (20 notifications, four bubbles painted), 16.9
ms (Super+X open) and 2.2 ms (quick panel open). Removing the base fill, the frame and the shapes altogether
(an upper bound no row-wise `fill` or corner cache can reach) saves 14 us of the notifications' 7.1 ms (0.2 %),
27 to 95 us of Super+X's 16.9 ms (0.2 to 0.6 %) and 16 to 58 us of the quick panel's 2.2 ms (1 to 3 %), against
a line of 10 % of the gesture.

Verdict: not kept, no code. The rule (at least 10 % of the gesture, same pixels, no resident cost) is out of
reach by one to two orders of magnitude; the cost is the glyphs, which P7 already measured (a warm glyph about
185 ns, a blend about 1 ns per pixel) and stopped.

## The pilot's host (2026-12-22)

Base `644f6971` against the tip of `refactor/pilot-host` (`8c0170ff`): the
popup host, the facade and the quick, tools and launcher openings moved onto it.

Method: release builds in two target directories on pc-simu-vpn, one sitting,
under `nice -n 19 flock -o`; `cpu` suite `--test-threads=1`, base and tip
alternated, 3 runs each; `memory` suite once each, then the startup test 3
runs each. Ranges are min to max of the runs. No cpu test covers the calendar
or tooltips, so they are not in the table.

| Gesture (total / burst, ms) | Base | Tip |
|---|---|---|
| Quick panel open | 2.2-2.4 / 1.8-2.0 | 2.1 / 1.7-1.8 |
| Wi-Fi detail, 40 networks | 3.7-3.8 / 1.1-1.6 | 3.7-4.0 / 1.0-1.9 |
| Launcher dmenu open, 2000 lines | 3.3-3.6 / 1.5-3.5 | 3.3-3.4 / 2.0-2.2 |
| Launcher dmenu typing, 2000 lines | 6.6-7.5 / 2.6-3.1 | 6.5-7.0 / 2.4-3.0 |
| `alpheus-launch --dmenu` client | 0.7-0.8 / 0.7-0.8 | 0.7-0.8 / 0.7-0.8 |
| Launcher emoji typing | 8.5-8.6 / 2.4-3.0 | 8.5-8.6 / 2.6-3.0 |
| Startup, 3 outputs | 5.1-5.2 / 3.2-4.5 | 4.8-5.4 / 3.3-3.8 |
| Super+X open | 16.6-17.2 / 6.6-7.4 | 16.8-17.5 / 7.2-7.4 |
| Super+X reopen | 15.9-16.6 / 5.4-6.5 | 15.6-16.5 / 5.8-6.1 |

Memory (KB, startup test, 3 runs each): startup PSS 11255-11296 on the base,
11515-11523 on the tip (+260); after warm-up 12203-12255 against 12522-12555
(+300). The tip shows the same offset (+250 to +350) on the quick, calculator
and tools cold figures, so it is a shared-page baseline, not a per-popup cost:
the popups' own open costs are equal or lower (quick panel 650 base, 394 tip;
Wi-Fi detail 1070, 814). The stripped `alpheus-demon` grows by 12 KB (10 560 440
to 10 572 728 bytes). Wake-ups at rest: 0 after the quick panel, 0 with the
launcher's keyboard kept, on both.

Super+X reopen: its burst ceiling (5 ms) is exceeded on the base as well
(5.4-6.5 ms), so the failure of `super_x_panel_reopen_cpu` is not the pilot's;
the tip is within the same range.

Conclusion: CPU flat on every gesture, wake-ups unchanged at zero, memory up
by about 0.26 MB of resident baseline (startup 11.5 MB, under the 15 MB budget),
unexplained by the 12 KB of code and to look at in the next batch.

## The popups' answers and the resting host (B1b, 2026-12-22)

Base `644f6971` against the tip of `feat/b1b` (the six module popups and the tray menu ask the
host; `settle` returns at once on a pass that changed nothing), release builds in two target
directories on pc-simu-vpn under `nice -n 19 flock -o`, the `memory` suite's startup test
(`startup_tray::pss_under_budget_and_stable`) alternated, 3 runs each. PSS at startup, KB:

| | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Base | 11243 | 11261 | 11247 |
| Tip | 11407 | 11399 | 11391 |

The tip is about 150 KB above the base (base 11.25 MB, tip 11.40 MB, spread under 20 KB), against
260 to 350 KB at the pilot's tip: the early-out and the cold paths took back about half of what
`refresh` touched on every pass; the rest is the code the pilot and B1 added to the resident
binary. Startup stays under the 15 MB budget; after warm-up 12.2 MB (base) and 12.5 MB (tip).

## The split, wave B (2026-12-23)

Wave B moved the compositor model, the readers, the two bus crates and the bar's painting out of
the daemon, into five crates. The release `alpheus-demon` went from 10,412,984 to 10,515,384 bytes
(+102,400, +0.98%); its `NEEDED` list is unchanged.

The cause, measured on unstripped builds: `.text` +85,712 bytes, of which

- about 33 KB of generics and inline code instantiated again per crate (fat LTO does not merge
  them);
- about 33 KB of changed inlining (`start_modules` now out of line at 31.5 KB, `run` 14 KB smaller);
- about 19 KB of bodies that grew.

The notification generic is not instantiated twice, and the crates' `testing` features do not
reach the release build.

The size and the startup PSS of the whole split so far, `split/pre-A` (50f28604) against the tip
of wave C after its close (11895d1e), on the build machine, release, `nice -n 19`, under the
measurement lock, each side in its own worktree and target directory:

- `alpheus-demon`, release, as built: 10,576,824 → 10,539,960 bytes (−36,864, −0.35%). The base
  still holds what wave A removed, so this is the net of that removal and of the split's growth,
  not the split's cost alone (wave B's own step is above);
- `startup_tray::startup_pss_per_source`, run alone, three alternated pairings, `bar only`:
  10,129 / 10,125 / 10,125 KB → 10,097 / 10,097 / 10,097 KB (medians 10,125 → 10,097, −28 KB);
- the same runs' `everything` row, read on two runs a side: 11,001 / 11,001 KB → 11,225 / 11,225 KB
  (+224 KB), steady. Not split by `smaps_rollup` and not explained here: it is the row to look at
  before a release.

## The split, at the end of wave F (2026-12-23)

Wave F made the last two crates, `alpheus-launcher-kit` and `alpheus-launcher`. The whole split,
measured on the build machine, release, `nice -n 19`, each side in its own worktree and target
directory, the memory runs under the measurement lock. The tip is b9f1a1fe. Two bases: `split/pre-A`
(50f28604), the tree before the split, which still holds the voice feature wave A removed, and
`split/post-A` (e75128d9), the same features as the tip. The memory figures are against
`split/post-A`: against `split/pre-A` they would compare unlike things.

| | `split/pre-A` | `split/post-A` | tip | tip − post-A | final tip, alone | bound |
| --- | --- | --- | --- | --- | --- | --- |
| `alpheus-demon`, release, as built (bytes) | 10,576,824 | 10,412,984 | 10,650,552 | +237,568 (+2.28%); +73,728 (+0.70%) over pre-A | 10,650,552 (the tip's size) | none |
| clean release build of `alpheus-daemon`, wall (user) | 2 min 43 s (5 min 16 s) | 2 min 27 s (5 min 14 s) | 1 min 56 s (5 min 29 s) | −31 s wall, +15 s user | not timed | none |
| `startup_pss_per_source`, `bar only` (KB) | not run | 9,904 ×3 | 9,944 ×3 | +40 | 9,708 / 9,597 / 9,526 | 15,360 |
| same test, `+ launcher` (KB) | not run | 9,904 ×3 | 9,944 ×3 | +40 | 9,592 / 9,688 / 9,630 | 15,360 |
| same test, `everything` (KB) | not run | 10,972 ×3 | 11,012 / 11,012 / 11,016 | +40 | 10,809 / 10,810 / 10,717 | 15,360 |
| `pss_under_budget_and_stable`, at startup (KB) | not run | 11,436 / 11,445 / 11,449 | 11,777 / 11,680 / 11,680 | +235 (medians 11,445 → 11,680) | 11,488 / 12,089 / 11,636 | 15,360 |
| same test, after about 8,270 events (KB) | not run | 12,796 / 12,776 / 12,780 | 13,057 / 13,012 / 12,996 | +232 (medians 12,780 → 13,012) | 12,634 / 12,634 / 12,651 (about 7,900 events) | 15,360, and start + 2,048 |
| `launcher_open_close_cycles_no_growth`, closed (KB) | not run | 10,534 / 10,534 / 10,538 | 10,766 ×3 | +232 | 10,817 / 10,825 / 10,814 | none |
| same test, open over closed (KB) | not run | +3,401 / +3,353 / +3,333 | +3,469 / +3,461 / +3,441 | +108 (medians 3,353 → 3,461) | +3,473 / +3,454 / +3,505 | 6,144 |

The three tests are `startup_tray::` tests of the memory suite, each run alone (`--exact`), three
pairings, base then tip. The build is timed once a side in a fresh target directory, on 24 threads:
the crates compile side by side, so the wall time falls while the work done rises a little.

**The final tip** (853a8f8d, the split's close-out and the fixes of its final review) was measured the same day by the same three tests, each alone, three
times, with no base beside it; the binary has the wave F tip's size to the byte. The build machine was not
idle: another project's builds held its load average between 85 and 128, and with memory under that
pressure fewer of the binary's file pages were resident, so the total PSS reads 100 to 400 KB under
the tip's column and moves from run to run; these figures are against their bounds, not a delta.
Anonymous memory is the tip's: `bar only` 960 / 964 KB, `everything` 1,100 / 1,104 KB. Under that
noise `startup_pss_per_source` failed two of its three runs on its comparison of one source against
`everything` (`+ privacy` 11,265 and `+ failed` 11,138 KB, over 256 KB above it), never on a total;
it is to be run again on an idle machine before a release. At rest, three runs each:
`backends::at_rest_no_wakeups_under_sway_and_mango` 0 wake-ups in 5 s under Sway and under Mango,
`bar_modules::at_rest_no_wakeups_under_each_style` 0 for every style on three outputs (the `cpu`
suite has no test at rest: the wake-ups are counted by the memory suite). The reference laptop was
not measured at the final tip: it is the owner's machine and his call.

**Anonymous memory does not move.** `startup_pss_per_source` reads it: `bar only` 960 → 964 KB,
`everything` 1,096 → 1,100 KB (one run 1,104), every run. A temporary print (not kept) of
`Pss_Anon` at the launcher test's closed point gave 1,064 / 1,060 KB on the base and 1,064 /
1,068 KB on the tip, where the total PSS reads +232 KB. So the +232…+235 KB of the two tests that
start a busier daemon (the resources at 1 s with a busy `pw-dump`; the launcher's applications) is
the binary's own file pages: the same code laid out over more pages, read at start. Nothing the
daemon keeps grew. This is the step wave C saw on `everything` (+224 KB against `split/pre-A`, two
runs): against `split/post-A` that row now reads +40 KB, and the step of about 230 KB shows in the
two tests above instead, all of it file pages.

**Wave F's own step in the binary** is +32,768 bytes: `split/post-E` (8df0a797, also
`split/pre-F`) builds to 10,617,784 bytes on the same machine, by the same method. On unstripped
builds of the two: `.text` +29,296, `.eh_frame` +4,720, `.eh_frame_hdr` +584, `.rela.dyn` +360,
`.gcc_except_table` +240, `.data.rel.ro` +176, `.rodata` −336. By symbol, the project's own code
is unchanged in sum (the daemon −399,625, `alpheus_launcher` +287,409, `alpheus_launcher_kit`
+112,128: −88 bytes); the growth is `core` +19,884, `alloc` +3,884 and `std` +2,273, generic code
instantiated again in the two new crates (sorts, drops, formatting), which fat LTO does not merge,
as in wave B. `png` 0.18.1 and `nucleo-matcher` 0.3.1 are linked once each, with the features they
had (`cargo tree -e normal -i`).

## Where the CPU goes, after the split (2026-12-28)

Where the processor time of each gesture goes on `main` 785605ff1 (the daemon split into crates), and
what changed since the profile of 2026-12-21. Measured on pugin, not pc-simu: the figures in ms are
not comparable with the earlier sections; shares (%) and user cycles are.

### Method

- Machine: pugin, Intel Xeon E3-1270 v6 (Kaby Lake, 4 cores / 8 threads, 3.8 GHz, turbo 4.2 GHz),
  kernel 6.12, `intel_pstate` governor `powersave`, idle at 800 MHz. Meltdown mitigation PTI and
  Spectre v2 IBRS are on: every syscall, page fault and `fork` costs several times what it costs on
  pc-simu's Ryzen. `perf_event_paranoid=2`: user time only, as in 2026-12-21.
- Figures: the `cpu` suites (`alpheus-daemon --test cpu`, `alpheus --test cpu`), release, `nice -n 19`,
  `--test-threads=1`, three full runs; medians of the three. A budget failure was rerun alone three
  times with `--exact`.
- Profile: a second build in its own target directory (`target-prof`) with
  `CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
  RUSTFLAGS="-C force-frame-pointers=yes"`. Each gated gesture recorded through the suite's own hook
  (`CPU_PERF=1`, `perf_gate` in `tests/common/cpu.rs`): a driver script reads the daemon's PID from
  the test's output, attaches `perf record -F 20000 -g --user-callchains -e cycles:u -e
  task-clock/period=50000/u -p <pid>`, then touches the `before` and `after` files. The start and the
  control center, which the hook does not gate, ran with `perf record` wrapping the test binary
  (children followed) and were cut afterwards by process (`--pid`) and, for the control center, by
  time (the first frame, then the Tab walk from 1.45 s later). Three runs per gesture; the shares are
  the mean of the three, `--percentage relative`, the daemon process only (the fakes it starts are
  left out, as the suite's sampler leaves them out).
- Two measures per run: user time (the `task-clock:u` samples x 50 us) and user cycles (the
  `cycles:u` periods summed). User cycles do not depend on the clock speed; user time does.
- Not profiled: the wallpaper (on its own thread, 2026-12-21's figures stand) and the output plug.

#### Why pugin's milliseconds are not pc-simu's

The same gesture costs the same user cycles in every run, but not the same time: twenty
notifications took 23.6, 25.7 and 24.2 Mcycles of user code, and 36.8, 7.9 and 34.0 ms of user time.
That is 0.64 GHz in two runs and 3.25 GHz in the third: on this machine a gesture of a few ms often
runs entirely before `powersave` raises the clock from its 800 MHz floor. The gestures that run the
longest per wake-up (notifications, volume, emoji and dmenu typing, the control center's walk) are
3 to 5 times their pc-simu figure; the ones that spend most of their time in the kernel or that
are long enough to ramp up (Super+X, the start, the decodes) are 1.15 to 1.4 times. Compare the
shares and the cycles below, not the ms; a regression check of the budgets needs pc-simu or a base
build on the same machine, back to back.

### Gesture figures (`cpu` suite, pugin, median of three runs, range)

| Gesture | Total ms | Burst ms | User Mcycles (perf runs) | User share of total |
|---|---|---|---|---|
| Wallpaper 4K PNG (own thread) | 93.5 (91.9-94.0) | 91.4 (90.4-92.4) | - | - |
| Wallpaper 4K JPEG | 70.6 (69.2-75.1) | 49.9 (36.1-51.0) | - | - |
| `swaybg` PNG / JPEG, for reference | 106.6 / 75.3 | | - | - |
| Twenty notifications | 33.6 (33.4-35.3) | 5.0 (4.4-5.0) | 24.2 | 80-95 % |
| Emoji typing `:smile` | 25.2 (23.6-50.4) | 7.2 (6.4-17.6) | 43.6 | about 100 % |
| Control center Tab walk | 20.4 (19.3-21.0) | 5.7 (5.7-5.9) | 14.2 | 61-68 % |
| Super+X open | 19.3 (19.1-20.1) | 8.6 (6.5-10.6) | 25.3 | 53-55 % |
| Super+X reopen | 17.6 (17.2-18.8) | 8.2 (7.5-8.6) | 16.3 | 44-47 % |
| Volume key held, daemon | 17.6 (16.7-17.7) | 2.0 (1.8-2.1) | 13.3 | 90-92 % |
| dmenu open, 2,000 lines | 13.5 (9.3-13.7) | 5.8 (5.3-8.4) | 5.7 | 50-60 % |
| dmenu typing `entry-1999` | not measured (below) | | 31 | about 100 % |
| Wi-Fi detail, 40 networks | 22.2 (21.2-22.2) | 7.7 | 13.3 | 78-82 % |
| Bar damage, resources every second (daemon) | 11.9 (10.5-12.6) | 0.9 | - | - |
| Quick panel open | 7.6 (5.0-8.7) | 3.9 (3.1-6.3) | 8.1 | 81-91 % |
| Daemon start, 3 outputs | 6.5 (6.1-6.8) | 5.3 (3.4-6.4) | 9.0 | 46-55 % |
| Control center first frame | 2.7 (2.7-2.9) | 2.3 (1.9-2.3) | - | - |
| Theme change, 3 outputs | 1.4 (1.4-1.7) | 1.3 | - | - |
| Output plugged / unplugged | 1.1 / 0.9 | 0.0 | - | - |
| Volume key held, fake `pw-dump` | 1.0 | 0.0 | - | - |
| `alpheus-launch --dmenu` client | 0.8 | 0.8 | - | - |

"User share" is the perf user time over the sampler's total in the same run; the rest is the kernel
(syscalls, `fork` and `exec`, page faults) with this CPU's mitigations.

Budget failures (the budgets are pc-simu's): twenty notifications over its 28 ms total in all six
runs (33.4-35.3); emoji typing over 27 ms in two of three lone reruns (36.3, 36.5); bursts over
`SPIKE` (5 ms) repeated for dmenu open, emoji typing, quick panel open, Super+X reopen, the Wi-Fi
detail and the control center's walk, and over the recorded 8.16 ms for Super+X open in two of three.
All are gestures the clock floor inflates (above): none is called a regression until it repeats on
pc-simu. dmenu typing was never reached in a plain run: the test checks the open's burst first and
stops there on this machine; under perf it ran twice (9.9 and 52.2 ms, the same 31 Mcycles).

### Hot spots, per gesture

Mean share of the daemon's user cycles over three runs. "Inclusive" counts a function with
everything it calls.

**Super+X open** (25 Mcycles user; kernel about 45 % of the total, the sixteen state probes'
fork, exec and wait):
1. Panel drawing, `App::launcher_redraw` (`alpheus-daemon` `features/launcher/surface/draw.rs`):
   70 % inclusive; `paint_boxed` 52 %, glyphs (`Fonts::glyph`, `alpheus-paint` `fonts.rs`) 37 %.
2. TrueType hinting of cold glyphs, `skrifa` `glyf::hint::engine::Engine::run`: 19 % self, the largest
   single function. `cosmic-text`'s `SwashCache::get_image` rasterizes each new glyph with hinting on.
3. Each state probe's answer redraws the whole panel: `tools_state` (`features/tools/app/mod.rs`)
   calls `launcher_redraw` for each of the 16 answers: 22 % inclusive.
4. The rest of painting, self: `paint_boxed` 6 %, `Fonts::glyph` (the blend) 6 %, `Grid::eq` (the
   unchanged-grid check) 4 %, `rounded` corners 2.5 %.
5. `malloc`/`free`: about 9 % self in all.

**Super+X reopen** (16 Mcycles; kernel about 55 %):
1. `launcher_redraw`: 56 % inclusive; of it, the 16 state answers' redraws (`tools_state`) 34 %.
2. Painting: `paint_boxed` 30 % inclusive; `Fonts::glyph` 10 % self; `Grid::eq` 6 % self.
3. `malloc`/`free`: 12 % self (`_int_malloc`, `malloc`, `__libc_malloc2`, `_int_free_chunk`), unchanged
   since 2026-12-21.
4. `launcher.toml` parsed again (`toml::de::parser::parse_document`): 2 % (Lot P2 measured and
   dropped this).
5. No ranking in the top: the 1.2 ms of ranking of 2026-12-21 is gone.

**Emoji typing `:smile`** (44 Mcycles):
1. The symbol walk, `rank::symbol_hits` (`alpheus-launcher` `state/launcher/rank.rs`) then
   `matching::symbol_rank::walk` (`matching/symbol_rank.rs`): 37 % inclusive, 35 % in the walk itself:
   per keystroke, both the English and the French tables split line by line (`CharSearcher` 16 % self)
   and each line searched (`StrSearcher` 4 %, `StrSearcher::new` 2 %, `is_contained_in` 5 %).
2. The locale's Compose table parsed on the first keyboard grab: SCTK's `KeyboardData::init_compose`
   to `xkb_compose_table_new_from_locale` (libxkbcommon's `parse`, `lex`, `xkb_keysym_from_name`,
   `strcmp`): 33 % inclusive. Once per daemon life (the keyboard is kept after a close).
3. Painting the rows: `Fonts::glyph` 6 % self, `paint_boxed` 5 %, hinting 4 %.
4. The prefix tier (`prefix_tier`): 6 %.
5. The `PATH` rescan: under 1 % of user time (its `statx` calls are kernel time, not visible here).

**dmenu typing `entry-1999`, 2,000 lines** (31 Mcycles):
1. The Compose table parse on the first keyboard grab: 43 % inclusive (`parse` 12 %, `lex` 10 %,
   `xkb_keysym_from_name` 8 %, `strcmp` 5 % self).
2. Painting the list: `paint_boxed` 13 % self.
3. Ranking: `nucleo_matcher` (prefilter, score, fuzzy match) about 6 %, `ranker::finish` 3 %,
   `Ranker::rank` 2 %.
4. `Fonts::glyph` 5 % self.

**dmenu open, 2,000 lines** (6 Mcycles): drawing 66 % inclusive; hinting 19 % self, `paint_boxed`
17 %; sorting the lines (`sort_unstable` on `(Cow<str>, u32)`) 3 %; the request decoder
(`RequestDecoder::feed`) 3 %.

**Twenty notifications** (24 Mcycles):
1. The bubbles drawn, `BubbleSurface::draw` via `notify_pass` and `bubbles_sync`
   (`features/notify/`): 42 % inclusive.
2. `Fonts::glyph`: 45 % inclusive, 19 % self (the blend); hinting of cold glyphs 11 % self.
3. The bars redrawn (`App::draw`, `redraw_all`, `paint_bar`): 21 % inclusive.
4. The session bus read (`bus_readable`): 13 % inclusive.
5. `DefaultHasher::write` (SipHash, the glyph caches' `HashMap`s): 2.5 % self; `memset` 3 %.

**Volume key held** (13 Mcycles):
1. The whole bar repainted at each step: `App::draw`, `redraw_all`, `paint_bar`: 53 % inclusive; its
   glyphs 33 %. `draw` skips an unchanged grid and the compositor is told only the changed spans
   (`surface/surfaces.rs`), but `paint_bar` repaints every pixel of the buffer.
2. `Fonts::glyph` 21 % self; its `blit` (`composite`) 18 % inclusive.
3. The OSD pill, `OsdApp::draw`: 17 % inclusive.
4. `DefaultHasher::write` 4 % self, hinting 6 %, `pixels::fill` 3 %, `cell_backgrounds` 2.5 %.

**Quick panel open** (8 Mcycles): `Popups::draw` 67 % inclusive; hinting of cold glyphs 35 % self
(`Engine::run` and `op_push`), 50 % inclusive in `SwashCache::get_image`.

**Wi-Fi detail, 40 networks** (13 Mcycles): the session thread's reread,
`WifiReader::reread` 39 % inclusive, of which `get_all` per access point through libdbus
(`dbus_connection_send_with_reply_and_block`) 36 %; hinting 8 %; `text::clean` 3 %.

**Daemon start, 3 outputs** (9 Mcycles): the bars' first paint, `paint_bar` 55 % inclusive, of which
hinting 30 % self (`Engine::run` 30 %, `op_push` 2 %, `do_def` 1 %); the dynamic loader's relocations
(`_dl_relocate_object`, `do_lookup_x`, `check_match`) 14 %; `build_app` 13 %.

**Control center Tab walk** (14 Mcycles; kernel about 35 %, the Diag tab's tools):
1. `draw`: 72 % inclusive.
2. Terminal output, ratatui's `apply_buffer` and crossterm's `flush`: 39 % inclusive;
   `Stdout::write_all` 8 % self. `ratatui::init()` gives a `CrosstermBackend<Stdout>`: every
   queued command goes through `Stdout`'s lock and its 1 KiB line buffer.
3. The rendering itself, `ui::render::render_at`: 31 % inclusive; `ui::draw::clear` 9 % self (each
   cell reset then styled), `ui::draw::put` 7 %, `Cell::eq` (ratatui's diff) 6 %.
4. `run::run` 8 % self; `core::fmt::write` 3-5 %.
5. Exec, `SystemExecutor::capture`: 2 % self.

### Against 2026-12-21

| Gesture | 2026-12-21 (pc-simu) | 2026-12-28 (pugin) |
|---|---|---|
| Super+X open | spawns 20 %, glyphs 14 %, config and theme reread 1.6 ms, ranking 0.4 ms | painting 70 %, hinting 19 % self, state redraws 22 %; spawns in the kernel (45 %), not in user code |
| Super+X reopen | spawns 2.4 ms, ranking 1.2 ms, rows 1.1 ms, `malloc` 12.6 % | state redraws 34 %, `malloc` 12 %, no ranking |
| First launcher open | "xkb keymap compile" 3.0-3.4 ms | it is the Compose table (`xkb_compose_table_new_from_locale`), 13-15 Mcycles, 33-43 % of the first typing gesture |
| Emoji typing | `symbol_hits` 1.5 ms, `PATH` rescan 0.9 ms | symbol walk 37 %, Compose 33 %, `PATH` not visible in user time |
| Notifications | glyph 34 %, blend 15 %, painting 44 %, Wayland 28 % | glyph 45 % (blend 19 % self, hinting 11 %), bubbles 42 %, bars 21 % |
| Control center | exec 44 % (`run_within` 4.9 ms), drawing 15 %, ratatui invisible | drawing 72 %, terminal output 39 %, exec 2 % |

Better:
- The Super+X reopen's ranking is out of the top (the 1.2 ms of 2026-12-21 is not visible).
- The control center's exec is down from 44 % to 2 % of its user time (the poll(2) executor and the
  per-domain refresh of the 2026-12-21 batch); its walk is now drawing and terminal output.
- Spawn's user side is small in every gesture; what is left of spawn is kernel time.

Unchanged:
- Painting is still most of every panel gesture, and the glyph's blend is still the largest painting
  function (`Fonts::glyph` self 6-21 %). The rule of 2026-12-21 holds: almost no hot code is `impl App`
  bookkeeping.
- `malloc` at 12 % of the reopen; `launcher.toml` reparsed at each open (2 %).
- The symbol walk per keystroke (Lot P5 removed the parse question; the walk is the floor it named).

New or larger:
- Hinting. `skrifa`'s TrueType bytecode interpreter is the largest single function of the start
  (30 %), the quick panel (35 %), Super+X open (19 %), dmenu open (19 %) and notifications (11 %). The
  profile of 2026-12-21 did not name it (its glyph figure folded it in). It is a cold-cache cost: each
  test starts a new daemon; in a long session it is paid at the first use of each glyph and size, and
  again after an eviction.
- The redraw per state answer on Super+X (22 % open, 34 % reopen): 17 full panel paints per open.
- On a CPU with PTI and IBRS the kernel is 45 to 55 % of Super+X (16 forks and execs), against
  20 to 25 % on pc-simu: the spawn method matters more on Intel machines of the X230t's generation
  than pc-simu showed.

### Targets, cheapest and most valuable first

Estimates are shares of the gesture's user cycles on pugin, turned into ms at pc-simu speed where
the 2026-12-21 figures allow; each needs its own back-to-back measurement on pc-simu before it is kept
(the rule of Lot P: at least 10 % of the gesture).

1. **One panel redraw per batch of state answers (Super+X).** `tools_state` redraws the launcher at
   each of the 16 answers. Adopt the state and mark the panel dirty; draw once when the loop has
   drained its channel (or at the next frame callback). Helps Super+X open (up to 22 %) and reopen
   (up to 34 % of user cycles, about 1 to 1.5 ms on pc-simu, and fewer commits for the compositor).
   Files: `crates/shell/alpheus-daemon/src/features/tools/app/mod.rs` (`tools_state`), the launcher's
   draw in `features/launcher/surface/draw.rs`. Risk: low; the switches could appear together instead
   of one by one (the answers arrive within a few ms). Decisions: does not cache states (the
   2026-12-21 decision that Super+X reads its toggles at every open stands); a "never cache the
   state" guard is untouched.
2. **A buffered terminal for the control center.** Build the terminal on
   `CrosstermBackend::new(BufWriter::with_capacity(64 KiB, stdout()))` (with the same panic hook
   `ratatui::init` installs) and flush once per frame. Helps the Tab walk and every TUI frame: output
   is 39 % of the walk's user time, and fewer `write` syscalls also cut its kernel share. Estimated
   gain: a third to a half of the output part, 1 to 2 ms of the walk. Files:
   `crates/control/alpheus-center/src/app/center/run/mod.rs` (the `ratatui::init()` call), `terminal.rs`
   and `flow.rs` (the `DefaultTerminal` type). Risk: low (a missed flush shows as a late frame; the
   TUI's snapshot tests use `TestBackend` and are unaffected). No decision involved.
3. **The symbol walk without a per-line search.** Find `must` once in each table with one
   substring search over the whole text (`str::match_indices`, or `memchr::memmem`, which is already in
   the lock file through other crates but is not a direct dependency), then parse only
   the lines that hold a hit, instead of splitting both tables into lines and searching each.
   Helps emoji and Unicode typing: the walk is 35 % of the emoji gesture's user cycles; a memmem pass
   over about 3,400 short lines should take a fraction of the per-line split and searcher setup
   (estimate: the walk two to four times faster, 0.5 to 1 ms over `:smile` on pc-simu). Files:
   `crates/shell/alpheus-launcher/src/matching/symbol_rank.rs` (`walk`). Risk: low to medium (the English and
   French tables are walked in step; a hit in either language must keep its row). Not the rejected
   P5 (which parsed once per open and held an index): no resident cost.
4. **Glyph hinting: off, or the light hinter.** `cosmic-text` hints every glyph unless the cache key
   carries `CacheKeyFlags::DISABLE_HINTING`; `skrifa`'s bytecode interpreter is 11 to 35 % of the
   start, the quick panel, Super+X open, dmenu open and notifications. Setting the flag in
   `Fonts::shaped`/`glyph` would remove it. Files: `crates/core/alpheus-paint/src/fonts.rs`. Risk:
   product-visible (stems and heights at small sizes change, the monospace grid may look softer).
   The owner's choice: show both renderings before deciding. Cost on a running session is lower
   than these tests show (a cold-cache cost).
5. **Bar repaint limited to the changed spans.** `draw` already computes the changed column spans
   for `damage_buffer`; `paint_bar` repaints the whole buffer anyway. Repainting only those spans
   into a buffer that holds the previous frame (copy the unchanged columns from the last buffer, or
   keep a per-buffer age) would cut the volume key's bar part (53 % of its user cycles) and every
   bar update (clock, workspaces, resources: the 11.9 ms of the bar-damage run). Files:
   `crates/shell/alpheus-daemon/src/wayland/app/surface/surfaces.rs` (`draw`), `alpheus-paint`'s
   `paint_bar`. Risk: medium (double buffering, scale changes, a stale column is a visible bug);
   the larger change of the list.
6. **Spawn without `fork` for the probes.** The 16 state probes go through `capture`, whose
   `pre_exec` (`unblock_signals`, `PR_SET_PDEATHSIG`) forces std to `fork` the daemon instead of
   `posix_spawn` (a `vfork`-like clone that copies no page tables). On pugin the kernel is 45-55 %
   of Super+X; on pc-simu 20-25 %. Not measurable with user-only perf: prototype first. Files:
   `crates/core/alpheus-common/src/exec/system.rs` (`capture`, `run_inner`), `exec/spawn/pre_exec.rs`.
   Risk: high. std's `posix_spawn` path empties the signal mask (the test
   `children_start_with_no_blocked_signal` still holds) but keeps ignored dispositions and cannot set
   `PDEATHSIG`; `a_child_starts_with_default_dispositions` and the PDEATHSIG behaviour pin what the
   fork gives. A direct `libc::posix_spawn` with `POSIX_SPAWN_SETSIGDEF` over every signal covers
   the dispositions, not `PDEATHSIG`. Owner's call on dropping `PDEATHSIG` for short probes that a
   timeout kills anyway.

Checked and not proposed:
- The Compose table (33-43 % of the first typing gesture): once per daemon life, inside SCTK's
  `get_keyboard_with_repeat`; making it lazy or moving it off the first open means working around
  SCTK, and dead keys need it. Worth an upstream question, not a change here.
- `launcher.toml` reread at each open: 2 % of the reopen; Lot P2 measured it under the line.
- The `PATH` rescan per keystroke: under 1 % of the user time; its cost is kernel `statx`, which
  this profile cannot see.
- The `DefaultHasher` (SipHash) of the glyph caches: 2.5-4 % of the notification and volume
  gestures; a faster hasher for `Fonts::last_use` would take a new dependency or a hand-written
  hasher for a few percent.
- Caching the toggle states: excluded by the 2026-12-21 decision.

Scripts, perf data and logs: `~/projets/alpheus/.worktrees/cpu/prof/` on pugin (`gate.sh`,
`profall.sh`, `analyze.sh`, `counts.sh`, `under.sh`; `p/*.data`).

## The CPU batch 1 (2026-12-28)

Base `785605ff1` (main) against `b95a178da` (`feat/cpu-lot1`): the Super+X Tools panel drawn once per
frame instead of once per state answer, the control center's terminal output buffered with one flush
per frame, and the symbol search run once per table (needles of 2 bytes or more) instead of line by line.

### Method

- Machine: pugin (Xeon E3-1270 v6, 4 cores / 8 threads, `powersave`, 800 MHz floor; see "Where the CPU
  goes, after the split" for why its milliseconds are unreliable). Release builds, each commit in its
  own worktree and target directory, `nice -n 19`, no other build running during the measured rounds
  (1-minute load 0.3 at the end).
- Figure: **user cycles** of the measured process, which do not depend on the clock speed. The daemon's
  gestures were recorded through the suite's own hook (`CPU_PERF=1`, `perf_gate`): the driver attaches
  `perf record -e cycles:u -c 200000 -p <daemon pid>` at the `before` gate and stops it at `after`;
  the gesture's cycles are the sample periods summed over the daemon's process (its forked fakes left
  out). The period is fixed at 200,000 because pugin caps sampling at 25,000 per second: a smaller
  period is throttled and undercounts. Checked against `perf stat -e cycles:u --no-inherit` on the
  same gesture: 41.00 against 41.04 Mcycles (emoji typing), 24.40 against 23.99 (Super+X open).
- Control center: the test binary (`alpheus --test cpu`, `the_control_center_tui_open_cpu`) run under
  `perf record -e cycles:u -c 200000`, the `alpheus` process cut by time: first frame = its first
  0.5 s; Tab walk = 0.55 s from the first burst after 1.3 s (it landed at 1.27 s in every run, just
  before the walk at about 1.5 s). The walk window also holds the Home tab's background refreshes
  (about 0.8 Mcycles per 100 ms, the same on both sides, about 4.4 Mcycles of the window).
- Six rounds, base and tip interleaved, the order swapped every round (base first on odd rounds).
  Median, then range, in Mcycles. `perf_event_paranoid=2`: user code only; the syscalls the batch
  saves (writes of the control center, frames of the Tools panel) are kernel time and not in these
  figures.

### The gestures the batch targets

| Gesture | base | tip | delta | runs |
|---|---|---|---|---|
| Super+X open | 23.4 (23.2-23.8) | 21.3 (20.6-22.2) | -9 % | 6 / 6 |
| Super+X reopen | 16.1 (15.4-16.4) | 12.8 (12.4-13.6) | -20 % | 6 / 6 |
| Emoji typing `:smile` | 37.5 (37.2-37.6) | 34.4 (34.2-37.6) | -8 % | 6 / 6 |
| dmenu typing `entry-1999`, 2,000 lines | 29.2 (28.0-31.2) | 30.2 (29.2-30.6) | +3 % | 6 / 4 |
| Control center Tab walk (window) | 14.6 (13.6-15.2) | 13.1 (12.6-16.0) | -10 % | 6 / 6 |
| Control center first frame | 8.1 (6.8-8.4) | 6.2 (6.0-6.2) | -23 % | 6 / 6 |

The ranges do not overlap for Super+X open, Super+X reopen and the first frame; for emoji typing one
tip run of six (37.6) sat at the base's level, the five others at 34.2-34.6. The walk with the Home
tab's background taken out is about 10.2 against 8.7 Mcycles (-15 %). dmenu typing has four tip runs:
the test reaches it only when the dmenu open's burst check passes, and on this machine it failed in
two tip rounds (and passed in all six base rounds); its plain-line search was not changed by the batch
(only symbol tables were), and +3 % is inside the controls' spread.

### Controls (gestures the batch does not touch)

| Gesture | base | tip | delta | runs |
|---|---|---|---|---|
| Quick panel open | 7.1 (5.6-8.0) | 7.0 (6.2-8.6) | -1 % | 6 / 6 |
| Twenty notifications | 23.4 (22.4-26.4) | 23.9 (22.8-24.6) | +2 % | 6 / 6 |
| dmenu open, 2,000 lines | 5.4 (5.2-5.6) | 5.6 (5.2-5.8) | +4 % | 6 / 6 |
| Wi-Fi detail, 40 networks | 14.0 (11.8-15.2) | 13.7 (11.4-16.4) | -2 % | 5 / 6 |

The controls move by -2 to +4 %: read a delta under about 5 % as noise on this machine.

### The `cpu` suite on the tip

`cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1` on the
tip: 17 passed, 5 failed (emoji typing, twenty notifications, `wifi_detail_forty_networks_cpu` on the
quick panel's burst, Super+X open, Super+X reopen). Each was rerun alone three times with `--exact`,
interleaved with the base's binary:

| Test | tip, 3 lone runs | base, 3 lone runs |
|---|---|---|
| Emoji typing | burst 5.9-6.7 ms over 5 ms, 3 of 3 | burst 6.0-16.1 ms, 3 of 3 (one also total 37.3 ms over 27) |
| Twenty notifications | total 30.9-37.4 ms over 28 ms, 3 of 3 | total 34.4-36.9 ms, 3 of 3 |
| Quick panel open (Wi-Fi test) | burst 5.4-7.2 ms over 5 ms, 3 of 3 | burst 7.3-7.6 ms, 2 of 3; Wi-Fi detail burst 8.7 ms in the third |
| Super+X open | burst 10.5 ms over 8.16 ms, 2 of 3 | burst 8.5-13.7 ms, 3 of 3 |
| Super+X reopen | burst 6.3-7.9 ms over 5 ms, 3 of 3 | burst 7.6-8.2 ms, 3 of 3 |

Every failure repeats on the base in the same sitting: they are pugin's 800 MHz floor against
pc-simu's budgets (as in the profile of main), not regressions of the batch. A budget verdict needs
pc-simu.

### Verdict

The batch does what it set out to do, in user cycles and back to back: Super+X reopen -20 % and open
-9 % (the panel drawn once per frame), emoji typing -8 % (the block search per table), the control
center's first frame -23 % and its Tab walk -10 % (about -15 % once the Home tab's background is taken
out: the buffered output with one flush per frame). The four controls stay within -2 to +4 %, and
dmenu typing, which the batch does not change, stays within that noise. For Super+X, about half of the
gesture's time on this machine is kernel time (the profile of main: user share 44-55 %), and the frames
and syscalls the batch saves there are not counted by these user-cycle figures. No `cpu` suite failure is the batch's:
all five repeat on the base on this machine.

## The bar's kept frame (2026-12-28)

Base `873cc7091` (main) against `4ec588315` (`perf/bar-damage`): each bar surface keeps its last frame
(width x height x 4 bytes) and, when only cells changed, repaints the glyphs near the changed cells and
copies every other column back from the kept pixels; under the `flat` style the compositor's damage is
the repainted spans.

### Method

- Machine: pugin (Xeon E3-1270 v6, `powersave`, 800 MHz floor), as in "The CPU batch 1". Release
  builds, each commit in its own worktree and target directory, `nice -n 19`, nothing else built
  during the measured rounds (1-minute load 0.4-0.8).
- Figure: **user cycles**, recorded through the suite's hook (`CPU_PERF=1`, `perf_gate`) with
  `perf record -e cycles:u -c 200000 -p <pid>` per gated process. The recorder keeps one `perf` per
  gated PID, since two tests gate two processes at once (the volume key: the daemon and the fake
  `pw-dump`; the bar-damage run: the compositor and the daemon). One sample is 0.2 Mcycles: the
  bar-damage run (18-23 samples) and the theme change (2-4 samples) sit at the edge of that resolution.
- Six rounds, base and tip interleaved, the order swapped every round. Median (range), Mcycles.
- The suite has no clock or workspace update gesture; the theme change (every bar repainted whole on
  3 outputs) stands in as the whole-repaint path.
- Where the cycles go: the tip rebuilt with frame pointers and symbols (`target-prof`), the volume key
  recorded with call graphs (`perf record -F 20000 -g`), 3 runs, against the same profile of main
  785605ff1 from "Where the CPU goes, after the split" (the bar's code is the same on 873cc7091).

### The gestures the batch targets

| Gesture | base | tip | delta | runs |
|---|---|---|---|---|
| Volume key held, daemon | 12.0 (11.4-12.6) | 11.1 (10.4-13.2) | -8 % | 6 / 6 |
| Bar damage, resources every second, 20 s, daemon | 3.6 (3.6-4.2) | 4.1 (3.2-4.6) | +14 % | 6 / 6 |
| Bar damage, the same 20 s, compositor (sway) | 1.3 (1.0-1.6) | 1.0 (0.8-1.4) | -23 % | 6 / 6 |
| Theme change, 3 outputs (whole repaint) | 0.6 (0.4-0.6) | 0.8 (0.6-0.8) | +33 % | 6 / 6 |

Only the volume key leans the right way, and its ranges overlap (five tip runs of six at 10.4-11.6,
one at 13.2). The bar-damage figures move by 0.4 and 0.3 Mcycles, two samples, both ways, with
overlapping ranges: no reading, either way, at this resolution. The theme change gains one sample
(0.2 Mcycles) in five runs of six: plausible, since a whole repaint now also copies the frame into the
kept one and measures every cell's overhang.

Profile of the volume key (share of the daemon's user cycles, 3 runs each):

| | main | tip |
|---|---|---|
| `App::draw` (the bars) | 54 % | 42 % |
| `paint_bar` / `paint_bar_skipping` | 39 % | 12 % |
| `Fonts::glyph`, self | 21 % | 9 % |
| `Fonts::overhang` (new) | - | 10 % |
| `memmove`, self (columns copied back) | 3 % | 7 % |
| `OsdApp::draw` (the pill) | 17 % | 19 % |

The painting itself went from about 5.2 to 1.4 Mcycles, as designed; but `BarFrame::changed` calls
`Fonts::overhang` for every changed cell at every frame, and `overhang` shapes the glyph and scans its
ink bounds each time, uncached: about 1.2 Mcycles, a third of what the painting saved. The copy-back
adds about 0.5. That is why the gesture gains 8 % and not the 30-40 % the bar's share promised. A cache
of the overhang per (character, bold, scale), cleared with the fonts' generation, would give most of
the rest back.

### Controls (gestures the batch does not touch)

| Gesture | base | tip | delta | runs |
|---|---|---|---|---|
| Quick panel open | 7.2 (6.2-8.0) | 6.1 (5.8-8.0) | -15 % | 6 / 6 |
| Wi-Fi detail, 40 networks | 13.0 (11.4-16.2) | 14.4 (11.6-17.4) | +11 % | 6 / 6 |
| Super+X open | 21.4 (20.2-22.8) | 21.9 (20.4-22.8) | +2 % | 6 / 6 |

The controls moved by -15 to +11 % in this sitting, wider than the batch 1 sitting (-2 to +4 %): read
any delta under about 15 % here as noise, the volume key's -8 % included.

### Memory

`startup_tray::startup_pss_per_source` and `startup_tray::pss_under_budget_and_stable`, release, each
alone with `--exact`, `--test-threads=1`, 3 pairings base/tip alternated (no measurement lock exists on
pugin; nothing else ran). 3 outputs of 1280 x 720 at scale 1, bar height 22 px: one kept frame is
1280 x 22 x 4 = 112,640 bytes (110 KiB), 330 KiB for three, under the 128 KiB mmap threshold, so on the
heap (anonymous).

| Reading (KB) | base | tip | delta |
|---|---|---|---|
| `bar only`, anonymous | 968 / 968 / 968 | 1,300 / 1,300 / 1,276 | +332 / +332 / +308 |
| `everything`, anonymous | 1,172 / 1,176 / 1,172 | 1,508 / 1,508 / 1,600 | +336 / +332 / +428 |
| `bar only`, PSS | 10,013 ×3 | 10,225 / 10,225 / 10,093 | +212 / +212 / +80 |
| `everything`, PSS | 11,021 / 11,025 / 11,021 | 11,237 / 11,237 / 11,329 | +216 / +212 / +308 |
| budget test, at start | 11,654 / 11,648 / 11,628 | 11,872 / 11,884 / 11,852 | +218 / +236 / +224 |
| budget test, after about 8,176 events and 5 plug cycles | 12,653 / 12,661 / 12,605 | 12,853 / 12,783 / 12,921 | +200 / +122 / +316 |

The anonymous step is the expected 330 KiB to within 2 KB in four runs of six (+332, +336): three
kept frames, nothing else. Total PSS rises less (+212 at start) because the binary's file pages moved
the other way in this build; the budget test passes on both sides (under 15 MB, growth within its
bounds, back near its start), and its end reading stays +122 to +316 KB over the base, the frames and
noise, with no sign of growth across the plug cycles.

### With the overhang cache (`37c69a676`)

The tip rebuilt at `37c69a676` (`Fonts::overhang` kept per character, bold and scale), against the same
base, same method: 8 interleaved pairs, the controls in the same sitting.

| Gesture | base | tip | delta | runs |
|---|---|---|---|---|
| Volume key held, daemon | 11.8 (11.8-12.8) | 10.8 (10.4-11.2) | -8 % | 8 / 8 |
| Quick panel open (control) | 7.8 (5.8-8.8) | 6.6 (5.6-7.8) | -15 % | 8 / 8 |
| Wi-Fi detail, 40 networks (control) | 12.4 (11.8-15.6) | 14.5 (11.8-15.6) | +17 % | 8 / 8 |
| Super+X open (control) | 21.0 (20.4-22.0) | 21.1 (20.8-21.8) | +0 % | 8 / 8 |

The volume key's ranges no longer overlap: every tip run (10.4-11.2) is below every base run
(11.8-12.8), about 1 Mcycle, -8 %, the same median gain as without the cache. The controls repeat the
first sitting's signs (quick panel -15 %, Wi-Fi detail +11 % then +17 %, Super+X flat): code the batch
does not run, so a layout or machine effect rather than the batch, and the reason a -8 % needs the
non-overlap to be read.

Profile of the volume key on the cached build (frame pointers, 3 runs, 11.2-12.1 Mcycles):
`App::draw` 42 %, `paint_bar_skipping` 12 % (`paint_columns` 12 %), `Fonts::glyph` 10 % self,
`memmove` 8 % self, `OsdApp::draw` 20 %, and `Fonts::overhang` still 10 % (`measure_overhang` inside it).
Binned by time, every overhang sample falls in the gesture's first 0.3 s (0.9-1.4 Mcycles, none after):
the cache works, and what is left is each new glyph's first measure (the shaping and hinting of a cold
glyph) in a daemon started for the test. The uncached build most likely paid the same cold cost (its
shapes were already cached after the first measure), which is why the cache does not move the total
here; on a session running for hours these glyphs are warm, and the 10 % is a test-start artefact.

Memory, one pairing (each test alone): `startup_pss_per_source` anonymous `bar only` 968 → 1,304 KB
(+336), `everything` 1,172 → 1,512 KB (+340), against +332 / +336 without the cache: the cache adds
about 4 KB. PSS `bar only` +220, `everything` +224 KB. `pss_under_budget_and_stable`: 11,621 → 11,821 KB
at start (+200), 12,690 → 12,957 KB after about 8,177 events (+267), passing on both sides.

### Verdict

The memory cost is what the design said: one frame per bar surface, 110 KiB per 1280 x 22 bar, +330 KiB
anonymous on three outputs, steady through plugs and events; the overhang cache adds about 4 KB. The
CPU gain is real but modest on this machine: the volume key -8 % (about 1 Mcycle), now with no overlap
across 8 pairs, against controls that move -15 to +17 % in code the batch does not touch. The repaint
itself is cut by three quarters (39 % to 12 % of the gesture); what keeps the total from following is
the column copy-back (`memmove` 3 % to 8 %) and each new glyph's first overhang measure in the test's
fresh daemon (10 %, all in the first 0.3 s, gone on a warm session). The bar-damage run and the theme
change stay within one or two samples. A budget verdict still needs pc-simu.
