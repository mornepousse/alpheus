# Glossary

The words alpheus's code and documents use, in alphabetical order. Where a word is a type or a
file, its name is given so that you can search for it; [`ARCHITECTURE.md`](ARCHITECTURE.md) says
where each lives.

### Ask

What a leaf wants of the host: open a popup or an overlay, close one, repaint (`OpenAsk`, `PopupAsk`). It is
a request, not an action: the host applies it in the refresh pass that ends the same loop pass and
answers by event (`Answer::Opened`, or `Answer::Refused` with the body back), in `shell/host/`.

### argv

A command line as a list of words, the program first, run without a shell. The type `Argv`
(`crates/core/alpheus-common/src/exec/argv/`) is one that has been checked: it is not empty, its program
is not blank and no word holds a NUL. `Override` is the three states of a command that has a
default: the key absent, `[]` (off), or a command of its own.

### Block

A run of adjacent modules that share a `GroupKind`, drawn as one unit by the block styles
(`islands`, `powerline`, `floating`, ...); in the code a `Group` in `alpheus-surface`'s `grid/mod.rs`, opened by
`layout::opens_group` when the kind changes, and empty under the `flat` style. Several modules can
form one block (sound, network, Bluetooth and battery are the `Status` kind); most others are a
block of their own.

### Budget test

A test in `crates/shell/alpheus-daemon/tests/memory.rs` or its modules in `tests/memory/` that starts the real daemon and asserts a memory
or wake-up bound; it refuses a debug build, so it is run in release (see
[`measurements.md`](measurements.md)).

### calloop

The event-loop library the daemon is built on: it waits on file descriptors, channels and timers
and calls one callback per source; Wayland (through smithay-client-toolkit) is one of them.

### Captive portal

A Wi-Fi network whose login page must be visited before it routes anything. NetworkManager reports
one only when a connectivity check URI is set; alpheus then gives one bubble per episode and opens
the page on a click, through `[network] portal` ([the network's extras](features/network.md#the-captive-portal)).

### Chip

The small block a module draws in the bar for a state, a glyph and sometimes a text: the timer's
`TimerChip` (`features/timer/mod.rs`) is the example.

### Deadline timer

`DeadlineTimer` in `alpheus-surface`'s `deadline.rs`: one calloop timer set to the earliest deadline while there is one
and absent otherwise, so a feature that waits for a time costs no wake-up at rest.

### Derived state

What the refresh pass computes from facts once per loop pass, so that no feature commands it: the
keyboard request, the popup repaint, the bubble sync, at most one overlay. In part: the host derives
the keyboard request (`Step::Keyboard`) and the one overlay, but a feature still calls `popup_paint`
to draw its open popup again.

### Detail

A second page of the quick settings panel opened from one row (Wi-Fi, Bluetooth, VPN,
do-not-disturb duration, outputs, Shield's blocked devices); in the code `crates/shell/alpheus-quick/src/details/wifi/`,
`crates/shell/alpheus-quick/src/details/bt/mod.rs`, `crates/shell/alpheus-quick/src/details/vpn/mod.rs`, `crates/shell/alpheus-quick/src/details/dnd.rs` and `crates/shell/alpheus-quick/src/details/shield/mod.rs`.

### Domain

One system service the D-Bus thread follows, the `Domain` enum in `crates/shell/alpheus-sources-dbus/src/wire/domain.rs`: network,
Bluetooth, battery, power profile and systemd's failed-units count. A signal re-reads only its own
domain.

### Executor

The `Executor` trait in `alpheus-common/src/exec/executor.rs`, the only way alpheus starts an external
program: `SystemExecutor` (`exec/system.rs`) in production, `FakeExecutor` in tests, and `NonBlocking` in the daemon,
which refuses the call that would block the event loop.

### Facade

A synchronous wrapper that lets a caller ask the host and get the result at once. One is left,
`ask_open_now` (`shell/popup/applier.rs`), marked `// facade:`: the overlays' owners open their
surface on its answer.

### Feed

`Feed<T>` in `state/feed.rs`: what the bar knows of one source, `Waiting` (nothing received yet, drawn as
nothing), `Down` (the source is gone, drawn as a dimmed dash) or `Ready(T)`.

### Glue

The half of a feature that talks to the outside (clock, files, processes, Wayland, the bus), in
`app.rs`; the other half, the pure model in `mod.rs`, is handed everything it needs. In the target
the only glue that may name `App` is Wayland glue (a `Dispatch` impl, a `QueueHandle<App>`
parameter).

### Guardrail

A test that reads the source files and fails on a forbidden pattern (a write to the compositor, a
D-Bus method that acts, a thread in a file that must have none); they are in
`crates/*/*/tests/guardrails.rs` and the `boundaries.rs` tests of each group.

### Host

`shell/host/`: the Wayland-free state machine that decides which popups and overlays are shown, with a thin
applier. It reads the facts, holds only the asks of the pass, and runs the steps Prepare, Close,
Open, Keyboard, Paint (`Step`).

### Layer surface

A Wayland surface of the layer-shell protocol (`zwlr_layer_surface_v1`) that a compositor draws at
a fixed layer: the bar is `Top`; the launcher, the bubbles, the OSD pill and the notes pad are
`Overlay`.

### Leaf

A feature that owns its state, takes what it reads as explicit arguments, returns its own `Out`, and never
names `App` or touches another feature's state (invariants I1a and I1b). The root calls it and maps the answer.
Target; no feature is fully one yet.

### Mail

The `Mail` enum in `startup/mail.rs`: what the other threads send the event loop through one channel (a
bar message, a finished launcher scan, a Shield result, ...). Each message is handled on the loop's
thread.

### Managed window

The one terminal window the daemon starts for the deep tools (the control center, `nmtui`, `wiremix`,
the Diagnostics tab's actions): app id `alpheus`, running `alpheus --managed <token>`. A press of the `center` verb
starts it, brings it to the front or closes it; the daemon keeps one `Option<Managed>` and only ever
touches the window it started (`docs/features/control-center.md`).

### Message

A `Msg` in `state.rs`: one thing a source said (the compositor's state, the clock, the sound, a
battery reading). `App::on_bar_message` applies it to `state::bar::Bar`.

### Module

An entry of `modules` in `bar.toml`, a `ModuleId`: something drawn in the bar. A *feature* is any
folder with a model and its glue; the notes pad and the clipboard history are features, not
modules.

### Needs

The `Needs` bit flags in `state/modules/table.rs`: the sources a module asks for. `startup::wanted` reads them
from the `modules` list, so a module that is not listed starts nothing.

### Night light

The warm tint of the screen at night, applied by the daemon through the compositor's gamma
(`zwlr_gamma_control_v1`, `features/auto/gamma/mod.rs`), either from the quick panel's row or from
`[auto] night_light` ([automatic behaviours](features/auto.md#night-light)).

### Out

A leaf's small typed outcome (`battery::Out`, `shield::Out`; `BusOutput` is the existing example),
returned by value and mapped by the root in one `match`. It may embed the three shared types: `PopupAsk`,
`Incoming` and `HookEvent`.

### Pill

The small bar of the on-screen display that shows a volume, microphone or brightness level for a
moment (`features/osd/`); also the module-colours mode `pills` (`module_colors = "pills"`), which fills a
block with its hue.

### Popup body

Today the `PopupBody` enum in `shell/popup/popup_body.rs` (in the target each panel's state goes back to its
feature, and the host keeps the surface and the kind): what an open popup shows (a tray menu, the calendar, a tooltip,
the media popup, the notifications panel, the quick panel, the power menu, the privacy list, the
resources popup, the timer). A popup is an `xdg_popup` hung from the bar's layer surface, one at a
time, dropped whole on close.

### Prepare

The host's first step of an open: every part that can fail (the xdg shell, the bar surface, the shared
memory pool, the positioner) is done while the old surface is still shown. A refusal closes nothing.

### Prove-it-bites

The rule that every test is shown to fail when the code it guards is broken: apply a mutation,
see the test go red, restore it (see [`CONTRIBUTING.md`](../CONTRIBUTING.md)).

### PSS

Proportional set size, the memory figure alpheus is measured in: a process's share of each page it
maps, read from `/proc/<pid>/smaps_rollup`; the budget tests print it and, for leak bounds, assert
`Anonymous:` (heap, stacks, written data) instead.

### Quick Look

The launcher's preview of a file row (`Ctrl+Space`): an existing thumbnail or the head of a text
file, decoded on one short-lived thread ([the launcher](features/launcher.md#quick-look)).

### Quiet window

The first 3 seconds after the daemon starts (`QUIET` in `features/hooks/mod.rs`), during which a change
only moves a hook's seed and fires nothing.

### Role and hue

The 16 colour *roles* (`bar_bg`, `fg`, `accent`, ...) and 7 *hues* (red to purple) of a theme, in
`alpheus-common/src/theme/roles.rs` and `alpheus-common/src/theme/hues.rs`; everything alpheus paints takes its colours from them.

### Scope and tap

A `Tap` (`crates/shell/alpheus-sources-dbus/src/session/taps/tap.rs`) is how the loop tells the D-Bus thread what to read for an open
quick panel: a `PanelScope` (`Closed`, `Row` or `Detail`) plus a socket pair the thread polls beside
the bus. The thread reads and follows only what the scope covers, and nothing when it is `Closed`.

### Seed

A hook event's first observed value (`features/hooks/mod.rs`): it is stored, never fired, so that the state
at start does not run a hook; only later changes (edges) do.

### Segment

What one module contributes to a bar: a `Segment` in `layout/segment.rs` (pieces of text with styles and
click targets: `Piece`, `layout/piece.rs`). `layout` places the segments left to right; a module with nothing to show returns
none.

### Source

A thread, supervised by `spawn_source` in `sources/compositor.rs`, that reads one part of the world (the
compositor, PipeWire, the system bus) and sends the loop messages, with a backoff when it goes
down. (The launcher's `[[sources]]` are a different thing: commands that list entries.)

### TUI

The terminal user interface; here, the control center (`alpheus`, built with ratatui), called the
TUI in the code.

### Verb

One request that `alpheus-launch` sends the daemon over its socket (`--toggle`, `--quick`,
`--osd`, `--dnd`, ...); the wire format is `alpheus-ipc/src/launcher_ipc/request.rs`, the list is in
[`cli.md`](cli.md).

### Wake-up

A voluntary context switch of a daemon thread: it blocked, then ran again. The budget tests read it
from `/proc/<pid>/task/*/status` and assert that it stays at zero, or under a small stated bound,
at rest.
