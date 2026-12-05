# Measurements

What alpheus costs in memory and wake-ups, how it is measured, and how it
compares with other shells. Updated with every delivery that costs anything
(see [CONTRIBUTING](../CONTRIBUTING.md#documentation)).

## Method

- **Release builds only.** The budget tests refuse a debug build: it inflates
  PSS by roughly 2x (measured 2026-10-05: startup with every module 17.4 MB
  in debug against 7.8 MB in release), which would either fail a budget tuned
  for release or pass one loosened to fit debug (header of
  `crates/alpheus-daemon/tests/memory.rs`).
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

The file is a root and nine modules (`tests/memory.rs`, `tests/memory/*.rs`); a test of a module is
named by its path, so a rerun alone reads `--exact startup_tray::pss_under_budget_and_stable`, and
`-- --list` prints every path (a plain filter still matches the bare name). The root keeps the
shared helpers, the power menu and the timer tests (the scheduled-shutdown ones included: a guardrail
scans the root for them); the modules are `startup_tray` (launcher cycles, the startup budget,
resources, the tray, popups), `bar_modules` (theme, styles, media, notifications, OSD), `quick` (the
quick panel, the Wi-Fi, VPN and Bluetooth details, OSD kinds), `backends` (Sway and Mango reads, the
keyboard module), `res_priv_disp` (the resources popup, privacy and camera, displays),
`small_features` (small features, calculator, prefixes, notes, windows, hooks), `failed_clip`
(failed units, clipboard), `tools` (the Tools menu, wallpaper) and `shield_kill` (Shield, the kill
list, captures and recordings).

On the Nix setup, prefix it with `nix develop -c`. The tests need a headless
Sway, a `dbus-daemon` and the other tools of the dev shell; they never run
against the live session.

## Memory

How much RAM a desktop shell keeps resident, measured as PSS
(`/proc/<pid>/smaps_rollup`). [Method](#method) says which figures come from
the tests and which from a real session. Updated with every delivery.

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
| Tray, linked in but unused (no `tray` in `modules`, no session bus) | +0.4–0.7 MB vs. the delivery before this one | one-time cost of a bigger binary (stripped 4.49 → 5.36 MB, +864 KB: libdbus linkage, menus, popups, calendar); measured back to back in release, a real cost, like the launcher's |
| Themes, linked in (9 presets, resolver, inotify watch, portal following) | +144–224 KB vs. the delivery before this one | one-time cost; binary 5.11 → 5.18 MiB (+76 KiB stripped); measured against the base just before this delivery, release, back to back, 2 runs each; an unused preset is rodata only |
| Themes, 50 reloads (3 outputs repainted each time) | +0–444 KB | `theme_reloads_no_growth`: 0 KB in four of five runs, 444 KB in the first run after a build; 0 loop wake-ups at rest after a reload |
| Bar shapes, linked in (6 styles, corner masks, placement) | within noise (−48…+156 KB) vs. the delivery before this one | one-time cost; binary 5.20 → 5.24 MiB (+44 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories; `flat` pays only the style match |
| Bar shapes, per style at start (all modules, 3 outputs), 23 styles | flat ≈ 8.0 MB in the older rows, 10.1–10.2 MB on this machine; every other style +0…+314 KB over flat | `startup_pss_per_style` over `BarStyle::ALL`, pc-simu, release, 3 runs (flat 10,241 / 10,132 / 10,136 KB). Over flat, min…max of the 3 runs: underline and powerline +0…+4, islands +4…+10, dots −12…−2, tab +68…+78, brackets +112…+126, floating, ghost, gradient, stripe, fade, capsules, rails, wells, dividers, float-islands +116…+126, wings +124…+130, powerline-round +138…+142, raised +176…+190, chips +258…+264, halo +276…+282, notch +292…+314. Each within the 512 KB bound and under the 15 MB budget; the larger ones are the styles with more masks, a taller or narrower buffer (floating family, notch) or extra shapes per module (halo, chips); masks are created on first use |
| Bar shapes, 69 style switches after 46 warm-up (3 outputs, all 23 styles cycled three times; floating reconfigures every bar) | +6 / +22 / +2 KB | `style_switches_no_growth`, 3 runs (9,510 → 9,516, 9,510 → 9,532, 9,544 → 9,546 KB; bound 768 KB); 0 whole-daemon and 0 loop-thread wake-ups in 5 s at rest under each of the 23 styles, 3 outputs (`at_rest_no_wakeups_under_each_style`, 1 run, bound 4) |
| Bar shapes, 23 styles linked in (17 added since the six-style row above) | within noise, slightly lower: `default_bar_at_start` −158…−146 KB (base 10,023 / 9,984 / 9,953 → 9,865 / 9,829 / 9,807 KB), `startup_pss_per_source` `everything` −100…−80 KB (base 10,377 / 10,326 / 10,290 → 10,277 / 10,233 / 10,210 KB) | stripped release binaries, bytes: `alpheus-demon` 8,561,592 → 8,614,840 (+52,248, +51 KiB), `alpheus` (control center) 2,094,080 → 2,102,272 (+8,192, +8 KiB); pc-simu, release, `nice -n 19`, under the memory lock, 3 alternating pairings against the merge-base with main (a3a15b39) in its own worktree and target directory. `Pss_File` of the daemon's `r--p` mapping 1,236 → 1,180 KB; `Pss_Anon` unchanged (1,132–1,148 KB both sides). `flat` pays only the style match; the base reads high on this machine, the sign is not a saving of the branch |
| Media, linked in but unused (no `media` in `modules`) | within noise (−52…+32 KB) vs. the delivery before this one | binary 5.24 → 5.33 MiB (+92 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| Media module, no player (on the bar's own session connection, tray off) | 0–4 KB in mode `auto`; 286–395 KB in a fixed mode | `media_module_pss_without_and_with_players`, 3 runs (7.2–7.3 MB with it, 1 output): in mode `auto` that connection is the light/dark portal's, already open; in a fixed mode (`dark`) the module opens it, and the figure includes the connection itself; with the tray on it shares the tray's connection |
| Media, 3 fake players | 85–112 KB | same test, 3 runs; at most 16 players, strings capped at 256 characters, 8 artists |
| Media, 100 track changes | +0 KB | `track_changes_no_growth`, +0 KB in each of 3 runs (the titles reuse glyphs already drawn: the glyph cache's own bound is measured by the 8,300-events row); 0 loop wake-ups at rest with a player playing and the popup closed, tray on and off (`at_rest_no_wakeups_with_a_playing_player`); the popup's 1 s tick runs only while it is open and the track plays |
| Notifications, linked in but unused (no `notifications` in `modules`) | +122–248 KB vs. the delivery before this one | binary 5.34 → 5.47 MiB (+140 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| Notifications server and bell, serving with nothing (own session connection, tray off) | 0–4 KB | `notifications_pss_idle_history_and_bubbles`, 3 runs (10.9 MB with it, 1 output): in mode `auto` that connection is the light/dark portal's, already open, as for the media row; with the tray on, it shares the tray's connection |
| Notifications, 50-entry history | 192–198 KB | same test; capped: app 64 B, summary 256 B, body 1 KiB, 6 actions; history in memory only |
| Notifications, 4 bubbles shown | 326–774 KB, −84…+76 KB once closed | same test; their surface and pool exist only while a bubble shows; 0 loop wake-ups at rest with a sticky bubble shown and once every bubble went (`at_rest_no_wakeups_with_notifications`) |
| OSD, linked in but unused (no `osd` in `modules`) | within noise (−28…+172 KB) vs. the delivery before this one | binary 5.48 → 5.54 MiB (+56 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| OSD, module on, nothing shown | 0–96 KB | `osd_pss_idle_shown_and_gone`, 3 runs (10.9–11.0 MB with it, 1 output): the last sound state and three instants; no surface, no timer, no sysfs read until `alpheus-launch --osd brightness` |
| OSD, one pill shown | 4–30 KB, −38…−12 KB once gone | same test; its surface and pool exist only while it shows (1.3 s after the last change); a held key keeps one surface; 0 loop wake-ups at rest once it went (`at_rest_no_wakeups_after_the_osd`) |
| Keyboard state, linked in, module off (Mango's `keyboardlayout` and `keymode` parsed, not published) | within noise: `bar only` −288…+187 KB, `everything` +56…+263 KB vs. the delivery before this one | stripped binary 8,745,912 → 8,750,008 bytes (+4 KiB); `startup_pss_per_source`, release, back to back against 21d1e081 in its own worktree and target directory, 3 runs each (base 7,112–7,435 / 8,381–8,425 KB, this one 7,143–7,356 / 8,437–8,684 KB), measured while other headless suites ran on the machine (the base itself tripped the `+ clipboard` and `+ failed` bounds once each in 6 runs, never twice). 0 compositor-thread wake-ups at rest under Sway and Mango in all 6 runs (`at_rest_no_wakeups_under_sway_and_mango`). No thread, timer or connection added: two optional strings per monitor in a snapshot already read |
| Keyboard module, linked in (`keyboard` not in `modules`) | within noise: `everything` −108, −108, −106 KB vs. the delivery before this one | stripped binary 8,750,008 → 8,766,392 bytes (+16 KiB); `startup_pss_per_source`, release, back to back against 8289e7b6 in its own worktree and target directory on the build machine, 3 pairings (base 10,146 / 10,150 / 10,065 KB, this one 10,038 / 10,042 / 9,959 KB); the default `modules` leaves the module out, so the default bar reads no layout. Taken on a loaded machine (other agents' suites ran on the build machine); the steady −107 KB is unexplained, probably the shared pages split across the daemons running at the same time |
| Keyboard module on (Mango) | anonymous +4 KB (each of 3 runs), PSS +68 KB over the same bar without it | `keyboard_module_pss_under_mango`, release, 3 runs under the build machine's exclusive measurement lock (8.9 MB with it, 1 output, the fake Mango): two short strings; no thread, timer, connection or child. The anonymous column is the figure that counts (PSS moves with the shared pages). 0 loop and 0 compositor-thread wake-ups in a 5 s window once a layout change is drawn, 3 runs (`at_rest_no_wakeups_with_the_keyboard_module`) |
| Keyboard module, layout changes (Mango) | anonymous +40 KB over the first 100, +0 KB over the next 100 (bound 8 KB), each of 3 runs | same test: monitors snapshots alternating two that differ only by the layout and the mode, 20 ms apart, each one drawn (the bar's redraw check reads both since this delivery). A longer run stays flat from 100 to 500 changes: the first 100 are the new letters' first rasterisation (`fr resize`) and the allocator settling, not a cost per change |
| Keyboard module on (Sway) | anonymous +4 KB (each of 3 runs), PSS +68 KB over the same bar without it | `keyboard_module_pss_under_sway`, release, 3 runs under the build machine's exclusive measurement lock (9.0 MB with it, 1 output, the isolated Sway read as the compositor, with a two-layout virtual keyboard): the subscription adds the `input` and `mode` events and one `GET_INPUTS` per session, read and dropped. 0 loop and 0 compositor-thread wake-ups in a 5 s window once a layout switch is drawn, 3 runs (`at_rest_no_wakeups_with_the_keyboard_module`). Module off, the Sway source sends what it sent before (`keyboard_off_subscribes_to_two_events_and_never_asks_inputs`); `at_rest_no_wakeups_under_sway_and_mango`: 0 compositor-thread wake-ups in 3 runs, base and this one. `startup_pss_per_backend` (module off), each run alone, back to back against 25a11f09 in its own worktree and target directory: Sway 10,170 / 10,170 / 10,170 KB → 10,378 / 10,378 / 10,382 KB, but the fake Hyprland, whose code this delivery does not touch, moved the same way (10,034 / 10,042 / 10,042 → 10,186 KB ×3) and Mango too (10,098–10,102 → 10,242–10,246 KB): a shift of the whole binary (stripped 8,766,392 → 8,778,680 bytes, +12 KiB), not a Sway cost. Those pairings left a steady +56 KB with the module off on Sway alone (+52…+60 KB, each run within ±4 KB), unexplained. Split by `smaps_rollup` in a re-run, 3 pairings 25a11f09 → ecfe676a under the exclusive lock: Sway PSS +148…+152 KB, of which file-backed (`Pss_File`) +140…+148 KB and anonymous +0…+12 KB; the fake Hyprland +148…+199 KB (file +144…+195, anonymous +4…+8) and Mango +148…+156 KB (file +144…+148, anonymous +4…+8) the same: the whole step is the binary's pages, and this re-run shows no Sway-only remainder |
| 100 layout switches (Sway) | anonymous +16 KB over the first 100, +0 KB over the next 100 (bound 8 KB), each of 3 runs | same test: `input type:keyboard xkb_switch_layout next` by the harness on its private socket, 20 ms apart (English (US), French, alternated); each switch is one `input` event, published without a read of the tree or of the inputs |
| OSD kinds, linked in (default kinds) | within noise: `everything` −40…−48 KB (10,213 / 10,217 / 10,217 → 10,173 / 10,169 / 10,173 KB), `osd_pss_idle_shown_and_gone` module cost 0 KB before and after | stripped binary 8,778,680 → 8,795,064 bytes (+16 KiB); `startup_pss_per_source` and `osd_pss_idle_shown_and_gone`, release, back to back against ecfe676a in its own worktree and target directory on the build machine, 3 pairings, each under the exclusive measurement lock. The default `[osd] kinds` reads what the module read before |
| OSD kinds on: `bluetooth`, `dnd`, `profile` (modules `bluetooth`, `notifications`, `osd`, `quick`) | anonymous 0, +4, −4 KB; PSS −4…+0 KB in two runs, −168 KB in one (a shared-page shift) | `osd_kinds_pss_off_and_on`, release, 3 runs under the exclusive lock (9.3 MB, 1 output, fake BlueZ on a private system bus): three `Passive` values, a few words each. One Bluetooth pill: +34…+128 KB shown, −12…+86 KB once gone in PSS (the run whose on figure dropped 168 KB), anonymous +0…+8 KB; its surface and timer are the OSD's own |
| OSD kind `bluetooth` alone, no `bluetooth` module | `+ osd kinds` 9,212 / 9,216 / 9,096 KB vs. `bar only` 9,175 / 8,839 / 8,839 KB (+37…+377 KB): the BlueZ domain and the D-Bus thread it needs, under `+ D-Bus` (9,628 KB ×3) | `startup_pss_per_source`, same pairings (the base does not know the key). No `pw-dump`: a list without `volume` and `mic` starts none (`osd_without_sound_kinds_needs_no_sound`). 0 loop wake-ups in 10 s after a volume pill and then a Bluetooth pill went, 3 runs (`at_rest_no_wakeups_after_the_osd`, base 0 in 3 runs too) |
| OSD kinds `layout` and `track`, linked in (default kinds) | `everything` +72…+80 KB, steady (9,985 / 9,981 / 9,985 → 10,061 / 10,057 / 10,061 KB); `bar only` 8,827 / 9,175 / 8,843 → 8,919 KB ×3 | stripped binary 8,807,352 → 8,811,448 bytes (+4 KiB); `startup_pss_per_source`, release, back to back against 4498fb38 in its own worktree and target directory on the build machine, 3 pairings under the exclusive measurement lock. The default kinds take no new path (no layout read, no player). Split by `smaps_rollup` (a later run, 3 pairings, same base, exclusive lock): `everything` `Pss_File` 8,228 ×3 → 8,296 ×3 KB (+68), `Pss_Anon` 1,136 / 1,132 / 1,132 → 1,132 / 1,136 / 1,132 KB (−4…+4), `Pss_Shmem` 660 → 660 KB: the step lives in the binary's file pages, not in anything the daemon keeps |
| The OSD kinds and keyboard branch as a whole, linked in (default kinds, `keyboard` not in `modules`) | `everything` +40…+48 KB (10,048 / 10,044 / 10,048 → 10,088 / 10,092 / 10,088 KB), all of it `Pss_File` (8,252 ×3 → 8,296 ×3 KB; `Pss_Anon` 1,136 / 1,132 / 1,136 → 1,132 / 1,136 / 1,132 KB); `bar only` +172 KB (8,790 → 8,962 KB ×3), again all file pages (`Pss_File` 7,570 → 7,742, `Pss_Anon` 1,000 → 1,000 KB); `+ keyboard` 10,092 KB ×3 (+0…+4 over `everything`), `+ osd kinds` 9,335 / 9,331 / 9,335 KB | stripped binary 8,766,392 → 8,811,448 bytes (+44 KiB); `startup_pss_per_source` with a temporary `smaps_rollup` print, release, back to back against main (51ced748) in its own worktree and target directory on the build machine, 3 pairings under the exclusive measurement lock. `pss_under_budget_and_stable`: 10,560 / 10,548 / 10,595 KB at start, 11,968 / 11,984 / 11,952 KB after about 8,270 events (under 15 MB). `at_rest_no_wakeups_under_sway_and_mango`: compositor thread 0 in all 3 runs under both; whole daemon 0 / 0 / 2 under Sway (bound 4 in 5 s) and 0 ×3 under Mango |
| OSD kinds on: the five passive kinds (modules `bluetooth`, `notifications`, `osd`, `quick`) | anonymous +4, 0, 0 KB; PSS +4, +172, +172 KB (the default-kinds figure moved, the on figure held at 9,401–9,405 KB) | `osd_kinds_pss_off_and_on` with `layout` and `track` added, release, 3 runs under the exclusive lock (fake BlueZ, no session bus: `track` finds no player). One Bluetooth pill: +102…+106 KB shown, +124…+128 KB once gone in PSS, anonymous +0…+4 KB |
| OSD layout and track pills (fake Mango, a fake player on a private session bus) | anonymous +36, +40, +44 KB over 100 layout changes and 100 new titles, each showing a pill (bound 64 KB); PSS 8.3–8.4 MB | `osd_layout_and_track_pills_no_growth`, release, 3 runs under the exclusive lock, measured after one pill of each kind (the glyphs' and the surface's first use). The titles bring digits the first pill had not drawn (the glyph cache's own bound holds them); each kind keeps one short string. 0 loop wake-ups in 5 s once the last pill went, 3 runs. The base cannot show these pills (the test skips it) |
| Quick settings, linked in but unused (no `quick` in `modules`) | +64…+196 KB vs. the delivery before this one | binary 5.59 → 5.70 MiB (+108 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (its `modules` list has no `quick`): the code linked in, unused |
| Quick settings, module on, panel closed | 96–108 KB | `quick_pss_idle_open_and_closed`, 3 runs (8.0 MB with it, 1 output): the power profile's state, read once from the system bus (no daemon: one GetNameOwner), and the sound tap; no surface, no timer, no sink list. With `quick` alone in `modules`, the D-Bus source thread may start for that profile (the default modules already run it) |
| Quick settings panel, open | 444–448 KB, +340–344 KB over idle once closed | same test; the closed figure is the first open's one-time warm-up, not a leak: `/proc/<pid>/smaps` shows the binary's code pages (≈ +320 KB) and the font file's (≈ +64 KB) now resident, the heap and the shm pool back to idle's; 20 more open/close cycles −18…+36 KB over closed; its surface and pool exist only while it shows; 0 loop wake-ups at rest once it closed (`at_rest_no_wakeups_after_the_quick_panel`) |
| Quick settings' Wi-Fi, linked in (Wi-Fi delivery) | +176…+372 KB vs. the quick settings delivery before it | binary 5.70 → 5.83 MiB (+136 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `quick` there), nine pairings: code linked in, unused. smaps at startup (one run each): the binary's resident code pages +244…+308 KB and its data +24 KB; heap, fonts and libraries unchanged within noise (the shm pools and anonymous memory move ±110 KB between runs) |
| Quick settings, Wi-Fi detail open (40 access points, 32 listed) | 1,018–1,034 KB over the panel's module at rest, +656…+672 KB of the daemon's own once closed (+84…+100 KB of it anonymous) | `quick_wifi_pss_detail_open_and_closed`, 3 runs (8.0–8.1 MB at rest, 1 output; re-measured with the VPN row in the panel, VPN delivery's final fix wave): the D-Bus thread reads the access points and saved profiles only while the detail is open (five match rules, removed with it; a socket pair wakes it, no thread, no timer). Once closed, smaps: the binary's code pages +192 KB and the font file's +384 KB touched by the first open (file-backed, clean, one-time; how many depends on page-cache fault-around and the tests run before), the main heap (most likely the painter's glyph caches, bounded), the shm pools −56 KB; the D-Bus thread's arena back to idle's. The test bounds anonymous memory only (heap, thread arenas, stacks, the binary's written data; pools apart): closed ≤ rest + 256 KB, 10 more cycles ≤ closed + 128 KB (measured +0…+40); total PSS and the file-backed share are printed, not asserted. 0 loop and 0 D-Bus-thread wake-ups at rest after (`at_rest_no_wakeups_after_the_wifi_detail`) |
| Quick settings' Bluetooth, linked in (Bluetooth delivery) | +12…+208 KB vs. the Wi-Fi delivery | binary 6.07 → 6.24 MiB (+168 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `quick` there), nine pairings: code linked in, unused |
| Quick settings, Bluetooth detail open (20 devices) | +1.1–1.8 MB over the panel's module at rest, +412…+516 KB once closed | `bluetooth_detail_pss_with_20_devices_and_after`, 8 runs (8.3–8.4 MB at rest, 1 output): the D-Bus thread reads the devices only while the detail is open (no rule added). Open, the daemon's own memory +436…+540 KB and the shm pools +774…+1,240 KB (4 runs), the moving part (most likely the detail growing one row per device found while it is open, its buffers re-made at each height), all gone with the popup; the closed figure is the daemon's own (the first open's code, font and glyph-cache pages, as for the Wi-Fi detail), the pools back to idle's. 10 more cycles +40…+64 KB; 0 loop, 0 D-Bus-thread and 0 whole-daemon wake-ups at rest after (`bluetooth_at_rest_no_wakeups_after_the_detail`, 5 runs) |
| Quick settings, Bluetooth acting connection | +54…+116 KB | `bluetooth_acting_connection_cost`, 5 runs (the detail with it against the rows without it): a second system-bus connection with the pairing agent, open only while the detail is open or a call is in flight; no thread (6 either way); 0 loop wake-ups in 5 s while it idles |
| Quick settings, Bluetooth headset row | +12…+20 KB | `bluetooth_headset_row_cost`, 5 runs (the rows on a Bluetooth headset against a wired sink): the bluez5 device and its profiles kept from `pw-dump` (≤ 8 devices × 32 profiles), one row more |
| Quick settings' VPN, linked in (VPN delivery) | +5…+64 KB vs. the base before the feature (one run read −438 KB: that run's whole new build read 0.2–0.6 MB low on every case, a boot shift) | binary 6.63 → 6.70 MiB (+68 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `quick` there): code linked in, unused |
| Quick settings, VPN detail open (10 profiles) | 846–854 KB over the panel's module at rest, +696…+704 KB of the daemon's own once closed (+60…+68 KB of it anonymous) | `quick_vpn_pss_detail_open_with_10_profiles_and_after`, 3 runs (8.0–8.1 MB at rest, 1 output; final fix wave): the D-Bus thread lists the profiles and reads their settings (no secret) only while the panel is open. Closed, the figure is the first open's one-time warm-up (smaps: the binary's code pages +192, the font file's +384…+448, the main heap), not a leak: the test bounds anonymous memory only, closed ≤ rest + 256 KB and 10 more cycles ≤ closed + 128 KB (measured +4…+72), the pools back to idle's; 0 loop, 0 D-Bus-thread and 0 whole-daemon wake-ups at rest after (`at_rest_no_wakeups_after_the_vpn_detail`, which also checks that a VPN change after the close is read by the network domain alone) |
| Quick settings' keyboard backlight, linked in (keyboard backlight delivery) | within noise at start (`everything` −176…−84 KB, `bar only` −110…−96, the new side reading low on every case) vs. the base before it | binary 8,745,912 → 8,762,296 bytes stripped (+16 KiB); measured against 07227887 in its own target directory, release, back to back, 3 runs each, on the `everything` case of `startup_pss_per_source`. `quick_pss_idle_open_and_closed` back to back (the harness's LED folder empty, so no row): open +426…+462 KB over rest against +362…+398 on the base, closed and 20 cycles within noise; that test's total-PSS cycle bound failed twice in six runs on this side while other suites loaded the machine (load 7.9), then passed three runs alone (`--exact`). `brightnessctl` is an external system tool the tests never run: no figure for it |
| Quick settings, keyboard backlight row shown | +8…+20 KB anonymous over the same panel without it (open minus rest, the two daemons' own); in total PSS, the panel's open-minus-rest cost +3…+74 KB higher with the row than without it (a difference of each daemon's own open-minus-rest, not of the two open figures: the two daemons' absolutes drift ±0.1–0.5 MB) | `quick_pss_with_the_radio_rows`, release, 3 runs (8.3–9.3 MB at rest, 1 output): a fake `fake::kbd_backlight` LED (1 of 2) against `kbd_backlight = false`. The row is one line, a short `String` and three bytes, read at open and dropped at close: anonymous memory closed −4…+12 KB from rest and 20 more cycles +16…+56 KB over closed, on both sides; no fd, thread or timer; no command without a key |
| Quick settings' airplane mode, linked in (airplane mode delivery) | within noise at start (`everything` −120…+113 KB, `bar only` +28…+114, `+ launcher` −231…+32, both sides alternated) vs. the base before both radio rows | binary 8,745,912 → 8,770,488 bytes (+24 KiB with the keyboard backlight row; this row +8 KiB over it); measured on pc-simu (quiet, load 0.1) against 07227887 in its own worktree and target directory, release, back to back, 3 alternated runs each, on `startup_pss_per_source`. `quick_pss_idle_open_and_closed` with no radio row shown (the harness's LED and rfkill folders empty): open costs 444–450 KB over rest against 334–390 on the base (paired +58…+116), closed +314…+320 against +250…+260, 20 more cycles flat on both: about +60…+80 KB the first open takes once and keeps, never growing. This compares both rows (the branch) against main, and it is the same figure as the one already seen with the keyboard backlight row alone (+426…+462 against +362…+398, row above): the airplane mode row adds nothing to it. Attributed with smaps at the headless proof (the row after next). The base's cycle bound failed once in three runs (+853 KB, 9,817 vs 8,964), the new side passed all three. `rfkill` is an external system tool the tests never run: no figure for it |
| Quick settings, airplane row shown (with the keyboard backlight row) | +0…+12 KB anonymous over the same panel without both rows (each daemon's own open minus rest); in total PSS the open-minus-rest cost is +26…+40 KB higher with them (+470…+482 against +440…+450) | `quick_pss_with_the_radio_rows`, release, pc-simu, 3 runs (9.6–9.7 MB at rest, 1 output): a fake `fake::kbd_backlight` LED and a fake rfkill folder (`rfkill0` wlan, `rfkill1` bluetooth, both on) against `kbd_backlight = false`, `airplane = false`. Two lines, a short `String` and a byte, read at open and dropped at close: anonymous memory closed +4…+12 KB from rest and 20 more cycles +48…+64 KB over closed, on both sides alike; no fd, thread or timer; no command without a key |
| Quick settings, both radio rows, headless proof (re-measured against main) | shown, +28…+34 KB PSS more open-minus-rest than without them (+474…+480 against +440…+452), +0…+8 KB anonymous (one run −4); the first open keeps +58…+72 KB more than main's whether the rows show or not; 0 wake-ups at rest, whole daemon and loop | pc-simu (quiet, load 0.0), release, against 07227887 (main where the branch starts) in its own worktree and target directory, 3 alternated runs, each under the exclusive memory lock. `quick_pss_idle_open_and_closed`: panel cost 444–458 KB over rest against 380–382 on the base (paired +62…+76), closed +314…+328 against +254…+256 (+58…+72), 20 more cycles +52…+56 over closed on both. `at_rest_no_wakeups_after_the_quick_panel`: 0 whole-daemon and 0 loop wake-ups in 10 s on both, 3/3. `quick_pss_with_the_radio_rows`: anonymous closed +12…+32 KB over rest with the rows (+4…+12 without), 20 more cycles +28…+56 over closed (without +48…+56). **smaps attribution of the first-open extra** (a temporary test, not kept, printing PSS by kind of mapping at rest, open and closed, 3 runs per build): the binary's code pages grow +256 KB at the first open against +192 on the base, every run, and stay once closed: that is the whole extra (64 KB = 16 pages of 4 KiB). The font file +128 KB on both, the main heap +16…+32 KB open against +16…+20 and back within +0…+24 once closed (base −8…0), the shm pools +36…+42 open and −68…−74 closed on both, libraries unchanged. The same +256 KB shows with `kbd_backlight = false` and `airplane = false`, where nothing is read and neither row's code runs, so it is not the rows' reads: the open path's code sits on 16 more pages in a binary 24 KiB larger (how the linker lays the functions out), paid once per daemon. `rfkill` and `brightnessctl` are external tools the tests never run: no figure |
| UI refresh, linked in (lighter bar, quick switches, six presets in the daemon; rail, dashboard and shapes in the TUI) | within noise at start (`everything` +4…+32 KB in two pairings, −160 in the third; `bar only` −64…−68, `+ privacy` −124…−80) vs. the delivery before this one | daemon binary 6,812,592 bytes both sides (6.50 MiB, same size, different bytes; the CPU history and the gauge are gone, the switches and labels are in), TUI binary 1.48 → 1.54 MiB (+60 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source`. One `+ resources` pairing reads +272 KB because that base run read 8,271 KB against 8,607–8,611 in its two others (the same case on this delivery: 8,535–8,543); `+ sound` −156…+32 |
| UI refresh, quick panel | module at rest 0–104 KB (base 0–100); open 316–338 KB over rest (base 256–274); closed +208…+210 KB over rest (base +126…+148, the first open's one-time warm-up); 20 more cycles −28…−4 KB over closed (base −2…+44) | `quick_pss_idle_open_and_closed`, 3 runs each (the 0–100 KB "module at rest" is not a cost of the module: an anonymous-memory step of ~110 KB that flips on both trees, smaps-attributed by the final review of the resources items delivery): the panel costs +60…+80 KB more open and after its first open than before (most likely the switch and labelled-button drawing's code and glyph pages, not attributed with smaps); within the test's bounds (closed ≤ idle + 512 KB, 20 cycles ≤ closed + 128 KB); 0 loop and 0 whole-daemon wake-ups at rest after (`at_rest_no_wakeups_after_the_quick_panel`) |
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
| Launcher feature, linked in but never opened (no `launcher` in `modules` even) | +0.3–0.7 MB vs. the delivery before this one | one-time cost of a bigger binary (`nucleo-matcher`, `xkeysym`, `xkbcommon`'s Rust bindings) plus `libxkbcommon.so` itself (≈ 60 KB of it, `/proc/<pid>/smaps`); measured against the base just before the launcher delivery, release, back to back — a real cost, not "noise" |
| Launcher, closed (socket only, nothing else resident) on top of that | +0 MB | no thread, timer or keyboard exists while closed |
| Launcher, open (typed query, keyboard bound) | ≈ +2.0–2.1 MB over closed | headless sway, 300 synthetic apps, `tests/memory.rs`, with dbus-rs |
| Launcher, open latency | ≈ 0.8–1.3 ms median (max 1.7–2.9 ms) | request accepted → first frame committed, 20 opens, with dbus-rs |
| Launcher, 50 open/close cycles | ≈ +0.1–0.2 MB vs. the post-warm-up baseline | 17 of them closed by a typed Escape, the rest by toggle, with dbus-rs |
| Launcher, 100,000-line dmenu | ≈ +6.6–6.8 MB open, back to +0.5 MB 1 s after cancel | worst-case dmenu size; memory released promptly on cancel; with dbus-rs |
| Launcher 2 (prefixes `?` `:` `$`, window switcher, 1,906 emoji), linked in | −91…+106 KB at start (`everything` of `startup_pss_per_source`, 3 pairings, the harness drifts: trust the deltas) | binary 6.63 → 6.70 MiB stripped (+64 KiB: the emoji table's text is 43 KiB of read-only data, paged in only when `:` is used, the rest code); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| Launcher, open with `:face` typed | +1.2–1.3 MB over closed | `launcher_prefixes_pss_open_and_closed`, 3 runs (9.4–9.6 MB closed, 1 output, 300 synthetic apps); closed again +32…+49 KB; the first open warms code and font pages once (+0.53–0.58 MB), so closed is read after one warm-up cycle |
| Window switcher, open after 20 paced and 20 back-to-back steps (three windows) | +1.0–1.2 MB over closed: the daemon's own memory +144…+296 KB, the box's shm pool +878 KB (its two frames, mapped 1,756 KB, shared with the compositor) | `windows_switcher_pss_and_rest`, 3 runs under headless sway (8.1–9.2 MB closed); paced and back to back read the same (a draw with both buffers busy waits for a release instead of allocating; before the final review a burst grew the pool to ≈ +4 MB); closing frees it all (closed again +7…+21 KB) |
| Window switcher, after a cycle | 0 loop wake-ups in 5 s | same test, 3 runs: `--windows`, 20 steps, Escape |
| Launcher command sources, linked in but none configured | within noise of the delivery before this one (−4…+92 KB closed; +0.1–0.2 MB open) | one-time cost of a bigger binary (stripped 5.54 → 5.59 MiB); measured back to back in release, 3 runs each, separate target directories |
| Launcher, open with a 300-line command source | ≈ +2.4–2.5 MB over closed (≈ +1.9–2.4 MB with no source) | headless sway, 300 synthetic apps, `tests/memory.rs` `launcher_sources_pss_latency_and_rest`, 3 runs |
| Launcher, a 300-line source's entries | ≈ 15–17 ms after the request (median of 21 opens) | the box shows first: open latency ≈ 1.7–2.2 ms median against 1.6–1.9 ms with no source; 0 wake-ups at rest after; the harness drifts between runs: trust the deltas |
| Control center (TUI) while open | ≈ 2 MB + its terminal | 0 at rest (not resident); the terminal dominates: alacritty ≈ 93 MB |
| Sway and Mango backends, linked in | +132…+140 KB vs. the delivery before this one | binary 5.83 → 5.97 MiB (+140 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (the fake Hyprland on both sides): the code linked in, unused |
| Bar daemon under Sway and under Mango, all modules, 3 outputs — at start | Sway 8.9–9.0 MB, Mango 8.9 MB (the fake Hyprland 8.9–9.0 MB in the same runs; Sway −16…+68 KB, Mango −136…−44 KB against it) | `startup_pss_per_backend`, 3 runs: Sway is the headless sway itself, read through its i3 IPC (two connections on the existing compositor thread), Mango a fake socket serving the real 0.18 captures (two watch connections, one `poll`); 6 threads under each; 0 compositor-thread wake-ups at rest under both (`at_rest_no_wakeups_under_sway_and_mango`; 0 whole-daemon wake-ups in 5 runs of 6; 2 once under Mango, in run 1, the full memory suite, cause not investigated, the compositor thread at 0 throughout) |
| Power button, linked in but unused (no `power` in `modules`) | −8…+84 KB over six pairings; one run read +288…+336 KB on all three of its pairings (its resources step moved too; a boot shift believed, not proven) vs. the delivery before this one | binary 5.97 → 5.97 MiB (+8 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `power` there): the code linked in, unused |
| Power button, menu closed | 184–192 KB | `power_menu_pss_idle_open_and_closed`, 3 runs (7.4 MB with it, 1 output): a one-cell segment; no surface, no timer; of those, ≈ +128 KB are new pages of the same Nerd Font file already mapped (⏻ U+23FB is in it, no other face is loaded; the kernel's fault-around adds to it) and ≈ +64 KB the module's code pages: file-backed, clean, paid once |
| Power menu, open | 432 KB, +280 KB over idle once closed | same test; the closed figure is the first open's code and font pages; 20 more open/close cycles +12 KB over closed; its surface and pool exist only while it shows, its timer only while reboot or power off asks; 0 loop wake-ups at rest once it closed, a pending question included (`at_rest_no_wakeups_after_the_power_menu`) |
| Power menu with rows of your own, digits and a countdown, the session-binds branch back to back against its merge-base with main (529a0bc6) | button at rest 192 KB (base 128); open 506–518 KB over it with two user rows (base 492–496 with none); closed +352…+356 KB over rest (base +344…+348); 20 more cycles +12…+16 KB | `power_menu_pss_idle_open_and_closed`, 3 runs each, alternated (8,697 KB without the module against 8,641: the branch's code); a countdown wakes the loop 11 times in 5 s and leaves no timer behind (`power_countdown_wakes_once_a_second`, `at_rest_no_wakeups_after_the_power_menu`); 2026-11-27, see "Session menu and keybindings" |
| Privacy indicators, linked in but off (no `privacy` in `modules`) | −80…+116 KB at start vs. the delivery before this one (the `everything` case, nine pairings; the `bar only` case −160…+60 KB) | binary 5.97 → 6.05 MiB (+76 KiB stripped); measured against the base just before this delivery, release, back to back, separate target directories, 3 outputs, 3 runs each of `startup_pss_per_source` and of two variants dumping `/proc/<pid>/smaps` and `status` at the same 3 s point (8.78–8.87 MB before, 8.79–8.89 MB after). The smaps split (`everything`): the binary's code pages +68 KB and its read-only data −56 KB (RssFile +12 KB), heap −12…+36 KB, shm pools unchanged (660 KB in both trees), other anonymous memory one 112 KB step either way in both trees (startup timing): the code linked in, unused, and nothing allocated. A first measurement read +344…+440 KB; its base runs read ≈ 0.4 MB low against the same commit and binary, a harness shift not reproduced since |
| Privacy indicators, module on at start | −88…+120 KB over the same bar without it (8.79–8.90 MB) | same test, 6 runs; the fake `pw-dump` serves a full-size initial graph (the sound fixture's dump), so this is the "large graph" figure: the capture model keeps only the nodes and links that matter (≤ 1,024 nodes, 4,096 links) |
| Privacy indicators, a capture shown | −60…+26 KB, −50…−28 KB once it ended | `privacy_pss_with_a_capture_and_after`, 3 runs (8.0–8.1 MB idle, 1 output); no surface unless the popup opens; 20 more capture cycles +16…+30 KB; 0 loop wake-ups at rest after a capture and 0 for the whole daemon (`at_rest_no_wakeups_after_a_capture`): the 0.5 s off-delay timer is armed only while an indicator is going off |
| Privacy indicators, a camera opened directly | one-time cost −236…+100 KB (`everything`; one base run read 9.35 MB, a boot shift); module on at start +84…+192 KB (`+ privacy`) vs. the base just before this delivery, 3 runs each, retaken once the harness points every test daemon's `[privacy]` at empty directories (about 9.0–9.2 MB, 3 outputs); a holder shown −38…+70 KB over idle, 0…+4 KB once gone, +20 cycles +32…+64 KB (8.5–8.6 MB, 1 output) | binary 6.05 → 6.07 MiB (+24 KiB stripped); `privacy_camera_pss_and_rest`, 3 runs; 0 loop and 0 whole-daemon wake-ups in 5 s after the holder went (the 300 ms scan timer and the 0.5 s off-delay are armed only after a trigger); the scan stays on the event loop: median 4.0–4.1 ms on 120 processes × 30 descriptors (the daemon scans only its own user: 93 processes and 2,726 descriptors measured on the workstation), 14–15 ms on a synthetic 500 × 20 tree, the worst case seen |
| Displays (output protocol), linked in but off | one-time cost +4…+168 KB (`everything` of `startup_pss_per_source`, nine pairings; no `displays` in that case) | binary 6.25 → 6.49 MiB (+244 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories. `+ sound`, `+ D-Bus` and `+ resources` read about +124…+504 KB higher on the new build with no code change on those paths and `displays` absent from those cases: base-side harness spread (the base's `+ resources` read below its `bar only` in run 1), not a cost |
| Displays, module on at start | +56…+204 KB with 1 output, −36…+36 KB with 3 | `displays_pss_at_start`, 3 runs (8.8–9.0 MB with 1 output, 9.3 MB with 3): heads and modes read at bind; bound base + 512 KB; 0 loop and 0 whole-daemon wake-ups at rest |
| Displays, trials and plug/unplug | trial open −46…+8 KB over idle; 20 more trials +0 KB; 20 plug and unplug cycles (no apply) +40…+44 KB, then **+8 KB** between cycles 21 and 41 and +0…+8 KB to 61 | `displays_pss_after_trials`, `displays_pss_after_plug_unplug_cycles`, 3 runs each, the daemon's own memory (PSS without the shm pools; checkpoint bound 32 KB). The pools are printed only: the bar's SCTK `RawPool` remaps on a resize (84…220 KB, also with the module off). 0 loop and 0 whole-daemon wake-ups after a trial (16 s) and after the cycles (10 s). A 64 KiB `displays.toml` raises the heap ≈ 2.8 MB once (the parse peaks ≈ 44× the file's size), re-parsed at each debounce end; a real file of a few profiles costs 20–60 KB |
| Battery alerts, rules, timed do-not-disturb and calculator, linked in | +24…+88 KB vs. the delivery before this one | binary 6.50 → 6.59 MiB (+98 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (9,256–9,266 → 9,290–9,344 KB): code linked in |
| 32 notification rules, four battery thresholds and `dnd_while_sharing` configured | −420…+64 KB at start | `small_features_cost_nothing_at_start`, 3 runs, 3 outputs, both bars with `notifications`, `battery` and `privacy` (8.6–8.8 MB; one base run read 9.1 MB, a boot shift: trust the −56…+64 KB of the other two): bounded at 128 KB; the rules are 32 short strings and the thresholds four numbers |
| Timed do-not-disturb on | 0 loop wake-ups in 10 s | `at_rest_no_wakeups_with_a_timed_dnd`, 3 runs: one timer armed at the end, nothing before it (a 1 s timer reads 10 wake-ups in 10 s: the test bites) |
| Calculator, open with `6*7` typed | +778–790 KB over closed | `launcher_calc_pss_open_and_closed`, 3 runs (9.4–9.5 MB closed, 1 output, 300 synthetic apps); closed again 0…+16 KB; the first open of any launcher box also warms code and font pages once (+390…+422 KB, the same with a plain toggle), so closed is read after one warm-up cycle |
| Calculator, after a cycle | 0 loop wake-ups in 5 s | `at_rest_no_wakeups_after_a_calc_cycle`, 3 runs: open with `--calc`, `6*7` typed, Escape |
| Resources items `net`, `disk`, `gpu` and the do-not-disturb duration, linked in | −12…+112 KB vs. the delivery before this one (`everything`, 3 pairings; `+ resources` +332, −116, +332 KB: the base read 8,220, 8,656 and 8,220 against 8,540–8,552 on this side, harness spread, those cases leave the new items off) | binary 6.59 → 6.63 MiB (+40 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source` (`everything` 9,199–9,311 → 9,275–9,311 KB): code linked in. The quick panel's figures did not move (module on 0–100 KB, open +338–342 KB over idle, closed +208–212 over idle against +268–272 on the base, 20 more cycles +36–40 KB); 0 wake-ups at rest with a timed do-not-disturb on both sides |
| Resources with every item (`cpu`, `memory`, `temperature`, `net`, `disk`, `gpu`) | +140…+248 KB over the default three | `resources_pss_default_and_every_item`, 3 runs, 1 output, interval 1 (8.1–8.2 MB with the default items, 8.34 MB with all six; smaps splits the one-time part into the binary's code pages +64 KB, the font file's pages +64 KB for the new glyphs and the heap +16…+20 KB; the test bounds it at +384 KB, and bounds what ~60 more passes keep at +64 KB of the daemon's own memory, pools left out); same tick: 14, 15 and 17 loop wake-ups in 5 s at interval = 1 (`resources_every_item_ticks_at_the_same_rate`, bound 4..=20; halving the period reads 24), no timer, thread or watch added |
| Event hooks, linked in (no `[hooks]` set) | −967…−188 KB vs. the delivery before this one (`everything`, 3 pairings: base 9,558, 8,759 and 8,827 against 8,591, 8,571 and 8,638 KB; the first base run read high, a boot shift, and the other machine sessions running tests at the same time widen the spread): nothing measurable | binary 6.71 → 6.77 MiB (+56 KiB stripped); measured the base just before the code vs this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `[hooks]`, so the model is `None` and every feed point is one `Option` check): code linked in, unused |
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
| Focus timer, linked in with the idle chip | −269…+222 KB at start vs. the base just before this delivery (`everything`, which now includes the chip: 8,934 / 8,656 / 8,873 KB base against 8,665 / 8,878 / 8,797 on this side; harness spread, no cost seen) | binary 6.71 → 6.77 MiB (+60 KiB stripped; `alpheus-launch` +4 KiB); measured back to back, 3 runs each, separate target directories, on `startup_pss_per_source`; every other case within the same spread |
| Timer, idle chip | +24…+48 KB over the same bar without it | `timer_pss_idle_running_and_popup`, 3 runs (7.0–7.9 MB, 1 output; the shm pools 112 KB apart from the module): one glyph and a cell, nothing resident, no timer, no file read while idle |
| Timer running / popup open | running +0…+4 KB of the daemon's own memory over idle; popup closed +88…+92 KB over running (the first open's code and font pages), 20 more cycles +16…+27 KB (bound 64 KB) | same test; one run's reading dropped by ≈ 0.5 MB between the running and closed readings (a harness shift, printed, not counted). Wake-ups: 0 idle and paused (`at_rest_no_wakeups_with_the_timer_idle_or_paused`); 4 in 65 s with a countdown running (two repaints, the chip's and the clock's, each a tick and a buffer release) (`timer_running_wakes_about_once_a_minute`, a one-second tick reads 68); 10 in 5 s with the popup open (the one-second tick and the previous buffer's release: two per repaint, traced), 0 in 5 s right after it closed by a click, a barrier verb having waited for the close's replies (`timer_popup_ticks_each_second_only_while_open`; closed by the verb, 1 in two of three runs when the window opens before the flush: the close's own round trip, the buffer destroys and the keyboard release answered by `delete_id` and `leave`) |
| Quick notepad (`--notes`), linked in (the buffer, the file store, paste through the data device) | −361…−44 KB at start vs. the delivery before this one (`everything` of `startup_pss_per_source`, 3 pairings; every other case −833…−111 KB too, the third base run reading ≈ 0.6–0.8 MB high on all rows: harness spread, so a cost of the linked-in code is not visible) | binary 6.71 → 6.84 MiB (+128 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories. The `wl_data_device_manager` is bound once at start (one protocol object): its share shows only in that `everything` row and is inside the noise; the data device itself exists only while the pad is open |
| Quick notepad, open with 2,000 characters typed | +794…+985 KB PSS over closed (3 runs) | `notes_pss_open_and_closed` (7.4–7.6 MB cold, 1 output; the pool, the text and the data device exist only while it shows); the first open also warms code and font pages once (+0.3–1.5 MB of file-backed PSS, the same as any box), so closed is read after one warm-up cycle |
| Quick notepad, closed again | +0…+92 KB of anonymous memory over the warmed closed figure (3 runs); anonymous memory 1.40–1.41 MB cold, 1.48–1.50 MB warmed | the same test; its bounds are on `Anonymous:` (smaps_rollup), because total PSS moves ±1 MB with what other processes share and with the page cache; total PSS and the file-backed share are printed |
| Quick notepad, at rest | 0 loop wake-ups in 5 s after a close, and 0 in 5 s with the pad open and saved | `at_rest_no_wakeups_after_notes`: the first window opens 1.1 s after the close (past SCTK's one key-repeat firing), the open-and-saved one is closed by the verb after it (never a scheduled key, which could land inside it); a save timer left re-arming every second makes the open-and-saved window read 5 |
| Tools menu, one release run on the branch (no back-to-back base comparison) | PSS cold 9,549 KB; first open 11,711; closed 10,087; open 11,731 (+1,644 over closed); closed again 10,099; after 20 more cycles 10,217 | `tools_pss_open_and_closed`, a single run: the daemon's own anonymous memory cold 1,568 KB, closed 1,704, open 2,040 (+336), closed again 1,716 (+12), after 20 more cycles 1,780 (+64); the shm pools closed 56 KB, open 1,372 (+1,316), closed again 56; 6 threads before and after (the reader thread `alpheus-tools` lives only while the box is open). Not measured against a base |
| Tools menu, a `choices_cmd` of 2,000 lines | anonymous memory +1,880 KB open over closed (1,704 → 3,584), +144 KB closed again (1,848), +64 KB after 5 more cycles (1,912); PSS open +2,656 KB over closed | `tools_choices_2000_lines`, a single run: the list is read on the short-lived thread under the 2,000-line, 256 KiB bound and dropped at close |
| Tools menu, at rest | 0 loop wake-ups in 5 s after a cycle, with a confirmation question pending and closed, and after one left to expire | `at_rest_no_wakeups_after_tools` (the assertion is `delta == 0`); the full memory suite passed 86 of 87 in that run: `pss_under_30mb_and_stable` read a growth of 10,883 → 11,929 KB (a low warm-up reading) and passed 3 of 3 alone (+483…+545 KB, bound 1,024) |
| Tools menu on the command panel (Super+X), open and closed, back to back against main (c2f53bdd), the same workload on both sides | PSS cold 9,397–9,722 KB against 9,299–9,422 (median +254: the panel's code and descriptions in the binary); open +2,005…+2,209 KB over closed against +1,115…+1,235; closed 10,025–10,387 against 10,099–10,203; after 20 more cycles 10,373–10,557 against 10,237–10,377. The shm pools +1,792 KB open against +878 (the box about 106 × 30 cells), back to 56 KB closed on both. Anonymous memory: open +304…+504 KB over closed against +328…+448; closed again +20…+104 against +0…+152 (bound 256); after 20 more cycles +16…+156 against −68…+88 (bound 128: 1 run of 6 read +156 and failed while another build was running on the machine, a cause not verified; the other 5 read +16…+104; rerun alone 3 times on an idle machine: +96, +120, +60, all passing). 60 cycles, one run on the branch: anonymous memory 1,368 KB closed again, then 1,452 / 1,472 / 1,484 / 1,516 / 1,512 / 1,524 KB after cycles 12, 22, 32, 42, 52 and 62: +84 KB in the first ten, +8 KB over the last twenty, a plateau and not a per-cycle leak | `tools_pss_open_and_closed`, release, headless sway, 1 output, 6 runs each side (runs 1–3: main three times, then the branch three times; runs 4–6 alternated), main built in its own target directory with the branch's `tools_cycle` copied in (four moves per cycle, Down Right Down Left, on both sides: main's category list drills into a level and comes back; its pools read +878 KB open where the earlier no-move run read +1,316, the reading most likely taken on a smaller box after the moves, not verified); 5 threads before and after on both. An earlier comparison mixed workloads (the branch typed four moves per cycle, main none) and is replaced by this one. The 20-cycle growth sits close to its bound: watch it |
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
| Diagnostics (the Units domain, the user manager's count client, the `failed` module, the Diag tab's backend), linked in, `failed` not in `modules` | −392…+844 KB PSS at start vs. the base just before this delivery (`everything` of `startup_pss_per_source`, 3 pairings: 8,425 → 8,033, 8,770 → 9,614, 9,354 → 9,610 KB); the harness drifts by about 1 MB between boots (the base's own `bar only` case read 7,466, 6,766 and 8,075 KB in the same three runs), so read the anonymous memory | the default bar's `Pss_Anon` (modules unset, `failed` in it on the new side, both managers served by a fake at count 0): 1,588 / 1,648 / 1,644 → 1,660 / 1,660 / 1,656 KB (+72, +12, +12), 6 threads either way, two more sockets (the units tap's pair); no session link and no thread added (the session link was already the portal's, mode `auto`). Binary, stripped, bytes: daemon 7,390,128 → 7,435,184 (+44 KiB), `alpheus-launch` unchanged, the control center 1,627,064 → 1,995,776 (+360 KiB: see the note below the table). Measured the base just before this delivery in a throwaway worktree with its own target directory, 3 runs each, back to back |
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
| The wallpaper drawn against swaybg, the real build (a8445e1d against main 87a97c10, swaybg 1.2.2, 1920 x 1080, a generated 4K image, 3 runs, mean) | Stack PSS, drawn against main + swaybg: X230t PNG 10,986 against 14,122 KB (−3,136), JPEG 11,131 against 14,380 (−3,249); P16 PNG 10,477 against 13,689 (−3,212), JPEG 10,458 against 14,102 (−3,644). The feature's own cost over the same build without `[wallpaper]`: +230 to +375 KB PSS, +90 to +184 KB anonymous. CPU to set, drawn against swaybg's whole run: X230t PNG 170 against 190 ms, JPEG 110 against 87 ms; P16 PNG 87 against 133 ms, JPEG 37 against 37 ms | [features/wallpaper.md](features/wallpaper.md#against-swaybg); `docs/superpowers/specs/2026-12-03-wallpaper-drawn-design.md`, "The measurement that justifies it" |
| Diag tab, first render | 209–491 µs median over 20 renders (max 0.66–1.27 ms), 3 runs, 120×36, the tools made 500 ms slow: the tab renders its "reading" state at once | `first_render_medians_of_20_runs`; the Home tab's 218–300 µs on the same runs; budget 100 ms. Nothing is read while another tab shows |
| Bar bindings and module tooltips, the whole branch (`[bindings]` absent, `tooltips` at its default: on) | within noise, nothing grew: `everything` 10,205 / 10,209 / 10,209 KB on main against 10,133 / 10,137 / 10,133 on the branch (−72, −72, −76; `bar only` 8,939 / 8,939 / 8,939 → 8,923 / 8,935 / 8,931); steady state 12,097 / 12,101 / 12,093 → 11,984 / 11,957 / 11,957 KB after about 8,260 events and 5 plug cycles (startup 10,781 / 10,814 / 10,816 → 10,605 / 10,585 / 10,642). The per-task runs agreed (each within noise against 07227887, main before the branch was rebased onto 51ced748; Task 3's +60 KB of binary pages did not repeat in Task 4's or these runs). The clock's tooltip, measured in Task 4: +248 KB once at the first show (its glyphs and the popup's first pool), +16 KB while shown, anonymous memory +0…+4 KB over 20 cycles; 0 wake-ups at rest, after a tooltip too | binary 8,766,392 → 8,827,832 bytes stripped (+60 KiB: the bindings' deserialiser, checks and dispatch, the nine tooltip texts and the module hover); an empty `bindings` map (24 B) and one bool in `BarConfig`; no allocation unless a binding exists or a tooltip shows; the hover timer armed only while the pointer rests on a zone with a tooltip. `startup_pss_per_source`, `pss_under_budget_and_stable`, release, back to back against main (51ced748) built in its own worktree and target directory on pc-simu, 3 runs each side alternated, under the exclusive memory lock; `module_tooltips_free_everything_on_close` and `at_rest_no_wakeups_after_a_module_tooltip` on the branch, 3 runs (Task 4) |
| mako, replaced by the notifications above | 6.7 MB | measured on the author's session (2026-10-08, 19.5 MB RSS); alpheus takes `org.freedesktop.Notifications` as soon as mako lets it go, ≈ 6.7 MB (the module serving costs 0–4 KB here; a live figure against a headless one) won back |
| swayosd, replaced by the OSD above | 7.6 MB | PSS on the author's session (2026-10-09): GTK4, libpulse, zbus, async-std; ≈ 7.6 MB won back once `swayosd-server` is no longer started (the module at rest costs 0–96 KB here; a live figure against a headless one) |
| Swaybg, replaced by the wallpaper above | 3.5 to 4.0 MB | the prototype's own measurement against swaybg 1.2.2 (PSS at rest, P16, disposable sway; the spec's table); an estimate until the last lot of the wallpaper plan measures the real build on pc-simu and the X230t. The older 1.4 MB figure (2026-10-05) was swaybg on another session |
| cosmic-text 0.12 → 0.19 (the painter's shaping and rasterising library) | −0.5…−0.6 MB at start (`everything` −0.6 MB: 10,418 / 10,386 / 10,450 KB before, 9,786 / 9,688 / 9,934 after; `bar only` 8,975 / 8,975 / 9,014 → 8,391 / 8,300 / 8,430); the launcher open/close cycle test reads −0.6 MB closed (9,999 / 10,128 / 10,046 → 9,352 / 9,362 / 9,496 KB) and 50 cycles add the same as before (+0…+80 KB); `fallback_font_pss_cost` −0.5 MB at start, the glyph render adds the same | stripped daemon 7,869,392 → 8,156,088 bytes (+280 KiB, +3.6 %: harfrust and the 0.19 swash are bigger than rustybuzz and the 0.12 swash, and rayon left the tree); measured against the base just before (main b7e3bb0), release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source`, `fallback_font_pss_cost` and `launcher_open_close_cycles_no_growth`; default features are the same as before minus `rayon` (no thread pool is built). The pixel tests are unchanged. `small_features_cost_nothing_at_start` read PSS and failed in about 3 runs out of 10 on 0.19 (+172 KB against +64…+72 KB) because the bar's shm pool (`memfd:smithay-client-toolkit`) reads 112 KB or 220 KB at the same point, depending on whether a second frame buffer was drawn when the reading is taken (main shows the same 220 KB once in 20 readings); `Anonymous:` is 1,032…1,060 KB without the rules and 1,036…1,040 KB with them, so the bound now reads it (the configuration's real cost, ≤ 128 KB, 18 runs green) and prints PSS |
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
> Diag tab. Where it went, from the symbol sizes of two unstripped release builds of the same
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
| Control center (`alpheus`), at start | PSS 2.5–2.6 MB (2,511–2,561 KB) | `the_control_center_stays_light_through_every_tab`: the real binary in a 120 × 36 pseudo-terminal, the Home tab's first refresh drawn; the tabs' tools are fakes printing the anonymised fixtures |
| Control center, every tab visited once | PSS 2.7–2.8 MB (2,767–2,781 KB) | Tab eight times, 400 ms each: every tab's refresh asked its fakes (the test checks that the Diag tab's did) |
| Control center, after 20 more cycles through the tabs | PSS 2.8–2.9 MB (2,809–2,885 KB); anonymous 972–984 KB, against 868 KB after every tab was visited (708–712 KB at start) | 160 more tab changes; the growth bound reads anonymous memory from the after-every-tab reading: +104…+116 KB, bound +1 MB |
| Control center, peak resident size | 5.2 MB (5,292–5,304 KB `VmHWM`) | read just before `q`; the quit is clean (exit 0, the terminal restored) |
| `alpheus-launch --toggle` | PSS 597–602 KB; peak resident size 2,296 KB | `alpheus_launch_stays_light`, headless sway: sampled every 10 ms while the daemon, stopped for 300 ms, keeps the client waiting for its reply; exit 0 once continued |
| `alpheus-launch --dmenu`, 300 lines | PSS 643–648 KB; peak resident size 2,276 KB | sampled every 10 ms while it waits on the open menu; exit 1 (cancelled) once `--close` closes it |

The control center's box (`alpheus-surface`, what `alpheus` execs without a TTY), 2026-11-28, release,
three runs, `crates/alpheus-daemon/tests/center_memory.rs` (a headless sway, the same fakes):

| Part | Memory | Notes |
|---|---:|---|
| Surface, open and painted | PSS 8.9 to 9.0 MB (8,904-8,985 KB); anonymous 1,116-1,124 KB | `center_surface_pss_open_walk_close` |
| Surface, every tab visited once | PSS 9.7 to 9.8 MB (9,682-9,771 KB); anonymous 1,560 KB | Tab eight times, 400 ms each |
| Surface, after 20 more cycles | PSS 9.8 to 9.9 MB (9,794-9,903 KB); anonymous 1,672-1,692 KB (+112 to +132 KB) | 160 more tab changes; peak 13.9 MB (13,880-13,900 KB `VmHWM`) |
| Surface, wake-ups at rest | 135 to 139 in 5 s over every thread (the loop thread 50 to 54, one turn per 100 ms, plus the worker thread the terminal version shares); the terminal version 236 to 238 with its 50 ms guard thread | `voluntary_ctxt_switches` summed over `/proc/<pid>/task/*`; bounds 175 for all threads, 60 for the loop thread |

Bounds, about twice the highest figure rounded up to the megabyte: PSS 20 MB, peak 28 MB, growth over the
cycles 1 MB of anonymous memory (the terminal's); wake-ups 5 s / `TURN` + 10 % + 5 (the window's edges).
The box costs about 6 MB more than the terminal version for the window, the pool of two buffers, the
scrims and the fonts; it exists only while open (closed, the process is gone: `center_surface_leaves_nothing_after_close`).

The bounds are first bounds, about twice the highest figure rounded up to the megabyte: PSS 8 MB
and peak 11 MB for the control center (its PSS read 3.6 MB once, in an earlier run of the same
test while more builds shared the machine), PSS 2 MB and peak 5 MB for `alpheus-launch`. They
catch a doubling, not a drift; a change to these parts is still compared back to back against its
base, as for the daemon. The peak is `VmHWM` of the child's own `/proc/<pid>/status`, never
`ru_maxrss` from wait4, which carries the resident size of the forked copy of the test from
before the exec. The control center's figures include the Diag tab's journal check, which only
tries to open `/var/log/journal/*/system.journal` and reads nothing from it; no other session
state, tool or bus is touched. The test also asserts that every call the tabs made was one a
fake answers, so a changed argv cannot measure error screens.

### The polkit agent

`alpheus-polkit` (the resident) and `alpheus-polkit-prompt` (started per request, exits when the
card closes) are measured by `crates/alpheus-daemon/tests/polkit_memory.rs`, release only. The
resident runs against a private `dbus-daemon` with a fake polkitd (`tests/support/polkit.rs`) and,
for the request, a fake prompt (`exit 0`); the prompt runs on the isolated headless sway with a fake
helper script. No real polkitd, helper, password or session is touched.

```sh
nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test polkit_memory -- --ignored --test-threads=1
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
`crates/alpheus-daemon/tests/keyring_memory.rs` and `pinentry_memory.rs`, release only, on the
isolated headless sway. The keyring prompt runs against a private `dbus-daemon` with a fake gcr
client, the pinentry against a fake gpg-agent on pipes; no real keyring, gpg-agent, card or session
is touched. Each program runs in its own user namespace (`harden` makes its `smaps_rollup`
unreadable to the test otherwise).

```sh
nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test pinentry_memory --test keyring_memory -- --include-ignored --test-threads=1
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
`wtype`'s virtual keyboard but ignores its Return, Escape and BackSpace (tried with Return on its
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

### Session menu and keybindings

Measured back to back against the branch's start (687fc186, the commit just before the work;
`main` has since moved to a merge this branch does not contain), release, each build in its own
target directory, 3 runs each, 2026-11-27.

| Step | Binary (stripped `alpheus-demon`) | `pss_under_budget_and_stable` (startup / after 8,200 events) | `at_rest_no_wakeups` |
|---|---:|---|---|
| Task 1: the binds parser (Mango), linked into no path yet | 10,094,416 → 10,094,416 B (+0: the unreferenced code is dropped at link) | base 9,866–9,892 / 11,153–11,173 KB; with it 9,204–9,645 / 9,929–11,197 KB: within noise | 0 in all, 5 threads, both builds, every run |

Task 2, the Keybindings level (on pc-simu, release, base 687fc186 and the branch alternated, 3
rounds, the memory lock held exclusively through the turnstile, 2026-11-27):

| Test | Base 687fc186 | With the level |
|---|---|---|
| `tools_pss_open_and_closed` (20 cycles): PSS open over closed | +2,017…+2,049 KB | +1,997…+2,209 KB |
| same: anonymous open over closed / closed again / after 20 more | +324…+356 / +32…+144 / −36…+108 KB | +304…+516 / +44…+164 / −20…+120 KB |
| same: shm pools open over closed; threads | +1,792 KB; 5 → 5 | +1,792 KB; 5 → 5 |
| `at_rest_no_wakeups_after_a_launcher_cycle` (5 s) | 2, 2, 0 wake-ups (base runs) | 0, 0, 0; 5 threads |
| `binds_pss_open_and_closed` (new: Mango through a FakeMango, `binds_files` naming an invented 100-bind file in 5 groups, open, Esc, close, 20 cycles) | — | PSS +1,957…+1,969 KB open over closed (the box's pools, as Tools open); anonymous +280…+292 KB open, +4…+28 KB closed again, +64…+88 KB after 20 more; 3 → 3 threads |

The level's 100 bindings cost no more than the panel's home open (anonymous open +280…+292 KB
against the panel's +304…+516) and are freed with the level: closed again +4…+28 KB. The panel's
figures stay within the base's spread. The runs were serialised by the lock, but another agent's
headless session was up on the machine at the time.

Whether the +64…+88 KB after 20 more cycles is a plateau or a trend: the test now also reads the
anonymous memory after 10 of those cycles. On the branch at Task 3 (below), +48…+76 KB after 10
and +64…+72 KB after 20: a plateau, the allocator's arenas settling, not a growth per cycle.

Task 3, the level drawn in the panel's box (on pc-simu, release, base `main` 51ced748, base
Task 2 3c591747 and the branch 911af237 alternated, 3 rounds, each run holding the memory lock
exclusively through the turnstile, nothing else measured meanwhile, 2026-11-27):

| Test | Base `main` | Base Task 2 | With the drawing |
|---|---|---|---|
| `tools_pss_open_and_closed`: PSS open over closed | +2,205…+2,213 KB | +2,125…+2,229 KB | +2,033…+2,213 KB |
| same: anonymous open over closed / closed again / after 20 more | +480…+488 / +24…+56 / +100…+120 KB | +400…+504 / −76…+48 / +104…+116 KB | +308…+488 / +44…+180 / −36…+96 KB |
| same: shm pools open over closed; threads | +1,824 KB; 5 → 5 | +1,824 KB; 5 → 5 | +1,824 KB; 5 → 5 |
| `binds_pss_open_and_closed`: PSS open over closed | — | +1,973…+1,989 KB | +1,977…+1,985 KB |
| same: anonymous open over closed / closed again / after 10 more / after 20 more | — | +264…+280 / −96…−76 / — / +64…+84 KB | +268…+276 / −104…−100 / +48…+76 / +64…+72 KB; 3 → 3 threads |

Drawing the level in the panel's box costs nothing measurable: its PSS open is the box's shm pools,
as at Task 2 (where the plain list already had the panel's box), and its anonymous memory open,
closed and cycled stays within Task 2's spread. One run of the branch's `tools_pss_open_and_closed`
read +180 KB closed again; the two others +44 and +48, inside the bases' spread.

Task 4, Sway's dialect (on pc-simu, release, base Task 3 b328e3e8 and the branch d73ca9f3
alternated, 3 rounds, each run holding the memory lock exclusively through the turnstile,
2026-11-27). The memory test now runs on both dialects: `binds_pss_open_and_closed` (Mango, as
before) and `binds_pss_open_and_closed_on_sway` (the harness's sway is the compositor read, the
same 100 bindings in 5 groups written as `bindsym $mod+…` with a `set` variable). The base has no
Sway parser, so its Mango run is the comparison:

| Test | Base Task 3 (Mango) | Branch, Sway | Branch, Mango (1 run) |
|---|---|---|---|
| PSS open over closed | +1,981…+1,989 KB | +1,957…+1,997 KB | +1,977 KB |
| anonymous open over closed / closed again | +272…+280 / −100 KB | +248…+288 / −92 KB | +268 / −104 KB |
| anonymous after 10 more / after 20 more | +52…+68 / +68…+100 KB | +44…+68 / +64…+80 KB | +56 / +68 KB |
| threads | 3 → 3 | 3 → 3 | 3 → 3 |

Reading Sway's config costs what reading Mango's does: the same 100 bindings, the same bounds,
freed with the level. Sway's cold PSS reads ~50 KB above Mango's (9,201 against 9,149–9,169 KB):
the daemon's own Sway backend in place of the FakeMango client, not the parser. Mango's figures on
the branch stay within the base's.

Task 5, `alpheus-launch --binds` (on pc-simu, release, base Task 4 e144d6a0 and the branch
alternated, 3 rounds, each run holding the memory lock exclusively through the turnstile; other
agents' builds ran on the machine meanwhile: loaded machine, 2026-11-27). The new
`binds_pss_open_and_closed_by_the_verb` is `binds_pss_open_and_closed` (Mango, the same 100
bindings) with each cycle opened by `--binds` and closed by a second `--binds`, instead of
`--tools`, its letter, Esc and `--tools`. The base has no verb, so its menu run is the comparison:

| Test | Base Task 4, menu | Branch, menu | Branch, `--binds` |
|---|---|---|---|
| PSS closed (after the first cycle) / open | 10,511…10,535 / 12,496…12,520 KB | 10,423…10,535 / 12,408…12,524 KB | 10,085…10,093 / 12,897…12,901 KB |
| PSS open over closed | +1,985…+1,989 KB | +1,985…+1,989 KB | +2,808…+2,812 KB |
| anonymous open over closed / closed again | +276…+280 / −104…−84 KB | +276…+280 / −96…+16 KB | +72…+76 / +16…+28 KB |
| anonymous after 10 more / after 20 more | +52…+68 / +80…+100 KB | +48…+68 / +76…+84 KB | +24…+44 / +52…+60 KB |
| threads | 3 → 3 | 3 → 3 | 3 → 3 |

The verb costs less than the menu, not more. The box's shm pools are the same (3,904 KB mapped,
the panel's size, both ways); their PSS reads higher open through the verb (2,792 KB against
1,880 by the menu, one diagnostic run each on the branch), attributed (from that one diagnostic
run) to the box drawing fewer frames and less of the pools being shared with the compositor at
the reading. So the absolute open PSS is higher through the verb: about 12,899 KB against
12,496…12,524 KB by the menu. Without the pools, the
daemon's own memory open over closed is +56 KB through the verb against +153 KB by the menu, and
closed it stays ~430 KB lower (10,037 against 10,471 KB): a `--binds` open never draws the panel,
so the panel's warm-up is never paid. The menu path on the branch stays within the base's.

Task 6, `[power]` and user rows in the ⏻ menu (on pc-simu, release, the base is the branch's
merge-base with `main` 529a0bc6 and the branch at Task 6 alternated, 3 rounds, each run holding
the memory lock exclusively through the turnstile; other agents' work ran on the machine
meanwhile: loaded machine, 2026-11-27). The branch's `POWER_BAR` gains two `[[power.entry]]` rows
(one plain, one with `confirm`) after the default three; the base's has none (it has no
`[power]`), so the delta is the code and the two rows together:

| Test | Base 529a0bc6 | Branch, two user rows |
|---|---|---|
| PSS without the module | 8,667…8,675 KB | 8,735 KB (×3) |
| button at rest over without | +128…+136 KB | +128…+132 KB |
| menu open over at rest | +480…+496 KB | +560 KB (×3) |
| closed / after 20 more cycles, over without | +476…+556 / +484…+492 KB | +544 / +552…+556 KB |
| loop wake-ups in 10 s after the menu (a question pending at the last close) | 0, 0, 0 | 0, 0, 0 |

The ~+64 KB without the module is the whole branch's code over the base (the cheatsheet's parser
and level, Tasks 1 to 5, and this task), the same in every column. The button at rest costs what
it did. The open menu costs +64…+80 KB more, the two rows' share of a taller popup (five rows
instead of three: its shm pool and two buffers) and their labels; after the menu closed and after
20 more cycles the branch keeps +60…+72 KB more over its own baseline than the base, within the
test's bounds (closed ≤ idle + 512 KB, cycled ≤ closed + 128 KB: +8…+12 KB measured). No wake-up
at rest after the menu, as before: the rows add no timer.

What stays after the menu closes is not the rows, and not the menu's buffers: one diagnostic run
(release, Task 7's tree, the same binary started twice, with the two rows and without them, smaps
by mapping) found the same +412…+416 KB held after the close in both, all of it file-backed pages
the first open faulted in: the binary's code +256 KB, the Nerd Font +128 KB, two shared libraries
+96 KB; the popup's shm pool went back to nothing at the close, and the anonymous
memory ended at or below its at-rest level (984 → 1,080 open → 972 KB with the rows, 980 → 1,092 →
972 KB without). Pages of code are faulted in by the 64 KB around each touched page, so how many a
first open brings in follows where the code it runs lies in the binary, and the branch's binary
(Tasks 1 to 6 added code) lays it out differently from the base's: that is where the +60…+72 KB
most likely came from (an attribution from that one run, not proven), and Task 7's measurement
below, against fce652bd, shows the same +416 KB held after the close on both sides.

Task 7, digits in the ⏻ menu (on pc-simu, release, base fce652bd (Task 6) and the branch at Task 7
alternated, 3 rounds, `power_menu_pss_idle_open_and_closed --exact`, each run holding the memory
lock exclusively through the turnstile; other agents' work ran on the machine before and between
the runs: loaded machine, 2026-11-27). Both sides draw the same `POWER_BAR` (the default three rows
and two `[[power.entry]]` rows); the branch's menu is 21 cells wide instead of 16 (the longest
text, "⏻ Power off? ⏎", plus the digit's gap and capsule) and carries five capsules:

| Test | Base fce652bd | Branch, Task 7 |
|---|---|---|
| PSS without the module | 8,731 KB (×3) | 8,739…8,759 KB |
| with the button at rest | 8,859 KB (×3) | 8,867 KB (×3) |
| menu open over at rest | +572 KB (×3) | +582 KB (×3) |
| closed over at rest | +416 KB (×3) | +416 KB (×3) |
| after 20 more cycles, over closed | +8 KB (×3) | +12 KB (×3) |

The digits' code is +8 KB at rest, in every column. The open menu costs +10 KB more: the wider
popup's buffers (five more cells per row) and the five capsule shapes, gone with the popup. Closed,
the menu holds exactly what the base's does (+416 KB over rest, the first open's code and font
pages); 20 more cycles keep +12 KB against +8 KB, within the test's bound (+128 KB) and one page
of noise. No timer is added: the digits act inside `key`.

Task 8, the countdown in the ⏻ menu (on pc-simu, release, base 67dbd98f (the branch just before
Task 8: Task 7 with the owner's decisions 11 and 12) and the branch at Task 8 alternated, 3 rounds,
`power_menu_pss_idle_open_and_closed --exact`, each run holding the memory lock exclusively through
the turnstile; the machine was quiet, load average 0.0 to 0.1 through the rounds, 2026-11-27). Both
sides draw the same `POWER_BAR`, without a countdown, so this measures the code:

| Test | Base 67dbd98f | Branch, Task 8 |
|---|---|---|
| PSS without the module | 8,739 KB (×3) | 8,735 KB (×3) |
| with the button at rest | 8,863…8,867 KB | 8,927 KB (×3) |
| menu open | 9,433…9,437 KB | 9,433 KB (×3) |
| closed / after 20 more cycles | 9,279…9,283 / 9,291…9,295 KB | 9,279 / 9,286…9,291 KB |

Open, closed and after the cycles the branch is where the base is, to the page. At rest with the
button it reads +60…+64 KB, the same in all three runs, and the open menu costs that much less over
it, so the open total is unchanged: attributed (not traced) to which code pages the first paint of
the button faults in (64 KB fault-around) in a binary whose layout the countdown's code moved, as
in Task 6; the menu's first open faults them in on both sides.

The countdown's own figures, on the branch only (`POWER_COUNTDOWN_BAR`: 5 s for the rows that ask
and of its own for "Row one"; 3 runs each):

| Test | Runs |
|---|---|
| loop-thread wake-ups over a 5 s countdown left to run (`power_countdown_wakes_once_a_second`) | 11, 11, 11 |
| the same with the timer armed every 100 ms (the mutation, one run) | 56 |
| loop / whole-daemon wake-ups in 10 s after a question and a countdown cancelled by Esc (`at_rest_no_wakeups_after_the_power_menu`) | 0 / 0, 0 / 0, 0 / 0 |

The plan's bound was 6 wake-ups over the countdown (one a second); each second wakes the loop
twice, its tick and the compositor's reply to the repaint the tick asks (attributed, not traced:
the buffer release), so the test's bound is 12. The timer exists only while the countdown runs:
none at rest after it was cancelled.

Close-out, the whole branch against its merge-base with `main` (on pc-simu, release, base
529a0bc6 in its own worktree and target directory and the branch at a0a40b5b alternated, 3 rounds,
`--exact` over the five tests below, each run holding the memory lock exclusively through the
turnstile; the machine was quiet, load average 0.1 to 0.3 through the rounds (1.5 at the first
run's start, as the base's build ended), 2026-11-27). Stripped `alpheus-demon` 8,807,352 →
8,938,424 B (+128 KiB, the cheatsheet's parsers and level and the power menu's rows, digits and
countdown). The branch's `POWER_BAR` has its two `[[power.entry]]` rows, the base's none.

| Test | Base 529a0bc6 | Branch |
|---|---|---|
| `pss_under_budget_and_stable`: startup / after ~8,270 events | 10,800…10,804 / 12,096…12,108 KB | 10,852…10,893 / 12,160…12,210 KB |
| `at_rest_no_wakeups` (5 s) | 0, 2, 0; 5 threads | 0, 0, 0; 5 threads |
| `tools_pss_open_and_closed`: cold / open over closed / closed again / after 20 more | 9,660…9,724 / +2,098…+2,206 / 10,547…10,671 / 10,659…10,725 KB | 9,756…9,780 / +2,202…+2,226 / 10,663…10,675 / 10,763…10,829 KB |
| same: anonymous open over closed / closed again / after 20 more | +372…+480 / +48…+144 / +0…+100 KB | +476…+500 / +36…+64 / +80…+100 KB |
| same: shm pools open over closed; threads | +1,824 KB; 5 → 5 | +1,824 KB; 5 → 5 |
| `binds_pss_open_and_closed`: PSS open over closed | — | +1,964…+1,980 KB |
| same: anonymous open over closed / closed again / after 10 more / after 20 more | — | +256…+272 / −88…−80 / +48…+52 / +72…+84 KB; 3 → 3 threads |
| `power_menu_pss_idle_open_and_closed`: without the module / button at rest | 8,641 (×3) / 8,769 KB (×3) | 8,697 (×3) / 8,889 KB (×3) |
| same: open / closed / after 20 more cycles | 9,261…9,265 / 9,113…9,117 / 9,125…9,129 KB | 9,395…9,407 / 9,241…9,245 / 9,253…9,257 KB |

The branch costs +48…+114 KB of total PSS at start and after the event load, about the +56 KB that
every test reads before any of the new features is used: its larger binary's pages. The command
panel opens and closes as it did, its anonymous memory within the base's spread. The cheatsheet's
100 bindings cost +256…+272 KB of anonymous memory while shown and are freed with the level, the
rest of its open PSS being the box's pools, as at Tasks 2 to 5. The power button at rest reads
+64 KB more than the base over the +56 KB, as at Task 8 (attributed to which code pages its first
paint faults in); the open menu, with two rows more than the base's, +10…+26 KB more over the
button; closed and cycled, the branch keeps +4…+12 KB more over rest than the base, within the test's
bounds. No wake-up at rest on the branch in any run.

## The surface plan, Task 1: the bar font and the launcher's terminals read in `alpheus-common`

`main` 38b79019 in its own worktree and target directory against the branch, alternated, 3 rounds,
release, `--include-ignored --test-threads=1`, each run under the memory lock, pc-simu, 2026-11-28.
`FontConfig` moves to `alpheus-common` (the daemon re-exports it) and the launcher's `terminal` and
`terminal_hold` defaults come from `Terminals::default()`: no new code runs in the daemon at start.

| Test | Base 38b79019 | Branch |
|---|---|---|
| daemon `startup_pss_per_source`: bar only / everything / + wallpaper | 9,213 (×3) / 10,404…10,412 / 10,443…10,455 KB | 9,213 (×3) / 10,408 (×3) / 10,443…10,447 KB |
| same, anonymous: bar only / everything | 1,008 / 1,144 KB (×3) | 1,008 / 1,144 KB (×3) |
| control center `the_control_center_stays_light_through_every_tab`: start / every tab / after 20 more cycles | 3,530…3,534 / 3,754 / 3,850…3,854 KB | 3,534 / 3,754 / 3,858…3,866 KB |
| same, anonymous: start / tabs / cycles; peak RSS | 708…712 / 868 / 964…968 KB; 5,432…5,436 KB | 712 / 868 / 968…980 KB; 5,440…5,448 KB |

The daemon reads the same to within the run-to-run noise of its per-source figures. The control
center's two start and tab figures are equal; the figure after 20 cycles reads +4…+12 KB, inside the
spread the test already shows between rounds (the base alone spans 4 KB), with no new code on that path.

## The surface plan, Task 2: the control center's state and drawing in `alpheus-center`

Same method as Task 1 (3 rounds alternated, release, memory lock, pc-simu, 2026-11-28), the test
`the_control_center_stays_light_through_every_tab` only. The program is the same code behind a crate
boundary; the stripped binary is the same size (2,061,312 B on both sides).

| Control center | Base 38b79019 | Branch |
|---|---|---|
| PSS: start / every tab / after 20 more cycles | 3,530…3,534 / 3,754…3,758 / 3,850…3,858 KB | 3,534 (×3) / 3,818…3,822 / 3,914…3,922 KB |
| anonymous: start / tabs / cycles | 708…712 / 868…872 / 964…972 KB | 712 / 868…872 / 964…972 KB |
| peak RSS | 5,432…5,440 KB | 5,496…5,504 KB |

Not equal, against what a pure move predicts: from the first tab visits the branch reads +64 KB of
PSS (constant over the three rounds, start equal), and its anonymous memory is
the same, so the difference is file-backed: the executable's pages that the tabs fault in (the
crate split changes the symbol hashes and the code layout; the binary's size is unchanged). It stays
inside the test's bounds and is not a leak (the cycles add the same ~100 KB on both sides).

## The surface plan, Task 3: fonts, glyphs and pixel primitives in `alpheus-paint`

The same code behind a crate boundary (pc-simu, release, `nice -n 19`, memory lock, 2026-11-28),
base 38b79019 against the branch, alternated: round 1 is the whole `memory` suite (111 tests, all
pass on both sides, 2,636 s and 2,639 s); rounds 2 and 3 are the 11 tests that read start-up and
per-style PSS (`pss_under_budget_and_stable`, `default_bar_at_start`, `startup_pss_per_style`,
`startup_pss_per_backend`, `fallback_font_pss_cost`, `launcher_open_close_cycles_no_growth`,
`popups_free_everything_on_close`, `style_switches_no_growth`, `theme_reloads_no_growth`,
`startup_pss_with_the_tray_under_15_mb`, `osd_pss_idle_shown_and_gone`), again 3 rounds a side.
The stripped `alpheus-demon` grows from 9,057,208 B to 9,077,688 B (+20,480 B, +0.23%).

| Daemon | Base 38b79019 | Branch |
|---|---|---|
| default bar at start: PSS / anonymous | 10,122…10,126 / 1,152…1,156 KB | 10,274…10,278 / 1,160…1,164 KB |
| start-up PSS per style, flat / floating | 10,344 / 10,460…10,464 KB | 10,488…10,492 / 10,608…10,704 KB |
| start-up PSS per backend, Sway | 10,524…10,536 KB | 10,684…10,688 KB |
| every module, 10 tray items | 10,606…10,610 KB (10,770 once) | 10,750…10,758 KB |
| style switches: warm-up / after 48 more | 9,689 / 9,705 KB (×3) | 9,773 / 9,789 KB (×3) |
| theme reloads: warm-up / after 50 more | 9,717 / 9,721 KB (×3) | 9,801…9,813 / 9,805…9,813 KB |
| launcher closed / after 50 cycles | 10,004 / 10,817…10,829 KB | 10,148…10,152 / 11,025…11,053 KB |

Not within noise, against what a boundary that costs nothing predicts: the branch reads +144…+152 KB
of PSS from the start (constant over the rounds, on every scenario), anonymous memory +4…+8 KB, and
what grows under every other test is the same offset: the growth within a test (style switches
+16 KB, theme reloads +4 KB, the launcher's 50 cycles) is equal on both sides. As in Task 2 the
difference is file-backed and sits in the executable's own code pages, the split having changed the
code layout under full LTO. Read by mapping (`default_bar_at_start` prints the PSS by mapping name;
the base's daemon run under `ALPHEUS_DEMON_UNDER_TEST` on the same harness, one run each, 2026-11-28),
the whole +152 KB is accounted for:

| Mapping (PSS) | Base 38b79019 | Branch | Delta |
|---|---|---|---|
| `alpheus-demon` r-xp (code) | 6,092 KB | 6,300 KB | +208 KB |
| `alpheus-demon` r--p (read-only data) | 1,280 KB | 1,220 KB | −60 KB |
| `alpheus-demon` rw-p | 4 KB | 4 KB | 0 |
| `[stack]` | 188 KB | 192 KB | +4 KB |
| `[heap]` / other anon / the shm pool | 420 / 184 / 220 KB | 420 / 184 / 220 KB | 0 |
| the three font files (Bold, Regular, DejaVu) | 304 / 556 / 188 KB | 304 / 556 / 188 KB | 0 |
| libc, libm, libdbus, ld.so and the other 20 mappings | identical | identical | 0 |
| total over all 32 mappings | 10,125 KB | 10,277 KB | +152 KB |

No font, library, heap or pool changes: the binary's code pages read +208 KB and its read-only data
−60 KB (the kernel maps 64 KB of the file around each fault, so which pages the start-up touches
follows where the code lies), +4 KB of stack. (An earlier reading here put `binary` at +16 KB at
rest; that figure did not match the total and is withdrawn.) It is 1.5% of the start-up figure,
10.3 MB against the 15 MB budget, and no leak.

## The surface plan, Task 4: the launcher's overlay pieces in `alpheus-paint`

Same method (pc-simu, release, `nice -n 19`, memory lock, 2026-11-28, base 38b79019 against the
branch, 3 rounds alternated). The whole `launch_memory` suite (2 tests: `alpheus-launch`, which
this change does not touch) and the daemon's launcher tests of the `memory` suite
(`launcher_*`, `at_rest_no_wakeups_after_a_launcher_cycle`, `binds_pss_*`,
`default_bar_at_start`, `pss_under_budget_and_stable`); all pass on both sides. The stripped
`alpheus-demon` is 9,057,208 B on the base and 9,077,688 B on the branch, the same size as after Task 3
(the overlay pieces add nothing measurable); `alpheus-launch` 406,288 → 410,384 B comes from Task 1's
config move into `alpheus-common`, not from this task.

| | Base 38b79019 | Branch |
|---|---|---|
| `alpheus-launch` `--toggle` / `--dmenu` (300 lines): PSS; peak RSS | 804 / 843 KB; 2,312 / 2,296 KB (×3) | 804 / 843 KB; 2,312 / 2,296 KB (×3) |
| default bar at start: PSS / anonymous | 10,126…10,130 / 1,156…1,160 KB | 10,274…10,278 / 1,156…1,160 KB |
| launcher closed / open | 9,996…10,004 / +1,755…+1,839 KB | 10,148…10,156 / +1,883…+1,891 KB |
| launcher after one cycle / after 50 more | 10,729…10,797 / 10,817…10,825 KB | 10,913…10,945 / 11,033…11,145 KB |
| binds, anonymous after 10 more cycles | 1,292…1,304 KB | 1,280…1,296 KB |
| open latency, median | 1,254…1,315 µs | 1,176…1,224 µs |

The launcher's stable figures sit at the same +144…+152 KB offset as Task 3 (file-backed pages of
the executable, whose layout the crate split changed); what a cycle adds is not higher in kind: the
anonymous memory after 10 more cycles is equal, the open cost reads +50…+100 KB inside the
spread the base shows between rounds, and the growth over 50 cycles is noisy on both sides (base
+20…+96 KB, branch +120…+200 KB in this round, −8…+132 KB in the Task 3 round), under the test's bound.
The `alpheus-launch` figures are identical to the byte.

## The surface plan, Task 5: the RGB cell painter in `alpheus-paint`

Same method (pc-simu, release, `nice -n 19`, memory lock, 2026-11-28, base 38b79019 against the
branch, 3 rounds alternated), the daemon's `default_bar_at_start` and `pss_under_budget_and_stable`
of the `memory` suite (run by exact name; both pass on both sides). `paint_cell` is not called by
the daemon: it is dead code there. The stripped `alpheus-demon` is 9,057,208 B on the base and
9,077,688 B on the branch, byte for byte what it was after Task 4: the painter adds nothing to it.

| | Base 38b79019 | Branch |
|---|---|---|
| default bar at start: PSS / anonymous | 10,110…10,114 / 1,152…1,156 KB | 10,278…10,282 / 1,160…1,164 KB |
| default bar at start, no session bus | 9,915 KB (run 1) | 10,071 KB (run 1) |
| `pss_under_budget_and_stable`: at startup / after warm-up | 10,864…10,868 / 11,928…12,212 KB | 11,012…11,028 / 12,284…12,316 KB |

The +168 KB at start is the offset of Tasks 3 and 4 (file-backed pages of the executable, whose
layout the crate split moved); the anonymous memory reads +8 KB, inside the spread of the base.

## The surface plan, Task 6: colours and modifiers resolved to RGB

The control center's `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`,
memory lock, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch). The binary now
links `alpheus-paint` and the colour resolution; the terminal path does not call them.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,526…3,530 / 3,750 / 3,850…3,858 KB | 3,534 / 3,754…3,758 / 3,850…3,866 KB |
| anonymous at start / tabs / cycles | 708…712 / 868 / 968…976 KB | 712 / 868…872 / 964…980 KB |
| peak RSS | 5,432…5,440 KB | 5,432…5,448 KB |

+4…8 KB of PSS, the new code's file-backed pages; the anonymous memory is equal within the spread.

## The surface plan, Task 7: the surface's backend and box geometry

Same test and method as Task 6 (`the_control_center_stays_light_through_every_tab`, release,
`nice -n 19`, memory lock, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch).
The backend, the box geometry and the buffer painter are linked into the binary; the terminal path
does not call them, so this is the cost of carrying them. The surface's own figure comes with its
memory test.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,530 / 3,750 / 3,846…3,854 KB | 3,530…3,534 / 3,754 / 3,854…3,858 KB |
| anonymous at start / tabs / cycles | 712 / 868 / 964…972 KB | 708…712 / 868 / 968…972 KB |
| peak RSS | 5,428…5,436 KB | 5,436…5,440 KB |

+0…4 KB of PSS at start and after the tabs, +4…8 KB peak: inside the rounds' own spread.

## The surface plan, Task 8: which version runs

`the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock, pc-simu,
2026-11-28, 3 rounds alternated, base 38b79019 against the branch). `main` now asks `isatty` twice
and `libc` becomes a regular dependency of the binary (it was already in the tree); the test runs
the binary in a pseudo-terminal, so it takes the terminal path.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,509 (×3) / 3,729…3,733 / 3,829…3,833 KB | 3,517…3,521 / 3,741…3,745 / 3,833…3,845 KB |
| anonymous at start / tabs / cycles | 712 / 868…872 / 968…972 KB | 712…716 / 872…876 / 964…976 KB |
| peak RSS | 5,432…5,436 KB | 5,436…5,448 KB |

+8…12 KB of PSS at start and after the tabs, +0…12 KB after the cycles, anonymous memory equal
within the spread: the new code's file-backed pages.

## The surface plan, Task 9: Wayland keys and pointer as crossterm events

`the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock, pc-simu,
2026-11-28, 3 rounds alternated, base 38b79019 against the branch). `alpheus` now links `xkeysym`
(already in the lock through smithay-client-toolkit) for the key table; the terminal path does not
call it.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,509 (×3) / 3,729…3,733 / 3,833…3,837 KB | 3,517…3,521 / 3,741…3,745 / 3,837…3,849 KB |
| anonymous at start / tabs / cycles | 712 / 868…872 / 972…976 KB | 712…716 / 872…876 / 968…980 KB |
| peak RSS | 5,436…5,440 KB | 5,440…5,452 KB |

+8…12 KB of PSS at start and after the tabs, +4…12 KB after the cycles; the anonymous memory is
equal within the spread (file-backed pages of the new code, as for Task 8).

## The surface plan, Task 10: one surface at a time

`the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock, pc-simu,
2026-11-28, 3 rounds alternated, base 38b79019 against the branch). The single-instance module
(request lines, `flock`, a Unix listener) is linked into the binary; the terminal version takes no
part in it and never calls it.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,509 (×3) / 3,729 (×3) / 3,821…3,833 KB | 3,581…3,585 / 3,741…3,745 / 3,845…3,849 KB |
| anonymous at start / tabs / cycles | 712 / 868 / 960…972 KB | 712…716 / 872…876 / 976…980 KB |
| peak RSS | 5,424…5,436 KB | 5,448…5,452 KB |

PSS at start reads +72…76 KB (constant over the three rounds) while the anonymous memory is equal
within the spread (+0…4 KB): a shift in the executable's file-backed pages, as after the crate split
(Tasks 2 to 4), and the figure is back to +12…16 KB once the tabs have been visited. Nothing the
terminal path runs reads the new code.

## The surface plan, Task 11 and 11b: the window and the loop, in its own program

History: Task 11 (f6f87103) linked the Wayland half into `alpheus`. The terminal version, which
never runs it, then cost +0.94 MB of PSS at start (4,439…4,443 KB against 3,505…3,509 KB) and +1.0 MB
after the tabs, its binary went from 2.06 MB to 4.86 MB, and `libxkbcommon.so.0` was loaded at start by
the dynamic linker. The owner chose two programs (2026-11-28): the surface is `alpheus-surface`,
its own package, which `alpheus` execs without a TTY. A package and not a second binary of `alpheus`,
because the dependencies of a package are those of all its binaries and `boundaries.rs` reads them from
`Cargo.lock`.

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory
lock, pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch after Task 11b):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,526…3,530 / 3,750 (×3) / 3,838…3,854 KB | 3,598…3,602 / 3,822…3,826 / 3,918…3,922 KB |
| anonymous at start / tabs / cycles | 708…712 / 868 (×3) / 956…972 KB | 708…712 / 868…872 / 964…968 KB |
| peak RSS | 5,420…5,436 KB | 5,500…5,504 KB |

+72 KB at start and after the tabs, the level of Task 10 (the single-instance module is no longer in
`alpheus`: this is the shift of file-backed pages that Tasks 2 to 4 and 10 already show, with the
anonymous memory equal within the spread). `readelf -d`: `alpheus` needs `libgcc_s`, `libm`, `libc`
only, as the base does; no `libxkbcommon`. Binary sizes (release): base 2,061,312 B, `alpheus`
2,065,408 B, `alpheus-surface` 4,862,984 B (needs `libxkbcommon.so.0` too).

The surface, by hand (the headless sway of `tests/center_surface.rs` through `alpheus` and its exec,
release builds, 3 runs, the PID of the started `alpheus` read: it is the surface's; Task 15 automates
this): open and painted, then every tab visited with the keys and back to Home.

| | PSS | anonymous | peak RSS |
|---|---|---|---|
| open and painted | 9,326…9,334 KB | 1,116…1,124 KB | 13,084…13,092 KB |
| every tab visited | 10,164…10,208 KB | 1,612…1,656 KB | 14,168…14,260 KB |

Task 11's figures for the same walk (surface linked into `alpheus`) were 9,266…9,270 KB open and
9,984…10,044 KB after the tabs, so the exec costs nothing measurable beyond run-to-run spread
(+60 KB open, +120…200 KB after the tabs, from a slightly different tab walk). Within the startup (15 MB) and
steady (30 MB) budgets of a part that is not resident; the process is gone after the close.

## The surface plan, Task 12: the instance in the loop

The socket is a calloop source of the surface's loop (a duplicate of the listener, level-triggered),
and a request is answered after the dispatch it woke: no thread, no timer.

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock,
pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,530 / 3,750 / 3,846…3,854 KB | 3,602 / 3,822 / 3,918…3,934 KB |
| anonymous at start / tabs / cycles | 712 / 868 / 964…972 KB | 712 / 868 / 964…980 KB |
| peak RSS | 5,428…5,436 KB | 5,500…5,516 KB |

The same +72 KB of file-backed pages as after Task 11b: the terminal version does not run the surface.

The surface, by hand (as in Task 11b: headless sway, release builds, 3 runs, the PID of the started
`alpheus`): open and painted 9,168…9,172 KB PSS (anonymous 1,116…1,120 KB), every tab visited
9,902…10,038 KB (anonymous 1,508…1,644 KB), peak RSS 13,900…14,604 KB. Task 11b's figures were
9,326…9,334 and 10,164…10,208 KB: the socket source costs nothing measurable.

## The surface plan, Task 13: tools that need a terminal

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock,
pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,526…3,530 / 3,750 / 3,850 KB | 3,602 / 3,822…3,826 / 3,918…3,926 KB |
| anonymous at start / tabs / cycles | 708…712 / 868 / 968 KB | 712 / 868…872 / 964…972 KB |
| peak RSS | 5,432 KB | 5,500…5,508 KB |

Unchanged since Task 11b (+72 KB of file-backed pages, anonymous memory equal): the hand-over lives in
`alpheus-surface`; `alpheus-center` gained a default method and a function the terminal never calls.

The surface, by hand (headless sway, release builds, 3 runs, the PID of the started `alpheus`; `fake-term`
as the terminal): open and painted 9,040…9,044 KB PSS, every tab visited 9,862…9,866 KB, then with a
tool running and the box hidden **8,142…8,146 KB** (anonymous 1,596…1,600 KB: the window, the scrims and
the pool are gone, the app and the fonts stay), then with the terminal ended and the box back
**10,568 KB** (anonymous 1,456 KB, peak RSS 13,828…14,400 KB). Hiding releases about 1.7 MB; the box
made again is about 0.7 MB above its first one (the allocator keeps what the first walk grew). All
three under the startup (15 MB) and steady (30 MB) budgets of a part that is not resident.

Fix round 1 of Tasks 12 and 13 (hidden loop without timer, signals on a signalfd, terminal released
on close), same walk, 3 runs: open 8,988 KB PSS, every tab visited 9,714…9,902 KB, tool running with
the box hidden **8,074…8,114 KB** (anonymous 1,584…1,624 KB), box back 10,480…10,560 KB. The hidden
figure is unchanged within the spread (8,142…8,146 KB before); what changes is that the hidden loop
no longer wakes ten times a second nor runs the tab's reads (not measurable in PSS).

## The surface plan, Task 14: the bar and the Tools menu open the surface

Daemon, `startup_pss_per_source` (release, `nice -n 19`, memory lock, pc-simu, 2026-11-28, 3 rounds
alternated, base 38b79019 against the branch). A default string (`[actions] open_tab`) and the preset's
argv changed; nothing resident did:

| | Base 38b79019 | Branch |
|---|---|---|
| PSS, bar only | 9,209…9,213 KB | 9,301 KB |
| PSS, everything | 10,404…10,408 KB | 10,560 KB |
| anonymous, bar only / everything | 1,004…1,008 / 1,140…1,144 KB | 1,012 / 1,148 KB |

The anonymous memory is equal within 8 KB. The 90 to 150 KB of PSS is file-backed: the branch's daemon
binary carries the plan's earlier moves (`alpheus-common`, `alpheus-paint`), and this task adds only a
changed default string and one `Ok(Some(..))` in place of a call, so it is code layout, not a heap or a thread. The terminal version and the surface are not touched by this commit.

## The surface plan, Task 15: memory and wake-ups of the surface

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock,
pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start | 3,121…3,279 KB | 3,197…3,351 KB |
| PSS every tab visited / after 20 more cycles | 3,345…3,503 / 3,441…3,607 KB | 3,417…3,571 / 3,521…3,667 KB |
| anonymous at start / tabs / cycles | 716…720 / 876…880 / 972…984 KB | 720 / 876…880 / 972…984 KB |
| peak RSS | 5,436…5,448 KB | 5,508…5,520 KB |

The anonymous memory is equal. The PSS deltas (+76, -82, +76 KB at start, the sign changing between
rounds) are inside the run-to-run spread of one build, which is about 150 KB. The earlier +72 KB is
code layout, not code: `size` of the two `alpheus` binaries reads text 2,015,795 B (base) against
2,016,114 B (branch), +319 B (+0.02 %), and the files differ by one page (2,061,312 against 2,065,408 B);
the surface is a separate program and the terminal gained nothing but a `fn`'s worth of code. The peak
is +60 to +80 KB, the same layout.

Surface: see "Parts that are not resident". Wake-ups at rest over 5 s, every thread: surface 135 to 139 (loop thread 50 to 54),
terminal 236 to 238 (bounds 175 and, for the loop thread, 60).

Daemon, full memory suite, one run each (44 minutes a run; the three-run rule is kept for the
Task 14 figures above and for the cheap suites): base 111 passed; branch 110 passed and
`at_rest_no_wakeups_after_the_resources_popup` failing with one loop-thread wake-up in 10 s. Rerun
alone five times each on the branch and on the base: the branch passed 4 of 5 (a first, separate series
of three failed twice), the base passed 4 of 5 and failed once with the same single wake-up. The same
flake on the base, a late event after the popup's third close, not a cost of this branch; the daemon
figures at rest are otherwise equal (loop-thread wake-ups 0 in every other rest test).

## The lightening pass

Goal: less code, smaller files, more useful tests, no visible change (`docs/superpowers/plans/2026-11-30-lighten.md`).
Every batch is measured against the base below: `main` at `08df73e5`, release memory suites, three
runs each, KB. The full tables are in `docs/superpowers/audits/2026-11-30-lighten-inventory.md`
("Figures", section 5). A pure move or split changes no binary and is measured once per batch.

| Measure | Base (runs 1 / 2 / 3) |
|---|---|
| Daemon startup PSS (`pss_under_budget_and_stable`) | 10 941 / 10 957 / 10 957 |
| Daemon startup `Pss_File` | 8 749 / 8 749 / 8 749 |
| Daemon steady PSS | 12 275 / 12 253 / 12 242 |
| Daemon steady `Pss_File` | 9 239 / 9 197 / 9 198 |
| Daemon startup `Pss_Anon` | 1 200 / 1 216 / 1 216 |
| Daemon steady `Pss_Anon` | 2 044 / 2 064 / 2 052 |
| Daemon with 10 tray items, startup PSS | 10 627 / 10 631 / 10 631 |
| `alpheus` TUI, PSS start / every tab / after 20 cycles | 3 576 / 3 732 / 3 840 (run 1) |
| `alpheus-launch`, `--toggle` / `--dmenu` 300 lines | 802 / 841 |
| `alpheus-surface`, PSS open / every tab / after 20 cycles | 9 084 / 9 870 / 9 946 (run 1) |

### Lot 3: inline tests moved out, the launch client's tests tabled

Twelve inline `mod tests` bodies moved to sibling `tests.rs` files and thirteen near-identical
`alpheus-launch` client tests became four table tests: no production line changed. Measured on pc-simu
against `main` at `08df73e5` (release, each in its own target directory, one run of the memory suite
each, not three: a run takes 44 minutes).

| Measure | `main` 08df73e5 | Lot 3 |
|---|---|---|
| Stripped bytes: `alpheus-demon` / `alpheus` / `alpheus-surface` | 9 077 688 / 2 065 408 / 4 891 656 | 9 077 688 / 2 065 408 / 4 891 656 (identical) |
| Stripped bytes: `alpheus-launch` | 410 384 | 406 288 (-4 096, one page) |
| Default bar at start, PSS / `Pss_Anon` (KB) | 10 131 / 1 164 | 10 126 / 1 160 |
| Startup PSS, every module (KB) | 10 324 | 10 332 |
| Steady PSS after 8 300 events (KB) | 12 132 | 12 136 |
| Wake-ups at rest under Sway (5 s) | 0 | 0 |

Figures are within the run-to-run noise. The one-page drop of `alpheus-launch` is not explained: no
release code of `alpheus-launch` or `alpheus-common` changed (only `#[cfg(test)]` bodies moved), so it is
read as section padding, not as a gain. In the memory suite, the base itself failed three tests in one run
(`at_rest_no_wakeups_after_the_resources_popup`, `power_menu_pss_idle_open_and_closed`,
`privacy_camera_pss_and_rest`) and the lot two (`privacy_camera_pss_and_rest`,
`shield_pss_detail_open_and_closed`); rerun alone three times, `shield_pss_detail_open_and_closed` passes on both and `privacy_camera_pss_and_rest` is flaky on both (the base fails it too), so none is a regression.

### Lot 4: test-only accessors and a dead name removed, one compositor name table, test tables

Seven small production deletions (`LOGIN1`, five test-only accessors and a wrapper), one name table for
the four compositors, and the tests merged into tables (segments, layout, `sources/dbus`, one painter
test counting instead of timing). Production: +32 −63 lines; the whole lot: +401 −525 across `alpheus-common`
(+26 −0), `alpheus-center` (+18 −22) and `alpheus-daemon` (+351 −501). Measured on pc-simu against
`main` at `08df73e5` (release, each in its own target directory, one run of the memory suite each, not
three: a run takes 44 minutes).

| Measure | `main` 08df73e5 | Lot 4 |
|---|---|---|
| Stripped bytes: `alpheus-demon` / `alpheus` / `alpheus-surface` / `alpheus-launch` | 9 077 688 / 2 065 408 / 4 891 656 / 410 384 | same stripped size on the four |
| Default bar at start, PSS / `Pss_Anon` (KB) | 10 110 / 1 164 | 10 113 / 1 164 |
| Default bar, no session bus, PSS / `Pss_Anon` (KB) | 9 899 / 1 140 | 9 902 / 1 140 |
| Startup PSS, every module (KB) | 10 301 | 10 309 |
| Steady PSS after 8 300 events (KB) | 12 094 | 12 116 |
| `alpheus-surface` PSS, open / every tab / after 20 cycles (KB) | 8 889 / 9 666 / 9 801 | 8 887 / 9 634 / 9 857 |
| Wake-ups at rest under Sway (5 s) / control center, surface and terminal (5 s) | 0 / 139 and 239 | 0 / 139 and 239 |

The four binaries have the base's stripped size (the deletions and the name table are
smaller than a page, and Lot 3's one-page drop of `alpheus-launch` does not show against `main`'s
build here), so every figure is within the run-to-run noise: no new thread, timer or wake-up, and
`Pss_Anon` is equal where it is read on both sides. `at_rest_no_wakeups_after_the_resources_popup`
failed once on the branch (one loop-thread wake-up in 10 s); rerun alone three times it passed three
times on the branch, and the base failed it once in its own three reruns: the same flake as in Lot 3's
and the first batch's notes, not a cost of this lot.

### Lot 5: the tray watcher by hand, `bar.toml` read key by key, `config.rs` split

`dbus-crossroads` removed (Task 14), `Raw` read one key at a time from `toml::de::DeTable` (Task 15),
`config.rs` split into six section files and its tests merged into tables (Task 16, moves and test
tables: no release line changed). Measured on pc-simu against `main` at `08df73e5` (release, each in its
own target directory, one run of the memory suite each, not three: a run takes 44 minutes). Stripped
`alpheus-demon` step by step: `main` 9 077 688, after Task 14 8 557 496 (−520 192), after Task 15
8 528 824 (−28 672), after Task 16 8 516 536 (−12 288: the split moves code between modules, which
shifts what the linker keeps together; the memory suite's own build of the branch measured 8 520 632).

| Measure | `main` 08df73e5 | Lot 5 |
|---|---|---|
| Stripped bytes: `alpheus-demon` | 9 077 688 | 8 516 536 (−561 152, −548 KiB) |
| Stripped bytes: `alpheus` / `alpheus-surface` / `alpheus-launch` | 2 065 408 / 4 891 656 / 410 384 | unchanged |
| Default bar at start, PSS / `Pss_Anon` (KB) | 10 100 / 1 164 | 9 860 / 1 136 |
| Default bar, no session bus, PSS / `Pss_Anon` (KB) | 9 885 / 1 136 | 9 728 / 1 128 |
| Startup PSS / `Pss_Anon`, every module (KB) | 10 289 / 1 148 | 10 125 / 1 132 |
| Startup PSS, every module, 10 tray items, 3 outputs (KB) | 10 516 | 10 340 |
| Startup, warm-up, steady PSS after ~8 300 events (KB) | 10 804 / 11 800 / 12 064 | 10 632 / 11 636 / 11 916 |
| Wake-ups at rest under Sway (5 s), whole daemon | 0 | 0 |

`Pss_Anon` and PSS fall (the binary is 548 KiB smaller; the one-run figures sit within the noise
elsewhere); no new thread, timer or wake-up, and the wake-ups at rest are 0 on both sides, so the lot
can be ticked on the measure. In the memory suite the base failed `privacy_camera_pss_and_rest` (the known
flake, once) and the branch two: `at_rest_no_wakeups_after_the_resources_popup` (one loop-thread wake-up
in 10 s) and `resources_pss_default_and_every_item` (a 203 KB growth over ~60 passes). Rerun alone three
times with `--exact`: the resources test passes 3 of 3 on the branch (own memory 8 903 / 8 901 / 8 898 KB
settled, 8 930 / 8 930 / 8 927 KB after ~60 passes: +27 / +29 / +29) and 3 of 3 on `main` (+24 / +25 /
+21); the popup wake-up test fails once in three on the branch and once in three on `main` (the second
run both times): the same flake as in Lots 3 and 4, not a cost of this lot.

### Lots 6 and 7: `alpheus-common` splits (moves) and the memory suite's tables and modules

Lot 6 moved code between files of `alpheus-common` (no line changed) and Lot 7 changed test code only (the
Wi-Fi, VPN and Bluetooth details and the calculator and prefix tests share one protocol each, then
`tests/memory.rs` was split into a root and nine modules): no release line differs from the base, so the
binaries are measured once, and the memory suite is run back to back, base and branch, two runs each
(not three: a run takes 44 minutes and the pc-simu is shared). Base: `main` at `a7d343b3` (Lot 6 merged), each
side in its own worktree and target directory, release, `--include-ignored --test-threads=1`, on pc-simu.

| Measure | base `a7d343b3` (runs 1 / 2) | Lot 7 (runs 1 / 2) |
|---|---|---|
| Stripped bytes: `alpheus-demon` / `alpheus` / `alpheus-surface` / `alpheus-launch` | 8 524 728 / 2 065 408 / 4 891 656 / 406 288 | same code, not rebuilt (tests only) |
| Startup PSS per source, "bar only" / "everything" (KB) | 8 901 / 10 128, 8 901 / 10 125 | 8 901 / 10 129, 8 902 / 10 129 |
| Startup PSS, every module, 10 tray items, 3 outputs (KB) | 10 276 / 10 279 | 10 277 / 10 280 |
| Default bar at start, PSS / `Pss_Anon` (KB) | 9 829 / 1 136, 9 863 / 1 136 | 9 860 / 1 132, 9 863 / 1 136 |
| Quick Wi-Fi detail, cost open / closed / cycled over rest (KB) | +970 / +559 / +592, +938 / +615 / +636 | +966 / +556 / +579, +971 / +553 / +592 |
| Quick VPN detail, cost open / closed / cycled over rest (KB) | +786 / +580 / +624, +631 / +463 / +480 | +786 / +572 / +628, +790 / +583 / +623 |
| Bluetooth detail, cost open (KB) | +1 069, +1 544 | +686, +1 192 (pools open 356 / 860, the part that moves) |
| Calculator box, open over closed / closed again (KB) | +698 / -7, +696 / +5 | +836 / +16, +820 / 0 |
| Prefix box, open over closed / closed again (KB) | +1 279 / +36, +1 223 / +226 | +1 226 / +108, +1 175 / +69 |
| Wake-ups at rest, Wi-Fi / VPN / Bluetooth details | 0 whole daemon, 0 loop, 0 D-Bus | same |

The stripped sizes are the base's own build of the four binaries (the Lot 6 splits and Lot 5's review fix
are in it: `alpheus-demon` 8 516 536 at Lot 5's end plus the 8 192 bytes of crossroads' answers restored).
Every figure of the changed tests stays within its bound, but not all inside the base's two-run spread: the
calculator box's open is about +130 KB on both branch runs (+836 / +820 against +698 / +696), VPN closed +583
against at most +580, Bluetooth open below the base. The likely cause is the new run order: with one test thread,
libtest runs tests by full name, the module paths reorder the suite, and the file-backed pages mapped depend on
the tests run before. Failures, by run: base 1 `at_rest_no_wakeups_after_the_resources_popup`
(the known one-wake-up flake) and `tools_pss_open_and_closed`; base 2 `quick_pss_idle_open_and_closed`; branch 1 the
resources popup; branch 2 the resources popup and `quick::osd_kinds_pss_off_and_on` (80 KB of anonymous
memory against 64). The base's `tools_pss_open_and_closed` and `quick_pss_idle_open_and_closed` pass on the branch;
`osd_kinds_pss_off_and_on` rerun alone three times with `--exact` passes 3 of 3 on the branch (anonymous default / on / gone: 1 040 / 1 068 / 1 048,
1 040 / 1 040 / 1 044, 1 036 / 1 040 / 1 044 KB) and 3 of 3 on the base: flakes, none repeats. Wake-ups at rest after a recording
read 2 on both branch runs and 0 on both base runs, and after a capture 0 on both branch runs against 2 and 0:
the whole-daemon count of two tests with no minute guard, within their own bound (4), the loop thread silent.

## The menus plan, Tasks 19 and 22: the managed window against the surface box, and the daemon

Back to back on pc-simu (reached through `pc-simu-vpn`), release, `--include-ignored --exact --test-threads=1`
under `flock -o`, three runs each, medians below. Base: `main` at `a0655b54`; head: `feat/menus-unify` at
`da44ff1b` (Lots 1 to 7 up to Task 21); each side in its own worktree and target directory. The harness
points `proc_dir` (and the other roots) into the test's own temporary runtime directory, never the real
`/proc`.

**The resident daemon (Task 22, and Task 19's leftovers).** Ran: `startup_tray::pss_under_budget_and_stable`,
`startup_tray::startup_pss_per_source`, `startup_tray::at_rest_no_wakeups_after_a_launcher_cycle`,
`failed_clip::clipboard_launcher_open_and_closed`. All passed on both sides, three of three (the third
`--exact` run of `startup_pss_per_source` on head included).

| Measure (KB unless noted) | base | head | delta |
|---|---|---|---|
| Default bar at start, PSS | 10 749 | 10 773 | +24 |
| After warm-up, PSS | 12 023 | 12 127 | +104 |
| After 8 250 events and 5 plug cycles, PSS | 12 053 | 12 142 | +89 |
| Per source, "bar only", PSS / `Pss_Anon` | 9 019 / 1 000 | 9 096 / 1 008 | +77 / +8 |
| Per source, "everything", PSS / `Pss_Anon` | 10 276 / 1 132 | 10 307 / 1 140 | +31 / +8 |
| Per source, "+ wallpaper", PSS / `Pss_Anon` | 10 275 / 1 136 | 10 393 / 1 148 | +118 / +12 |
| Wake-ups at rest after a launcher cycle (5 s), threads | 0 (2 / 0 / 0), 5 | 0 (0 / 0 / 0), 5 | none, none |
| Clipboard launcher, closed, PSS | 10 106 | 10 291 | +185 |
| Clipboard launcher, open on 50 entries, PSS | 11 115 | 13 527 | +2 412 |
| Clipboard launcher, closed again, PSS | 10 114 | 10 319 | +205 |
| Clipboard launcher, anonymous warmed closed / closed again | 1 300 / 1 308 | 1 332 / 1 356 | +32 / +48 |

The resident daemon grows slightly against base: about +0.1 MB PSS after warm-up and +8 to +12 KB of
anonymous memory, on all three runs of each side, and within the budgets (start under 15 MB, steady under
30 MB). The anonymous memory, the heap the program keeps, grows by at most 12 KB; the PSS step is the file-backed
pages of a bigger binary (the unified drawing and the managed-window control code are linked in). Stable
over time: the 8 250-event run ends +15 KB over its warm-up, as on base (+30). The clipboard launcher open on
50 entries costs +2.4 MB more than on base and gives it all back on close (closed again +205 KB over base,
the same gap as closed): this is the transient cost of the one drawing (the launcher's list painted through the
shared path), not a leak (anonymous after four cycles +24 / +28 / -4 KB on head, +8 / +8 / -116 on base). Whether
a 2.4 MB transient on an open clipboard list is acceptable is the owner's call: it is reported, not decided here.

**The control center (Task 22).** The old surface box is the base's `center_surface_pss_open_walk_close`
(`alpheus-surface`, headless sway, a Wayland box with its own painter); the managed terminal is the program
as the daemon's window runs it, `alpheus --managed <token>` in a pty (`crates/alpheus/tests/memory.rs`), the
figures of the program without the terminal emulator's own memory (`foot` is a separate process, not in them).
The base's `alpheus` in a pty is the same program without `--managed`.

| Measure (KB) | surface box, base | `alpheus` in a pty, base | managed `alpheus`, head |
|---|---|---|---|
| PSS at start | 8 997 | 3 337 | 3 221 |
| PSS after every tab visited | 9 775 | 3 493 | 3 509 |
| PSS after 20 more cycles | 9 869 | 3 597 | 3 609 |
| `Pss_Anon` at start / tabs / cycles | 1 120 / 1 556 / 1 672 | 712 / 868 / 972 | 712 / 872 / 972 |
| Peak RSS | 13 884 | 5 444 | 5 456 |

The managed window's program costs 3.5 MB of PSS against 9.8 MB for the surface box (-6.3 MB, the Wayland
connection, the font shaper and the painter are not in it), the same as the program run by hand (+12 KB peak,
+0 anonymous after the cycles); the terminal emulator that hosts it is not counted here and is the cost to add
when the window is open. Runs on head: 3 183 / 3 221 / 3 225 at start (the test's three
measured runs; two more earlier runs failed for the reason below).

A bug of Task 20's test, found here: `crates/alpheus/tests/memory.rs` starts the head program with
`--managed memory-1`, but `center_control::token_ok` only accepts `<digits>-<digits>`; the program exits with
"--managed expects the daemon's token", so `the_control_center_stays_light_through_every_tab` fails on head with
"the control center never drew". The figures above come from the remote worktree with the token changed to
`1-1` (nothing else changed); the branch's test now passes `1-1` too.

The surface box's first run failed for a missing `alpheus-surface` release build on the base (the test refuses a
stale binary): built, then three runs (8 997 / 8 975 / 8 997 KB at open). Nothing was left unrun.

## CPU

What a heavy gesture costs in processor time, and the longest burst of computation inside it. A
burst is what a person sees as a stutter, a total is only a regression guard.

- **What is read.** The run time (nanoseconds on a CPU) of every thread of the measured process,
  from `/proc/<pid>/task/*/schedstat`. Run time, never wall time: a loaded machine that deschedules
  the daemon adds nothing. A child that exits during a gesture will be read from the parent's
  `cutime` and `cstime` (clock ticks, 10 ms); the probe has the parser, the gesture that needs it
  (the wallpaper setter) comes later in the plan.
- **The sampler.** A test thread (`crates/alpheus-daemon/tests/common/cpu.rs`) reads every thread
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
|   | The control center TUI, one Tab walk Home to Diag, to the Diag heading plus 500 ms (wait 7.5-7.6 ms; the Home tab's first refresh after the first frame is not counted) | 6.2-6.3 (median 6.3) | 0.0 | 2026-12-01 |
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

### Task 17, finding 1: the launcher's keyboard kept, no Compose parse on a seat without one (2026-12-02)

pc-simu, release, three runs each, back to back (base b384f5cc in its own target directory, the new tests copied in), medians. Total CPU ms, burst ms.

| Gesture | Base | Fix |
|---|---|---|
| Super+X panel open, seat without a keyboard (the harness's) | 17.4 (17.0-17.7), burst 7.6 (5.1-8.5) | 15.9 (15.6-16.4), burst 6.3 (6.2-6.8) |
| Super+X panel reopen, a keyboard on the seat | 17.1 (17.1-17.2), burst 7.9 (7.9-9.9) | 14.2 (13.4-14.3), burst 5.0 (4.5-5.4) |

Two causes. SCTK builds a keyboard's data, and parses the locale's Compose table, before it checks that the seat has a keyboard: a seat without one parsed the table at every launcher open and refused (`overlay::keyboard_with_repeat` now asks the seat first). With a keyboard, `launcher_close` released it at every close, so the table was parsed at every open; the launcher's close now keeps it bound (a popup or a capture that closes later still releases it, and a launcher panic too).
Cost: at rest with a keyboard on the seat after one cycle, PSS 10,690-10,842 KB on base against 10,794-10,826 (medians 10,706 and 10,822, +116 KB), anonymous 1,324-1,476 KB against 1,428-1,460 (+116 KB): the parsed table, resident once a launcher has opened. A daemon whose launcher is never opened keeps nothing; a popup's close releases it again. Wake-ups at rest: `at_rest_no_wakeups_with_the_launcher_keyboard_kept`. The typing gestures bring their own virtual keyboard (`wtype`), which the seat announces and removes: their bind is not a re-open and is not changed. The `overlay.rs` seat pre-check (a seat without the keyboard capability refused before SCTK builds anything) has a unit test (`a_seat_without_a_keyboard_is_refused_before_anything_is_bound`, on a seat stand-in without Wayland) that guards the decision in `bind_if_keyboard`, not its call site: a direct `get_keyboard_with_repeat` call would still pass it; the measured CPU cannot (the budget of 37 ms against 17.4 ms on base). A regression costs about 1.5 ms of CPU per open on a seat without a keyboard (the Compose table parsed for nothing), and nothing on a seat that has one.

### Task 17, finding 2: the font inventory filtered by file name (2026-12-02)

pc-simu, release, three runs each, back to back against b384f5cc (its own target directory), medians. `fontdb` parsed every file of the font directory (100 files) to keep four faces; the files whose name starts with a wanted family (`DejaVuSansMono*`, `JetBrainsMonoNerdFont*`) are now the only ones parsed, and the whole directory is read when that does not find every family (a file not named after its family, a family that is not there).

| Gesture | Base | Fix |
|---|---|---|
| Daemon start, 3 outputs | 8.4 (8.3-8.4) total, burst 7.6 (7.5-8.1) | 4.9 (4.9-5.2) total, burst 3.9 (3.8-4.5) |

The start leaves `KNOWN_SPIKES` (empty now); its budget falls from 29 to 25 ms (2 x 4.9 ms or +20 ms). RAM: the inventory holds four faces' metadata, not a hundred, for the length of `from_dir`; not raised.

### Task 17, finding 3: the ranker's fold without the case-folding table for ASCII (2026-12-02)

pc-simu, release, three runs each, back to back against b384f5cc (its own target directory), medians, `launcher_dmenu_2000_lines_cpu`: typing `entry-1999` (ten keys, 2,000 lines) total 7.3 ms (7.0-7.5), burst 3.0 ms (2.8-3.0) on base against 6.5 ms (6.4-7.8), burst 2.6 ms (2.5-3.4): about 0.08 ms a key, inside the noise of one run (7.8 ms). The cost was not folding each entry per key but `to_lower_case`'s binary search of a table for every character, ASCII included: `fold` now lowercases ASCII directly (`normalize` leaves it alone) and takes the table only for the rest. No folded copy of the names is kept (a `String` per entry, and per command of a 20,000-command history, for the same gain). The open (3.4 ms, burst 1.5-3.2 against 3.3 ms, burst 1.5-2.6) is unchanged.

### Task 17, finding 4: the hotplug cycle's unplug and the memory run's profiles (2026-12-02)

A test-only change: no daemon code, so no before/after figure (the `Output unplugged` gesture already read the apply: 0.2 ms, budget unchanged). The unplug's profile moves HEADLESS-1 from (1920, 0) to (0, 0) at the end of the 500 ms debounce (a real, counted apply: `geometry.rs` normalises the layout to start at the origin). `drive::hotplug` waited for (1920, 0), true for the first 460 ms and so not a wait for the apply; the comments saying the lone profile "sends nothing" described a head already at the origin.

Waiting for (0, 0) in every cycle of `displays_pss_after_plug_unplug_cycles` does not work: the unplug always brings back the set {HEADLESS-1}, which `too_many_applies` (a sliding 60 s window) stops at 3 automatic applies a minute. Run on pc-simu: cycles 1 to 3 apply, the 4th is skipped (one `displays: profile not re-applied (too many changes)` line logged), HEADLESS-1 stays at (1920, 0) and the wait never ends. `drive::hotplug` therefore ends when the head is gone. A first fix waited for the last unplug's apply only ("the run's first, within 3 a minute"), which was wrong: the `TRAY_SETTLE` sleeps after cycles 1, 21 and 41 each let the unplug's apply fire, so cycle 61's was the 4th inside the window unless the first was over 60 s old (about 9 s of margin on pc-simu; an `extra` cycle always failed).

The memory run now uses `hotplug_profiles_right` (plug and unplug only: neither sends an apply, so the test no longer touches `zwlr_output_configuration_v1`; renamed `displays_pss_after_plug_unplug_cycles` on 2026-12-03, and `displays_pss_after_applied_plugs` is the test of the apply path): HEADLESS-1 at (0, 0) and the plugged head to its right (1280, 0), so the unplug leaves HEADLESS-1 where the lone profile puts it and sends no apply, whatever the number of cycles; a 1 s sleep after the last one lets the unplug's 500 ms debounce end before the rest window. `tests/cpu/displays.rs` keeps `hotplug_profiles` (the apply is what it reads). With no apply per cycle `displays_pss_after_plug_unplug_cycles` passed three times in a row on pc-simu: without the pools 9,345 / 9,345 / 9,345 KB after 21, 41 and 61 cycles (9,349 after 21 in the second run; 9,313-9,317 after 1), no growth after the 21st. With an apply per cycle (the layout before this change, 40 cycles against 20) the same test failed three times with +~100 KB "still growing", on this branch and on b384f5cc alike. That growth was a steady rise within each run, 3 out of 3, on the base too. The 179 to 823 KB spread of the font pages is across runs and does not explain it. It is not reproduced in anonymous memory by plug-side applies: the earlier reading was PSS without the pools, file pages included. The unplug-side apply (the old layout moved HEADLESS-1 back) is not covered by any test. `displays_pss_after_applied_plugs` (2026-12-03) plugs a head, moves it below the first and scales it 1.25 (one real `zwlr_output_configuration_v1` apply per cycle, the unplug applying nothing), 41 cycles, and bounds `Pss_Anon` (20 cycles <= +128 KB, the next 20 <= +32 KB): on the P16 under load, three runs, 1,064 KB after 1 cycle, 1,092-1,100 after 21 and 1,096-1,104 after 41, flat; the PSS without the pools printed beside it moved between 8,936 and 9,057 KB with no trend. An 8 KB `Box::leak` per apply made it fail (1,264 KB after 21 against 1,076 after 1). pc-simu confirms next.

## The lock screen (`alpheus-lock`, 2026-12-03)

The lock screen is a separate program, measured back to back with hyprlock on the same headless sway
harness, one 1280x720 output, release build, three rounds alternating, medians, on the X230t (no GPU:
hyprlock renders in software there). Lock at `d2308d8d`, hyprlock through
`outside::hyprlock_lock_and_unlock` at `a27d60d2`. Full table, per-round values and caveats in
[the audit](superpowers/audits/2026-12-03-lock-screen.md).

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
the CPU is compared. The acceptance bounds are the tests of `crates/alpheus-lock/tests/memory.rs`.
