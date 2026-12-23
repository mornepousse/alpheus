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
   `StartServiceByName` goes to the bus driver (`upower::activate_if_absent`; decisions: "UPower is
   the one service the daemon may start"), and `start_service_by_name_names_upower_alone`
   (`crates/alpheus-sources-dbus/src/dbus/dbusrs_bus/tests.rs`) pins that it can name UPower and nothing else. Two: Bluetooth's
   acting connection, `crates/alpheus-sources-dbus/src/dbus/bt_act/mod.rs`.
   **Architecture invariant:** the `dbus` crate is named only in the files of `DBUS_FILES` (the
   system bus's `dbusrs_bus/mod.rs`, `bt_act/mod.rs`, `crates/alpheus-sources-dbus/src/dbus/charge/act/mod.rs` and four files of `session_bus/`) and the system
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

One Cargo workspace of thirty-five crates in seven layers. **A crate names only crates of the
layers below it.** The table is the judge's (`CRATES` in `crates/alpheus-arch/tests/it/edges.rs`);
`the_graph_only_depends_down` reads `cargo metadata` and fails on an edge that does not go down,
`every_crate_is_classified` on a crate with no layer. The few edges inside a layer are rows of
`ALLOWED`, a list that only shrinks. Each crate's `AGENTS.md` says what to read first.

| Layer | Crate | What it holds | It may name |
|---|---|---|---|
| L0 base | `alpheus-common` | the [executor](GLOSSARY.md#executor) (`exec`), configuration, theme model, the control center's backends, compositor detection, the socket's wire protocol | no crate; no ratatui, no Wayland |
| L0 base | `alpheus-paint` | fonts and their capped glyph caches, pixel primitives, corner masks, the frame of a boxed surface | `alpheus-common` (`ALLOWED`) |
| L0 base | `alpheus-base` | the log, the clock, state files, system calls, inotify, text width, the non-blocking executor | `alpheus-common` (`ALLOWED`) |
| L0 base | `alpheus-surface` | what a layer-shell surface shares: the cell grid and its painting, keys, the [deadline timer](GLOSSARY.md#deadline-timer), retired Wayland objects | common, base, paint (`ALLOWED`) |
| L1 config | `alpheus-config` | every config struct and its parser; nothing that acts on one | L0 |
| L2 vocab | `alpheus-vocab` | plain data two crates share and neither owns: the views the bar paints, the asks, the popup kinds and placement. Types, constants, accessors of at most five lines, at most 14 files (`vocab_is_data`, `vocab_api_is_snapshotted`) | L0 and L1; it names none |
| L3 sources | `alpheus-compositor` | the normalised compositor model, the four sessions (Hyprland, niri, Mango, Sway), the socket's peer lookup | L0 to L2 |
| L3 sources | `alpheus-sources` | the readers (resources, backlight, sound, the PipeWire graph), the supervision of a source thread, and the models the bus crates fill so that readers link no D-Bus (the tray's, the uplink, the players, the notification centre's contract, Bluetooth's calls) | L0 to L2 |
| L3 sources | `alpheus-sources-dbus` | the system bus readers (NetworkManager, UPower, BlueZ, power profiles, systemd's units) and the battery's charge-limit core | L0 to L2, and `alpheus-sources` (`ALLOWED`) |
| L3 sources | `alpheus-session-bus` | the one session connection, its codec, the tray's watcher and host, MPRIS, the notification server's wire, the user's units, the appearance setting | L0 to L2, `alpheus-sources`, and `alpheus-sources-dbus` for the D-Bus plumbing (`ALLOWED`, one way only) |
| L4 models | `alpheus-bar` | what the bar paints (state and messages, the modules' table, layout, segments, actions, tooltips, placement, the pointer's geometry, the painter, the background, the list rows) and the launch of a command (`run`) | L0 to L3; no bus crate |
| L4 models | `alpheus-launcher-kit` | the sources the launcher lists, each self-contained: calculator, desktop entries and their scan, configured sources, recent files' readers, symbol tables, usage history, clipboard history and offer rules, process table | L0 and L1 today; not `alpheus-bar` |
| L4 models | `alpheus-card` | the card the prompts draw: rows, field, `Secret`, the layer-shell loop, `harden` | common, paint; no crypto, no D-Bus |
| L4 models | `alpheus-center` | the control center's state (`app/`) and drawing (`ui/`), a ratatui library | common; no Wayland |
| L5 leaves | `alpheus-displays` | the outputs' model and the decisions of the displays control | L0 to L4, no other leaf (so for every leaf) |
| L5 leaves | `alpheus-popups` | a family: the calendar's month, the resources rows, the power menu | as above |
| L5 leaves | `alpheus-status` | a family: the battery's alert, the media players and their popup, the privacy indicators, the on-screen display's pill | as above |
| L5 leaves | `alpheus-timer` | the focus timer's model, steps, popup, shutdown countdown, lock-screen lookup | as above |
| L5 leaves | `alpheus-notify` | a family: the notification centre and its bubbles' rows, do-not-disturb, the failed-units notice, the captive portal's machine, the configuration errors | as above |
| L5 leaves | `alpheus-shield` | a family: Shield mode's model, worker and USB listing; the automatic behaviours' machines | as above |
| L5 leaves | `alpheus-quick` | the quick settings panel: rows, keys, drawing, the Wi-Fi, Bluetooth, VPN and Shield details, the battery panel | as above |
| L5 leaves | `alpheus-captures` | the flow of one capture, the frame and its maths, paths, delivery, the selector's and picker's models, the recorder, the external tools | as above |
| L5 leaves | `alpheus-notes` | the notepad: text, lines, marks, keys, the model of one pad, tabs and their files, the drawing | as above |
| L5 leaves | `alpheus-settings` | a family: the saved settings laid over `bar.toml`, and the managed control-center window's press | as above |
| L5 leaves | `alpheus-launcher` | the launcher: matching and ranking, the modes, the queries, the run of a choice, the recent files' rank and preview, the Tools menu, the view | as above, and the kit |
| L6 programs | `alpheus-daemon` (binary `alpheus-demon`) | the resident daemon: the loop, Wayland, the socket, startup, and the glue of every feature; it also draws the [wallpaper](features/wallpaper.md) | every layer below; no ratatui |
| L6 programs | `alpheus` | the control center program over `alpheus-center`; without a TTY it asks the daemon for its managed terminal window | center, common; no Wayland, no fonts |
| L6 programs | `alpheus-launch` | the small client of the daemon's socket (`--toggle`, `--dmenu`, `--quick`, ...) | common only |
| L6 programs | `alpheus-lock` | the [lock screen](features/lock.md): `ext-session-lock-v1`, PAM in forked authentication children | common, paint, surface; not the daemon (`the_lock_depends_on_no_daemon`) |
| L6 programs | `alpheus-polkit` | the [polkit agent](features/polkit.md)'s resident: one `poll`, no Wayland, no font, no thread | common |
| L6 programs | `alpheus-polkit-prompt` | the polkit card, one process per request | card, common; no D-Bus |
| L6 programs | `alpheus-keyring-prompt` | gcr's prompter on the session bus, with the `sx-aes-1` crypto | card, common; the crypto crates are here only |
| L6 programs | `alpheus-pinentry` | gpg-agent's PIN card (Assuan on stdin and stdout) | card, common |
| L6 programs | `alpheus-wifi-qr` | the [Wi-Fi QR card](features/network.md): the profile read through `nmcli`, encoded with `qrcodegen` | card, common; no D-Bus |
| L6 programs | `alpheus-arch` | the judge, dev-only: tests over the workspace's sources, manifests, documents and test set | no crate; it reads the others as text |

The same test confines some dependencies to a few crates (`CONFINED`): `dbus` to the two bus
crates, the daemon and the keyring and polkit programs; smithay-client-toolkit to the crates that
draw a surface; `cosmic-text` to `alpheus-paint`, `alpheus-surface`, `alpheus-bar` and the daemon;
`nucleo-matcher` to `alpheus-launcher`. The daemon's end-to-end tests name `alpheus-launch` and
`alpheus-keyring-prompt`, two rows of `ALLOWED`.

`crates/alpheus-common/tests/boundaries.rs` enforces these boundaries from `Cargo.lock`. The control
center re-exports the shared modules (`alpheus::backends`, `config`, `diagnostics`, `displays`,
`exec`).

**Architecture invariant:** the foundation carries no display dependency
(`the_foundation_carries_no_display_dependency`), the control center's state and drawing (`alpheus-center`) no Wayland
(`the_tui_does_not_carry_wayland`), the terminal program no painting nor Wayland (`the_terminal_binary_does_not_carry_painting_or_wayland`), the painting core neither ratatui nor D-Bus
(`the_paint_crate_carries_neither_ratatui_nor_dbus`), the daemon no ratatui (`the_daemon_does_not_carry_ratatui`),
`alpheus-launch` only `alpheus-common` (`alpheus_launch_stays_tiny`), and the D-Bus library stays
in the daemon (`dbus_stays_in_the_daemon`, `neither_zbus_nor_blocking_is_in_the_daemon`).

## How a feature is laid out

A feature is two halves in two crates.

- **The pure half** is a leaf crate (`crates/alpheus-timer/`), or one module of a family crate when
  the feature is small (`crates/alpheus-status/src/media/`). It holds the state, the decisions and
  the drawing, with its tests beside each file. It names no Wayland type, no loop, no socket, no
  bus and never `App`: the daemon is above it, so the compiler refuses.
- **The glue** is the feature's folder in the daemon, `crates/alpheus-daemon/src/features/<name>/`:
  the files that name `App`, Wayland, the loop or the socket. It holds the feature's object in
  one field of `App`, feeds it and carries out what it answers.

**Leaves do not name each other.** Between crates the manifest says so. Inside a family crate
(`alpheus-popups`, `alpheus-status`, `alpheus-notify`, `alpheus-shield`, `alpheus-settings`) the
modules are leaves too, and `the_leaves_of_a_family_crate_name_no_sibling`
(`crates/alpheus-arch/tests/it/family.rs`) fails when one names the module beside it.

**What two features share goes down, never sideways:**

| What is shared | Where it goes |
|---|---|
| plain data that crosses from one crate to another (a view the bar paints, an ask, a popup kind) | `alpheus-vocab` |
| a model a reader fills and a feature reads (the players, the uplink, the tray's items) | `alpheus-sources` |
| shared drawing (the grid's zones, the list rows, the painter) and the launch of a command | `alpheus-bar` |
| a configuration struct | `alpheus-config` |

**The leaf contract.** Each clause names what holds it, the compiler first.

| Clause | Held by |
|---|---|
| It depends on lower layers only: no `alpheus-daemon`, no other leaf, no Wayland, no `calloop`, no `dbus` | the manifest and the edge test |
| It never learns `App`, the host, a surface or a loop handle | the compiler: those types live in the daemon |
| It receives what it reads as arguments (the time, the executor, plain values) | the compiler: nothing else is reachable |
| It answers with a small `Out` of its own, by value; a variant names a request and never carries the leaf's state | review |
| The root maps the `Out` in one mapper of `startup/route/`, with no decision on a leaf's state | `the_mappers_route_and_do_not_decide` |
| Every file of a leaf crate starts no thread and has no panicking call | `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`, over the daemon's lists |

**How one feature asks another.** A leaf cannot name another leaf. Either it returns a variant of
its `Out` that names the request with a type of `alpheus-vocab`, and the root's mapper hands it to
the other leaf (and hands the answer back as an input when one is needed); or it reads a fact of
the other as an argument the root evaluates (a view from `alpheus-vocab`, a bool). An ask is never
dropped.

**A new crate, request or module** needs its row in the judge: `CRATES` for a crate,
`crates/alpheus-arch/classify.toml` for a request or a bar module, `MOVED` in
`crates/alpheus-daemon/tests/support/files.rs` for a crate the daemon links. The test that fails
names the row. A move is scripted (`scripts/split/move.sh`) and is its own commit;
`tests_are_kept` checks that it kept every test.

## Target: what is not done

The split is done: the layers above are the code. What is left is written here and nowhere else.

- **The glue is still `impl App`-shaped.** The files of `crates/alpheus-daemon/src/features/` hold
  about 22 000 production lines, most of them methods on `App`: 326 methods and 36 fields that
  are not feature objects (`APP_METHODS`, `APP_FIELDS` in `crates/alpheus-daemon/tests/ratchets.rs`).
  The counts only go down; no plan rewrites the glue as a whole.
- **Four features stayed whole in the daemon**, pure half and glue together (see "What the root
  still holds"): the wallpaper, the hooks, the tray's bridge and the notification panel.
- **Captures and notes are to become on-demand programs**, started per use as the cards are, so
  that the resident daemon stops carrying their glue. Not designed yet; this is why the
  screencopy protocol file stayed in the captures' glue and did not move to `wayland/`.
- **Two re-exports are kept** in the daemon, the objects `App` holds
  (`features::config_errors::ConfigErrorsApp`, `features::failed::Notice`); `REEXPORTS` in
  `crates/alpheus-daemon/tests/ratchets/reexports.rs` says why.
- **Three judge tests the design named were not written**: a check of a leaf's front door
  (`leaf_front_door_shape` in the spec), one that the asks form no cycle (`asks_are_a_dag`), and
  one that a new crate gets no exception row in the readability ratchets
  (`new_crates_have_no_exceptions`). Review holds the three today.
- **The watch's parsers** (`crates/alpheus-daemon/src/watch/`) did not go down to
  `alpheus-sources`: the theme's hot reload is still one module of the root.

How the split was made, wave by wave, is history:
[`superpowers/specs/2026-12-23-split-in-place.md`](superpowers/specs/2026-12-23-split-in-place.md).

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

`crates/alpheus-daemon/src`, by what a file is for. Most folders are the glue of a *feature*; its
pure half is in its crate ([How a feature is laid out](#how-a-feature-is-laid-out)), and the feature's page in [`features/`](features/README.md) says what it
does for the user.

### What the root still holds, and why

`crates/alpheus-daemon/src` after the split, counted on 2026-12-23 (`find <folder> -name '*.rs' |
xargs wc -l`; the second figure leaves the test files out):

| Folder | Lines | What it is, and why it is in the root |
|---|---|---|
| `features/` | 32 888 (22 236) | the glue of every feature, one folder each: the files that name `App`, Wayland, the loop or the socket |
| `shell/` | 4 985 (3 576) | the popup host (`shell/host/`), the guard, an overlay's close reason, the socket: they own surfaces and the loop |
| `startup/` | 3 310 (2 266) | assembling the daemon, the loop, the routing of bar and bus messages, one mapper per leaf (`startup/route/`), the stop |
| `wayland/` | 2 689 (2 317) | `App`, the Wayland handlers, the surfaces, the seat and the pointer |
| `watch/` | 1 225 (627) | the theme's hot reload: one inotify descriptor on the loop; it repaints `App`'s surfaces |
| `sources/` | 501 (84) | starting the compositor's session thread and describing the session; the readers themselves are in the L3 crates |
| `appearance/` | 371 (183) | the portal's light or dark preference, followed on the session connection |
| `bar_pointer.rs` | 45 | the glue between the seat's pointer event and the band's geometry (`alpheus_bar::pointer`) |
| `lock.rs` | 107 | one daemon at a time: the `flock` |
| `lib.rs`, `main.rs` | 34 | the modules' list and the entry point |

The root gets no new file (`the_daemon_s_root_gets_no_new_file`).

Four features kept their pure code in `features/`, beside their glue:

| Folder | Lines | Why it was not cut |
|---|---|---|
| `features/wallpaper/` | 2 628 (1 344) | its picker, decode and job are tied to the surface and the decode thread they feed; no other feature names them |
| `features/tray/` | 1 946 (1 383) | what is left is the bridge between the session bus and the bar; the tray's model is `alpheus-session-bus`'s and `alpheus-sources`'s. Too small for a crate (the orchestrator's decision at wave D) |
| `features/hooks/` | 1 571 (886) | too small for a crate (the same decision) |
| `features/notify/panel/` | 901 | the notification panel draws the media card of `alpheus-status`: inside `alpheus-notify` it would name another leaf |

In a feature's folder `mod.rs` declares the files and re-exports what the root needs, and `app.rs`
or `app/` is the glue. A feature's submodules are private: the compiler keeps one feature out of
another's insides. An item only the feature's own files use is `pub(super)`.

### The rules of the root

These rules were written before the split, for features inside the daemon. They hold for the root
and for the glue. Where a paragraph below says "target" or names a batch (P, B1, N, L1 to L4), the
rule holds and the batch is history; a leaf's own half is now held by its crate's manifest
([How a feature is laid out](#how-a-feature-is-laid-out)).

> **A feature never names `App` outside its glue, and never touches another feature's state.**

A feature's pure half owns its state, takes what it reads as explicit arguments and returns what
it wants done. It does not call a sibling, post a bubble, open a popup, bind a keyboard or arm a
timer by itself. The root (`wayland/`, `startup/`, `shell/`) is wiring: it calls the leaf, maps the
answer in one `match`, and runs one refresh pass.

#### `App` only hands out

`App` holds Wayland handles, `host`, `bus` (the notification service is in it today) and one object per feature, typed with its
full path. Nothing else is added: no method, no free function over `App`.
Today it holds far more ([Target: what is not done](#target-what-is-not-done)); the ratchets keep it from growing.

#### The leaf and its `Out`

- A handler takes the event plus only what it reads (`now`, `&dyn Executor`, `serving: bool`,
  `&Bar`), and returns the feature's own small `Out` by value. No `Ctx`, no sink, no `Vec` per
  event. More than four arguments: group them in a small struct of the feature, never a root-wide
  context.
- The root maps each `Out` in one `match` in the router (`startup/route/`), at most five lines per arm.
- Three shared types may appear in an `Out`, because they truly target the host: `PopupAsk`
  (open, close, repaint), `Incoming` (a notice) and `HookEvent`. A fourth needs a line in
  [`decisions.md`](decisions.md). These types live in `alpheus-vocab`.
  No global `Effect` enum, no `Box<dyn FnOnce(&mut App)>`, no
  publish/subscribe between features, no free function over `App`.
- A feature that needs another's answer gets it as an argument from the root; a feature that
  wants another to act returns a variant of its `Out`, and the root calls the other.
- The one place a feature may name `App` is its Wayland glue: a `Dispatch` impl or a function that
  takes `QueueHandle<App>`, in a file listed by the ratchet (the orphan rule keeps those impls
  with `App`). The list only shrinks. A leaf crate cannot name `App` at all:
  its glue is in the root (`features/<name>/` or `wayland/`).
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

The ratchets hold the shape of the daemon crate: their figures only go down, and a rise fails.
`ratchets.rs` and `ratchets/` hold them. Between crates a manifest says what a ratchet counted;
inside the daemon the ratchets still count the glue. A ratchet changes only in a judge commit. The
table was written as the split's plan (§e of its spec) and is kept as written: the second column
is what the split did, the third the wave that did it.

| Ratchet today | After the split | Until |
|---|---|---|
| `features_name_app_only_in_glue` (`ratchets/features_name_app.rs`, I1a): files under `features/` naming `App`, `crate::wayland` or `QueueHandle<App>` outside the glue list | replaced by the manifest: a leaf crate cannot name `App`; its list loses each leaf's rows in the leaf's wave | wave F |
| `features_touch_no_foreign_state` (`ratchets/features_touch.rs`, I1b), with `app_hands_out_no_feature_object` and `app_is_never_renamed` (`ratchets/app_not_renamed.rs`) | replaced by the manifest (no sibling edge) and the edge test; the `Self::`, lender and accessor evasions have no spelling left | wave F, with the last leaf |
| `ratchets/feature_pairs.rs` (`PAIRS`, 15 pairs) | replaced by the edge test and the cuts of each wave; a pair leaves the list in the commit that cuts it | wave F |
| `ratchets/feature_paths.rs`: `pub mod` at the top of a feature's `mod.rs`, deep `crate::features::<f>::<m>` paths | replaced by `pub(crate)` and `deny(unreachable_pub)` in each crate | the feature's wave |
| `ratchets/features_name_startup.rs` (`NAMED_BY_FILE`): `crate::startup` named by a feature | replaced by the manifest: a leaf cannot name the root | the feature's wave |
| `ratchets/app_methods.rs` (`APP_METHODS_BY_FILE`), `ratchets/app_free_fns.rs` (`APP_FREE_FNS_BY_FILE`), `APP_FIELDS` | stay **reported only**, never a goal; a new method or field still fails; they fall as the glue is rewritten | wave F, removed with the old root's shape |
| `ratchets/map_routing.rs` (`DECISIONS_BY_MAPPER`, `the_mappers_route_and_do_not_decide`), `app_gets_no_new_trait` (`APP_TRAITS`) | stay: root-side text tests; the root cannot read a leaf's private state, which closes the largest hole. Known hole: a decision on a local bound from state, or a condition on a second line | kept |
| the readability set: long functions, nesting, inline tests, type files, folder width, visibility, names, test layout, file order, `size_ceiling.rs` | stay, moved into `alpheus-arch` and run over every crate of the daemon's family; a new crate gets no exception row (by review: the test was not written) | moved before the first new crate needs it |
| the 29 `guardrails*.rs` files and the log-word tests | stay, as judge files; their file walker is derived from the workspace members, never from a path, so a moved file is read the day it appears, and a canary per rule makes an empty tree fail | kept |
| the memory, `cpu`, headless and private-bus suites | unchanged: they run the one binary | kept |

The judge's own rules, each with a canary, all in `alpheus-arch`: the edge test, the vocab
snapshot and `vocab_is_data`, the family rule, the guards over the moved crates, the living
documents, and the tripwires over the test set (`tests_are_kept`, `test_counts_hold` and
`cargo_tomls_are_judged`). Three the design named were not written
([Target: what is not done](#target-what-is-not-done)).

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
- a **file module** becomes a folder (`<name>/mod.rs`, `<name>/tests.rs`), or its tests are
  `<name>_tests.rs` beside it, declared from the parent's `mod.rs`.
- **never** a file `<name>.rs` with a folder `<name>/` holding its tests: a folder named like a file
  suggests code, not tests. `clippy::self_named_module_files` (`deny`, STYLE rule 8) makes the
  shape impossible and `ratchets/test_layout.rs` keeps its list at 0. No `#[path]` on a module
  (`module_paths.rs`), and a `#[test]` only in the places above (`test_places.rs`).

The feature's own `tests.rs` holds only what crosses its files.

#### When code is tidied

| The work | What is tidied |
|---|---|
| A new feature | Born as a leaf crate at L5, or a module of a family crate (see [`CONTRIBUTING.md`](../CONTRIBUTING.md)); its glue and mapper in the root |
| Real work on a feature that is still whole in the daemon | Its first batch cuts its pure half out, then the work starts |
| A small fix | Only the functions it changes; nothing moves |
| A move between crates | The scripted move, then the knots cut by hand, never in one commit |

Moving and changing are never in the same commit. A move changes no behaviour. The guardrails a moved file keeps are in
[`CONTRIBUTING.md`](../CONTRIBUTING.md) ("A move keeps the guardrails"), its header in [`STYLE.md`](STYLE.md). The ratchets in
`crates/alpheus-daemon/tests/ratchets.rs` and its `ratchets/` folder keep the rest from getting worse
(`App`'s fields and methods, file by file; the daemon's root files; public submodules and deep paths
between features; the pairs of features that use each other; long functions) and, over every crate,
what makes code costly to read: functions over 60 lines or nested over 4 blocks, inline tests over
80 lines, constants below functions, several important types in one file, a folder of more than 12
files, a bare `pub` field or feature item, a name like `helper`. See [`STYLE.md`](STYLE.md), "What is
checked". Their figures only go down.

#### Where each feature is

| Feature | Pure half | Glue in `crates/alpheus-daemon/src/` |
|---|---|---|
| [Automatic behaviours](features/auto.md) | `crates/alpheus-shield/src/auto/` | `features/auto/` (with `gamma/`, `the one file that speaks `zwlr_gamma_control_v1`)` |
| [Bar](features/bar.md), [keyboard](features/keyboard.md), [themes](features/themes.md) | `crates/alpheus-bar/src/` | `wayland/`, `bar_pointer.rs`, `appearance/` |
| Battery (the alert, the chip, the panel, the charge limit) | `crates/alpheus-status/src/battery/`, `crates/alpheus-bar/src/segments/battery/`, `crates/alpheus-quick/src/model/battery/`, `crates/alpheus-sources-dbus/src/dbus/charge/` | `features/battery/` |
| [Calendar](features/calendar.md) | `crates/alpheus-popups/src/calendar/` | `features/calendar/` |
| [Captures](features/captures.md) | `crates/alpheus-captures/src/model/` | `features/captures/` |
| [Clipboard](features/clipboard.md) | `crates/alpheus-launcher-kit/src/clipboard/` | `features/clipboard/` |
| Configuration errors | `crates/alpheus-notify/src/config_errors/` | `features/config_errors/` |
| [Control center](features/control-center.md) (its terminal window) | `crates/alpheus-settings/src/center/` | `features/center/` |
| [Displays](features/displays.md) | `crates/alpheus-displays/src/` | `features/displays/` |
| Do not disturb | `crates/alpheus-notify/src/dnd.rs` | `features/dnd/` |
| [Failed units](features/failed.md) | `crates/alpheus-notify/src/failed/`, `crates/alpheus-sources-dbus/src/dbus/units.rs`, `crates/alpheus-session-bus/src/session_bus/user_units/` | `features/failed/` |
| [Hooks](features/hooks.md) | none: whole in the daemon | `features/hooks/` |
| [Launcher](features/launcher.md) | `crates/alpheus-launcher/src/`, `crates/alpheus-launcher-kit/src/` | `features/launcher/`, `features/processes/` |
| [Media](features/media.md) | `crates/alpheus-status/src/media/`, `crates/alpheus-session-bus/src/session_bus/mpris/` | `features/media/` |
| [Notes](features/notes.md) | `crates/alpheus-notes/src/pad/` | `features/notes/` |
| [Notifications](features/notifications.md) | `crates/alpheus-notify/src/notify/`, `crates/alpheus-session-bus/src/session_bus/notifications/` | `features/notify/` |
| [On-screen display](features/osd.md) | `crates/alpheus-status/src/osd/` | `features/osd/` |
| [Portal](features/network.md) | `crates/alpheus-notify/src/portal/` | `features/portal/` |
| [Power menu](features/power.md) | `crates/alpheus-popups/src/power/`, `crates/alpheus-sources-dbus/src/dbus/power.rs` | `features/power/` |
| [Privacy](features/privacy.md) | `crates/alpheus-status/src/privacy/`, `crates/alpheus-sources/src/pipewire/` | `features/privacy/` |
| [Quick settings](features/quick-settings.md), Wi-Fi, Bluetooth, VPN | `crates/alpheus-quick/src/model/` | `features/quick/` |
| [Resources](features/resources.md) | `crates/alpheus-popups/src/resources/`, `crates/alpheus-sources/src/resources/` | `features/resources/` |
| [Settings](features/settings.md) | `crates/alpheus-settings/src/settings/` | `features/settings/` |
| [Shield](features/shield.md) | `crates/alpheus-shield/src/shield/` | `features/shield/` |
| [Timer](features/timer.md) | `crates/alpheus-timer/src/model/` | `features/timer/` |
| [Tools menu](features/tools-menu.md) | `crates/alpheus-launcher/src/tools/` | `features/tools/` |
| [Tray](features/tray.md) | `crates/alpheus-session-bus/src/session_bus/` (the watcher, `the host`, `the menu sessions)` | `features/tray/` |
| [Wallpaper](features/wallpaper.md) | none: whole in the daemon | `features/wallpaper/` |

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
  **Architecture invariant:** inotify lives in `inotify.rs`, `watch/mod.rs` and `crates/alpheus-status/src/privacy/camera.rs`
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
  systemd is held to them too: `crates/alpheus-sources-dbus/src/dbus/` and `features/` name no acting systemd method and calls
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
  rows and a [detail](GLOSSARY.md#detail) for each list (Wi-Fi is in `crates/alpheus-quick/src/model/wifi/`; `bt.rs`, `vpn.rs`, `dnd.rs`,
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
  that names the clipboard, Shield and diagnostics for it, and `crates/alpheus-launcher/src/tools/diag/mod.rs` (the menu's pure half is `crates/alpheus-launcher/src/tools/`) builds the
  diagnostics tools' argv (the scans, the USB events). The kill list (`alpheus-launch --kill`) is
  another mode: `crates/alpheus-daemon/src/features/processes/mod.rs` is pure (the `/proc` snapshot, the rows, the exclusions, the one
  `send`, through a `Signaller` seam) and `features/processes/app/mod.rs` the wiring, with one `DeadlineTimer`
  armed only while the list is open and its second sample or a force-kill question is pending.
  The recent files are another: `files/xbel/mod.rs` (a hand scanner of GTK's `recently-used.xbel`) and
  `files/mounts/mod.rs` are pure, `files/recent/mod.rs` reads and `stat`s the entries on the scan thread
  (delivered as `Mail::Files`, after the catalog), `crates/alpheus-daemon/src/features/launcher/show/mod.rs` starts Open folder's `gdbus` as a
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
  of the D-Bus thread (`crates/alpheus-sources-dbus/src/dbus/units.rs`), the user manager's is read in `crates/alpheus-session-bus/src/session_bus/user_units/mod.rs`.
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
- **`crates/alpheus-daemon/src/features/displays/`** ([displays](features/displays.md)). The screens' layout through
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
| `sound` | reads the `pw-dump -m -N -R` child's output | `crates/alpheus-sources/src/sound.rs` (`spawn_source`) | when the sound source is needed |
| `D-Bus` | the system bus, one connection, blocked on it | `crates/alpheus-sources-dbus/src/dbus/mod.rs` | when a domain is needed |
| a font thread | cosmic-text's rayon (`RAYON_NUM_THREADS` is 1) | `startup::build_app` | always |
| the launcher's scan | applications, `$PATH`, the command sources, then the recent files (`recently-used.xbel`, `/proc/self/mountinfo` and a `stat` per local entry) | `crates/alpheus-launcher-kit/src/scan/mod.rs` (`SCAN_THREAD`) | one per open, ends after delivering |
| `alpheus-preview` | one Quick Look read: a thumbnail's decode or a text head | `alpheus-launcher`'s `files/preview/mod.rs` (`LOADER_THREAD`) | only while Quick Look is on and a load runs; one at a time |
| `alpheus-tools` | one Tools entry's state or choices | `alpheus-launcher`'s `tools/read/mod.rs` | only while the Tools box is open |
| `alpheus-shield` | one Shield command or device read | `crates/alpheus-shield/src/shield/run/mod.rs` | until it has reported |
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
