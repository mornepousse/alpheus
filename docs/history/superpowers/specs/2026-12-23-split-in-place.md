# Splitting alpheus-daemon in place, family by family

2026-12-23: done. The present layout is described in `docs/ARCHITECTURE.md` ("Crates", "How a feature is laid out") and in each crate's `AGENTS.md`; this file is the record of the design.

Date: 2026-12-23. Status: design for the owner's review; nothing is built. Branch `docs/shell-design`.
Companions: `2026-12-23-harness.md` (the oracle, built first) and `2026-12-23-agent-rules.md` (how agents work,
proposal). Supersedes `2026-12-23-alpheus-shell.md` ("beside"), which stays as the record of what was weighed.

Inputs: the four research notes (`notes/2026-12-23-research-{rewrites,crate-layout,agents,wayland-shells}.md`,
cited "RW", "CL", "AG", "WS"), the three inventories (`notes/2026-12-23-shell-inventory-{core,bar,overlays}.md`),
`notes/2026-12-23-asks-between-features.md` ("asks"), `docs/ARCHITECTURE.md`, `docs/STYLE.md`. Figures marked
"measured today" were counted on this branch with `grep` over `crates/alpheus-daemon/src` and are orders of
magnitude (they include `#[cfg(test)]` paths).

**Owner decisions of 2026-12-23, all kept**: split in place, no second daemon and no second system; order is
harness, then protections for agents, then extraction family by family; Mango and Sway first, Hyprland and niri
keep working as today; all 23 bar styles; `bar.toml` read at start and the theme reloaded hot; the "awaiting
confirmation" decisions kept; the launcher keeps its keyboard after closing; one process; lightness first; the
owner is the only user, so a behaviour may break if it is noted, but the daemon runs every day.

**Second round of owner decisions, 2026-12-23, all kept (this revision answers the critical review of `f6423b3f`)**:

1. **Lean version.** A pure move is done by a **script**, not by an agent: `git mv`, a path rewrite (`sed` or a
   small script, committed), then `cargo check`. The compiler verifies it; it gets no agent and no review of its own.
   Agents are used only for the real knots: breaking cycles, the vocab crate, the config crate, and glue that must be
   split by hand. **One review per wave**, not per batch. The harness is cut to its essentials (`harness.md`). Every
   cost in this document is re-counted honestly (§d.4).
2. **A real-use stop after every wave.** The owner runs the daemon built at the end of the wave, on his machine,
   before the next wave starts. It is written into each wave's done criterion (§d.1).

**Settled questions, written in** (they were open questions of the first draft):

- The "22 leaves" of the owner are `ARCHITECTURE.md:589` (17 leaves plus 5 partial). The waves are **built from the
  measured graph** (§a.3), not from that list.
- `alpheus-tools` (tools, processes, center, settings) and `alpheus-notify` (notify, dnd, portal, failed,
  config_errors) keep their families.
- There is a single judge crate, `alpheus-arch`.
- The integration machine is **pc-simu**.

The only questions left for the owner are the two at the end of `agent-rules.md` (approval of the hook and the
`settings.json` change; approval of 2 to 3 tasks per agent).

## 0. What this design is, in six sentences

`crates/alpheus-daemon` stays the one binary (`alpheus-demon`, same names, same lock, socket and log words). Code
leaves it **by moving**, folder by folder, into new crates of the same workspace; the moves are **scripted** and
checked by the compiler, and the binary behaves the same (the harness proves it). A crate is cut only along a line
the compiler can then hold: its `Cargo.toml` names only crates below it, so a leaf **cannot** name `App`, a
sibling, Wayland or D-Bus. What the compiler cannot say is a short text test or review (§c, §e). The work is five
**waves**, each ending in a tag, a review and a real-use stop by the owner (§d). The root (`alpheus-daemon`)
shrinks to Wayland, the loop, the host, the socket, the bar's pointer glue and one mapper per leaf, and is tidied
only after the leaves are out (§d, wave E).

The evidence behind the shape: every successful Rust migration kept a working binary at each step and swapped one
bounded component at a time (RW §0.2); the warnings are about the from-scratch rewrite (RW §0.1); a crate split pays
in incremental `check` and `cargo test -p <leaf>`, not in clean or release builds (CL §2); and boundaries last where
a dependency is excluded or a second consumer exists (CL §3), not where size alone says so.

## a. The target layout

### a.1 Layers and the one rule

The first draft put the bar below the compositor, the sources and the buses. The code says the opposite: the bar's
model **names** them (`layout/mod.rs:29` names `CompositorState`; `state.rs:22,29,81` name `CompositorState`,
`session_bus::icons::TrayIcon` and `sources::dbus::Uplink`; `actions/mod.rs:28,33` name `Workspace`, `Gesture`,
`Orientation`; `segments/mod.rs:23,33-34` name `CompositorState`, `Status`, `TrayIcon`; `modules/mod.rs:26`, `actions`
`:34` and `watch/mod.rs:30` name `shell::popup::{ModulePopup, PaintCtx}`). So the bar sits **above** them.

```
L6 root      alpheus-daemon            Wayland, loop, host, socket, the bar's pointer and appearance glue, the watch attach
                                       code, one mapper per leaf; the binary
L5 leaves    alpheus-<feature> ...     one crate per feature or per family; private state; `Out`
L4 models    alpheus-bar, alpheus-launcher-kit      what the bar paints; what the modes of one family share
L3 sources   alpheus-compositor, -sources, -sources-dbus, -session-bus      readers and the normalised compositor model
L2 vocab     alpheus-vocab             data that crosses from one crate to another; defined by neither side
L1 config    alpheus-config            every config struct and its parser, built from moves only
L0 base      alpheus-common, -paint, -surface (exist), -base (new)
```

The first draft's numbering had the compositor, the sources and the buses at "L2" and the bar at "L3" in the
owner's reading; with `alpheus-config` and `alpheus-vocab` as their own low layers the numbers shift by two, the
**order** is the owner's. **Rule: a crate depends only on lower layers.** An edge between crates of the same layer
is forbidden (so the bar and the launcher-kit never name each other, and the L3 crates never name each other:
what two of them share goes to vocab), with one exception the orchestrator decided at wave B: the two bus crates,
`alpheus-sources-dbus` and `alpheus-session-bus`, may name `alpheus-sources` and `alpheus-compositor` (the
readings' types of `system.rs`, `supervise`, the normalised model); each such edge gets its row in the edge
test's `ALLOWED` when the bus crate exists. `alpheus-sources-dbus` exists and has its row over
`alpheus-sources` (it does not name `alpheus-compositor`, so that row is not written: a row with no edge fails).
`alpheus-session-bus` has its row over `alpheus-sources` since the tray's models went there (below).
**The models the bar paints live in `alpheus-sources`, not in a bus crate**: `tray.rs` (`ItemKey`, `Status`,
`Gesture`, `Orientation`, `Icon`, `TrayIcon`, the glyphs) and `uplink.rs` (`Uplink`). They are plain data a reader
fills; what reads a D-Bus value into them stays in the bus crates, which re-export them under their old paths. So
`alpheus-bar` depends on no bus crate and links no `dbus` (`dbus_stays_in_the_daemon`, no exception row).
A second exception, the orchestrator's decision when `session_bus/` was cut: `alpheus-session-bus` may name
`alpheus-sources-dbus`, one way only and with one `ALLOWED` row. Reason: that crate holds the D-Bus plumbing
both buses share, and a third crate for three names would cost more than the edge. The session bus names
exactly three of its `pub` items, each by a plain path: `dbus::PROPERTIES`, `dbus::BUS_DRIVER` and
`dbus::dbusrs_bus::sig`; a fourth name is a finding. It names `alpheus-sources` for the tray's
models alone (its second row), and not `alpheus-compositor`. `alpheus-sources` and `alpheus-compositor` do not name each other:
measured at the move, no file of either imports the other. Programs outside the daemon (`alpheus`, `alpheus-lock`, `alpheus-polkit`,
`alpheus-card`, `alpheus-keyring-prompt`, `alpheus-pinentry`, `alpheus-launch`, `alpheus-center`, `alpheus-wifi-qr`)
are classified too, as L6 or L5, so that an unclassified crate fails (§a.4).

**What stays in the root, and why** (each is named in the evidence above and in the code):

- `appearance` (`appearance/mod.rs:30` names `wayland::App`, and `:25-28` the bus host): the portal watcher is glue;
  its pure part (the colour-scheme parse) may move down at wave B only if it is separable by a script.
- the `bar_pointer` glue (`bar_pointer.rs:14,98` name `wayland::App`, `bar_index`, and implement `Placement` methods
  in the root). The pointer *geometry* moves to the bar; the event glue stays.
- the `watch` attach code (`watch/mod.rs:30-32,413` name `PaintCtx`, `startup::describe`, `App`, `ShieldApp`). The
  parsers and the inotify bookkeeping go to `alpheus-sources`; the code that mutates `App` stays.
- `ModulePopup`, `Placement`, `Anchor` and `PaintCtx` (today `shell::popup`) **move down**: they are what the bar,
  the actions and the watch all name, so they go to `alpheus-vocab` (data and two pure geometry methods; an honest
  exception to the vocab limit of §a.4, written in its charter).

### a.2 The crates

28 new crates plus the root (`alpheus-config` is the addition); with the three existing foundation crates that is
about 32 in the daemon's graph. Sizes are production lines measured today (`crates/alpheus-daemon/src`), to be
re-counted at each wave. The "May name" column is checked against the **real imports** in the daemon today (a
crate row that the code does not support is the failure to avoid): where today's code names a higher layer, the
cut is listed in §a.3.

| Layer | Crate | Takes (today's path in `crates/alpheus-daemon/src`) | Lines | May name |
|---|---|---|---|---|
| L0 | `alpheus-common` | exists: `exec`, config parsers, theme, `launcher_ipc`, compositor detection | — | std |
| L0 | `alpheus-paint` | exists: fonts, glyph caches, pixel primitives | — | `cosmic-text` (only here) |
| L0 | `alpheus-surface` | exists: cell grid, boxed frame, `Retired`, keys, `deadline` | — | smithay-client-toolkit (as today; `wayland-client` and `calloop` reach it only through the toolkit's `reexports`) |
| L0 | **`alpheus-base`** | `log.rs`, `state_file.rs`, `sys.rs`, `nonblocking.rs`, `inotify.rs`, `clock.rs`, `text.rs`, and the launcher's test helper `TempDir` behind a `testing` feature | ~1.4 k | std, libc, `alpheus-common` (`nonblocking` wraps its executor), `unicode-normalization` and `unicode-width` (`text`, `width`) |
| L1 | **`alpheus-config`** | `config/` (`BarConfig`, `ModuleId`, `Binding`, `Verb`, the assemble step) **and every feature's config struct**: `AutoConfig`, `NightLightConfig`, `BatteryConfig`, `NetworkConfig`, `VoiceConfig`, `QuickConfig`, `LauncherConfig` and `read_config`, ... | ~5 k | base, common |
| L2 | **`alpheus-vocab`** | the views the bar paints (`NotifyView`, `MediaView`, `TimerChip`, `ShieldView`, `Privacy`, `PowerState`, `ChipLook`), the asks (`ShieldAsk`, `DndVerb`, `Sharing`), `Incoming`, `HookEvent`, `Reads`, `PopupKind`, `OverlayKind`, `quick::WIDTH`, `Control`, `Focus`, `ModulePopup`, `Placement`, `Anchor`, `PaintCtx` | ≤ 14 files, data only (§a.4) | base, common, config |
| L3 | **`alpheus-compositor`** | `compositor/` (the normalised model), the four sessions `sources/{hypr,niri,mango,sway}` and `sources/peer` (the socket's peer lookup) | ~3.5 k | base, vocab (as moved it names base only) |
| L3 | **`alpheus-sources`** | the other threads and parsers: `system.rs`, the tray's models (`tray.rs`) and the uplink (`uplink.rs`) that the bus crates fill and the bar paints, resources, backlight, sound and the PipeWire graph, `sources/supervise.rs`, `watch/` parsers | ~3 k | base, common, vocab, config, and paint (`sound.rs` calls `memory::release_memory`) |
| L3 | **`alpheus-sources-dbus`** | `sources/dbus/` (the system bus readers) **and the battery charge-limit core** it names today (`ChargeAct`, `Charging`, `DbusChargeAct`, `Keeper`, `Limitable`: `sources/dbus/mod.rs:55`) | ~3.5 k | `dbus` (only here and below), base, vocab, config, and `alpheus-sources` and `alpheus-compositor` (orchestrator's decision at wave B, an `ALLOWED` row each) |
| L3 | **`alpheus-session-bus`** | `session_bus/` (codec, MPRIS, tray watcher, notification server wire) | ~6.4 k | `dbus`, base, common, config, vocab, and `alpheus-sources-dbus` for `PROPERTIES`, `BUS_DRIVER` and `dbusrs_bus::sig` (the orchestrator's decision, §a.2) |
| L4 | **`alpheus-bar`** | `state`, `modules`, `layout`, `segments`, `actions`, `tooltips`, `placement`, `bar_pointer` geometry (not moved at wave B, a debt: its four pure functions are `pub(crate)` beside the glue, and two of their seven tests name the root's `shell::popup::Placement`, so the file cannot move by script with its tests unchanged), `painter`, `background`, and `grid`, `icons`, `list`, which all of them name (moved with them; ~13.8 k lines with tests; the painter names `cosmic-text`) | ~9 k | base, common, paint, surface, config, vocab, compositor, sources (the tray's models and `Uplink` live there: no bus crate, no `dbus`) |
| L4 | **`alpheus-launcher-kit`** | as made (wave F): the sources the launcher lists, each self-contained: `calc/`, `desktop/`, `scan/`, `sources.rs`, `files/` (the readers: types, `xbel/`, `mounts/`, `md5/`, `recent/`), `symbols/` (the tables, without the ranking), `history/`, `clipboard/` (history and offer), `processes/`. `Mode`, `Origin`, the rows and the query history name the matching and the model: they stay for `alpheus-launcher` | ~4.0 k | base, common, config, libc, unicode-normalization |
| L5 | `alpheus-status` | the pure halves of `features/battery/` (the alert), `media/` (players, popup), `privacy/` (indicators, the camera's watch), `osd/` (the pill): one top-level module per leaf. **Replaces `alpheus-battery`, `-media`, `-privacy` and `-osd`** (the orchestrator's decision at wave C: each pure half is 1 to 4 files, under the floor of 5 files that `daemon_files` asks of a moved crate, and the research note counts families, not features); `alpheus-arch`'s `family.rs` forbids a module to name its sibling, so a leaf still cannot reach a leaf. The battery's panel stays in the daemon (it names quick) | ~3.9 k with tests | session-bus (media's players, the alert's clamp), sources, compositor, bar, surface, vocab, config, base, common |
| L5 | `alpheus-notify` | the pure halves of `features/notify/` (the centre, `text.rs`, `bubbles.rs`), `dnd/`, `failed/`, `portal/`, `config_errors/`: one top-level module per leaf, under the `family.rs` rule. Made at wave D. The glue stays in the daemon, and so does `notify/panel/` (it names the media card of the leaf crate `alpheus-status`: debt). `Centre` and `Wire` went down to `alpheus-sources` so that the centre links no bus | 3.5 k with tests | bar, base, common, config, sources (the clamp, the centre's contract, the network's state), vocab; no bus crate |
| L5 | `alpheus-shield` | the pure halves of `features/shield/` (the model, `run/`, `usb/`) and `auto/` (the machines `power/`, `shield/`, `headset/`, `night/`, and `Order`): one top-level module per leaf, under the `family.rs` rule. Made at wave D. The glue (`shield/app/`, `auto/app/`) stays in the daemon, and so does `auto/gamma/` (it names `wayland`'s `App` and `Binder`). auto's Shield machine reads the uplink's plain model in `alpheus-sources`, so the crate links no bus | 3.2 k with tests | base, common, config, sources (the uplink, the players, the system's state), vocab; no bus crate |
| L5 | `alpheus-timer` | the pure half of `features/timer/` as one module `model` (the model, `steps.rs`, `popup/`, `shutdown/`, `lockscreen/`: five files, the floor of `daemon_files`); the glue `app/` stays in the daemon. Made at wave D | 2.4 k with tests | bar, base, common, config, sources (the clamp's `action`), surface, vocab; no bus crate |
| L5 | `alpheus-popups` | the pure halves of `features/calendar/`, `resources/`, `power/`: one top-level module per leaf, under the same `family.rs` rule as `alpheus-status` | 2.3 k | bar (with `session`, moved there at wave C), surface, sources, config, base, common |
| L5 | `alpheus-displays` | `features/displays/` (model, control; the wlr file stays in the root as it is) | 1.9 k | vocab |
| L5 | `alpheus-wallpaper` | `features/wallpaper/` (picker, decode, job) | 1.5 k | launcher-kit |
| L5 | `alpheus-clipboard` | `features/clipboard/` (offer, history, device owner) | 2.2 k | vocab |
| L5 | `alpheus-captures` | `features/captures/` | 4.2 k | vocab |
| L5 | `alpheus-voice` | not made: the voice feature was removed on 2026-12-23 | 0 | |
| L5 | `alpheus-notes` | `features/notes/` | 3.6 k | launcher-kit |
| L5 | `alpheus-tray` | `features/tray/`. **Stays in the daemon** (the orchestrator's decision at wave D: too small for a crate; debt) | 0.5 k | session-bus |
| L5 | `alpheus-hooks` | `features/hooks/`. **Stays in the daemon** (the orchestrator's decision at wave D: too small for a crate; debt) | 0.9 k | vocab |
| L5 | `alpheus-quick` | the pure half of `features/quick/` as one module `model`: the panel's root, `rows.rs`, `keys.rs`, `draw.rs`, `follow.rs`, `types.rs`, `more.rs`, its details as modules of it (`wifi/`, which was `features/wifi/`; `bt/`, `vpn/`, `shield/`, `dnd.rs`; `battery/`, which was the battery's panel) and the plain reads the wiring fills (`dnd_read.rs`, `taken.rs`). One leaf, not a family: no `family.rs` row. Made at wave D. The glue (`app/` with `center` and `wifi_follow`, `bt_app.rs`, `spawn.rs`) stays in the daemon; do-not-disturb reaches the panel as `DndRead` (plain values), and Bluetooth's plain calls went down to `alpheus-sources`, so the crate links no bus and no other leaf | 11.7 k with tests (5.8 k without) | bar, base, common, config, sources (the system's state, Bluetooth's calls), surface (the keys), vocab; no bus crate; the compositor's example state for one test (dev) |
| L5 | `alpheus-captures` | the pure half of `features/captures/` as one module `model`: the flow, `frame/`, `paths/`, `deliver/`, `encode.rs`, `select/`, `pick/`, `record/`, `tools/` | ~1.8 k | base, common, config, surface, png |
| L5 | `alpheus-notes` | the pure half of `features/notes/` as one module `pad`: `text/`, `lines/`, `marks.rs`, `keys.rs`, `model/`, `tabs/`, `store/`, `switch/`, `keep.rs`, `view/` | ~1.9 k | bar, base, common, surface, xkeysym |
| L5 | `alpheus-settings` | a family of two leaves (wave E): `settings` (`file.rs`, `overlay.rs`, `class/`, `launcher.rs`, `theme.rs`) and `center` (the press). The glue and both glues' tests stay in the daemon | ~0.6 k | bar, base, common, compositor, config, toml |
| L5 | `alpheus-launcher` | as made (wave F): the rest of the pure block of `features/launcher/` (matching with `symbol_rank/`, model, view, run, `files/rank` and `files/preview`, the Tools menu's pure files; the modes are variants of one `Mode`: no crate per mode). Processes and the clipboard's history are the kit's | ~11.2 k | the kit, bar, compositor, sources, vocab, config, base, common, paint, surface, libc, nucleo-matcher, png |
| L5 | `alpheus-launcher-files` | the recent-files mode: split only when it brings a dependency the rest lacks | ~1.5 k | launcher-kit |
| L5 | `alpheus-tools` | not made: tools and processes are modules of `alpheus-launcher` (wave F); center and settings are `alpheus-settings` (wave E) | 0 | |
| L6 | `alpheus-daemon` | `wayland/` (every protocol file `git mv`ed there, still `impl Dispatch for App`: §b), `shell/`, `startup/`, `appearance`, `bar_pointer` glue, `watch` attach code, the mappers | ~35 k → less | everything |

Why these cuts and not 35: the research counts families, not features (CL §6). Four crates exist to **exclude a
dependency** (`-sources-dbus` and `-session-bus` for `dbus`; `-paint` for `cosmic-text`; the launcher for
`nucleo-matcher`) and the rest sit where **a second consumer** reads the data (`-vocab`, `-config`, `-bar`).
`alpheus-popups`, `-notify`, `-shield`, `-tools` are families because their members import each other or share a
kit; a family inside one crate keeps the text test `the_leaves_of_a_family_crate_name_no_sibling` (`alpheus-arch`, `family.rs`) for its members. `alpheus-launcher` at
~10 k is at the review trigger CL §6 names, not a cap. There is no residual crate.

### a.3 The graph the code has today, and what it asks of the cut

Measured today, over `features/*` (80 directed edges between 30 features, count by `crate::features::X` paths):
**7 features name no other feature** (calendar, displays, dnd, media, privacy, resources, tray); **16 pairs name
each other** (auto/quick, battery/quick, captures/launcher, captures/voice, clipboard/launcher, clipboard/voice,
failed/notify, launcher/processes, launcher/settings, launcher/tools, launcher/wallpaper, notify/shield,
osd/quick, power/quick, quick/shield, quick/wifi). The two hubs are `launcher` (8 features name it, mostly
`testing::TempDir`, `read_config`, `LauncherConfig`, `ScanEnv`, `Mode`, `Origin`) and `quick` (mostly `WIDTH`,
`ShieldAsk`, `Toggle`, `FAILED_SHOWN`).

Three more cycles cross the layers, found by grepping the lower modules for `crate::features`:

1. **The bar's model names feature types** (about 14: `NotifyView`, `MediaView`, `TimerChip`, `ChipLook`,
   `ShieldView`, `Privacy`, `PowerState`, `charge_style`, `failed::total`, `quick::Focus`, `media::Control`,
   `tools::FOLDER`, `quick::SOURCE`, the OSD icons). The **views and constants** go to vocab. The **logic** (the
   battery chip functions, `failed::total`, `power::any_rows`) goes to the bar crate: vocab must not hold logic.
2. **The sources name features**: `sources/dbus/mod.rs:55` names the battery charge-limit core (it goes down with
   the reader, §a.2), `session_bus/{codec,mpris,notifications,output}` name `Incoming`, `MediaView` and friends
   (vocab), `compositor/hypr.rs` one feature item, `pipewire/mod.rs` the privacy graph item. The compositor and the
   buses are therefore **not movable before wave A** (vocab).
3. **The config names features** (`config/mod.rs:160-163` imports `AutoConfig`, `BatteryConfig`, `NetworkConfig`,
   `VoiceConfig`; `config/assemble/mod.rs:14` imports `NightLightConfig`, `Place`, `ShieldAuto`), and about 40 leaf
   files read `crate::config`. A leaf cannot name `alpheus-bar` for its own config, and `config` cannot name the
   leaves: **every config struct moves down into `alpheus-config`**, by moves only (each feature's `config.rs` is
   already a leaf file; the parts of `config/mod.rs` that call a feature's logic, such as `Needs`, `DISKS`,
   `text_width` and `check_network`, are the few lines an agent splits by hand).

**So the vocabulary crate and the config crate are not optional: the bar, the sources and the leaves are in a cycle
today, and `alpheus-vocab` plus `alpheus-config` are the cut that breaks it.** The "22 leaves" are
`ARCHITECTURE.md:589` (17 leaves plus 5 partial); the waves of §d.0 come from the measured edges above.
### a.4 The edge test and the vocab snapshot (both in the judge crate)

All workspace-wide rules live in one dev-only crate, `crates/alpheus-arch` (no binary, no runtime dependency; a
test crate). Its whole directory is a judge path (agent-rules §3), so an agent cannot add a row.

```rust
// crates/alpheus-arch/tests/it/edges.rs   (the data is the only thing a reviewer reads)
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Layer { Base, Config, Vocab, Source, Model, Leaf, Root }  // L0 .. L6 of §a.1
const CRATES: &[(&str, Layer)] = &[
    ("alpheus-common", Layer::Base), ("alpheus-paint", Layer::Base), ("alpheus-surface", Layer::Base),
    ("alpheus-base", Layer::Base), ("alpheus-config", Layer::Config), ("alpheus-vocab", Layer::Vocab),
    ("alpheus-compositor", Layer::Source), ("alpheus-bar", Layer::Model), ("alpheus-launcher-kit", Layer::Model),
    ("alpheus-battery", Layer::Leaf), /* ... one line per crate of the workspace ... */
    ("alpheus-daemon", Layer::Root),
];
/// Crates that only some crates may name: (crate, the workspace crates allowed). `wayland-client` and `calloop` are not
/// direct dependencies of any alpheus crate (they come through `smithay_client_toolkit::reexports`), so they get **no
/// row**: a row would be empty and prove nothing. The Wayland types are confined by confining the toolkit and
/// `alpheus-surface`, which re-exposes them; a leaf that needs a surface type does not exist (§b).
const CONFINED: &[(&str, &[&str])] = &[
    ("dbus", &["alpheus-sources-dbus", "alpheus-session-bus", "alpheus-daemon", "alpheus-polkit", "alpheus-keyring-prompt"]),
    ("smithay-client-toolkit", &["alpheus-surface", "alpheus-card", "alpheus-lock", "alpheus-daemon"]),
    ("alpheus-surface", &["alpheus-bar", "alpheus-card", "alpheus-lock", "alpheus-daemon"]),  // the allowance is read from `grep` at wave B
    ("cosmic-text", &["alpheus-paint"]), ("nucleo-matcher", &["alpheus-launcher"]),
];
/// Every workspace edge that is not strictly downward, every confined crate named outside its allowance,
/// and every workspace crate that is not classified: one message each, naming the edge.
fn violations(meta: &Metadata) -> Vec<String> { /* from `cargo metadata --no-deps --offline` */ }

#[test] fn the_graph_only_depends_down() { assert_eq!(violations(&metadata()), Vec::<String>::new()); }
#[test] fn the_rule_bites() { // canary: a synthetic Metadata with leaf -> leaf, leaf -> root, an unclassified crate
    assert_eq!(violations(&canary()).len(), 3); }
#[test] fn every_crate_is_classified() { /* workspace members == CRATES names, in both directions */ }
```

Why a `#[test]` and not `cargo-deny` or `cargo-deplint` (CL §3): no new tool in the dev shell, the rule is
`layer(from) > layer(to)` so there is **no row per edge to raise**, and the canary proves the rule still reads
metadata. The table's only edits are "a crate exists, in this layer": the orchestrator makes them in the commit
that creates the crate (agent-rules §3), so an extraction never edits a list of offenders.

**Public API of `alpheus-vocab`.** A growth of a hub is a reviewed diff (CL §3). `cargo public-api` needs a nightly
and a new tool; instead `alpheus-arch` walks `crates/alpheus-vocab/src/**/*.rs` and writes every line that starts
with `pub ` (items, fields, variants, `impl` heads) to an `insta` snapshot `vocab.api` (already a dev dependency).
`#![deny(unreachable_pub)]` is set in the crate.

**An honest limit for vocab** (the first draft said "no method but `new`, `Default`, `PartialEq`" and then listed
battery chip functions and `failed::total` as vocab, which contradicts it). The limit is: **types, constants and
tiny pure accessors** (a method of at most five lines, no I/O, no branch on another crate's state) and nothing
else; at most 14 files; no field typed with a leaf type (trivially true, vocab names no leaf). The only
accepted geometry is `Placement::inside` and `Anchor`'s two helpers, written in the charter because the bar, the
actions and the watch all name them (§a.1). Logic that the bar needs about a leaf's data, such as the battery chip
functions (`charge_style`), `failed::total` and `power::any_rows`, **goes to `alpheus-bar`**, not to vocab. If a
type needs more than that, it is not vocab: it belongs to its reader (the charge-limit core went to
`-sources-dbus`). A test `vocab_is_data` checks the file count and that no `fn` body in vocab exceeds five lines.
Changing the snapshot is a judge commit.

**The config crate** has a charter too: "every config struct and its parser, nothing that acts on one". It names
`base` and `common` only; a config struct that needs a leaf's logic to build (`NetworkConfig`'s `check_network`) gets
that call split by hand at wave A.

**Charters** (the `stdx` line, CL §3): `alpheus-common`, `alpheus-base` and `alpheus-config` each carry a first line in `lib.rs`
saying what may not enter ("nothing that names a feature, a surface, a bus or a protocol"); `alpheus-vocab`: "data
that two crates both need and neither owns; no logic, no I/O". The hubs have 25 to 30 dependents; each added type is
a decision.

## b. How Wayland glue leaves `App`: it does not, and nothing needs it to

The first draft (b.3) designed a delegate form: a host trait per protocol, a generic `Delegate`, a
`delegate_dispatch!` line per interface (about 13), and the protocol files converted. **No move needs it, and it
is removed.** What is true today: four files in `features/` implement protocol events on the root type
(`displays/wlr`, `clipboard/control.rs`, `auto/gamma`, `captures/screencopy`), and `wayland/mod.rs` has the rest.
They keep that form.

**The decision.** At the wave that moves the feature, the protocol file is `git mv`ed into the root's `wayland/`
folder as it is, with `impl Dispatch<..> for App` unchanged, by the move script. The leaf crate takes the pure model
(`ControlData`, the ramp tables, the offer history) and has **no Wayland dependency**; the root file calls the
leaf's functions. The cost is one file in `wayland/` per protocol (four) and the existing text test
`features_name_app_only_in_glue` loses a row as each file leaves `features/`. No host trait, no generic delegate,
no macro line, no signature change: the move stays a move. If one day a handler's one `App` reach (gamma's `Failed`
arm calls `app.quick_refresh()` today) must go through an `Out`, it is a separate change with its own test, not part
of the split.

**Sealed traits.** The beside spec's three "sealed" traits (`Overlay`, `Deadline`, `View`) could not be implemented
across crates (CL §3). Decision: **no sealed trait and no new trait at a leaf boundary**. `Deadline` and `View` are
dropped (§g). **The `Overlay` trait and its scanner test `overlay_implementors_match_overlay_kinds` are removed
from this design**: the root's existing `match` over `OverlayKind` keeps routing overlays, and no move needs a
trait there. They go to "later, if needed" (§h).
## c. The leaf contract and the asks, held by the compiler

### c.1 The contract

A leaf crate is a plain library. Table: what each clause is, and what holds it (compiler first).

| Clause | Held by |
|---|---|
| Depends on lower layers only: no `alpheus-daemon`, no sibling, no Wayland, no `calloop`, no `dbus` (unless an L2 source crate) | **compiler** (the manifest) + the edge test |
| Its state is private; `lib.rs` re-exports the front door only; submodules private | **compiler** (`pub(crate)`, `unreachable_pub` as `deny`) |
| It never learns `App`, `Pass`, the host, a surface or a loop handle | **compiler** (those types are in the root) |
| It receives what it reads as arguments: `Reads { now, exec, serving }` of `vocab` and plain values | **compiler** (nothing else is reachable) |
| It answers with one `#[must_use] enum Out` of its own, small, by value, no `Vec` per event | text test `leaf_front_door_shape` (kept, moved to `alpheus-arch`) |
| An `Out` variant names a request (open, notice, ask, spawn); it never carries the leaf's whole state | review (the honest limit of WS and AG) |
| The root routes the `Out` in one mapper of at most 5 lines per arm, no branch on a leaf's state | text test `map_routing` (kept; the root cannot read private state anyway) |
| Its tests build the leaf and its explicit arguments, feed events, compare `Out`s | review + the crate's own `tests.rs` |

```rust
// crates/alpheus-battery/src/lib.rs   (the whole front door; `app.rs` stays in the root as glue)
pub struct Battery { alerts: Alerts, limit: Limit /* private */ }
#[must_use] #[derive(Debug, PartialEq, Default)]
pub struct Out { pub notice: Option<Incoming>, pub ask: Option<vocab::ShieldAsk>, pub redraw: bool }
impl Battery {
    pub fn new(cfg: &BatteryConfig) -> Self { .. }
    pub fn on_reading(&mut self, reading: &PowerState, r: Reads<'_>) -> Out { .. }
    pub fn on_tick(&mut self, r: Reads<'_>) -> Out { .. }
}
// crates/alpheus-daemon/src/startup/route/battery.rs   (the root's only knowledge of the leaf)
pub(crate) fn map_battery(app: &mut App, out: battery::Out) {
    if let Some(n) = out.notice { app.notify.post(n); }
    if let Some(a) = out.ask { app.shield_ask(a); }
    if out.redraw { app.pass.dirty = true; }
}
```

`Many<T, N>`, the `Leaf` trait, `Shell::run` and `Leaf::fail` of the beside spec are **not** introduced (§g): the
existing `guarded` call sites and fail paths (`shell/guard.rs`, `launcher_fail`) move with their mapper as they are.
A generic at a crate boundary is avoided on purpose (CL §2: monomorphisation is per crate).


### c.2 Asks between features

The asks note found 12 asks and 6 multi-hop chains, all of the form "A makes B do something inside a closure the
root lends" (`with_shield(|s| ..)`). Under the cut a leaf **cannot** name B, so there are only two ways:

1. A returns a variant of its `Out` naming the request, with a type from `vocab` (`Out::Shield(ShieldAsk)`); the root's
   mapper hands it to B (`app.shield.on_ask(ask, now)`) and, if A needs the answer, hands the answer back as an input
   (`quick.on_shield_started(result)`). One entry (a verb, a key, a feed) calls one mapper, which calls the next.
2. A reads a fact of B as an explicit argument evaluated by the root (a `&ShieldView` of `vocab`, a bool).

Rules (each pinned): the type of an ask is in `vocab` and names its sender and receiver in a `//!` header line;
`asks_are_a_dag` parses the headers and fails on a cycle (kept from the beside spec §2.4, 20 lines). **Today's
behaviour for an ask is kept as it is**: the first draft added a `debug_assert!` on mapper depth and a fixed-word log
that dropped the ask in release; a release build must not drop an ask, so neither is added (the longest chain of the
asks note is three; a longer one is a review finding, not a runtime rule). A **lender** (a closure that gives one
leaf the root's access to another) cannot be written: the receiving type is not nameable in the sender's crate. The
15 `PAIRS` of `feature_pairs.rs` fall as each pair is cut (§d.0), and the ratchet is deleted with the last.

**Where the chains go** (from the asks note, decisions in §d): privacy gives `Out::Sharing(bool)` and the root's
`map_privacy` does the popup and the DND (the 4 entries call `map_privacy`); auto gives `ShieldAsk::Switch` and gets
`on_shield_started`; the launcher gives `ShieldPicked(ids)`; notify's DND verbs return a `Reply`. The eight
`quick_refresh` callers keep calling `app.quick_refresh()` **as they do today**: a leaf that calls it returns an
`Out` flag, and its mapper makes the same call. No `pass.quick_refresh` flag is introduced, and no `Children` handle
for detached children (captures, voice, centre): both are mechanisms no move needs and are listed in §h as "later, if
needed".

## d. The extraction order: six waves, each ending in a tag, one review and a real-use stop

### d.0 The plan in one paragraph, and the leaves' list

Order: **foundation, vocabulary and config, models and sources, then leaves from the ones nobody needs to the hubs**,
so that each step moves code whose dependencies are already below it. The waves are built from the measured graph
(a.3), **not** from the owner's list of 22 (`ARCHITECTURE.md:589`: 17 leaves plus 5 partial); that list is
settled as a reference only.

| Wave | Crates | Why now | Cut needed first (an agent) |
|---|---|---|---|
| 0 | `alpheus-arch`, harness, hook | the oracle and the protections come first | none: written by the orchestrator |
| A | `alpheus-base`, `alpheus-config`, `alpheus-vocab` | every other cut points down into these three | the 14 views and the asks to vocab; `ModulePopup`/`Placement`/`Anchor`/`PaintCtx` to vocab; the feature configs to `alpheus-config` and the few lines of `config/mod.rs` that call a feature (`Needs`, `DISKS`, `text_width`, `check_network`); `read_config` and `TempDir` (a `testing` feature) |
| B | `alpheus-compositor`, `-sources`, `-sources-dbus`, `-session-bus`, `alpheus-bar` | models and readers; the bar is **above** them | `sources/dbus` and `session_bus` stop naming features (the charge-limit core goes down with the reader; `Incoming`, `MediaView` are vocab by then); the bar's logic about a leaf's data (`charge_style`, `failed::total`, `power::any_rows`) goes into the bar; `appearance`, the `bar_pointer` glue and the `watch` attach code are split from their pure part and stay |
| C | calendar, resources, power, displays, media, privacy, tray, dnd, battery, osd, hooks, portal, config_errors (13) | name no other feature, or only vocab, config and quick's constants (all down by A) | per leaf only the few lines naming a sibling; `displays` keeps its wlr file in `wayland/` |
| D | as made: `alpheus-timer` (timer); `alpheus-notify` (notify, dnd, failed, portal, config_errors); `alpheus-shield` (shield, auto); `alpheus-quick` (quick, with wifi and the battery panel as its modules). Debt, left in the daemon: `hooks` and `tray` (too small for a crate), `notify/panel/`, failed's `start_plan`, `auto/gamma/` | the mutual pairs and the first hub; cut at `Incoming`/`ShieldAsk` | the mutual pairs notify/shield, failed/notify, auto/quick, quick/shield, osd/quick; the eight `quick_refresh` callers return an `Out` flag |
| E | made: `alpheus-captures` (captures; its own `Transform`, so no wayland crate), `alpheus-notes` (the notepad's pad: made in wave E, not F, as it needs nothing of the launcher's kit), `alpheus-settings` (a family of two leaves: the settings' model and the center's press). Stays in the daemon: `wallpaper` (3 pure files, under the floor), `hooks`, `tray`, `notify/panel`, failed's `start_plan`, `auto/gamma`, captures' `lost.rs`, and the settings' knotted files (`SettingsApp` holds the clock's calloop source; `app/`, `apply/`, `clock_tick.rs`). `screencopy.rs` was split and deliberately not moved into `wayland/` (captures is to become an on-demand program). Voice is removed; the clipboard goes with the launcher in F | none left: the pairs with voice went with it | the pidfd watch tokens stay in the root |
| F | `alpheus-launcher-kit` made (the two-crate grouping: about 15k lines is over one crate's guide, and the listed sources are self-contained); `alpheus-launcher` made (the launcher's pure half, 41 production files, 709 tests; the Tools glue's `pure` alias is gone). What stays in the daemon is glue: `features/launcher/host/`, `surface/` and `show/` (Open folder's call on the loop), `features/tools/` (`app/`, `join.rs`), `features/clipboard/`, `features/processes/app/`. Then the close-out | first written as one crate holding the launcher, tools, processes and the clipboard's history as modules: the modes are variants of one `Mode`, so no crate per mode; a kit below it only if size calls for it. Then the close-out: shims, symlinked fixtures, `bar_pointer` | `launcher/processes`, `tools`, `clipboard/launcher` pairs become modules of one crate |

Wave F's notes. The folds came first: the kill list's pure half, the clipboard's history and offer rules, and the Tools menu's pure half went under `features/launcher/{processes,clipboard,tools}/`; the three fold commits carry the `git mv` together with the `mod` lines that stitch it (accepted: a move that does not build cannot be checked). The glue left in `features/{processes,clipboard,tools}` names its pure half through one path of its `mod.rs` (`pure`, for the clipboard and tools) or through what `launcher/mod.rs` re-exports (the kill list), until the crate gives them a crate path. The folder guards follow the files through the `LEFT` table, which also takes a daemon folder (`files::is_of` for the guards that scan by prefix). The shared pure lines of `shell/run` are `alpheus_bar::run`.

### d.1 Waves

**What a pure move is, and who does it.** A pure move is the orchestrator running `scripts/split/move.sh` (a spec file
of the orchestrator, a judge-adjacent path an implementer cannot edit). It does not use an agent, is not reviewed on
its own and gets no mutation proof:

```sh
# scripts/split/move.sh <crate> <layer> <rewrite.map> <path>...      (sketch; the orchestrator runs it)
set -eu
crate=$1; map=$2; shift 2
test -z "$(git status --porcelain)"                         # a clean tree
scripts/split/new-crate.sh "$crate"                         # Cargo.toml from a template; the alpheus-arch table line is a separate judge commit
for p in "$@"; do git mv "crates/alpheus-daemon/src/$p" "crates/$crate/src/$p"; done
# every `old => new` line of $map rewrites `crate::old` in the moved files, and `crate::old` in the daemon to the new crate's path
while read -r old new; do
  grep -rlE "crate::$old\b" crates/*/src | xargs sed -i -E "s#crate::$old\b#$new#g"
done < "$map"
cargo check --workspace --all-targets 2>&1 | tail -40       # the compiler is the reviewer of a move
```

A move that `cargo check` does not accept after the rewrite map is **not a pure move**: it is a knot, and goes to an
agent with the compiler's first errors in the brief. The map is committed in the move's commit message, so the
check that tests are kept (agent-rules §3.3) can apply the same rewrite to the base side. The commit is `refactor(<crate>):
move X (scripted)`, one per move, never mixed with a code change.

**What an agent does.** Only the knots of the right column of §d.0: a cycle cut (a call becomes an `Out` variant,
c.2), a vocab type extraction, the config split, glue split by hand. The agent's commits change code and move nothing.
An implementer takes 2 to 3 knots (agent-rules §4). **One reviewer per wave**, over the wave's whole diff, with
fresh eyes and the checks of agent-rules §3.

**Rollback point.** Before each wave the orchestrator tags the integration branch tip: `split/pre-<wave>` (`split/pre-A`,
...). A `git revert` of a step works **only while that step is at the branch tip** (a later commit that builds on the
moved paths breaks the revert). The real rollback is therefore
`git reset --hard split/pre-<wave>` **on the integration branch** (never on `main`, which is reached only on the
owner's go), which is safe because nothing of the wave has been merged. If the owner has already run a wave and found a
problem in a later one, the fix goes forward on a fix commit, or the branch returns to the previous wave's tag.

**Done, for every wave, in this order:**

1. every crate of the wave builds and tests alone with only lower layers (`cargo test -q -p <crate>`), and
   `cargo test -p alpheus-arch` passes (edges, tripwires, tests-kept, test counts);
2. fmt, clippy, `cargo test --workspace` green; the harness green against `B0`'s goldens on pc-simu;
3. the wave's rows of §f recorded (size, PSS, wake-ups) on pc-simu, each delta explained or within bound;
4. the single wave review is done and its findings are fixed or listed;
5. **the owner has run the daemon built at the end of the wave and said go** (`nix build .#alpheus-demon` of the
   integration branch tip, run by him on his session; no agent starts it). The next wave does not start before
   that. Anything he notes goes to a fix commit before the tag `split/pre-<next wave>`.

| Wave | Scripted moves | Agent knots | Wave-specific done (adds to the five above) | Rollback |
|---|---|---|---|---|
| **0** | none | none: the orchestrator writes `alpheus-arch`, the lean harness and the hook (one agent batch under the hook for the mechanical tripwires) | the harness is green and pinned on `B0`; the hook blocks an implementer edit of a judge path in a live trial (E0 trial, agent-rules §2.2, with its fallback); the three Cargo.toml tripwires bite; `cargo test -p alpheus-arch` passes and its canary bites | delete the crate and the hook; nothing else touched |
| **A** | `log`, `state_file`, `sys`, `nonblocking`, `inotify`, `clock`, `text` to base; `config/` and every `*/config.rs` to config; the view and ask files to vocab | the config split (`Needs`, `DISKS`, `text_width`, `check_network`), `read_config` and `TempDir` behind `testing`, the battery `PowerState`/charge-core separation, vocab (14 views, `ModulePopup`, `Placement`, `Anchor`, `PaintCtx`) | the three crates build alone; `alpheus-config` names no feature; `alpheus-vocab` passes `vocab_is_data` and its snapshot is reviewed; `config/`, `state`, `layout`, `segments`, `actions`, `tooltips` no longer contain `crate::features`; **left as debt by the wave's review**: the `pub use` shims of the daemon's `lib.rs` for `alpheus_config::config` and `alpheus_base::{clock, log, state_file}` and the `config` alias of `features/launcher/mod.rs` (they go in wave F), the bar still naming `features::privacy::Privacy` in `state.rs` and `segments/mod.rs` (cut in wave B), the battery chip still in `segments/battery`, and `alpheus-base` naming `alpheus-common`, not std and libc alone | `split/pre-A` |
| **B** | `compositor/` and the four sessions, `sources/dbus`, `session_bus`, `pipewire`, `watch` parsers, `state`, `modules`, `layout`, `segments`, `actions`, `tooltips`, `placement`, `painter`, `background`, with tests and the 21 `insta` snapshots (10 of `layout`, 11 of `segments`; an earlier draft said 23, a miscount: `split/pre-B` holds 21 under the bar's modules and all 21 moved) | the cuts of §d.0 row B | `cargo test -p alpheus-bar` passes alone, snapshots unchanged (`.snap` blobs identical); `compositor_requests_are_read_only`, `mango_writes_only_its_request_lines`, `sway_writes_only_its_messages` read the new crate through the derived walker and pass their canaries; `dbus` appears only in the two bus crates and L6 (edge test); Mango (`FakeMango` over a headless sway, `tests/common/mod.rs:159`) and Sway suites equal; Hyprland and niri fixtures unchanged | `split/pre-B` |
| **C** | the 13 leaves, each its pure files with tests, plus the protocol file of `displays` into `wayland/` | per leaf, the lines naming a sibling | each crate builds and tests alone; `features/<f>/` holds glue only; its guardrail still reads its source (canary) | `split/pre-C` |
| **D** | the pure files of notify, shield, auto, timer, quick, wifi; gamma file to `wayland/` | the mutual-pair cuts; the `quick_refresh` flag callers | notify/shield no longer name each other; the pairs of §a.3 gone from `PAIRS`; the notification, Shield, quick, wifi and `at_rest` suites equal; PSS of the quick panel within the recorded bound | `split/pre-D` |
| **E** | as made: captures, notes, settings with center (`alpheus-captures`, `alpheus-notes`, `alpheus-settings`). `screencopy.rs` split, and not moved into `wayland/`: captures is to become an on-demand program. No voice (the feature is removed); the clipboard waits for F | captures' frame names its own `Transform`; the settings' launcher and theme readers take plain values | overlay rows R-31 and R-32 pass on the new crates; `the_recording_signal_reaches_only_the_recorder_alpheus_started` equal | `split/pre-E` |
| **F** | `alpheus-launcher`: the launcher, tools, processes and the clipboard's history as modules of one crate (a kit below it only if size calls for it); then the close-out | the pairs become modules of one crate | launcher suites (socket, keyboard kept, `a_keymap_change_releases_the_kept_launcher_keyboard`, `nothing_resident_while_the_launcher_is_closed`) equal; all 16 pairs gone; close-out: the root's `Cargo.toml` is the only one naming every leaf, ratchets the compiler replaced are deleted in judge commits, `ARCHITECTURE.md` and `AGENTS.md` rewritten (docs commit first), `cargo doc` clean, the lightness table of §f recorded on pc-simu and the X230t | `split/pre-F` |

Debt carried to wave F, counted at the end of wave C (2026-12-23): 110 `pub use` lines in the daemon's `src/`, 55 of them
re-exports of a moved crate kept so old paths compile (71 lines at the end of wave B); 26 symlinked fixtures in
`crates/alpheus-daemon/tests/fixtures/`; `alpheus-status` linking `dbus` through `alpheus-session-bus` for media's
players, paid at the wave's close (the players' wire state, `Value` and `clamp` moved to `alpheus-sources`; the
crate links no bus and `dbus_stays_in_the_daemon` holds it with no exception row).
Wave F removes the first two; its done includes the 55 shims and the 26 links at zero.

Counted again at the end of wave D (2026-12-23): 81 `pub use` lines, 38 of them re-exports of a moved crate; 26
symlinked fixtures. Added by the wave's review: `alpheus-sources` also holds contracts that are no reader's model
(`Centre` and `Wire`, the notification server's contract; Bluetooth's call and agent types; `PortalAsk`), a candidate
for a small `alpheus-contracts`-style home or the vocabulary if a fourth comes (no crate now; `alpheus-vocab` is at its
cap of 14 files); `features/shield/app/tests.rs` still names `features::notify`; the features' ratchets count a
re-exported module again, at 62 deep paths and 69 public submodules (53 and 53 were blind counts); R-13's
`a_compositor_message_also_applies_the_clock` is missing until E; `log::write("...")` literals are outside the
log-word golden. Wave F's done includes the 38 shims at zero.

Counted again at the end of wave E (2026-12-23): 82 `pub use` lines, 39 of them re-exports of a moved crate; 26
symlinked fixtures. `alpheus-notes` and `alpheus-settings` added no re-export. The center leaf of `alpheus-settings`
has no test of its own: `features/center/tests.rs` and `features/settings/tests.rs` mix the pure tests with the glue's
and stayed whole in the daemon; splitting them is wave F's. The features' public submodules are 59. Wave F's done
includes the 39 shims and the 26 links at zero.

Every wave is a branch `refactor/wave-<id>` cut from the integration branch; the integration branch is merged to `main`
only on the owner's go. A move commit never changes code; a commit that changes code never moves.

**Docs first** (owner memory `docs-architecture-d-abord`): before wave A, `ARCHITECTURE.md`, `CONTRIBUTING.md` and the
per-crate `AGENTS.md` (agent-rules §5) are updated to the target by the orchestrator; each wave then makes the doc
true, and the cost of a stale line is a finding.

### d.2 The recipe for one leaf (what the script does, what an agent does)

1. *(agent, only if the leaf names a sibling)* `refactor(<f>): cut the call to <sibling>`: the call becomes an `Out`
   variant (c.2) and the mapper in the root delivers it; the pair's ratchet row falls.
2. *(orchestrator)* `chore(<f>): create alpheus-<f>`: `Cargo.toml` and the `alpheus-arch` table line.
3. *(script)* `refactor(<f>): move the pure files (scripted)`: `git mv` of the model, `chip`, `panel`, `alert`, `view/`,
   with their tests, the rewrite map applied, `cargo check`.
4. *(script)* `refactor(<f>): front door`: `lib.rs` re-exports the front door; the rest `pub(crate)`. Callers import the
   crate directly: **no shim is left** (the first draft's shim and its removal step are gone: the rewrite map
   changes the callers in step 3).
5. *(orchestrator)* `docs(<f>): crate AGENTS.md and the feature page`.

What stays on `App` for every leaf: one field of the leaf's type (`App` gains none, loses none), its `app.rs`/`surface.rs`
glue, and one mapper. `App` does not shrink by moving; it shrinks when the glue is rewritten in wave F, which is a
consequence, not a goal (AG R6.3).

### d.3 Mango and Sway first

Wave B moves all four sessions together (their code is one family and pure), but the **order of verification** is
Mango, then Sway: their headless suites gate every wave from B on. "Mango headless" means the `FakeMango` fake
compositor running over a headless sway (`tests/common/mod.rs:159`), not a real Mango. Hyprland and niri keep their
fixtures, and `every_dialect_row_has_a_fixture` (harness row R-40) is written in wave 0 so the seam does not rot. No
behaviour for Hyprland or niri changes in this design.

### d.4 What it costs, honestly

Tokens, in millions, counted from the per-agent size the owner's notes set (150 to 250 k per agent) and the knots listed above. "Orch." is the orchestrator session (briefs, scripts, judge commits,
docs, reading reports). A pure move costs no agent; it costs the orchestrator a few thousand tokens and some
`cargo check` wall time.

| Wave | Agent knots | Review (one) | Orch. | Total |
|---|---|---|---|---|
| 0 harness, hook | 0.5 (two batches) | 0.15 | 0.45 | **1.10** |
| A base, config, vocab | 0.9 (config 0.3, vocab 0.5, base 0.1) | 0.20 | 0.30 | **1.40** |
| B models and sources | 0.5 | 0.20 | 0.25 | **0.95** |
| C 13 pure leaves | 0.35 | 0.15 | 0.25 | **0.75** |
| D notify, shield, timer, quick, wifi | 0.6 | 0.20 | 0.30 | **1.10** |
| E recorders | 0.3 | 0.15 | 0.20 | **0.65** |
| F launcher family, close-out | 0.6 | 0.20 | 0.40 | **1.20** |
| **Total** | **3.75** | **1.25** | **2.15** | **about 7.2 M** |

Plan on **7 to 9 M**: the 7.2 is the figure with no knot that costs twice its estimate; wave A (config and vocab) is
the largest risk, and the first scripted moves will show how many `cargo check` errors a "pure" move really leaves.
The first draft (batches of three leaves, an agent per move, a review per batch, a heavier harness) was estimated
at **15 to 20 M**; the lean version is **about 40 to 45 % of it**. What it does not save: wall-clock time on pc-simu
(the headless, memory and cpu suites of each wave) and the owner's time (six real-use stops). Measures per wave
(agent-rules §6) are written in the plan's notes.
## e. What happens to the existing ratchets

Principle (AG R4.4): a rule that can be a compile error replaces its ratchet; a ratchet that stays is a wall
(target 0, any hit fails) or reported only; no ratchet is a goal. Judge commits only (agent-rules §3).

| Ratchet today (`tests/ratchets/`, `tests/*.rs`) | After the split |
|---|---|
| `features_name_app_only_in_glue` (I1a) | **Replaced by the manifest** for each extracted leaf (its crate cannot name `App`); its list loses the leaf's rows at each wave; deleted in wave F |
| `features_touch_no_foreign_state` (I1b), `app_hands_out_no_feature_object`, `app_is_never_renamed` | Replaced by the manifest (no sibling edge) and the edge test; deleted when the last leaf is out (wave F). The `Self::`, lender and accessor evasions (AG §1) have no spelling left |
| `feature_pairs` (`PAIRS`, 15 pairs) | Replaced by the edge test + cuts of §d.0; each pair leaves the list in the commit that cuts it; deleted in wave F |
| `feature_paths` (deep `crate::features::<f>::<m>` paths) | Replaced by `pub(crate)` + `deny(unreachable_pub)` in each crate |
| `features_name_startup` (`NAMED_BY_FILE`) | Replaced by the manifest: a leaf cannot name `crate::startup` |
| `app_methods` (`APP_METHODS_BY_FILE`), `app_free_fns`, `APP_FIELDS` | Stay **reported only** (never a goal); a new method or field still fails. They fall as glue is rewritten in wave F and are removed with the old root's shape |
| `map_routing` (`DECISIONS_BY_MAPPER`), `app_gets_no_new_trait` | Stay (root-side text tests; the root cannot read a leaf's private state, which removes the largest hole). Known hole stays noted |
| readability set (long functions, nesting, type files, folder width, visibility, names, test layout, `size_ceiling`) | Stay, **moved** into `alpheus-arch` and run over every daemon-family crate, listing no path under a new crate (`new_crates_have_no_exceptions`, kept from the beside spec §6.2) |
| the 30 `guardrails*.rs` and log-word tests | Stay, in judge paths. Their file walker is **derived from the workspace members** (`cargo metadata`), never from a path: a crate that moves is read the day it appears, and `guardrails_read_every_file` plus a canary per rule means an empty or renamed tree fails, not passes (bar I6, beside spec §6.1) |
| memory, cpu, headless, private-bus suites | Stay unchanged; they run the one binary |

New, short, and the only new rules: the edge test, the vocab snapshot and its shape test, `asks_are_a_dag`,
`leaf_front_door_shape` (moved), `new_crates_have_no_exceptions`, and the three judge tripwires of agent-rules §3.3
(`tests_are_kept`, `test_counts_hold`, `cargo_tomls_are_judged`). `overlay_implementors_match_overlay_kinds` of the
first draft is removed with the `Overlay` trait (§b). Total new text tests: about eight, each with a canary.

## f. Lightness checks per wave

The release profile (`lto = true`, `codegen-units = 1`, `strip = true`) is **not touched**: under fat LTO a crate
boundary does not change code (CL §2), so the expected delta is zero to noise, and any delta is a duplicate
monomorphisation or a dependency feature to chase. The base figures are `docs/measurements.md`: stripped
`alpheus-demon` 8,614,840 bytes, start PSS about 9.8 to 10.2 MB (`startup_pss_per_source`), budget 15 MB.

| Check | When | How | Bound |
|---|---|---|---|
| Stripped binary size of `alpheus-demon`, `alpheus`, `alpheus-launch` | end of **every wave** (a build, no run) | `nix build .#alpheus-demon ...` or `cargo build --release` + `strip`, byte count against `B0`'s | a change of more than 0.5 % (about 43 KB) is a finding to explain, not a failure |
| `cargo llvm-lines` / `cargo bloat --crates` diff | waves B, D, F (the largest moves) | duplicated generic instantiations, a leaf copy | none new above 8 KB |
| PSS at start, steady, per-source (`memory` suite), `at_rest_no_wakeups_*` | end of **each wave**, on pc-simu under `flock -o` | docs/measurements.md method: base in its own worktree and target dir, three alternated runs | the existing rows' bounds; deltas trusted, not absolutes |
| Non-resident parts (`alpheus`, `alpheus-launch`, `alpheus-lock`, prompts) | waves B, F | their memory tests and byte size | unchanged within noise |
| X230t real measurement | waves D and F | binary built on pc-simu, run by the owner | wake-ups at rest 0, PSS in budget |
| Clean build time, dev and release (`cargo build --timings`), critical path | waves B, D, F | pc-simu | clean dev within ±10 % (CL §2); release unchanged (fat LTO); report the long pole |
| Incremental time for four edits (leaf body, leaf `pub` signature, a vocab type, a root mapper) in `check`, `build`, `test -p <leaf>` | waves C and F | same edits at base and after | `test -p <leaf>` faster; a vocab edit may be slower (it rebuilds the world); reported |
| `cargo test --workspace` wall time and number of test binaries | waves C, F | one `tests/it/main.rs` per crate, `doctest = false` where unused (CL §2: matklad) | reported; keep binaries ≤ crates + the daemon's suites |
| Agent context for three real tasks (a small leaf, a launcher mode, a new ask) | wave F | lines an agent opens, counted from the files it read, against today's | down; this is the owner's first criterion |

A wave does not merge while its size or PSS row is unexplained; the explanation goes in the measurements doc. No new
dependency, thread or timer appears in any step (the edge test would show a new `dependencies` line in `Cargo.toml`
of a leaf; the `alpheus-arch` crate is a dev-only member).

## g. What is dropped from the beside spec, and why

| Beside spec element | Dropped because |
|---|---|
| A new daemon `alpheus-shell` beside the old one; two sets of names (lock, socket, log) while both exist; the binary-parameterised differential harness `UNDER_TEST=old|shell` | The owner chose in place. One binary means the oracle is the binary at `B0` and recorded goldens (harness.md), not a second implementation |
| `alpheus-features` residual crate; `alpheus-sources` as one lump | Moves go **to their final crate** directly; no crate to dissolve (CL §3) |
| The new root: `Shell { wl, core, f }`, `Wayland`/`Core`/`Leaves` groups, `shell_shape`, `core/leaves/<f>.rs` | A rewrite of the root is not needed to get the boundary; the root is tidied in wave F once leaves are out |
| `Leaf` trait, `Shell::run::<L>`, `L::map`/`L::fail`, `maps_only_map` | The existing `guarded` call sites, `map_<f>` mappers and `map_routing` already do this job; a generic at the boundary is what CL §2 warns against |
| `PASS` as a table of nine phases; `pass.quick_refresh` | Not needed by any move; the eight `quick_refresh` callers keep calling it (§c.2) |
| `Deadlines` replacing about 24 timers; `Deadline` trait | The largest second-system risk (RW §0.5); timers stay per feature |
| Surface registry `Surfaces<S>` replacing `owns*` | The existing `surface_id` lookup stays |
| `Many<T, N>`, `Reads` as a root-wide context | `Many` is a generic at the boundary; `Reads` stays as plain fields in vocab |
| Three sealed traits (`Overlay`, `Deadline`, `View`) | Cannot be implemented across crates; **all three are now dropped**, `Overlay` included (§b) |
| The delegate form for Wayland protocol files, host traits, `delegate_dispatch!` lines | No move needs it; the files are `git mv`ed into `wayland/` and keep `impl Dispatch for App` (§b) |
| The ask-depth `debug_assert!`, the `Children` handle, `pass.quick_refresh` | No move needs them; a release build must not drop an ask (§c.2) |
| `NoticeWire` trait and `NotifyService` rewrite; the compositor `Dialect` seam rewrite; the `Reads::serving` redesign | Not needed to cut crates; each can be a later measured change |
| `exceptions_are_decided` | Kept in spirit by the judge-path rule: an exception is a judge commit with the owner's go |
| "About 35 crates" | 28 new crates, grouped by family (CL §6) |
| An agent per move, a reviewer per batch, shims and a shim-removal step | Pure moves are scripted and compiler-checked; one review per wave; no shim is left (the rewrite map changes callers at once) |

Kept from the beside spec, unchanged: the layer rule and the leaf's rules, `vocab` (as a closed folder, now with an
honest limit: §a.4), the asks pattern and `asks_are_a_dag`, `leaf_front_door_shape`, the derived guardrail walker with a
canary per rule, `new_crates_have_no_exceptions`, and the owner decisions of §0.

## h. Risks and what is left

Risks. (1) **The vocabulary and config hubs**: `alpheus-vocab` and `alpheus-config` have 25 or more dependents; every
edit rebuilds the world. Held by a charter, the snapshot and the file bound; if vocab passes 14 files the split is
wrong, not the bound. (2) **Cycle cuts change code**: the knots of §d.0 are the only commits that are not pure moves;
each is separate, with a test that bites, reviewed by outcome in the wave's review. (3) **Test binary count**: 28
more crates add link steps; mitigated by one integration binary per crate. (4) **A move that is not pure**: caught
by `cargo check` failing after the rewrite map, never by hope. (5) **A hook that fails open** lets an implementer
edit a judge; the wave review's diff over the judge paths is the backstop (agent-rules §3), with its fallback if
`PreToolUse` carries no agent field (agent-rules §2.2). (6) **A run-time write**: a `build.rs` or a new test that
writes a file when run changes the tree; the git diff over the judge paths after every task shows it.

**Later, if needed** (moved out of the design because no move needs them): the `Overlay` trait and its scanner test,
the ask-depth guard, the `Children` handle, `pass.quick_refresh`, the Wayland delegate form with host traits, the
`Deadlines` registry. Each is its own measured change after wave F.

**Settled** (§0): the 22 leaves are `ARCHITECTURE.md:589`; `alpheus-tools` and `alpheus-notify` keep their families;
one judge crate; the integration machine is pc-simu; the stop after each wave is the owner's. **Open for the owner**:
only the two questions at the end of `agent-rules.md`.
