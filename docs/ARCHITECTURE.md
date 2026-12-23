# Architecture

A map for someone who wants to change alpheus and has to find where. It says what each folder is
for and what it must never do; it does not repeat the code. Names to search for are in
`code font`; lines are not given because they move, so search for the name. The reasons behind the
rules are in [`decisions.md`](decisions.md) and [`SCOPE.md`](SCOPE.md); each feature has a page in
[`features/`](features/README.md). Words in the [glossary](GLOSSARY.md) are linked at their first
use. The `//!` header of each source file is the detailed reference and says which feature page and
decisions it follows. Further reading: [`tour.md`](tour.md) follows one battery change from the
D-Bus thread to the screen, and [`adding-a-module.md`](adding-a-module.md) is the recipe for a new
module, walked through the timer.

## Bird's-eye view

alpheus is a Wayland desktop shell for people who want it light: a status bar, an application
launcher, a notification server, an on-screen display, a quick settings panel and a terminal
control center. It is split in three programs that share a foundation:

- the **daemon** (`alpheus-demon`) runs all session long. It is one process with one event loop;
  it draws the bar and everything that pops up from it, and it does nothing unless something
  happened (a message from a [source](GLOSSARY.md#source), a Wayland event, a deadline).
- the **control center** (`alpheus`, called the TUI in the code) is a terminal program (ratatui)
  that you open to change a setting. It runs the system's tools through a worker thread and exits
  when closed.
- `alpheus-launch` is a tiny client that sends the daemon one [verb](GLOSSARY.md#verb) on a socket
  (open the launcher, show the OSD, switch do-not-disturb...).

Two ideas run through all the code. The first is a split inside every feature: a **pure model**
(plain data and functions of their arguments, tested without Wayland, a clock or a process) and
the [glue](GLOSSARY.md#glue) that connects it to the outside. In a feature folder the model is
`mod.rs` and the glue is `app.rs` (a `surface.rs` holds the Wayland side where there is one); a
model never reads a clock, a file or starts anything. The second is that lightness is a checked
rule, not a wish: a module that is not in `modules` creates no thread, connection or timer, and
at rest there are no [wake-ups](GLOSSARY.md#wake-up) (see [Threads](#threads) and
[`measurements.md`](measurements.md)).

The path of a bar change, the same for every module a source feeds ([`tour.md`](tour.md) walks it
for one battery change):

```
source thread --Mail::Bar(Msg)--> event loop --on_bar_message--> state::Bar
                                                                     |  dirty flag
 commit <-- Fonts::paint_bar <-- Bar::grid <-- after_dispatch <------+
```

## Rules

The guardrails of [`SCOPE.md`](SCOPE.md), checked mechanically by
`crates/alpheus-daemon/tests/guardrails.rs`, which reads the source files — the scans that read code
are given `production_code_without_comments`, so no comment can satisfy one or move its boundaries,
and so are the log guardrails, which ask what a line really carries; the rules that forbid a word
outright read the comments too — and fails on a forbidden pattern.

1. **No sleep or `dpms` handling.** Locking and blanking are left to a separate idle manager
   (hypridle, swayidle); alpheus never turns a screen off or suspends.
   **Architecture invariant:** `dpms` is a forbidden word in the daemon's sources
   (`the_daemon_only_reads_from_the_compositor`) and in every crate's (the control center's
   `the_source_never_talks_to_the_compositor_or_the_displays_directly`), and no output power
   management appears (`output_power_management_never_appears`).
2. **The compositor is only read,** with three exceptions, each confined to one file: the screens'
   layout (`zwlr_output_configuration_v1`, `features/displays/wlr/mod.rs`), the clipboard's own selection
   (`set_selection`, `features/clipboard/control.rs`) and the night light's gamma ramps
   (`zwlr_gamma_control_v1`, `features/auto/gamma/mod.rs`). Anything else that changes the compositor (a
   workspace switch on a click) runs a configured external command through the executor, see
   [`compositors.md`](compositors.md).
3. **Nothing resident without a reason.** A closed feature owns no thread, timer, watched
   descriptor or keyboard. One exception, measured: once the launcher has opened, its keyboard
   stays bound after the close (≈ 0.1 MB, no wake-up), so the Compose table is not parsed at every
   open; see "The launcher keeps its keyboard after a close" in [`decisions.md`](decisions.md).
   **Architecture invariant:** `nothing_resident_while_the_launcher_is_closed`, despite its name,
   is a static table for the whole daemon: every production place that can start a thread, arm a
   timer, watch a descriptor (`Generic::new`) or bind a keyboard is listed with the reason it does
   not run at rest, and a new one fails until it is added with its reason.
4. **The system D-Bus is read-only** and called through the owner's unique name, never the
   well-known one (which would let D-Bus activation start the service). Only a broadcast signal is
   heard: one with a destination is dropped (decisions: "A system-bus signal is heard only when it
   is a broadcast"). Two exceptions are named
   and pinned. One: at a session's start, if the battery is wanted and UPower has no owner, one
   `StartServiceByName` goes to the bus driver (`battery::activate_if_absent`; decisions: "UPower is
   the one service the daemon may start"), and `start_service_by_name_names_upower_alone`
   (`sources/dbus/dbusrs_bus/tests.rs`) pins that it can name UPower and nothing else. Two: Bluetooth's
   acting connection, `sources/dbus/bt_act/mod.rs`.
   **Architecture invariant:** the `dbus` crate is named only in the files of `DBUS_FILES` (the
   system bus's `dbusrs_bus/mod.rs`, `bt_act/mod.rs`, `features/battery/charge/act/mod.rs` and four files of `session_bus/`) and the system
   connection's files name no acting method (`d_bus_is_confined_to_sources_and_read_only`).
5. **No command by hand.** `alpheus-common::exec::Executor` is the **only** way alpheus launches a
   system tool (`run`, `spawn`, `stream`, `capture`, `run_silent`, `spawn_with_input`,
   `run_with_stdin_file`, `spawn_with_env`, `spawn_watched`, `spawn_watched_free`). `SystemExecutor` takes argument
   vectors, never a shell, and kills and reaps the process group on timeout; `spawn_watched` starts a
   long-running program (a capture's annotation editor or recognizer, the recorder) as the daemon's
   own child (a capture's tools, the recorder and the launcher's Open folder `gdbus`) and hands the loop its pidfd, which turns readable only when the program ends, so
   nothing polls or waits for it; tests use `FakeExecutor`, which records the command lines, so no
   test calls a real `wpctl`, `nmcli` or `systemctl`. In the daemon it is wrapped in `NonBlocking`,
   which refuses `run` (it would freeze every bar).
   **Architecture invariant:** only the source runners and Shield's runner call `capture`, and
   neither builds a shell line (`only_the_runners_capture_and_never_through_a_shell`);
   `spawn_with_env` only runs hooks (`spawn_with_env_only_runs_hooks`).
6. **Lightness.** Memory is measured per feature against the commit before it and recorded in
   [`measurements.md`](measurements.md) (budget 15 MB at rest, see [`decisions.md`](decisions.md); the daemon sits at about 11 to 12 MB); an
   unused option costs nothing; at rest nothing wakes (no polling beyond the resources module's
   interval); no heavy dependency for configuration (plain TOML parsing, and protocol clients
   written by hand instead of an async runtime; D-Bus is dbus-rs over the system libdbus); the
   control center renders its first frame in under 100 ms.

## Crates

One Cargo workspace; the table names all twenty-three:

| Crate | What it is | Does not depend on |
|---|---|---|
| `alpheus-common` | the shared foundation: the [executor](GLOSSARY.md#executor) (`exec`), configuration, theme model, the control center's backends (sound, network, Bluetooth, brightness, energy, power, displays, diagnostics), compositor detection and the launcher's wire protocol (which also carries the Displays tab's verbs) | ratatui, Wayland |
| `alpheus-paint` | the painting core of the bar and the daemon's overlays: the fonts and their capped glyph caches, the pixel primitives, the corner masks, the frame of a boxed surface, and the overlay pieces (cell grid, box size, hit test, the scrim) | ratatui, D-Bus |
| `alpheus-surface` | what a layer-shell surface of alpheus shares, for the bar and the lock: the cell grid and its painting (`grid/`), the keys a surface understands (`keys/`), the [deadline timer](GLOSSARY.md#deadline-timer) (`deadline.rs`) and the retired Wayland objects (`retired.rs`) | ratatui, D-Bus |
| `alpheus-base` | the daemon's plain helpers, moved out of it by wave A of the split: the log (`log.rs`), the system calls (`sys.rs`), the clock and text re-exports, the non-blocking executor (`nonblocking.rs`) | features, surfaces, buses, protocols |
| `alpheus-config` | where every config struct and its parser goes (wave A of the split); empty until the config split is done | features, surfaces, buses, protocols |
| `alpheus-vocab` | the data that crosses from one crate to another and that neither side defines (wave A of the split): the views the bar paints, the battery state, the privacy indicators, the notification ask, the popup kinds and placement (`vocab/`); types, constants and accessors of at most five lines | logic, I/O, features, surfaces, buses, paint types |
| `alpheus-compositor` | the normalised compositor model (`compositor/`), the four sessions that read a compositor's socket (`hypr.rs`, `niri.rs`, `mango.rs`, `sway/`) and the socket's peer lookup (`peer/`), moved by wave B of the split; the example state and the fake sessions sit behind its `testing` feature, which only tests enable | features, surfaces, buses, the vocabulary |
| `alpheus-sources` | the readers below the buses, moved by wave B of the split: the readings' types (`system.rs`), the resources reader (`resources/`), the backlight (`backlight.rs`), the sound thread (`sound.rs`) and the PipeWire graph (`pipewire/`), and the supervision of a source thread (`supervise.rs`); and two models the bus crates fill and the bar paints, kept here so that the bar links no D-Bus: the tray's (`tray.rs`: `ItemKey`, `Status`, `Gesture`, `Orientation`, `Icon`, `TrayIcon`, the glyphs) and the uplink (`uplink.rs`); and what the session bus decodes into and the status leaves read, kept here so that `alpheus-status` links no D-Bus: the followed players and their track (`players/`), the decoded variant (`value.rs`) and the notification text's caps (`clamp.rs`) | features, surfaces, buses, the compositor |
| `alpheus-sources-dbus` | the system bus readers, moved by wave B of the split (`dbus/`, the daemon's `sources::dbus`): NetworkManager, UPower, BlueZ, power profiles, systemd's units, and the battery's charge-limit core. It may name `alpheus-sources`; `dbus` is linked here, in `alpheus-session-bus`, in the daemon and in the keyring and polkit programs, nowhere else |
| `alpheus-session-bus` | the session bus, moved by wave B of the split (`session_bus/`, the daemon's `session_bus`): the one connection (`SessionConn`), its codec, the tray's watcher and host, MPRIS, the notification server's wire, the user's units and the appearance setting. It may name `alpheus-sources`, whose tray models, players, `Value` and `clamp` it fills and re-exports, and `alpheus-sources-dbus`, which holds the D-Bus plumbing both buses share (the orchestrator's decision, one way only), and names three things of it: `PROPERTIES`, `BUS_DRIVER` and `dbusrs_bus::sig` |
| `alpheus-bar` | what the bar paints, moved by wave B of the split: its state and messages (`state.rs`), the modules' table, `layout/`, `segments/`, `actions/`, `tooltips/`, `placement.rs`, the `painter/`, `background.rs`, and the three they all name (`grid.rs`, `icons.rs`, `list/`); the daemon re-exports `actions`, `grid`, `segments` and `state` under their old paths; the painter's PNG writer is behind its `testing` feature. It depends on `alpheus-base`, `-common`, `-compositor`, `-config`, `-paint`, `-sources`, `-surface` and `-vocab`, and on no bus crate: the tray's models and `Uplink` come from `alpheus-sources`. Its 21 snapshots (10 of `layout`, 11 of `segments`) moved with it | the daemon, any feature, a bus crate, `dbus`, smithay-client-toolkit |
| `alpheus-displays` | the outputs' model and the decisions of the displays control, moved by wave C of the split (`model/`, `control/`); no Wayland: the wlr protocol file and `app/` stay in the daemon |
| `alpheus-popups` | a family of leaves, one top-level module each, moved by wave C: the calendar's month (`calendar/`), the resources rows (`resources/`), the power menu (`power/`); the glue (`app.rs`, `power_app.rs`) stays in the daemon |
| `alpheus-status` | a family of leaves, one top-level module each, moved by wave C: the battery's alert (`battery/`), the media players and their popup (`media/`), the privacy indicators and the camera's watch (`privacy/`), the osd's pill (`osd/`); it links no bus crate (the players' wire state is `alpheus-sources`'s); the glue and the battery's panel (it names quick) stay in the daemon |
| `alpheus-timer` | the focus timer's pure half, moved by wave D: the model (`model/mod.rs`), the steps the wiring takes (`steps.rs`), the popup (`popup/`), the shutdown countdown (`shutdown/`), the lock screen's lookup (`lockscreen/`); the glue (`app/`) stays in the daemon's `features/timer/`. No bus crate |
| `alpheus-notify` | a family of leaves, moved by wave D, one module each: the notifications centre with its text and the bubbles' rows (`notify/`), do-not-disturb (`dnd.rs`), the failed-units notice (`failed/`), the captive portal's machine (`portal/`), the configuration errors (`config_errors/`). No bus crate: the centre implements `alpheus-sources`'s `Centre`. The glue of each (`app`, `service/`, the bubbles' surface, the server's aliases) and `notify/panel/` (it names the media card of `alpheus-status`: debt) stay in the daemon; `family.rs` forbids a module to name its sibling |
| `alpheus-shield` | a family of two leaves, moved by wave D, one module each: Shield mode's model, its worker and the USB listing (`shield/`), and the automatic behaviours' machines (`auto/`: `power/`, `shield/`, `headset/`, `night/`). No bus crate: the uplink's model is `alpheus-sources`'s. The glue (`shield/app/`, `auto/app/`) and the gamma controls (`auto/gamma/`, which names `wayland`) stay in the daemon; `family.rs` forbids a module to name its sibling |
| `alpheus-quick` | the quick settings panel's pure half, moved by wave D: one leaf, one module (`model/`). The panel's root (`mod.rs`), its rows, keys, drawing and follow-up (`rows.rs`, `keys.rs`, `draw.rs`, `follow.rs`, `types.rs`, `more.rs`), its details as modules of it (`wifi/`, `bt/`, `vpn/`, `shield/`, `dnd.rs`, the battery panel `battery/`) and the plain reads the wiring fills (`dnd_read.rs`, `taken.rs`). No bus crate (Bluetooth's plain calls are `alpheus-sources`'s) and no other leaf: do-not-disturb reaches the panel as `DndRead`, three plain values. The glue (`app/` with `center` and `wifi_follow`, `bt_app.rs`, `spawn.rs`) stays in the daemon's `features/quick/` |
| `alpheus-captures` | the captures' pure half, moved by wave E: one leaf, one module (`model/`). The flow of one capture (`mod.rs`: `plan`, `Flow`, `Finish`, `notice`), the frame and its maths (`frame/`, with its own `Transform`), `paths/`, `deliver/`, `encode.rs`, the selector's and the picker's models (`select/`, `pick/`), `record/` and `tools/`. The daemon's `features/captures/` keeps the glue: `app.rs`, `screencopy.rs` (the protocol, and the protocol's transform turned into the frame's), the two overlays (`select_app/`, `pick_app/`) and `lost.rs` | Wayland, calloop, the daemon's `Mail` and socket, buses, other leaves |
| `alpheus-notes` | the notepad's pure half, moved by wave E: one leaf, one module (`pad/`). The buffer (`text/`), the soft wrap (`lines/`), the marks (`marks.rs`), the keys (`keys.rs`), the model of one pad (`model/`), the tab list (`tabs/`), the files (`store/`), the switch between tabs (`switch/`), what a pad keeps across a close (`keep.rs`) and the drawing (`view/`). The daemon's `features/notes/` keeps the glue: `app.rs`, `surface.rs` and `paste.rs` | Wayland, calloop, the daemon's `Mail` and socket, buses, other leaves |
| `alpheus-settings` | a family of two leaves, moved by wave E, one module each: the saved settings (`settings/`: `file.rs` the file and its values, `overlay.rs` their laying over `bar.toml`, `class/` what a change restarts, `launcher.rs` and `theme.rs` the launcher's and the theme's keys, which take the saved values and the configuration directory) and the managed control-center window's press (`center/`: `press`, `managed_argv`). The daemon keeps the glue: `features/settings/` (`mod.rs` with `SettingsApp`, which holds the clock's loop source, `app/` the verbs, `apply/`, `clock_tick.rs`) and `features/center/` (`run.rs`, `app.rs`), with both glues' tests; `family.rs` forbids a module to name its sibling | Wayland, calloop, the daemon's `Mail` and socket, buses, other leaves |
| `alpheus-launcher-kit` | the sources the launcher lists, moved by wave F: a kit at L4, each module self-contained and naming nothing else of the launcher. The calculator (`calc/`), the desktop entries (`desktop/`) and their scan with the scan thread (`scan/`), the configured sources' lists (`sources.rs`, which runs their commands through the executor), the recent files' readers (`files/`: the types, `xbel/`, `mounts/`, `md5/`, `recent/`), the symbol tables (`symbols/`; the ranking stayed with the matching), the usage history (`history/`), the clipboard's history and the rules of an offer (`clipboard/`), the kill list's process table (`processes/`). It names `alpheus-base`, `alpheus-common` and `alpheus-config` | Wayland, D-Bus, `alpheus-bar`, any leaf |
| `alpheus-launcher` | the launcher's pure half, moved by wave F: a leaf at L5 above the kit. The matching and its ranker with the symbols' ranking (`matching/`), the model and its modes (`model/`), the query history (`queries/`), what a choice runs through the executor it is handed (`run/`), the action list (`actions/`), the recent files' rank, preview (its loader thread) and Open folder's items (`files/`), the Tools menu's catalog, navigation, panel, readers and key binds (`tools/`), the view (`view/`). It names the kit, `alpheus-bar` (the grid, the lists, the painter, the shared command launch), `alpheus-compositor`, `alpheus-sources`, `alpheus-vocab`, `alpheus-config`, `alpheus-base`, `alpheus-common`, `alpheus-paint` and `alpheus-surface` | Wayland, D-Bus, calloop, `App`, any other leaf |
| `alpheus-center` | the control center's state (`app/`) and drawing (`ui/`), a library: ratatui, no terminal handling, no Wayland | Wayland |
| `alpheus` | the control center program, the terminal version (re-exports `alpheus-center`); without a TTY it asks the daemon for its managed terminal window (the `center` verb). It carries no Wayland and no painting | D-Bus, Wayland, fonts |
| `alpheus-daemon` (binary `alpheus-demon`) | the resident daemon: bar, launcher, notifications, OSD, tray, quick settings, privacy indicators, Shield mode, displays (the screens' layout through `zwlr_output_manager_v1`, profiles on hotplug) and the [wallpaper](features/wallpaper.md): one background layer surface per output (`features/wallpaper/surface.rs`), the image decoded once on a short-lived `alpheus-wallpaper` thread (`features/wallpaper/decode/mod.rs`, scheduled by `job/mod.rs`) that mails one frame per distinct buffer size | ratatui |
| `alpheus-launch` | a small client for the daemon's socket (`--toggle`, `--dmenu`, `--quick`, ...) | Wayland, fonts |
| `alpheus-card` | the card the three prompts draw: card, field, `Secret`, drawing, style, the layer-shell loop, the lock that keeps one card on screen, and `harden` | crypto, D-Bus |
| `alpheus-polkit-prompt`, `alpheus-keyring-prompt`, `alpheus-pinentry` | the three card programs, each started per request over `alpheus-card`: the polkit card, gcr's prompter on the session bus (with the `sx-aes-1` crypto), gpg-agent's PIN card (Assuan on stdin and stdout) | each other; the crypto crates are in the keyring prompt only |
| `alpheus-wifi-qr` | the [Wi-Fi QR card](features/network.md) (binary `alpheus-wifi-qr`): the connected network's profile and password read through `nmcli`, encoded with `qrcodegen`, drawn over `alpheus-card`; started per use | D-Bus, the daemon, ratatui; `qrcodegen` is in its tree alone |
| `alpheus-polkit` | the [polkit agent](features/polkit.md)'s resident: dbus-rs on the system bus, one `poll`, no Wayland, no font, no thread; it starts `alpheus-polkit-prompt` per request | Wayland, fonts |
| `alpheus-lock` | the [lock screen](features/lock.md) (binary `alpheus-lock`): `ext-session-lock-v1`, PAM in forked authentication children, drawing through `alpheus-paint` and `alpheus-surface` (the grid, keys and timers it shares with the bar; the lock does not depend on `alpheus-daemon`, `the_lock_depends_on_no_daemon`) | ratatui, D-Bus, the daemon |
| `alpheus-arch` | the judge, dev-only: tests over the workspace's sources, manifests and test set (coverage tripwires, rule rows, the edge test); no code of its own runs in a session | any runtime crate; it reads the others as text |

`crates/alpheus-common/tests/boundaries.rs` enforces these boundaries from `Cargo.lock`. The control
center re-exports the shared modules (`alpheus::backends`, `config`, `diagnostics`, `displays`,
`exec`).

**Architecture invariant:** the foundation carries no display dependency
(`the_foundation_carries_no_display_dependency`), the control center's state and drawing (`alpheus-center`) no Wayland
(`the_tui_does_not_carry_wayland`), the terminal program no painting nor Wayland (`the_terminal_binary_does_not_carry_painting_or_wayland`), the painting core neither ratatui nor D-Bus
(`the_paint_crate_carries_neither_ratatui_nor_dbus`), the daemon no ratatui (`the_daemon_does_not_carry_ratatui`),
`alpheus-launch` only `alpheus-common` (`alpheus_launch_stays_tiny`), and the D-Bus library stays
in the daemon (`dbus_stays_in_the_daemon`, `neither_zbus_nor_blocking_is_in_the_daemon`).

## Target: the daemon split into crates

The daemon is being split **in place** into crates of the same workspace (the spec is
[`superpowers/specs/2026-12-23-split-in-place.md`](superpowers/specs/2026-12-23-split-in-place.md),
the agents' rules
[`superpowers/specs/2026-12-23-agent-rules.md`](superpowers/specs/2026-12-23-agent-rules.md)).
`crates/alpheus-daemon` stays the one binary, `alpheus-demon`, with the same lock, socket and log
words. Code leaves it by scripted moves, folder by folder; the compiler then holds each boundary,
because a crate's `Cargo.toml` names only crates below it.

**What is true today, and what is the target.** Wave A has begun: `alpheus-base` holds the
daemon's `log`, `state_file`, `sys`, `inotify`, `clock`, `text` and `nonblocking`, and `alpheus-config`
holds `config/`, the launcher's, the tools' and the wallpaper's configuration;
the rest of the daemon is one crate, laid out as "The daemon's codemap" says, and the judge crate
`alpheus-vocab` holds the views and asks the bar's model names (`PaintCtx` stays with the popup
host, since it names a paint type; the privacy merge stays in its feature, named by `state.rs`
until the bar stops feeding it);
`alpheus-arch` runs its edge test over today's crates. Wave B has begun too: `alpheus-compositor`
holds `compositor/`, the four sessions and `peer`, and `alpheus-sources` holds `system`, `resources`,
`backlight`, `sound`, `pipewire/` and `supervise`, and `alpheus-sources-dbus` holds `sources/dbus/` as its
`dbus/` (a path written `sources/dbus/…` below is read there), and `alpheus-session-bus` holds `session_bus/`
under the same name (a path written `session_bus/…` below is read there), and `alpheus-bar` holds `state.rs`, `modules/`, `layout/`, `segments/`, `actions/`, `tooltips/`, `placement.rs`, `painter/`, `background.rs`, `grid.rs`, `icons.rs` and `list/` (a path so written below is read there); the daemon's `sources/mod.rs` keeps `start`,
`describe` and `mango_path`, and re-exports the moved modules under their old paths. Everything else here
is the target. Waves A to F make it true one by one; each wave updates this section in its docs
commit, moving a line from "target" to "today". A line of this section that the code contradicts
after its wave is a finding.

| Wave | Crates it creates | State |
|---|---|---|
| 0 | `alpheus-arch` (the judge), the harness's goldens, the hook | built |
| A | `alpheus-base`, `alpheus-config`, `alpheus-vocab` | in progress: the base moves done, the knots left |
| B | `alpheus-compositor`, `alpheus-sources`, `alpheus-sources-dbus`, `alpheus-session-bus`, `alpheus-bar` | the five crates made; the bar links no D-Bus (the tray's models and `Uplink` are in `alpheus-sources`). Debt: the pointer's geometry (`bar_pointer`) still sits with its glue in the daemon, because two of its seven tests name the root's `shell::popup::Placement` and its functions are `pub(crate)`, so it does not move by script |
| C | the 13 leaves that name no other feature: calendar, resources, power, displays, media, privacy, tray, dnd, battery, osd, hooks, portal, config errors | begun: `alpheus-displays` holds `features/displays/model/` and `control/` (a path so written below is read there); the feature's glue stays in the daemon Then by family, not one crate per leaf (the orchestrator's decision, 2026-12-23): the pure half of a small leaf is one to four files, under the five files the guards ask of a moved crate (`daemon_files`), and the research note already groups leaves by family. `alpheus-popups` holds calendar, resources and power; `alpheus-status` holds battery, media, privacy and osd (in place of the spec's four crates); one top-level module per leaf, and `alpheus-arch`'s `family.rs` keeps a module from naming the one beside it. `session` went down to `alpheus-bar`. Not moved yet: hooks, tray, and the notify family (dnd, portal, failed, config errors). |
| D | notify (with failed), shield (with auto), timer, quick (with Wi-Fi) | made: `alpheus-timer` holds `features/timer/`'s model, `alpheus-notify` the models of notify, dnd, failed, portal and config_errors, `alpheus-shield` the models of shield and auto, and `alpheus-quick` the quick panel's model with Wi-Fi and the battery panel as its modules. Debt left in the daemon: `hooks` and `tray` (too small for a crate), `notify/panel/` (it names the media card of `alpheus-status`), failed's `start_plan`, and `auto/gamma/` (it names `wayland`) |
| E | captures, notes, settings with center | made: `alpheus-captures` holds `features/captures/`'s model, `alpheus-notes` the notepad's pad, `alpheus-settings` the settings' model and the center's press (a family of two leaves). `captures/screencopy.rs` was split (the frame and its maths are the crate's `frame/`, with its own `Transform`) and deliberately **not** moved into `wayland/`: captures is to become an on-demand program, so its protocol file stays with its glue. The voice feature no longer exists (removed on 2026-12-23), and the clipboard goes with the launcher in wave F. Debt, left in the daemon: `wallpaper` (3 pure files, under the floor of 5 for a crate), `hooks` and `tray` (too small), `notify/panel/` (it names the media card of `alpheus-status`), failed's `start_plan`, `auto/gamma/` (it names `wayland`), captures' `lost.rs` (it names the overlays' close reasons), and the settings' knotted files: `features/settings/mod.rs` (`SettingsApp` holds `clock_tick::ClockTick`, a calloop source), `app/mod.rs` (`answer` takes the `App`), `apply/` and `clock_tick.rs` |
| F | `alpheus-launcher-kit`, then `alpheus-launcher`; the close-out | made: `alpheus-launcher-kit` (L4, about 4k lines: the sources the launcher lists) and `alpheus-launcher` (L5, about 11k lines: the rest of the pure block of `features/launcher/`: matching with the symbols' ranking, model, view, run, the recent files' rank and preview, the Tools menu's pure files), above the kit; the Tools glue's `pure` alias went with it. The daemon keeps the glue: `features/launcher/` (`host/`, `surface/`, `show/`), `features/tools/`, `features/clipboard/`, `features/processes/`. Target as first written: one crate holding the launcher, tools, processes and the clipboard's history as modules. The modes are variants of one `Mode`, so there is no crate per mode; a kit below it (`alpheus-launcher-kit`) only if size calls for it. Then the close-out: the shims, the symlinked fixtures, `bar_pointer` |

**The debt waves B and C leave**, counted on 2026-12-23 at the end of wave C, all of it paid in
wave F (the close-out):

- 110 `pub use` lines in the daemon's `src/` (`grep -rn "^\s*pub use" crates/alpheus-daemon/src`),
  of which 55 re-export a moved crate (`pub use alpheus_...`) so that the old paths compile (71
  lines at the end of wave B). They go when the callers name the crates themselves;
- 26 symlinked fixtures in `crates/alpheus-daemon/tests/fixtures/`: the files moved with their
  readers into the crates' own `tests/fixtures/`, and the daemon's tests that still read them go
  through a link. They go with those tests' move or rewrite;
- `alpheus-status` linked `dbus` through `alpheus-session-bus` at the end of wave C, for the media
  leaf's players. Paid at the wave's close: the players' wire state, `Value` and `clamp` sit in
  `alpheus-sources`, the crate depends on no bus crate, and `dbus_stays_in_the_daemon`
  (`alpheus-common`, `tests/boundaries.rs`) checks it like any other crate, with no exception row.
  `alpheus-bar` links none either: what it paints comes from `alpheus-vocab`.

**At the end of wave D** (2026-12-23), the same counts and what the wave's review added:

- 81 `pub use` lines in the daemon's `src/`, 38 of them re-exports of a moved crate (110 and 55 at
  the end of wave C): the callers of timer, notify, shield and quick name the crates. The shims
  with no user at all are gone (`portal`'s `FALLBACK_URL` and `login_url`);
- 26 symlinked fixtures, unchanged;
- `alpheus-sources` is no longer only "the readers below the buses". It also holds contracts
  that are nobody's reading: `Centre` and `Wire` (`centre.rs`), what the session bus's
  notification server asks of the notification centre, and Bluetooth's call and agent types
  (`bt_act.rs`: `ActCall`, `ActMethod`, `ActError`, `AgentRequest`, `AgentReply`), plain data the
  bus crate carries out and the quick panel builds; with them `PortalAsk` (`portal_ask.rs`). They
  sit there because it is the lowest crate both sides link, not because they belong. If a fourth
  such contract comes, they move together to a small home of their own (an
  `alpheus-contracts`-style crate) or, for the plain data, to the vocabulary; no crate is made
  for three files. `alpheus-vocab` cannot take them today: it is at its cap of 14 files
  (`vocab_is_data`);
- `features/shield/app/tests.rs` still names `features::notify` (`Urgency`): a test of one
  feature's glue reaching another feature, to rewrite on the vocabulary's word in wave F;
- the folder guards follow the moved files (`LEFT` in the daemon's `tests/support/files.rs`, and
  `alpheus-arch`'s `guards.rs` for every crate of `MOVED`), and the features' ratchets count a
  module a `mod.rs` re-exports from its crate: 62 deep paths into another feature and 69 public
  submodules are the true figures (53 and 53 were the counts gone blind), both to bring down;
- R-13's row is open until wave E: on a compositor message the App puts the bar's clock right,
  but re-checks neither the timed do-not-disturb nor the focus timer (`rules.toml`);
- the log-word golden (`every_log_word_is_golden`) reads `log("...")` and `LOG_` constants, not a
  literal handed to `log::write("...")`: `failed: notice` is in no golden.

**At the end of wave E** (2026-12-23), the same counts:

- 82 `pub use` lines in the daemon's `src/`, 39 of them re-exports of a moved crate (81 and 38 at
  the end of wave D). `alpheus-notes` and `alpheus-settings` added none: their glue names the
  crates' paths, and the settings' front door lost its two (`file`'s items and `overlay`);
- 26 symlinked fixtures, unchanged;
- `alpheus-settings`' center leaf holds no test of its own: `features/center/tests.rs` mixes the
  press's tests with the glue's (a `Center` over a fake executor) and stayed whole in the daemon,
  as `features/settings/tests.rs` did (it opens a `SettingsApp`). Both read the crate through the
  glue's imports. Splitting the two files is wave F's;
- the features' public submodules are 59 (62 before the settings' three left).

**The debt wave A leaves**, listed by its review, each with the wave that pays it:

- the daemon's `lib.rs` still re-exports what moved, so the old paths compile: `pub use
  alpheus_config::config` and `pub use alpheus_base::{clock, log, state_file}`, and
  `features/launcher/mod.rs` keeps `pub use alpheus_config::launcher as config`. These shims go in
  wave F (the close-out), when the callers name the crates themselves;
- the bar still names a feature: `state.rs` and `segments/mod.rs` import
  `features::privacy::Privacy`. The cut is wave B's, when `alpheus-bar` is made and the merge is
  fed to it;
- the battery chip sits in `segments/battery`, in the bar, and not with the battery leaf: it moves
  with `segments/` to `alpheus-bar` in wave B, and is the battery leaf's to take or leave in wave C;
- `alpheus-base` names `alpheus-common` (and `unicode-normalization`, `unicode-width` for `text`
  and `width`), not std and libc alone as first planned: `nonblocking` wraps common's executor.

Each wave ends in a tag, one review of its whole diff and a **real-use stop**: the owner runs the
daemon built at the wave's end on his session and says go before the next wave starts. No agent
starts it.

### The layers

```
L6 root      alpheus-daemon            Wayland, the loop, the host, the socket, the bar's pointer and
                                       appearance glue, the watch attach code, one mapper per leaf
L5 leaves    alpheus-<feature> ...     one crate per feature or per family; private state; its `Out`
L4 models    alpheus-bar                what the bar paints (a launcher kit only if wave F's size calls for it)
L3 sources   alpheus-compositor, -sources, -sources-dbus, -session-bus      readers, and the normalised
                                       compositor model
L2 vocab     alpheus-vocab             data that crosses from one crate to another, owned by neither side
L1 config    alpheus-config            every config struct and its parser, built from moves only
L0 base      alpheus-common, -paint, -surface (exist), -base (new)
```

**The rule: a crate depends only on the layers below it.** Two crates of one layer never name each
other: the bar and the launcher kit do not, nor do the four source crates; what two of them share
goes to `alpheus-vocab`. The rule is held by `alpheus-arch`'s edge test
(`crates/alpheus-arch/tests/it/edges.rs`): `the_graph_only_depends_down` reads `cargo metadata`,
`every_crate_is_classified` fails on a crate with no layer, and `the_rule_bites` is its canary. The
rule is `layer(from) > layer(to)`, so an extraction never adds an exception row; the only edit is
"this crate exists, in this layer", made by the orchestrator in the commit that creates the crate.
The same test confines some dependencies to a few crates: `dbus` to the two bus crates and the
root, `cosmic-text` to `alpheus-paint`, `nucleo-matcher` to the launcher, the toolkit and
`alpheus-surface` to the crates that draw a surface.

Today the edge test holds a transition: the three base crates depend on each other
(`alpheus-paint` and `alpheus-surface` on `alpheus-common`, `alpheus-surface` on `alpheus-paint`),
the daemon's end-to-end tests name `alpheus-keyring-prompt` and `alpheus-launch`, and `cosmic-text`
and the toolkit are named by more crates than the target allows. These are rows of its `ALLOWED`
and `CONFINED` tables, which only shrink. The programs outside the daemon are classified too:
today `alpheus-card` and `alpheus-center` are kits (L4) under their programs, the programs and
`alpheus-arch` are L6.

### The crates

| Layer | Crate | Role | Takes, from `crates/alpheus-daemon/src` today |
|---|---|---|---|
| L0 | `alpheus-common`, `alpheus-paint`, `alpheus-surface` | exist (see [Crates](#crates)) | nothing |
| L0 | `alpheus-base` | the daemon's plain helpers, no feature | `log.rs`, `state_file.rs`, `sys.rs`, `nonblocking.rs`, `inotify.rs`, `clock.rs`, `text.rs`, `argv.rs` (filling an argv template), `images.rs` (a folder's images by name), a `TempDir` behind a `testing` feature |
| L1 | `alpheus-config` | every config struct and its parser, nothing that acts on one | `config/` and every feature's `config.rs` |
| L2 | `alpheus-vocab` | data two crates need and neither owns: the views the bar paints, the asks, `Incoming`, `HookEvent`, `Reads`, `PopupKind`, `OverlayKind`, `ModulePopup`, `Placement`, `Anchor` | the view and ask types; `shell/popup`'s shared types |
| L3 | `alpheus-compositor` | the normalised compositor model and the four sessions | `compositor/`, the Hyprland, niri, Mango and Sway sources, `sources/peer/` |
| L3 | `alpheus-sources` | the other reading threads and parsers, and the supervision of a source thread | `system.rs`, `tray.rs`, `uplink.rs`, `players/`, `value.rs`, `clamp.rs`, resources, backlight, sound, `pipewire/`, `sources/supervise.rs`; the parsers of `watch/` are still to come |
| L3 | `alpheus-sources-dbus` | the system bus's readers and the battery's charge-limit core | `sources/dbus/` |
| L3 | `alpheus-session-bus` | the session bus: codec, MPRIS, the tray's watcher, the notification server's wire | `session_bus/` |
| L4 | `alpheus-bar` | what the bar paints, and the logic it needs about a leaf's data | `state.rs`, `modules/`, `layout/`, `segments/`, `actions/`, `tooltips/`, `placement.rs`, the pointer's geometry, `painter/`, `background.rs`, `switch.rs` (a row's switch), `shutdown.rs` (the scheduled shutdown's words) |
| L4 | `alpheus-launcher-kit` | made in wave F (the launcher's family is about 15k lines, over one crate's guide): the sources the launcher lists, each self-contained | `calc`, `desktop`, `scan`, `sources`, `files`, `symbols`, `history`, `clipboard`, `processes` |
| L5 | `alpheus-<feature>` | one leaf per feature, or per family whose members import each other (`alpheus-popups`: calendar, resources, power; `alpheus-notify`: notify, dnd, portal, failed, config errors; `alpheus-shield`: shield and auto; `alpheus-quick`: quick and Wi-Fi; `alpheus-settings`: settings and center; wave F's `alpheus-launcher`: the launcher, tools, processes and the clipboard's history as modules of one crate, the modes being variants of one `Mode`) | `features/<name>/`, its pure files |
| L6 | `alpheus-daemon` | the binary: `wayland/` (every protocol file, `Dispatch for App`), `shell/`, `startup/`, `appearance`, the pointer's glue, the watch attach code, one mapper per leaf | what stays |

The full list, with sizes and what each crate may name, is §a.2 of the spec. `alpheus-common`,
`alpheus-base` and `alpheus-config` carry a charter as the first line of their `lib.rs` ("nothing
that names a feature, a surface, a bus or a protocol"); `alpheus-vocab`'s is "data that two crates
both need and neither owns; no logic, no I/O": types, constants and accessors of at most five
lines, in at most 14 files, its public lines pinned by a snapshot in `alpheus-arch`.

### The leaf contract

A leaf crate is a plain library. Each clause names what holds it, the compiler first.

| Clause | Held by |
|---|---|
| It depends on lower layers only: no `alpheus-daemon`, no sibling, no Wayland, no `calloop`, no `dbus` | the compiler (the manifest) and the edge test |
| Its state is private; `lib.rs` re-exports the front door only | the compiler (`pub(crate)`, `unreachable_pub` denied) |
| It never learns `App`, `Pass`, the host, a surface or a loop handle | the compiler: those types live in the root |
| It receives what it reads as arguments: `Reads { now, exec, serving }` from `alpheus-vocab`, and plain values | the compiler: nothing else is reachable |
| It answers with one small `#[must_use] enum Out` of its own, by value, no `Vec` per event | a text test in `alpheus-arch` (`leaf_front_door_shape`) |
| An `Out` variant names a request (open, notice, ask, spawn) and never carries the leaf's state | review |
| The root maps the `Out` in one mapper, at most five lines per arm, with no branch on a leaf's state | `map_routing` |
| Its tests build the leaf and its arguments, feed events and compare `Out`s | review, and the crate's own tests |

On `App` a leaf keeps one field of its type, its Wayland glue in the root and one mapper
(`startup/route/`). `App` neither gains nor loses a field by a move; it shrinks when the glue is
rewritten in wave F.

### How one feature asks another

A leaf cannot name another leaf, so there is no lender (a closure that lends one leaf the root's
access to another): its receiving type cannot be named in the sender's crate. There are two ways
left:

1. The asking leaf returns a variant of its `Out` naming the request, with a type from
   `alpheus-vocab` (`Out::Shield(ShieldAsk)`). The root's mapper hands it to the other leaf and,
   when the first needs the answer, hands that back as an input (`on_shield_started(result)`).
2. The leaf reads a fact of the other as an explicit argument the root evaluates (a `&ShieldView`
   from `alpheus-vocab`, a bool).

The type of an ask lives in `alpheus-vocab` and names its sender and receiver in its `//!` header;
`asks_are_a_dag` fails on a cycle. An ask is never dropped, in debug or release.

### The waves, and what a wave may contain

A pure move is the orchestrator running `scripts/split/move.sh` (to be written before wave A): a
`git mv` and a rewrite map of paths, checked by `cargo check`. Its commit is `refactor(<crate>):
move X (scripted)` and changes no code. A move that does not compile after its map is a knot: an
agent cuts it (a call becomes an `Out` variant, a type goes to vocab, glue is split by hand) in
commits that change code and move nothing. Before each wave the integration branch is tagged
`split/pre-<wave>`, its rollback point. What each wave must show before its tag is §d.1 of the
spec.

## Entry points

**The daemon.** `main.rs` calls `startup::run`, which installs the panic hook, limits glibc's malloc
arenas and pins its mmap threshold at 128 KiB (decisions: "Large blocks are always mapped on their
own", so a capture's frame is unmapped when freed instead of staying in an arena), blocks the
terminating signals before any thread exists, takes the single-instance lock (`lock::acquire`),
binds the launcher socket and reads the configuration (`load_settings`). Then `build_app` loads the
fonts, connects to Wayland and builds `wayland::App` and the calloop `EventLoop`;
`insert_core_sources` adds the [mail](GLOSSARY.md#mail) channel, the clock and the
resources timer; `start_modules` and `start_sources` start what the configured modules
[need](GLOSSARY.md#needs); `start_guard` starts the signal thread; `main_loop` dispatches until
`App::stop` is set, then `shut_down`. The loop lives in `startup/mod.rs`; `wayland/mod.rs` holds `App` and
the Wayland handlers.

**The control center.** `crates/alpheus/src/main.rs` calls `app::run::run` (in `crates/alpheus-center/src`), which builds the `App`,
starts the worker (`worker::spawn_with`) and loops: send the requests the `App` queued, draw
(`ui::render`), wait up to 100 ms for an event, hand over the worker's answers, `App::on_tick`.

Without a TTY `alpheus` sends the daemon the `center` verb (`alpheus-common`'s `launcher_ipc`) and exits: the
daemon starts, focuses or closes the managed terminal window that runs `alpheus --managed <token>`, and a
tab or tool switch reaches that window on its control socket (`center_control`, served once per turn by
`app/run/managed/mod.rs`).

**`alpheus-launch`.** `crates/alpheus-launch/src/main.rs` calls `alpheus_launch::run` with the
arguments, the socket path (`launcher_ipc::socket_path`) and the standard streams, and exits with
its return code (see [`cli.md`](cli.md)).

## The daemon's codemap

`crates/alpheus-daemon/src`, by what a file is for. Most folders are *features*: `mod.rs` is the
model, `app.rs` the glue, and the feature's page in [`features/`](features/README.md) says what it
does for the user.

### Two parts: as it is today, and the target

The daemon is being rebuilt around one rule (the spec is
[`superpowers/specs/2026-12-21-features-as-leaves.md`](superpowers/specs/2026-12-21-features-as-leaves.md),
the plan [`superpowers/plans/2026-12-22-features-as-leaves.md`](superpowers/plans/2026-12-22-features-as-leaves.md)).
The code is not there yet. This section keeps the two apart:

- **As it is today** says what the code does now, including where it breaks the target.
- **The target and its rules** says what every new line must follow, and which test enforces each rule.

Where the two differ, new code follows the target and the difference is listed in "As it is today".
Batches are named as in the plan: pilot (P), B1, N, L1 to L4.

That plan stopped on 2026-12-23 and is followed by the split into crates
([Target: the daemon split into crates](#target-the-daemon-split-into-crates)). Its rule stays:
a leaf never names `App` and never touches another's state. What changes is where a leaf lives: in
its own crate, where the compiler holds the rule, instead of `features/` under text ratchets. Below,
"the target" is the shape a feature has inside the daemon before its wave moves it out; where the
crate target says otherwise, it wins.

### As it is today

#### The layout

```
src/
  features/   one folder per feature: battery, bluetooth, wifi, timer, launcher...
  shell/      the popup host's code, the guard, an overlay's close reason, the socket, the runner
  wayland/    the Wayland handlers and surfaces of App
  startup/    assembling the daemon, the loop, the routing of bar messages
  sources/    the machinery the threads and D-Bus share
```

The bar's drawing (`painter/`, `background.rs`, `layout/`, and `grid.rs`, which names the zones' targets over the cell grid of `alpheus-surface`) is still at the root: there
is no `draw/` folder. `lib.rs` and `main.rs` stay at the root. Files move as real work touches
them, never in a sweep.

#### Five places where the code does not match the old text of this file

| What the old text said | What the code does | Fixed by |
|---|---|---|
| The layout has a `draw/` folder | It does not exist; bar drawing is at the root. `layout` is a folder, not `layout.rs` | Create it or drop it from the layout, decided in batch L4 |
| One field per feature | 36 `App` fields are not feature objects (`APP_FIELDS`). The launcher is three loose fields | `App` keeps Wayland handles, `host`, `notify`, `bus` and one object per feature; the launcher is one object (batch L3) |
| A feature does not reach into its host | Features call `popup_*`, `launcher_guarded` and `notify_act` freely: two-way pairs through `App` methods, 15 of them listed in `PAIRS` | The leading rule and its ratchet (below); `PAIRS` goes with the pairs |
| One owner for the session bus | Was two (the tray's `Tray` and `link.rs`, each with its own fan-out). **Fixed in batch N1:** `SessionConn` (`session_bus/conn.rs`) owns the one connection, the tray is a client of it, and `bus_output` (`startup/bus/`) is the one fan-out | Done |
| `shell/` is never a feature's state | `shell/popup` holds the popup's state: `PopupBody` has the state of the menu, the tooltip, the notification panel and the quick panel, plus the keyboard; the calendar, resources, power, timer and media panels are leaves (batch L1a: their state is `CalendarApp`, `ResourcesApp`, `PowerApp`, `TimerApp` and `MediaApp`'s, `PopupBody` names them by a unit variant; each has its own field on `App`, called through the popup routing in `shell/popup/mod.rs` and `kinds.rs`, as the owner decided on 2026-12-23). The `POPUPS` table is gone: `module_toggle` and `module_closed` in `kinds.rs` are `match`es on the kind | `shell/host/` holds the host's state by design; the notification and quick panels' state goes back to their features (L1b, L3) |

#### What else is true today

- `on_bar_message` feeds ten readers in `FEED_ORDER` (batch N3). Of them battery, auto, privacy, hooks and
  the OSD answer from their own object (`on_reading`, `on_message`, `heard`, `privacy_at`) and the root maps the
  answer in an arm; `quick_take`, the portal's mapper and `failed_after_bar` stay `App` methods, since they
  need the panel, the bus and the notice together.
- Batch L1b: do-not-disturb, the displays, the failed-units notice, the configuration errors and Shield mode are
  leaves: `DndApp` (`set`, `apply`, `verb`, `sharing_follow`, `load`, `check_clock`), `OutputsApp` (`done`,
  `event`, `tick`, `verb_guarded`), `Notice::deliver`, `ConfigErrorsApp` and `ShieldApp` (`start`, `readable`,
  `switch`, `allow`, `list`, `mail`, `tick`, `verb`, `picked`, `ask`, ...) answer their own small `Out`, which the
  root maps in `startup/route/outs.rs` and `startup/route/shield.rs` (arms of at most five lines). Batch L1c:
  the dispatch sites (the socket's `Route`, the `Mail` match, the timers, the popups) call the leaf's field and
  hand its answer to the feature's one `map_<feature>` (`map_dnd`, `map_displays`, `map_config_errors`,
  `map_shield`); the pass-through entry methods are gone (`ratchets.rs`, `the_route_holds_one_mapper_per_leaf`).
  A timer's callback is a non-capturing closure given to the leaf's `sync` (`fn(&mut D, Instant)`). Shield takes
  what it reads as explicit arguments (flag watched, panel open, the instant), no `Ctx`, and answers one `Out`,
  a small fixed struct whose `steps()` come in a fixed order, with no `Vec` per event; the root runs each step
  under its own guard, and a worker that cannot start is told to the loop as a failed report, never run inside
  the step. The failed-units feature keeps nine bus-orchestration methods in the route (a figure that only goes
  down). Not a leaf yet: the clipboard (see the plan's L1b note).
- The Wayland handlers route by `surface_id` (`wayland/surface_id.rs`, I7): one lookup over each
  owner's `owns*`, then one exhaustive `match SurfaceId` in `layer.rs`, `pointer.rs` and the keyboard's
  `leave`. `seat.rs` and `outputs.rs` still ask the owners directly.
- The notification server has no handle of its own. `notifications()` resolves it through the
  tray's connection (`SessionConn`), and `notify_act` has 11 call sites in 7 files, each needing all of `App`.
- The keyboard request is derived by the host (`Step::Keyboard`, `keyboard_acquire` has two call
  sites: `seat.rs` and the host's applier). A feature still paints a popup (`popup_paint`: 8 call
  sites in `timer`, `resources`, `power`, `tray`, `notify`, `media`, the route and the applier) and
  the host closes the other overlays when an ask needs it; the target hands these back as an `Out`.
- `App` has 327 methods and its free functions are listed too (`APP_METHODS`, `APP_FREE_FNS`); the
  figures are in `ratchets/`. By file the rows add to 333 (243 under `features/`, 90 in the root: the
  mappers of `startup/route/`, the dispatch, the Wayland glue); the target is about 60 in all. The
  projection from here is 150 to 200: what is left in `features/` are the methods that need
  more than two other objects, and they leave only when their leaf takes its reads as arguments.
  The mappers route and do not decide (`the_mappers_route_and_do_not_decide`: no `if` or `match` on a
  feature's state in a `map_` body; `map_displays` 1, `map_dnd` 1, `map_shield` 2 are left).
  The OSD is a leaf (`osd/app/mod.rs`, `OsdApp` and its `Out`; its Wayland glue is the child module
  `surface.rs`, so the fields are private); the wallpaper's backdrop events and the pad's key are the
  leaves' (`wallpaper::Out`, `NotesApp::key`); the area selector and the colour picker are leaves too
  (`SelectSurface` and `PickSurface` answer `SelectOut` and `PickOut`; `map_select` and `map_pick`
  route; the surfaces' creation stays glue); what stays glue and why is in the plan's L2a and L2b notes.
  The bell's view and the active player still reach the OSD through `osd_hear`, a counted transition.
- Features still name `App` in their `app.rs`, and the methods that must stay on `App` live there
  (`battery_deliver` is one). That is the old rule at work; the target removes it, feature by feature.

#### Who may call whom

Visibility holds today and in the target.

- A feature's submodules are private; `mod.rs` re-exports what others need. The compiler then
  keeps one feature out of another's insides. Where an integration test needs an item, it is
  re-exported `pub`; the submodule stays private. A re-export used only by tests is
  `#[cfg(test)]`, and one used inside the crate is `pub(crate)`. Inside a private submodule an item
  may say `pub`: the re-export in `mod.rs` sets how far it reaches. An item only the feature's own
  files use is `pub(super)`.
- `sources/` keeps the threads, the bus connections and their supervision. What is read and what
  it means belong to the feature.
- What the threads and taps of several features share stays in `sources/`: the charge tap
  (`ChargeTap`, `sources/dbus/tap.rs`) is made by the battery and held in `BatteryApp`, but its
  machinery is the taps' common one. The same holds of `signal.rs` and `fake.rs`.
- A bar message stays in `state.rs` (`Msg::Battery`, `Bar.battery`): the bar's state is what the
  sources said, and a feature's object does not hold it.

### The target and its rules

> **A feature never names `App`, and never touches another feature's state.**

A feature is a leaf object. It owns its state, takes what it reads as explicit arguments and
returns what it wants done. It does not call a sibling, post a bubble, open a popup, bind a
keyboard or arm a timer by itself. The root (`wayland/`, `startup/`, `shell/`) is wiring: it calls
the leaf, maps the answer in one `match`, and runs one refresh pass. `APP_METHODS` is a symptom,
not a goal: it is reported and only goes down.

#### The target layout

The root that remains when the waves are done (the crates it leaves are in
[the crate target](#the-crates)):

```
src/
  shell/      the host (shell/host/), the guard, the socket, the runner
  wayland/    App, the Wayland handlers and every protocol file, surface_id: wiring
  startup/    assembling the daemon, the loop, the refresh pass, one mapper per leaf crate
  features/   until its wave, a feature's leaf; afterwards only its glue (`app.rs`, `surface.rs`)
```

The bar's drawing goes to `alpheus-bar` (wave B), so there is no `draw/` folder; `sources/`,
`compositor/` and `session_bus/` go to the L3 crates.

#### `App` only hands out

`App` holds Wayland handles, `host`, `bus` (the notification service is in it today) and one object per feature, typed with its
full path: `crate::features::` while the feature is in the daemon, its crate's path once its wave
has moved it. Nothing else is added: no method, no free function over `App`.
Today it holds far more (see "As it is today"); the ratchets keep it from growing.

#### The leaf and its `Out`

- A handler takes the event plus only what it reads (`now`, `&dyn Executor`, `serving: bool`,
  `&Bar`), and returns the feature's own small `Out` by value. No `Ctx`, no sink, no `Vec` per
  event. More than four arguments: group them in a small struct of the feature, never a root-wide
  context.
- The root maps each `Out` in one `match` in the router (`startup/route/`), at most five lines per arm.
- Three shared types may appear in an `Out`, because they truly target the host: `PopupAsk`
  (open, close, repaint), `Incoming` (a notice) and `HookEvent`. A fourth needs a line in
  [`decisions.md`](decisions.md). In the crate target these types live in `alpheus-vocab`.
  No global `Effect` enum, no `Box<dyn FnOnce(&mut App)>`, no
  publish/subscribe between features, no free function over `App`.
- A feature that needs another's answer gets it as an argument from the root; a feature that
  wants another to act returns a variant of its `Out`, and the root calls the other.
- The one place a feature may name `App` is its Wayland glue: a `Dispatch` impl or a function that
  takes `QueueHandle<App>`, in a file listed by the ratchet (the orphan rule keeps those impls
  with `App`). The list only shrinks. In the crate target a leaf crate cannot name `App` at all:
  its glue stays in the root (`features/<name>/` or `wayland/`), and the list goes in wave F.
- Tests: one `check(events, expected_out)` helper per feature builds the leaf and compares its
  `Out` by equality; only the routers need `App`.

#### State derived once per loop pass

After each `dispatch`, one `refresh()` pass computes what follows from the facts, in a written
order. Features do not send commands for these:

| Derived | From |
|---|---|
| the keyboard request (`keyboard_wanted()`) | an overlay is shown, or a grabbing popup is shown |
| one popup repaint | the last rows asked in the pass |
| one bubble and panel sync | the notification service's `changed` flag |
| one bar redraw | `dirty` |
| at most one overlay | what is shown; the host closes the others |

The keyboard keeps its own decisions. The pass only hands it the request (`Keyboard::set_wanted`);
keeping, deferring a release while a key is down, and the launcher's kept keyboard stay in
`shell/popup/keyboard.rs` (see "The launcher keeps its keyboard after a close" in
[`decisions.md`](decisions.md)).

#### The host

`shell/host/` is a Wayland-free state machine (`Host`, `Facts`, `Step`) plus a thin applier
(`refresh_host`). It replaces the open and close logic of popups and overlays, the "close the
others" lines at the top of each opener, and the keyboard commands.

- **Facts are read, not stored.** What is shown is held by its owners; the host takes it as `Facts`
  each pass and holds only the asks of the pass: one open slot, one close slot, the last rows.
- **Asks and answers.** An owner asks (`ask_open`, `ask_close`, `repaint`) and gets an answer by
  event (`opened`, or `refused` with its body back). An ask is applied by the refresh that ends
  the same pass, so an answer is never late and carries no token. A token comes only with an open
  that spans passes. A second open ask in a pass supersedes the first, which is answered
  `Refused` with its body: nothing is dropped silently.
- **Steps, in this order:** Prepare (every fallible part, nothing torn down), Close (flush the
  owner, drop, the owner's `closed`), Open, Keyboard, Paint. **Prepare runs before Close**, so a
  popup that cannot open closes nothing. The one failure left after the close is the compositor's
  popup request; the ask is refused and the old popup is gone.
- **Kinds and exclusion.** `PopupKind` is a module popup, a menu or a tooltip; `OverlayKind` is
  the launcher, the notepad, the selector or the picker. A grabbing popup closes the launcher or
  the notepad and replaces another popup. A tooltip is refused while the launcher or the notepad
  is open, and closes nothing. An overlay closes any popup and any other overlay.
- **A bounded loop.** `refresh` runs at most `MAX_STEPS` (8) steps, with a `debug_assert!` at
  the bound. In release it logs a fixed word, refuses the ask, lets go of what `prepare` made, and then runs only closes and releases, so a grab is
  never left behind.
- **Facades.** One remains: `ask_open_now`, for a caller that must know at once whether its overlay
  opened (the launcher's reply to a waiting client, the notepad, the selector, the picker): ask,
  settle, return the result. It is marked `// facade:` and counted. The popups ask and are answered
  in `route_answers`, one `match` on what was asked.
- **The host rests.** `settle` returns at once unless something asked, closed, repainted,
  changed what is shown or left the keyboard out of step with the facts (`Host::touch`: `Popups::install` and `take`, the overlays' closes and fail
  paths, and `ask_open_now` after an overlay's answer). A quiet pass touches none of the host's
  code; a ratchet reads the touch sites in the source.
- **Panic guards.** Every call into an owner from the refresh runs under its guard (`guarded`,
  `launcher_guarded`, `notes_guarded`, `select_guarded`). A panic closes that feature's surface by
  its own fail path (`launcher_fail`, `notes_fail`, `select_close(Error)`), never the bar.
- **Retirement.** A Wayland object the host drops goes through `retired/`, never dropped inside a dispatch.

Rules for any queue that remains (the `Mail` channel, a deferred answer): collapse repeats; a
gone target is a no-op, not an error; never drop silently; tokens only with asynchrony; FIFO, and
an answer joins the tail.

#### The surface lookup

`App::surface_id(&WlSurface) -> Option<SurfaceId>` (`wayland/surface_id.rs`) asks each owner's
existing `owns*` in turn (the bars last: the only scan). The handlers of `wayland/layer.rs`
(scale, closed, configure), `wayland/pointer.rs` and the keyboard's `leave` translate their
callback, look the surface up before any guard and run one exhaustive `match SurfaceId`. A new
surface kind that forgets a handler fails to compile. There is no stored registry: it would be a
second copy of what each owner knows. `wayland/outputs.rs` and `seat.rs` are not surface
callbacks (an output, a capability): they have no chain to replace.

#### One session bus owner, one notification service

- `SessionConn` (`session_bus/conn.rs`; `session_bus::bus::SessionBus` is the wire type it wraps)
  owns the session connection, whether or not the tray module is on: opened once, at the first
  client that needs it (`startup/bus/`, `open_bus`), never reconnected. Media, notifications,
  portal and failed units are clients; the tray is a client too (`router::Tray` holds no
  connection). One `bus_output` does the fan-out, in the order of `BUS_ORDER`.
- `NotifyService` (`features/notify/service/`) is the one door a notice goes through. It holds no
  connection and no `App`: `post` and `act` take the `SessionConn`, and run on the server that
  `SessionConn` keeps (the server answers the bus, so it stays with its connection; the service
  owns the `changed` flag and the live notice of each `NoticeOwner`). A leaf returns
  `Out::Notice(Box<Incoming>)` (battery does); a feature that is not a leaf yet posts through `self.bus.post(..)`
  (one borrow of `BusApp`). Every post or act, and every bus output (the fan-out's `Bubbles` and
  `Panel` steps only mark), sets `changed`; `App::notify_pass` runs twice per loop iteration (before
  and after the settle), routes what the server kept, then syncs the bubbles and the panel once from
  what is marked (I9, `take_changed` read last, so a panic while routing keeps the change). A notice that wants its click back is
  posted with a `NoticeOwner` (`Timer`, `Portal`); the click comes back as a `NoticeClick` and the
  root's match in `notify_activate` routes it to its owner. The service lives in `BusApp` (`bus.notify`),
  beside the connection whose server it runs on, not in a field of `App`: the field and constructor
  ratchets allow no new one. The loop dispatches without waiting while an idle callback is queued
  (at most 8 times in a row): calloop runs only the idles queued before `dispatch_idles`.

#### The feed orders

Two fan-outs carry an order, and each order is one commented constant with a test (I8). Each
position says why it is there, or says "order kept as found, reason not recorded".

**`FEED_ORDER`, the `Mail::Bar` fan-out** (`startup/route/mod.rs`, batch N3; `on_bar_message` loops over it, each feeder under its own panic guard, and maps the answer of the feature in one `match` arm):

| Position | Why |
|---|---|
| Quick | takes a sound message's sink list (and a Wi-Fi, Bluetooth or VPN state) first: the bar never keeps them |
| Osd | reads every sound message (and a passive kind's) before the bar keeps it: its trigger rules compare it with the last one |
| Hooks | a sound or compositor source going down must be known when the privacy indicators it clears reach `hooks_capture` |
| Privacy | reads sound and compositor messages after the hooks |
| Battery, Auto, Portal, Compositor | order kept as found, reason not recorded |
| Bar | the bar's own handling, after the feeders |
| Failed | settles the system count after the bar applied `Msg::Units`; the user manager's read for `Msg::UnitsRead` runs here too (it used to run before the bar, which does nothing with that message) |

The quick panel refreshes at the end if it took something.

**`BUS_ORDER`, the session-bus fan-out** (`startup/bus/order.rs`, batch N1): bus closed, portal mode, media view,
notifications view, user units, then the bubble sync, then the tray's icons, the menu's end with
the bus, a menu closed, a menu opened, a menu changed, and the media popup and panel refreshes,
then the sync (timer, idle callbacks, the tray's frame request). Only three reasons are recorded:
a closed bus is dropped first so every later step sees it gone (the two old fan-outs disagreed;
the link's order was kept); the bubble sync follows the notification view; and a menu close comes
before a menu open (a close and an open can arrive in one batch, and an open handled first would
let the old request's close end the new one). The others: order kept as found, reason not
recorded.

The constants, once they exist, are the contract; this page does not parse into a test.

#### Invariants

Each has a test that enforces it, or will. "(enforced)" means the test exists today; "(target,
batch X)" means the rule is written and its test comes with that batch.

1. **I1a. A feature never names `App`**, except in its Wayland glue (a `Dispatch` impl, a
   `QueueHandle<App>` parameter), in a listed file. `features_name_app_only_in_glue`, a text
   ratchet over a shrinking list that counts every occurrence of the words `App` and `wayland`
   (not lines, so a second `App` on a line costs too; the methods of an `impl App` block are held
   per file by `app_gets_no_new_method`): 282 occurrences in 63 files outside the glue, 20 files
   hold glue; launcher 58, quick 35, settings 22, notify 20 and captures 16 heaviest (measured on
   2026-12-23, after voice went; the ratchet's list is the code's count to the unit, so its sum is
   the figure: `awk -F'[(,)]' '/APP_NAMED_BY_FILE/{a=1;next} /^\];/{a=0} a&&NF>2{s+=$3;n++} END{print s, n}'
   crates/alpheus-daemon/tests/ratchets/features_name_app_lists.rs`). (enforced; each
   leaf batch shrinks the list) `app_is_never_renamed` makes the count sound: no `use ... as`, no
   `type X = ...App`, anywhere in the daemon (a wall, zero today).
   **I1b. A feature never touches another feature's state**: no access to another feature's
   field of `App`, no `crate::features::<other>::` path beyond its front door. An access is
   `<receiver>.<field>` for the receivers `app`, `self` (inside an `impl App` or `impl X for App`
   block only: elsewhere it is a feature's own object), and any name the
   file types `: &App` or `: &mut App` (chosen over "any `.field.` on a non-local value" because
   feature fields such as `timer` or `media` are also names of local fields and would give false
   positives); and a foreign field named in `let App { a, b, .. } = ...` (or `let Self { .. }`
   inside an `impl App`). `features_touch_no_foreign_state`, counted per feature, only down, target
   0: 66 accesses and 36 deep paths today (launcher 17, quick 14, tools 13, notify 6),
   the launcher, quick, tools and notify heaviest. A call to another feature's lender
   (`.with_<feature>(..)`) counts as one access to that feature; the counter stays as a guard.
   The lenders were a **transition**, not a shape: a caller returns an `Out` naming the request and
   the root's mapper delivers it. They are **gone** (`with_dnd` and `with_shield` were the last, removed
   with the launcher's, the quick panel's and `shell/popup/applier.rs`'s asks). `app_hands_out_no_feature_object` counts
   the methods of `App` (any impl block, any file) that return a `&` or `&mut` of a feature's
   object type: zero today, a per-file list that only goes down. Known gaps: a receiver bound by
   `let s = &mut *app;`, a destructuring in a parameter pattern, a free function returning a
   feature's object from `&mut App`. (enforced)
2. **I2. At most one overlay is shown; a grabbing popup is never shown with one; a tooltip is
   refused, and closes nothing, while the launcher or the notepad is open.**
   `host::every_sequence_keeps_the_invariants` (over every sequence of up to four ops) and
   `host::a_tooltip_never_closes_an_overlay`. (enforced)
3. **I3. The keyboard is bound only while something wants it or a key is down**, except the
   launcher's kept keyboard. The host derives the request; `Keyboard` keeps, defers and composes.
   `host::every_sequence_keeps_the_invariants`, `host::the_launchers_close_keeps_the_keyboard_and_a_popups_releases_it`,
   `keyboard::a_deferred_release_runs_only_when_one_was_asked`, `keyboard::a_wanted_keyboard_cancels_a_deferred_release` and the launcher's memory test. (enforced)
4. **I4. A close runs the owner's flush with the state, then drops, then the owner's `closed`.**
   `host::every_sequence_keeps_the_invariants` (the host's order) and
   `guardrails_popup::a_popup_close_is_flush_then_drop_then_closed` (the real close). (enforced)
5. **I5. Every open ask is answered exactly once, `Opened` or `Refused` with its body; a refused
   prepare closes nothing.** `host::every_sequence_keeps_the_invariants`,
   `host::a_refused_prepare_closes_nothing`. (enforced)
6. **I6. Closing a gone target changes nothing.** `host::closing_what_is_gone_is_a_no_op`.
   (enforced)
7. **I7. `surface_id` names the owner each `owns*` names, and a handler routes by one exhaustive
   `match SurfaceId`.** `surface_id::surface_id_agrees_with_owns`, `surface_id::every_surface_id_has_an_arm` (the
   handlers' exhaustive matches are the compiler's). (enforced)
8. **I8. A `Mail::Bar` message reaches the feeders in the order of `FEED_ORDER`, and a
   session-bus message in the order of `BUS_ORDER`.** `route::feed_order_is_the_documented_order`
   (enforced, batch N3; `startup/route/tests.rs`) and `bus::bus_order_is_the_documented_order` (enforced, batch N1;
   `startup/bus/tests.rs`); neither parses this page.
   **I8b. An owner's call from the refresh is guarded: a panic closes that feature, never the bar.**
   `host::a_panicking_owner_closes_itself_only`. The same holds for a feeder of `FEED_ORDER` and a step of
   `BUS_ORDER`: `route::a_panicking_feeder_skips_only_itself` and `bus::a_panicking_step_skips_only_itself`. (enforced)
9. **I9. Only `NotifyService` posts a bubble, and a posted bubble is synced once per pass.**
   `service::one_sync_per_pass`, `guardrails_notify`; the posting features reach the service through `bus.post`, so it is partly enforced: of 21 sites, 1 is a leaf (`Out::Notice`, battery), 11 post and 9 act through the bus. (partly enforced, batch N2)
10. **I10. A Wayland object dropped by the host is retired, never dropped inside a dispatch.**
    `a_released_keyboard_is_retired_then_dropped_after_the_dispatch`. (enforced)
11. **I11. A refresh settles within its step bound.** `host::an_ask_that_cannot_settle_is_refused_at_the_bound` and
    `host::every_sequence_keeps_the_invariants`. (enforced)

Test names marked target are the names the plan gives; they may change when written, and this list
changes with them.

#### The ratchets

Today's ratchets hold the shape of the one daemon crate: their figures only go down, and a rise
fails. `ratchets.rs` and `ratchets/` hold them. In the crate target most of them become compile
errors: a rule the compiler can say replaces its ratchet, a ratchet that stays is a wall (target 0)
or reported only, and no ratchet is a goal. A ratchet changes only in a judge commit. The table is
the target (§e of the split spec); the third column says how long today's ratchet lives.

| Ratchet today | After the split | Until |
|---|---|---|
| `features_name_app_only_in_glue` (`ratchets/features_name_app.rs`, I1a): files under `features/` naming `App`, `crate::wayland` or `QueueHandle<App>` outside the glue list | replaced by the manifest: a leaf crate cannot name `App`; its list loses each leaf's rows in the leaf's wave | wave F |
| `features_touch_no_foreign_state` (`ratchets/features_touch.rs`, I1b), with `app_hands_out_no_feature_object` and `app_is_never_renamed` (`ratchets/app_not_renamed.rs`) | replaced by the manifest (no sibling edge) and the edge test; the `Self::`, lender and accessor evasions have no spelling left | wave F, with the last leaf |
| `ratchets/feature_pairs.rs` (`PAIRS`, 15 pairs) | replaced by the edge test and the cuts of each wave; a pair leaves the list in the commit that cuts it | wave F |
| `ratchets/feature_paths.rs`: `pub mod` at the top of a feature's `mod.rs`, deep `crate::features::<f>::<m>` paths | replaced by `pub(crate)` and `deny(unreachable_pub)` in each crate | the feature's wave |
| `ratchets/features_name_startup.rs` (`NAMED_BY_FILE`): `crate::startup` named by a feature | replaced by the manifest: a leaf cannot name the root | the feature's wave |
| `ratchets/app_methods.rs` (`APP_METHODS_BY_FILE`), `ratchets/app_free_fns.rs` (`APP_FREE_FNS_BY_FILE`), `APP_FIELDS` | stay **reported only**, never a goal; a new method or field still fails; they fall as the glue is rewritten | wave F, removed with the old root's shape |
| `ratchets/map_routing.rs` (`DECISIONS_BY_MAPPER`, `the_mappers_route_and_do_not_decide`), `app_gets_no_new_trait` (`APP_TRAITS`) | stay: root-side text tests; the root cannot read a leaf's private state, which closes the largest hole. Known hole: a decision on a local bound from state, or a condition on a second line | kept |
| the readability set: long functions, nesting, inline tests, type files, folder width, visibility, names, test layout, file order, `size_ceiling.rs` | stay, moved into `alpheus-arch` and run over every crate of the daemon's family; a new crate gets no exception row (`new_crates_have_no_exceptions`) | moved before the first new crate needs it |
| the 29 `guardrails*.rs` files and the log-word tests | stay, as judge files; their file walker is derived from the workspace members, never from a path, so a moved file is read the day it appears, and a canary per rule makes an empty tree fail | kept |
| the memory, `cpu`, headless and private-bus suites | unchanged: they run the one binary | kept |

The new rules, each with a canary, all in `alpheus-arch`: the edge test (written), the vocab
snapshot and `vocab_is_data` (a placeholder waits for the crate), `asks_are_a_dag`,
`leaf_front_door_shape`, `new_crates_have_no_exceptions`, and the tripwires over the test set
(`tests_are_kept`, `test_counts_hold` and `cargo_tomls_are_judged`, written).

#### Inside a feature

The same names in every feature. A file exists only when it has something to hold.

| File | Holds |
|---|---|
| `mod.rs` | the state and the rules, pure; the only way into the feature |
| `bus.rs` | what it reads from, and asks of, D-Bus |
| `audio.rs` | its PipeWire side |
| `panel.rs` | its part of the quick panel, or its own panel |
| `chip.rs` | what the bar shows of it, tooltip included |
| `config.rs` | its section of `bar.toml`, and the check of that section (`BatteryConfig::checked`) |
| `app.rs` | the wiring: its object in `App`. Today it also holds the `impl App` methods that must stay on `App`; in the target it holds only the Wayland glue (a `Dispatch` impl, a `QueueHandle<App>` parameter) and the root maps its `Out` |
| `tests.rs` or `tests/` | its tests; a file's own tests sit in the folder of that file (below) |

A file too big becomes a folder of the same name. A subject none of these names covers gets a file
named for it (`alert.rs`).

The tests of a file are a child module of it: inline, `#[cfg(test)] mod tests { … }` at the end of
the file while they are short (80 lines at most, `alert.rs`, `bus.rs`). Past that:

- in a **folder module**, `tests.rs` beside its `mod.rs` tests that folder, declared from `mod.rs`
  with `#[cfg(test)] mod tests;`; a subject of its own is `<subject>_tests.rs` in that folder
  (`charge/session_tests.rs`), and a big suite is a `tests/` folder inside it. A child module sees
  its parent's private items, so a test reaches what the module keeps private and nothing is made
  `pub` for it.
- a **file module** becomes a folder (`chip/mod.rs`, `chip/tests.rs`), or its tests are
  `chip_tests.rs` beside it, declared from the parent's `mod.rs`.
- **never** a file `chip.rs` with a folder `chip/` holding its tests: a folder named like a file
  suggests code, not tests. `clippy::self_named_module_files` (`deny`, STYLE rule 8) makes the
  shape impossible and `ratchets/test_layout.rs` keeps its list at 0. No `#[path]` on a module
  (`module_paths.rs`), and a `#[test]` only in the places above (`test_places.rs`).

The feature's own `tests.rs` holds only what crosses its files.

#### When code is tidied

| The work | What is tidied |
|---|---|
| A new feature | Born as a leaf crate at L5 (`crates/alpheus-<name>`, see [`CONTRIBUTING.md`](../CONTRIBUTING.md)); its glue and mapper in the root |
| Real work on a feature (it has a spec and a plan) | Its first batch moves the feature to `features/`, then the work starts |
| A small fix | Only the functions it changes; nothing moves |
| A wave of the split | Its scripted moves, then the knots its agents cut, never in one commit |

Moving and changing are never in the same commit. A move changes no behaviour. The guardrails a moved file keeps are in
[`CONTRIBUTING.md`](../CONTRIBUTING.md) ("A move keeps the guardrails"), its header in [`STYLE.md`](STYLE.md). The ratchets in
`crates/alpheus-daemon/tests/ratchets.rs` and its `ratchets/` folder keep the rest from getting worse
(`App`'s fields and methods, file by file; the daemon's root files; public submodules and deep paths
between features; the pairs of features that use each other; long functions) and, over every crate,
what makes code costly to read: functions over 60 lines or nested over 4 blocks, inline tests over
80 lines, constants below functions, several important types in one file, a folder of more than 12
files, a bare `pub` field or feature item, a name like `helper`. See [`STYLE.md`](STYLE.md), "What is
checked". Their figures only go down.

#### Where the restructuring stopped (2026-12-23)

Done: the host (`shell/host/`) with its step bound, guards and tests; the leaves listed under "Where
each feature stands"; the one session-bus fan-out; the ratchets above, including the trait and the
mapper ones. Waiting in the plan (`docs/superpowers/plans/2026-12-22-features-as-leaves.md`): the
captures' flow behind a `Children` handle (designed in the notes, not built), the clipboard,
L3 (the launcher as one object, the notification and quick panels' state back to their features) and L4 (the `draw/` folder or its removal). A new
feature must be a leaf from its first commit: its object, its `Out`, one mapper in `startup/route/`;
in the crate target, in its own crate.

#### Where each feature stands

Each move updates its row. "Moved" means the feature lives in `features/`; it does not mean it is a leaf yet. Leaves today (an `Out` answered through a mapper of `startup/route/`, or its own object): battery, auto, privacy, hooks, dnd, displays, config errors, Shield, the OSD, the wallpaper, the calendar, resources, power, timer and media popups, and the area selector and colour picker; the launcher, quick settings, notifications, the notepad's key and the failed-units notice are partly converted; the clipboard, tray, tools, settings and Wi-Fi are not. A new feature must be a leaf.

| Feature | Where it is | Moved |
|---|---|---|
| Battery (the model, a feature of the bar and the panel) | `features/battery/` (`mod.rs` the model, `config.rs`, `bus.rs` the UPower reader, `charge/mod.rs` and `charge/act/mod.rs` the charge limit, `alert.rs` the low-battery alerts, `app/mod.rs` the object that holds the alerts and the charge tap and feeds them, `chip/mod.rs` the bar's chip and tooltip, `panel/mod.rs` the quick settings row) | yes |
| [Automatic behaviours](features/auto.md) | `features/auto/` (`config.rs` the `[auto]` table; `power.rs`, `shield.rs`, `headset/mod.rs`, `night.rs` the pure machines; `gamma/mod.rs` the one file that speaks `zwlr_gamma_control_v1`; `app.rs` the glue, `AutoApp`) | yes |
| [Bar](features/bar.md) | `segments/mod.rs`, `modules/mod.rs`, `layout.rs`, `grid.rs`, `painter/mod.rs`, `background.rs`, `state.rs` | no |
| [Calendar](features/calendar.md) | `features/calendar/` | yes |
| [Captures](features/captures.md) | `features/captures/` (`mod.rs` the pure flow, `screencopy.rs` the one file that speaks the protocol, `select/mod.rs` and `pick/mod.rs` the models, `select_app/mod.rs` and `pick_app/mod.rs` their surfaces, `encode.rs`, `deliver/mod.rs`, `paths.rs`, `tools.rs`, `record/mod.rs`, `app.rs` the glue) | yes |
| [Clipboard](features/clipboard.md) | `features/clipboard/` (`control.rs` the one file that names the protocol, `device/mod.rs` the device's owner, `app.rs` the glue) and `alpheus-launcher-kit`'s `clipboard/` (`offer/` and `history/`, the pure parts) | yes |
| [Control center](features/control-center.md) (its terminal window) | `alpheus-settings`' `center/` (the pure press) and `features/center/` (`run.rs` the terminal's start and end, `app.rs` the glue) | yes |
| [Displays](features/displays.md) | `features/displays/` (`wlr/mod.rs` the one file that speaks the protocol, `model.rs` and `control.rs` the pure parts, `app.rs` the glue) | yes |
| [Failed units](features/failed.md) | `features/failed/`, `sources/dbus/units.rs` | yes |
| Configuration errors (said on screen once) | `features/config_errors/` (`mod.rs` the once-only rules, `out.rs` its answer; the root posts the bubble) | yes |
| [Hooks](features/hooks.md) | `features/hooks/` | yes |
| [Keyboard](features/keyboard.md) | `segments/mod.rs`, `compositor/`, `sources/mango.rs`, `sources/sway/mod.rs` | no |
| [Launcher](features/launcher.md) | `features/launcher/` (the glue: `host/`, `surface/`, `show/`), `alpheus-launcher` (the pure half: `matching/`, `model/`, `run/`, `view/`, `files/` the recent files and Quick Look, `actions/` the action list, `queries/` the query history) and `alpheus-launcher-kit` (the sources it lists, `symbols/` the `:` tables) | yes |
| [Media](features/media.md) | `features/media/`, `session_bus/mpris/mod.rs` | yes |
| [Notes](features/notes.md) | `features/notes/` (`mod.rs` re-exports `NotesApp`; `text.rs`, `lines.rs`, `keys.rs`, `model.rs`, `view.rs`, `store/mod.rs`, `marks.rs`, `tabs.rs` the pure parts; `app.rs`, `paste.rs`, `surface.rs`, `switch/mod.rs` the glue) | yes |
| [Notifications](features/notifications.md) | `features/notify/`, `features/dnd/` (the do-not-disturb model), `session_bus/`, `features/quick/dnd.rs` | yes |
| [On-screen display](features/osd.md) | `features/osd/` | yes |
| [Portal](features/network.md) (the captive portal's bubble) | `features/portal/` (`mod.rs` the pure machine, `config.rs` `[network]`, `app.rs` the wiring) | yes |
| [Power menu and profiles](features/power.md) | `features/power/`, `sources/dbus/power.rs` | yes |
| [Privacy](features/privacy.md) | `features/privacy/`, `pipewire/graph.rs` | yes |
| [Quick settings](features/quick-settings.md) | `features/quick/` | yes |
| [Resources](features/resources.md) | `features/resources/`, `sources/resources/mod.rs`, `config/resources.rs` | yes |
| [Shield](features/shield.md) | `features/shield/`, `features/quick/shield/mod.rs` | yes |
| [Themes](features/themes.md) | `appearance/mod.rs`, `painter/`, `background.rs`, `placement.rs` | no |
| [Timer](features/timer.md) | `features/timer/` | yes |
| [Tools menu](features/tools-menu.md) | `features/tools/` (the glue) and `alpheus-launcher`'s `tools/` (the pure half) | yes |
| [Tray](features/tray.md) | `features/tray/` (`app/mod.rs`, `bridge/mod.rs`, `menu_app/mod.rs`), `session_bus/` | yes |
| [Wallpaper](features/wallpaper.md) | `features/wallpaper/` (`mod.rs` the pure picker, `decode/mod.rs` and `job/mod.rs` the pure parts, `surface.rs` a backdrop, `app/mod.rs` the leaf); `state_file.rs` stays at the root, shared by several features | yes |
| [Wi-Fi](features/quick-settings.md) (the quick panel's list) | `features/wifi/` (`mod.rs` the list, `attempt.rs` the connection attempt, `follow.rs` the attempt that outlives the panel, `rows.rs` the rows and the `share` tag), `alpheus-wifi-qr` for the QR card, `sources/dbus/wifi/mod.rs` | yes |

### The core

- **`startup/mod.rs`, `startup/`.** Assembles the daemon and owns the loop. `Mail` is what the other
  threads send the loop; `App::on_bar_message` is where a bar message (`Msg`) is applied, and where
  the hooks, the battery alerts and the privacy feed are fed from.
  **Architecture invariant:** the panic hook is installed before any thread starts
  (`the_panic_hook_is_installed_before_anything_else`), and the `started` hook runs only once the
  launcher socket is watched (`hooks_start_after_the_launcher_socket_watch`).
- **`state.rs`, `system.rs`, `config.rs`, `modules/mod.rs`.** `state::Bar` is the pure state: what the
  sources said, nothing else. `system.rs` holds the normalized readings (sound, network, Bluetooth,
  profiles, resources; the battery's types are in `features/battery/`). `config.rs` reads `bar.toml` once at start and defines
  `ModuleId` (the bar's modules in their default order); the sections' structs and checks live in
  `config/` (one file each). `modules/mod.rs` has one row per module (`MODULES`) and the `Needs`
  flags: the sources a module asks for, so that an absent module costs nothing.
- **`layout.rs`, `segments/mod.rs`, `grid.rs`** (the grid is `alpheus-surface`'s, the bar names its zones' `Target`). From state to a screen: each module produces a
  [segment](GLOSSARY.md#segment), `layout` places them left to right in `bar.toml` order and writes
  a `Grid` of cells and click zones, with one `Group` per [block](GLOSSARY.md#block) under the
  block styles. The grid is the tested object; the painter only copies it.
- **`painter/mod.rs`, `painter/`, `background.rs`, `placement.rs`.** Draws a grid into a shared-memory
  buffer with cosmic-text (`Fonts::paint_bar`), then the per-style background pass, the corner
  masks and the opaque region; `placement.rs` says where a bar's
  [layer surface](GLOSSARY.md#layer-surface) sits per style.
  **Architecture invariant:** the legacy 7-colour `Palette` is never named in the daemon's sources
  (`the_daemon_paints_with_roles_never_the_legacy_palette`; the test checks only that).
- **`wayland/mod.rs`, `wayland/`, `shell/popup/`, `list/mod.rs`, `keys.rs`, `retired.rs`.** `App` and its
  Wayland handlers (one `Top` layer surface per output, the pointer, the keyboard); `shell/popup/` has
  `Popups` (the host: the open popup, the shared keyboard, its painting), `OpenPopup` and the [popup body](GLOSSARY.md#popup-body) `PopupBody`; `list/mod.rs` (its `Boxed`, shapes and `padded` are `alpheus-surface`'s) the rows the
  launcher, the menus and the calendar share; `keys/mod.rs` (in `alpheus-surface`, re-exported) the
  keys the surfaces understand; `retired/mod.rs` (same) the Wayland objects that must not be dropped
  inside the loop's dispatch.
  **Architecture invariant:** a released keyboard is retired, then dropped after the dispatch
  (`a_released_keyboard_is_retired_then_dropped_after_the_dispatch`).
- **`deadline.rs`** (in `alpheus-surface`, re-exported). The [deadline timer](GLOSSARY.md#deadline-timer) `DeadlineTimer`: one calloop
  timer at the earliest deadline while there is one, none otherwise. Every feature that needs a time
  owns one; none ticks.
- **`actions/mod.rs`, `nonblocking.rs`.** Click and wheel to command (the workspace command is
  configurable); `NonBlocking` wraps the daemon's only executor and refuses the blocking `run`.
  **Architecture invariant:** every command a click on a full bar can start is on an allowlist
  (`every_click_on_a_full_bar_stays_on_the_allowlist`) and the only system executor is built inside
  `NonBlocking` (`the_only_system_executor_is_wrapped_in_non_blocking`).
- **Small shared files.** `clock.rs`, `inotify.rs` and `watch/mod.rs` (the one inotify wrapper and the
  theme's hot reload), `state_file.rs` (the hardened writer of small state files), `memory.rs`, `sys.rs` (the one `poll`
  wrapper), `lock.rs`, `log.rs`, `text.rs`, `icons.rs`, `backlight.rs`, `session.rs`.
  **Architecture invariant:** inotify lives in `inotify.rs`, `watch/mod.rs` and `features/privacy/camera.rs`
  alone, and only watches (`the_theme_and_camera_watches_only_read`).

### Sources: what feeds the loop

- **`sources/`.** The supervised threads that read the outside world and send bar messages:
  `spawn_source` gives a source its own small-stack thread, a backoff (1 s doubling to 30 s) and a
  "-" on a panic. Here live the compositor sessions (`hypr.rs`, `niri.rs`, `mango.rs`, `sway.rs`),
  the sound source (`sound.rs`, which reads a `pw-dump -m -N -R` child), the resources reader
  (`resources.rs`, no thread: it runs on the loop), the compositor's pid for the kill list
  (`peer/mod.rs`: the kernel's peer credentials of a connection made and dropped at once, on the loop)
  and the system D-Bus thread (`dbus/`, one file per [domain](GLOSSARY.md#domain) plus the taps the
  panels use, see [scope and tap](GLOSSARY.md#scope-and-tap)). Compositor detection is
  `alpheus-common::compositor`; see [`compositors.md`](compositors.md).
  **Architecture invariant:** the compositor's requests are fixed lists and read-only
  (`compositor_requests_are_read_only`, `mango_writes_only_its_request_lines`,
  `sway_writes_only_its_messages`) and its sockets are opened only under `sources/`
  (`compositor_sockets_opened_only_in_sources`); the D-Bus rules are in [Rules](#rules), 4, and
  systemd is held to them too: `sources/dbus/` and `features/` name no acting systemd method and calls
  `subscribe_units(` only from `units.rs` and the files that define or fake it
  (`no_acting_systemd1_method_in_the_daemon`); the only command the daemon keeps running is the
  sound source's `pw-dump` (`the_only_stream_is_pw_dump_monitor`).
- **`compositor/`, `pipewire/`.** The normalized compositor state and its four parsers; the model
  of what `pw-dump -m` says (sinks, sources, defaults and, only when built for privacy, the capture
  graph in `graph.rs`; `tap.rs` is the `SoundTap` the quick panel shares with the sound thread).
  The rest of the daemon sees only these models.
- **`session_bus/` and `tray/`.** The tray and every other session-bus feature on a second,
  non-blocking dbus-rs connection driven by the loop: `conn.rs` (`SessionConn`) owns the one connection and the clients (media, notifications, portal, failed units, the tray); the
  status-notifier watcher (`router.rs`, `Tray`) and host, the dbusmenu menus and the MPRIS and notification codecs live
  here; `features/tray/bridge/mod.rs` and `features/tray/menu_app/mod.rs` connect it to the bar. No thread.
  **Architecture invariant:** the tray's D-Bus is confined and allowlisted
  (`tray_d_bus_is_confined_and_allowlisted`), the portal is read through exactly two members
  (`the_portal_is_read_through_exactly_two_members`), and the files of the tray, the popups and
  the calendar start no thread and no command (`the_tray_spawns_no_thread`, despite its name: it
  checks every file on the `NO_THREAD_NOR_COMMAND` list, which spans several features).
- **`appearance/mod.rs`.** The desktop's light or dark preference, from the portal, on the one
  session-bus connection.

### Features

Each has a page in [`features/`](features/README.md) unless noted.

- **`features/quick/`** ([quick settings](features/quick-settings.md)). The panel under the bar's right end:
  rows and a [detail](GLOSSARY.md#detail) for each list (Wi-Fi is in `features/wifi/`; `bt.rs`, `vpn.rs`, `dnd.rs`,
  `shield.rs`). `mod.rs` holds `Quick`, with `rows.rs`, `keys.rs` and `follow.rs` beside it; `app.rs` the wiring; `state.rs` the state reader;
  `bt_app.rs` Bluetooth's glue. The D-Bus thread reads only while the panel is open, through a
  `PanelScope` and a `Tap`. It never runs a command that is not configured or on the allowlist,
  never puts a password on an argument line, never logs a name.
  **Architecture invariant:** `every_quick_command_stays_on_the_allowlist`,
  `the_quick_model_and_its_state_reader_only_read`,
  `the_wifi_password_goes_to_stdin_only_and_is_wiped_after`.
- **`features/launcher/`** ([launcher](features/launcher.md), keys in [`configuration.md`](configuration.md), verbs in [`cli.md`](cli.md)).
  The application launcher: a centred Overlay box created at open and freed at close. `host.rs`
  decides the socket's requests; `surface.rs` is the Wayland side; `shell/socket/` (and its `glue/`)
  the socket; `scan/mod.rs` the catalog built on a short-lived thread at each open; `features/tools/` (the
  [Tools menu](features/tools-menu.md), a feature of its own) is a mode of the box, `join.rs` there is the one file
  that names the clipboard, Shield and diagnostics for it, and `launcher/tools/diag/mod.rs` (the menu's pure half is `launcher/tools/`) builds the
  diagnostics tools' argv (the scans, the USB events). The kill list (`alpheus-launch --kill`) is
  another mode: `launcher/processes/mod.rs` is pure (the `/proc` snapshot, the rows, the exclusions, the one
  `send`, through a `Signaller` seam) and `features/processes/app/mod.rs` the wiring, with one `DeadlineTimer`
  armed only while the list is open and its second sample or a force-kill question is pending.
  The recent files are another: `files/xbel/mod.rs` (a hand scanner of GTK's `recently-used.xbel`) and
  `files/mounts/mod.rs` are pure, `files/recent/mod.rs` reads and `stat`s the entries on the scan thread
  (delivered as `Mail::Files`, after the catalog), `files/show/mod.rs` starts Open folder's `gdbus` as a
  watched child whose pidfd lives only until it ends, and `files/preview/mod.rs` (with `md5/mod.rs`) is
  Quick Look, loaded on one short-lived `alpheus-preview` thread. `actions.rs` is the list of a row's
  actions that its card and its keys both read; `queries/mod.rs` the opt-in query history.
  **Architecture invariant:** `the_launcher_socket_is_bound_only_in_socket_rs`,
  `every_launcher_activation_stays_on_the_allowlist`,
  `every_tool_run_is_a_configured_argv_with_the_choice_whole`,
  `the_parallel_branches_are_named_only_in_tools_join`,
  `the_kill_list_has_no_panicking_path_and_logs_fixed_words`, `open_folder_watches_only_gdbus`,
  `the_query_history_is_written_only_by_queries_rs`, `the_preview_loader_starts_only_behind_its_running_flag`.
- **`features/notify/`** ([notifications](features/notifications.md)). The model of alpheus's own
  `org.freedesktop.Notifications` server, the bubbles (`bubbles_surface.rs`), the panel under the
  bell and the battery alerts; the server itself is `session_bus/notifications/mod.rs`. It never
  panics on a client's text and never logs it.
  **Architecture invariant:** `every_dnd_change_goes_through_dnd_apply` (`DndApp::apply`),
  `the_notification_server_has_no_panicking_path`, `the_notification_rules_log_nothing`.
- **`features/config_errors/`**. Says a configuration error on screen once: `bar.toml` ignored at startup
  (a bubble held until alpheus serves the notifications) and a bar click whose program cannot start (one
  bubble per module and button). The text of the error reaches the screen only; the log keeps fixed words.
- **`features/osd/`** ([the on-screen display](features/osd.md)). `Watch` decides when a sound change shows
  the [pill](GLOSSARY.md#pill); `surface.rs` is its Overlay surface, with an empty input region,
  dropped after 1.3 s. It reads sysfs and shows; it never writes.
  **Architecture invariant:** `the_osd_only_reads`,
  `the_osd_and_the_bubbles_are_created_on_the_overlay_layer`.
- **`features/media/`** ([media](features/media.md)). The MPRIS players and the popup, fed from
  `session_bus/mpris`.
  **Architecture invariant:** `the_media_files_have_no_panicking_path`.
- **`features/privacy/`** ([privacy](features/privacy.md)). Who holds the microphone, the camera or the
  screen, from the PipeWire capture graph, the compositor's screencast events and (`camera.rs`,
  `camera_app.rs`) a watch on `/dev/video*` plus one debounced `/proc/*/fd` scan.
  **Architecture invariant:** `the_camera_watch_opens_nothing_under_dev`,
  `the_camera_logs_name_no_process`, `the_privacy_module_has_no_panicking_path`.
- **`features/timer/`** ([the focus timer](features/timer.md), the reference feature: `mod.rs` model,
  `app.rs` glue, `popup.rs`) and the scheduled shutdown beside it (`shutdown.rs`, pure). Two
  `DeadlineTimer`s: the timer's, armed only while a timer runs, and the shutdown's, armed only while a
  shutdown is scheduled; the models read no clock.
  **Architecture invariant:** `the_timer_is_wired_through_one_path`,
  `the_shutdown_is_wired_through_one_path`, `the_timer_has_no_panicking_path`.
- **`captures/`** ([captures](features/captures.md)). Screenshots, the area selector, the colour
  picker, and the external annotation, OCR and recording tools. `mod.rs` is the pure flow (one
  capture at a time); `screencopy.rs` the only file that speaks `zwlr_screencopy_manager_v1`;
  `select/mod.rs` and `select_app/mod.rs` the area selector (model and layer surface), `pick/mod.rs` and
  `pick_app/mod.rs` the colour picker; `encode.rs` writes the PNG, `deliver/mod.rs` copies or saves it,
  `paths.rs` names the files; `tools.rs` runs the annotation and OCR tools and `record/mod.rs` the
  recorder, each as a watched child; `app.rs` wires it to the daemon. Nothing is held at rest: the
  frame, the buffers and the surfaces live only while their capture does, the short-lived
  `alpheus-capture` thread only while it encodes and copies, the frame's 5 s `DeadlineTimer` only
  while a frame is awaited, and a watched child's pidfd only while the child runs. The clipboard is
  touched only when the capture succeeded.
  **Architecture invariant:** `screencopy_only_in_screencopy_rs`,
  `the_frame_deadline_is_armed_only_while_a_frame_is_awaited`,
  `the_capture_worker_always_mails_its_ending`,
  `the_recording_signal_reaches_only_the_recorder_alpheus_started`,
  `the_capture_logs_fixed_words_only`.
- **`features/resources/`** ([resources](features/resources.md)). The popup's rows and graphs, from the ring
  of the last 60 samples in `system::Resources`.
  **Architecture invariant:** `the_resources_popup_has_no_panicking_path`,
  `a_resources_tick_repaints_only_an_open_popup_after_applying_the_reading`.
- **`features/power/`** ([the power menu](features/power.md)). The power button's menu; it runs only a
  `[quick]` session command that is set, and reboot and power off ask first.
  **Architecture invariant:** `every_power_menu_activation_is_a_configured_session`,
  `the_power_menu_lets_go_of_its_timer_and_runs_only_its_entry`.
- **`features/failed/`** ([failed units](features/failed.md)). The count: the system manager's is a domain
  of the D-Bus thread (`sources/dbus/units.rs`), the user manager's is read in `features/failed/app/mod.rs`.
  **Architecture invariant:** the user manager is asked for one property (`NFailedUnits`, never
  `GetAll`) and told `Subscribe`, nothing else of systemd's
  (`the_user_manager_is_asked_for_one_property_and_subscribed_to`).
- **`features/shield/`** ([Shield mode](features/shield.md)). A flag file's state, its switch and the
  blocked USB devices, all through commands the user configures; one job at a time on a short-lived
  thread (`run.rs`). It does no root work.
  **Architecture invariant:** `a_shield_action_is_never_a_capture_and_shutdown_stops_the_commands`,
  `the_shield_logs_name_nothing`, `the_shield_watch_is_the_theme_watchs_instance`.
- **`features/hooks/`** ([event hooks](features/hooks.md)). A command of the user's per event, with the data
  in the environment; each event's first value is a [seed](GLOSSARY.md#seed) and the
  [quiet window](GLOSSARY.md#quiet-window) of the first 3 s fires nothing.
  **Architecture invariant:** `hook_logs_carry_fixed_words_only`,
  `the_hooks_are_fed_where_state_changes`.
- **`outputs/`** ([displays](features/displays.md)). The screens' layout through
  `zwlr_output_manager_v1`: `wlr/mod.rs` speaks the protocol, `model.rs` and `control.rs` are the pure
  model and controller (the trial, profiles on hotplug), `app.rs` the glue. It is the one place
  alpheus changes the screens' layout.
  **Architecture invariant:** `outputs_protocol_only_in_wlr_rs`,
  `output_power_management_never_appears`, `the_displays_are_restored_before_the_app_is_dropped`.
- **`features/calendar/`** ([calendar](features/calendar.md)). A month grid under the clock, dates worked out
  in the file (no date crate). It is on the `NO_THREAD_NOR_COMMAND` list.
- **`features/notes/`** (the pad of `alpheus-launch --notes`, [notes](features/notes.md)). A
  plain-text pad of up to nine tabs in the launcher's box; its files are written only through
  `state_file`, their names come from `tabs.rs` alone, and its save timer, paste pipe and tab list
  live only while it is open.
  **Architecture invariant:** `notes_files_are_written_only_through_state_file`,
  `the_notes_timer_and_pipe_live_only_while_open`, `nothing_of_the_tabs_is_resident_while_closed`.
- **`features/auto/`** ([automatic behaviours](features/auto.md)). One pure machine per behaviour (power
  saving, Shield on an untrusted Wi-Fi, the headset pause, the night light), each armed by its own
  `[auto]` key and absent otherwise; `app.rs` feeds them from messages the daemon already receives and
  carries out their orders through the executor. `gamma/mod.rs` is the only file that names the gamma
  protocol. None of them has a timer or a thread of its own: the night light follows the clock's tick.
- **`clipboard/`** (the history, off unless enabled, [clipboard](features/clipboard.md)).
  `control.rs` is the one file that names the data-control protocols and the only `set_selection`;
  text only, bounded, memory only.
  **Architecture invariant:** `data_control_only_in_control_rs`,
  `the_clipboard_selection_is_set_only_by_the_own_source`,
  `the_clipboard_sensitive_hint_type_is_never_received`.

## The control center (`crates/alpheus-center/src`)

- **`app/`** is the state and logic: the `App` that every key, mouse event, worker answer and tick
  changes. `tab.rs` has one `TabSpec` per tab; each tab has `app/<tab>.rs` (items and keys) and
  `ui/<tab>.rs` (rows and shortcut hints). `input.rs` and `keymap.rs` route keys, `mouse.rs` the
  mouse. `worker/mod.rs` is the one place that runs the backends while the program is up, on its own
  thread. `run.rs` is the real program; closing reverts an open display trial through the daemon.
- **`ui/`** draws an `App` (`ui::render`) and returns the map of clickable regions; `rail/mod.rs` is the
  wide layout, `shape.rs` applies the theme's style, `tabs.rs` dispatches to each tab's drawing.
  `theme.rs` and `theme_file.rs` (the one file the Theme tab writes), `external_tools.rs` (handing
  the terminal to a tool such as wiremix) and `fuzzy.rs` sit beside them.

The control center never talks to Wayland or writes to the compositor; every command goes through
the executor. The Diagnostics tab reads `systemctl`, `journalctl` and `coredumpctl` through the executor's
bounded `capture` on the worker, and a system unit's restart runs in the tab's own window so that
the polkit agent can ask (alpheus never runs `sudo` or `pkexec`); see
[the control center](features/control-center.md).
**Architecture invariant:** `every_launched_command_is_on_the_allowlist`,
`systemctl_never_starts_stops_or_changes_the_environment` and
`the_source_never_talks_to_the_compositor_or_the_displays_directly`, in
`crates/alpheus-center/tests/guardrails.rs`.

## The core (`crates/alpheus-paint/src`)

What the bar and the daemon's overlays paint with.
`fonts.rs` loads the font database once (only the faces that prove useful) and shapes and
rasterizes glyphs through cosmic-text; its glyph cache and shape memo are capped (`MAX_CACHE`).
`pixels.rs` has the premultiplied ARGB8888 primitives, `masks.rs` the rounded-corner masks (made on
first use), `frame.rs` the frame of a boxed surface, `memory.rs` the call that hands a peak's freed pages back to the system. `overlay.rs`
holds the pieces every overlay surface is made of: the output's cell grid, the redraw and configure
decisions, the box's size and hit test in cells, the keyboard binding with its repeat, and `Scrim`,
the transparent layer surface that catches a click outside. It is pure but `Scrim`; it knows
neither a grid nor a widget, and what drives it (state, the event loop) stays in each program. It
depends on Wayland only through smithay-client-toolkit, for the overlay pieces, and on neither
ratatui nor D-Bus. It is resident code, so it starts no thread, arms no timer, watches no fd and
runs no command (`the_painting_crate_starts_no_thread_timer_watch_or_command`). Its start-up cost
is measured in `docs/measurements.md`.

**Architecture invariant:** `the_paint_crate_carries_neither_ratatui_nor_dbus` and
`the_painting_crate_starts_no_thread_timer_watch_or_command`.

## The foundation and the client

`alpheus-common` holds `exec/` (the `Executor` trait, `SystemExecutor`, `FakeExecutor`), `config.rs`
(`config.toml`), `theme/` (the 16 roles, hues, presets, `theme.toml`), `backends/` (one trait per
domain), `displays/`, `diagnostics/` (parsers, redaction, the bug report), `compositor.rs` (which
compositor, from its environment variables; it opens no socket) and `launcher_ipc/mod.rs` (the wire
protocol: std only, every size bounded as soon as it is known). `alpheus-launch` is one `run`
function: parse a verb, send one request on `$XDG_RUNTIME_DIR/alpheus-launcher.sock` (owner-only,
mode 0600; the daemon's side is `shell/socket/mod.rs`), print the answer. The control center is its
second client (the Displays tab's verbs, the Diagnostics tab's `failed-refresh`).

## Threads

The daemon is one event loop plus a few threads that block without a timeout:

| Thread | What it does | Started in | Lives |
|---|---|---|---|
| main (the loop) | calloop: Wayland, mail, deadline timers, the socket, inotify, a watched child's pidfd | `startup::main_loop` | always |
| `guard` | waits for SIGTERM, SIGHUP and SIGINT; asks the loop to stop; forces the exit after 1 s (3 s while alpheus records) | `startup::start_guard` | always |
| `compositor` | one compositor session, read-only | `sources::start` (`spawn_source`) | always |
| `sound` | reads the `pw-dump -m -N -R` child's output | `sources/sound.rs` (`spawn_source`) | when the sound source is needed |
| `D-Bus` | the system bus, one connection, blocked on it | `sources/dbus/mod.rs` | when a domain is needed |
| a font thread | cosmic-text's rayon (`RAYON_NUM_THREADS` is 1) | `startup::build_app` | always |
| the launcher's scan | applications, `$PATH`, the command sources, then the recent files (`recently-used.xbel`, `/proc/self/mountinfo` and a `stat` per local entry) | `features/launcher/scan/mod.rs` (`SCAN_THREAD`) | one per open, ends after delivering |
| `alpheus-preview` | one Quick Look read: a thumbnail's decode or a text head | `alpheus-launcher`'s `files/preview/mod.rs` (`LOADER_THREAD`) | only while Quick Look is on and a load runs; one at a time |
| `alpheus-tools` | one Tools entry's state or choices | `alpheus-launcher`'s `tools/read/mod.rs` | only while the Tools box is open |
| `alpheus-shield` | one Shield command or device read | `features/shield/run/mod.rs` | until it has reported |
| `alpheus-capture` | cuts, encodes and copies or saves one capture's frame (or copies a tool's result) | `features/captures/app.rs` | until it has reported (one capture at a time) |
| `alpheus-wallpaper` | decodes the image once and mails one frame per distinct buffer size, waiting for the loop's go after each | `features/wallpaper/app/mod.rs` | until the set ends or goes stale (one at a time) |
| pipe readers | drain a command's output so a full pipe cannot block it | `alpheus-common/src/exec/system.rs` (`drain`) | until the command ends |

At rest, with every module on, the daemon has **six threads**: the loop, `guard`, `compositor`, the
font thread, `sound` and `D-Bus`; everything else exists only while it has work. The count is
recorded in [`measurements.md`](measurements.md). `at_rest_no_wakeups`
(`crates/alpheus-daemon/tests/memory/startup_tray.rs`) asserts that the `sound` and `D-Bus` threads wake 0
times, the whole daemon at most 4 times in 5 s, and the thread count stays at or under 12 (the six
plus transient command reapers).

## Tests

Unit tests sit beside the code. Guardrail tests read the *source files*
(`crates/alpheus-daemon/tests/guardrails.rs`, `crates/alpheus-center/tests/guardrails.rs`,
`crates/alpheus-common/tests/boundaries.rs`). The ratchets of `crates/alpheus-daemon/tests/ratchets.rs`
count what is not tidied yet (`App`'s fields, methods and free functions over it, the files at the daemon's root, the
functions over 60 lines, the readability counts of [`STYLE.md`](STYLE.md)) and fail when a figure
moves or a new offender appears; each only goes down. An inline test module over 80 lines moves out in one of
the shapes of "Inside a feature". Integration tests use a private `dbus-daemon` (never
the session or system bus), fake Hyprland and Mango sockets, a headless sway and fake `pw-dump` and
MPRIS peers; those that need sway are `#[ignore]`d. The [budget tests](GLOSSARY.md#budget-test)
(`crates/alpheus-daemon/tests/memory.rs` and `memory/`) measure [PSS](GLOSSARY.md#pss) and wake-ups of the real
daemon in a release build, see [`measurements.md`](measurements.md). Fixtures are anonymized
captures. Every test must *bite*: [prove-it-bites](GLOSSARY.md#prove-it-bites) and
[`CONTRIBUTING.md`](../CONTRIBUTING.md).
