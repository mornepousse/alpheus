> **Superseded 2026-12-23 by `2026-12-23-split-in-place.md`** (split in place, no second daemon); kept as the record of what was weighed.

# alpheus-shell: a clean daemon beside the old one

Date: 2026-12-23. Status: design for the owner's review; nothing is built. Branch `docs/shell-design`
(main 2db909e0 plus the inventory commit c4c5cbd8). The port plan is not written yet.

Inputs, read in this order: the three inventories (`notes/2026-12-23-shell-inventory-{core,bar,overlays}.md`,
cited "core §n", "bar §n", "ovl §n"), the two studies (`notes/2026-12-21-study-wayland-projects.md` "W",
`notes/2026-12-21-study-large-rust-projects.md` "R"), `notes/2026-12-23-asks-between-features.md` ("asks"),
`docs/ARCHITECTURE.md` ("The target" and "Where the restructuring stopped") and the previous spec
`specs/2026-12-21-features-as-leaves.md` ("FAL"). This spec keeps FAL's rules (leaf, `Out`, explicit
arguments, derived state, the host) and changes what FAL could not: **where the code lives**, so that the
rules are enforced by the compiler and by tests with nothing to raise, not by lists that shrink.

## 0. Why a new crate, and what is decided

The restructuring of `alpheus-daemon` stopped at 67 fields and 431 methods on `App`, 108 foreign accesses
(I1b), 15 pairs of features, lenders (`with_shield(|s| ..)`), and ratchets that were met by moving the
problem (asks §a; ARCHITECTURE "Where the restructuring stopped"). The studies say what makes a large
codebase healthy: leaves that never see the root, one derivation pass per loop turn, small typed answers,
a boundary the build checks (R §7.9: "boundaries have measure zero unless the build checks them").
`alpheus-shell` is the daemon written to that shape, from the contracts of the inventories, reusing every
pure part by **moving** it.

**Owner decisions, 2026-12-23** (all kept):

| Decision | Where it lands |
|---|---|
| Mango and Sway first; Hyprland and niri later; the seam is designed for four | §2.9 |
| All 23 bar styles in v1; their geometry is pure and moves as is | §1, row "bar" |
| `bar.toml` read at start; theme reloaded hot; no hot reload | §2.11 |
| Decisions "awaiting confirmation" (Tools menu, timer, resources) kept as they are | §4 rows |
| Every owner decision of `decisions.md` kept unless named here; the launcher keeps its keyboard | §5 |
| Lightness: 0 wake-ups at rest, PSS within today's budget, no new dependency, thread or timer without a reason | §2.10, §6 |

**Technical choices already made**: one session-bus owner; a `NotifyService` with its own handle; a surface
registry; pure leaves moved not copied; the socket wire byte for byte; session-safety guardrails and fixed
log words ported first; distinct lock, socket and log names while both daemons exist; a panic guard on
every owner call.

**Choices made in this spec** (technical; each says why where it appears): the `Leaf` trait and `Shell::run`
(§2.3); `Shell` split into three groups (§2.1); a closed `vocab` of cross-feature types (§1, §2.4); one
`Deadlines` set and one calloop timer instead of ~24 (§2.10); the registry as an RAII wrapper (§2.6);
state isolation in trial mode (§7).

**Owner decisions of the inventories answered here** (they asked, the owner's list above answers):
core Q1 no hot reload; Q3 four backends, two verified; Q5 distinct names; Q6 keep the launcher keyboard;
Q7 one bus owner; Q8 exit codes identical; Q9 log lines frozen; bar Q6 all 23 styles; overlays Q1 same as
core Q3; overlays Q2 (Tools menu a launcher mode) kept as it is; overlays Q3 to Q12 kept as they are (§8).

## 1. Crates: where the code lives

```
alpheus-common   alpheus-paint   alpheus-surface        exist; the shared foundation (no change but one seam, §7)
alpheus-features NEW  pure: the bar's model and every leaf, with its Out and its tests
alpheus-sources  NEW  the threads and parsers that feed the loop (compositors, sound, system D-Bus, resources, session-bus codec)
alpheus-shell    NEW  the root: loop, Wayland, host, bus, socket, surfaces, one glue file per leaf
alpheus-daemon   old; deleted when the shell replaces it (§7)
```

Dependency arrows only point down: `shell -> sources -> features -> {common, paint, surface}`; `shell ->
features`. **`alpheus-features` has no `smithay-client-toolkit`, `calloop`, `wayland-*` or `dbus` in its
`Cargo.toml`**: a leaf cannot name `Shell`, a surface, a loop handle or a bus message (compile error, not a
rule). `alpheus-sources` carries `dbus` (the existing confinement `d_bus_is_confined_to_sources_and_read_only`
now means "only this crate and `alpheus-shell/src/bus/`").

**How both daemons use the moved leaves.** Each move is its own commit (`refactor(features): move X`,
no behaviour change, the feature's tests move with it). The old crate keeps its paths through a one-line
shim per module (`pub(crate) use alpheus_features::battery;` in `features/mod.rs`), so every old `use` still
compiles and the old daemon's glue (`app.rs`, `impl App` methods) stays where it is. A moved item that the
old glue touches is `pub` for now. The shims and that `pub` are the only transitional things; both go with
the old crate (§7). New crates carry **no entry** in any list of offenders (§6).

| What moves | From (`crates/alpheus-daemon/src`) | To |
|---|---|---|
| bar model: `state` (`Bar`, `Msg`, `Feed`), `modules` (`MODULES`, `Needs`), `layout`, `segments`, `actions` (`Wheel`, clicks), `tooltips`, `placement`, `clock`, `bar_pointer` (geometry), `painter`, `background`, `appearance`, `config/` (bar.toml structs, checks, bindings) | same names | `alpheus-features/src/bar/…` (23 styles and their `insta` snapshots included) |
| every leaf's pure files (`mod.rs`, `config.rs`, `chip`, `panel`, `alert`, `model/`, `view/`, …) | `features/<f>/` | `alpheus-features/src/<f>/` (same file names; `app.rs`, `surface.rs`, `bus.rs` glue stay behind: see §4 per row) |
| `NotifyService` and the notification model (`Center`, `Entry`, `Incoming`, text, bubbles stack, DND) | `features/notify`, `features/dnd` | `alpheus-features/src/notify/` (takes a `NoticeWire` trait, §2.8) |
| supervision and the four compositor sessions, `compositor/` normalised model | `sources/{mod,hypr,niri,mango,sway}`, `compositor/` | `sources`: sessions; `features/src/compositor/`: the `CompositorState` model (the bar and the launcher read it) |
| sound and PipeWire graph, system D-Bus readers (7 files), resources reader, session-bus codec, MPRIS, watcher object | `sources/*`, `pipewire/`, `session_bus/{codec,mpris,watcher}` | `alpheus-sources` |
| `Host`, `Facts`, `Step`, `Wanted`, `refusal`, `ask`, `release_decision`, `KeysDown`, `debounce`, `guard`, the socket `Server`/`Conn`/`Pending`, `lock`, `log`, `nonblocking`, `startup/{wanted,feed,stop}`, `FEED_ORDER`, `BUS_ORDER`, `surface_id`'s shape, `restore`, `binder`, `buffers` (pure fns) | `shell/*`, `startup/*`, `wayland/*` | `alpheus-shell/src/…` (§2): Wayland-free files keep their tests; they are moved into the shell, not into features, because they speak of surfaces |
| shared by both daemons already | `alpheus-common` (`exec`, `shutdown`, `launcher_ipc`, `theme`, `local_time`, `scope`, `secret`, `compositor` detection) | unchanged |

**`vocab`** (`alpheus-features/src/vocab/`, at most 12 files by the folder-width rule, one type per file):
the data that crosses from one leaf to another, defined by **neither**: `Incoming`, `HookEvent`,
`PopupKind`, `OverlayKind`, `Reads`, `Many<T, N>`, `Wanted`, and one file per cross-feature ask
(`ShieldAsk`, `DndVerb`, `Sharing`, ...). Why: FAL allowed three shared types; the asks note found twelve
asks and six multi-hop chains, so the shared vocabulary exists whatever we call it. Naming it a closed
folder makes each entry a visible decision, and a leaf that wants a sibling's type has nowhere to import it
from (§6).

**Splitting further (the owner's question of 2026-12-23).** §3: `alpheus-features` is a **residual crate that
shrinks to nothing**: each feature goes into its own crate (about 35 in all, at most 10 k lines each) as soon
as its old glue only needs its front door. Not separate repositories, not separate processes.

## 2. The core

### 2.1 The root and its size

```rust
// alpheus-shell/src/core/shell.rs
pub struct Shell { pub(in crate::core) wl: Wayland, pub(in crate::core) core: Core, pub(in crate::core) f: Leaves }

pub(crate) struct Wayland {            // protocol objects and their bookkeeping: glue, never decisions
    conn: Connection, qh: QueueHandle<Shell>, globals: Globals, outputs: Outputs, seat: Seat /* keyboard, pointer, retired */,
    shm: Shm, gamma: GammaGlue, data_control: ControlGlue, data_device: DeviceGlue, screencopy: CopyGlue, output_mgr: ManagerGlue,
}
pub(crate) struct Core {               // services every feature shares, none of them a feature
    loop_handle: LoopHandle<'static, Shell>, host: Host, surfaces: Surfaces, bus: Bus, notify: NotifyService,
    children: Children, deadlines: Deadlines, exec: NonBlocking<SystemExecutor>, mail: Sender<Mail>,
    config: Config, fonts: Fonts, pass: Pass,
}
pub(crate) struct Leaves { bar: Bar, battery: Battery, quick: Quick, launcher: Launcher, /* one per feature, §4 */ }
```

| Target | Value | Held by |
|---|---|---|
| `Shell` fields | 3 | the type |
| `Wayland` fields | at most 12 | `shell_shape` test (§6) |
| `Core` fields | at most 12 | same; each is a service with its own file |
| `Leaves` fields | exactly one per feature crate-folder | a test compares the field list with the folders and with `core/leaves/*.rs` (derived, nothing to edit) |
| `impl Shell` methods | about 90 in all, only in `core/` and `wl/` (today 431) | reported, never a goal (W §"Honest bottom line"); the real guard is §6 |
| free functions over `Shell` | 0 | `no_free_fn_over_shell` |
| production lines of `alpheus-shell` | about 15 000, none over 400 a file | reported; `size_ceiling` stays |

Why three groups: niri (`State { backend, niri }`), cosmic-comp and Alacritty split the root into disjoint
fields so two can be borrowed at once (W Summary 1; R §7). It is also what lets `run` (§2.3) borrow a leaf
and the services together. Why `Leaves` is a group and not 31 fields of `Shell`: a leaf's field is read
only by its glue file (`core/leaves/<f>.rs`), because `Leaves`' fields are private to `core/leaves/`.

### 2.2 How events enter: four doors, one file each

```
Wayland dispatch  wl/handlers/*.rs      translate -> SurfaceEvent -> registry -> one exhaustive match -> run::<Leaf>
calloop sources   core/route/timer.rs   clock, resources, Deadlines, child pidfds, inotify, bus fd -> run::<Leaf>
Mail channel      core/route/mail.rs    one match over `Mail`; sources' threads send, the loop routes
socket verbs      socket/route.rs       exhaustive over `Request`; answered before any launcher guard
```

Every door ends in the same call, `Shell::run::<L>(call)` (§2.3). No door touches a leaf's fields and no
leaf method is called anywhere else. `Mail` keeps today's variants (core §2: `Bar(Msg)`, `Catalog`,
`Entries`, `Files`, `Preview`, `ToolState*`, `Shield`, `Capture`, `Wallpaper`, `Stop`), plus `Child(ChildId)`
(§2.4); a feature's mail carries only that feature's data. A `Stop` or a closed channel ends the loop.

### 2.3 How a feature is reached: `Leaf`, `run`, and one glue file each

Every leaf has **one file in the root**, `core/leaves/<f>.rs`, of at most 80 lines: its pick, its mapper
and its fail path. That file is everything the root knows about the feature.

```rust
// alpheus-shell/src/core/leaf.rs
pub(crate) trait Leaf: Sized {
    const OWNER: &'static str;                       // the fixed word of the guard's log line ("launcher error in")
    type Out;                                        // the leaf's own #[must_use] Out
    fn pick(f: &mut Leaves) -> &mut Self;            // the only reader of Leaves' fields
    fn map(sh: &mut Shell, out: Self::Out);          // a `match out`: arms of at most 5 lines, no branching (§6)
    fn fail(sh: &mut Shell);                         // this leaf's own fail path (close its surface, release the keyboard)
}

impl Shell {
    /// The one way into a leaf: guarded, with that leaf's fail path on a panic, then its Out mapped.
    pub(crate) fn run<L: Leaf>(&mut self, call: impl FnOnce(&mut L, Reads<'_>) -> L::Out) {
        let reads = Reads { now: Instant::now(), exec: &self.core.exec, serving: self.core.notify.held() };
        match guarded(L::OWNER, || call(L::pick(&mut self.f), reads)) {   // `wl`, `core` and `f` are disjoint borrows
            Some(out) => L::map(self, out),
            None => L::fail(self),
        }
    }
}
```

`Reads` is the only view of the root a leaf gets: `now`, the executor, and `serving` (does the own server
hold the notification name; core I2). Anything else is an explicit argument evaluated by the caller
(`&Bar` of a leaf's tooltips, a cell, a key). `run`'s closure receives **one** leaf: it cannot name a second,
so it is not a lender. A leaf with more than four arguments groups them in a struct of its own crate
(never a root-wide context: FAL, "Not to do").

**One `map_<f>` per feature** is `L::map`, in the feature's glue file. **Hosts call leaves directly**: the
popup and overlay applier (§2.7) does `self.run::<Quick>(|q, r| q.on_flush(why, r))` for its `flush`,
`closed`, `key`, `pointer`, `opened` hooks, a `match kind` of one-line arms in `core/route/popup.rs`
(FAL's `match kind` replacing the `POPUPS` table), never an `App` method in between.

The guard keeps today's semantics (core §15): the payload is never logged, one fixed line `<OWNER> in <what>`
(the launcher's stays `launcher error in`, a word the tests read), and each leaf's `fail` is its existing
fail path (`launcher_fail` takes the launcher, **then** releases the keyboard, then returns early; notes
saves first; selector and picker close with `Lost::Error`). `[profile.release]` keeps unwinding.

### 2.4 How features ask each other

A feature never calls a sibling. It returns a variant of its `Out` that names the request; the root's
`map` gives it to the receiver, and, when the sender needs the answer, gives the answer back as an input.

```rust
// quick asks shield; the type is the vocab's, the receiver defines how to answer
quick::Out::Shield(vocab::ShieldAsk)                       // sender: alpheus-features/src/quick
// core/leaves/quick.rs, one arm
Out::Shield(ask) => sh.run::<Shield>(|s, r| s.on_ask(ask, r.now)),    // the Out of Shield is mapped by Shield's own map
```

Rules, each pinned in §5/§6:

1. **An ask is a nested call, not a queue.** `run` returns after mapping, so `map_quick` -> `run::<Shield>` ->
   `map_shield` -> `run::<Quick>(on_listed)` unwinds on the stack. The depth of the nesting is bounded by
   the ask graph, which is a **DAG over asks** (answers are separate edges and point back): `asks_are_a_dag`
   reads `vocab/` (each ask type names its sender and its receiver in a `//!` header line the test parses)
   and fails on a cycle. A debug build also stops at depth 4 (`debug_assert!`, a fixed-word log in release
   and the ask is dropped: no feature has a chain above 3: asks §a, "Chains longer than one caller").
2. **The chains of the asks note stay as written**: privacy -> `Sharing(bool)` -> DND; auto -> `ShieldAsk::Switch`
   then `auto.on_shield_started(result)`; launcher -> `ShieldPicked(ids)` then the pending reply; notify ->
   `DndVerb` returning a `Reply`; quick's six Shield asks and `Refresh` (one `Out::Refresh` replaces the
   eight `quick_refresh` callers: a flag, §2.5). Each is one entry (a verb, a key, a feed) calling `run` once.
3. **A detached child** is a `Children` handle owned by `Core` (asks §d): `watch(id, fd)`, `unwatch(id)`, at
   most 2 tokens, answers by `Mail::Child(id)` -> `on_child_ended`. Captures, voice and the center use it;
   no leaf touches the loop. `Out::{Spawn, Watch, Kill}` name the request.
4. **Notices** go to `NotifyService` by `Out::Notice(Box<Incoming>)` only (§2.8).
5. A **Wayland request** (create a surface, ask a frame, set a ramp) is an `Out` the glue executes; the
   glue answers by an input (`Step::Frame`, `on_surface_ready`). A leaf never holds a protocol object:
   **leaves hold decisions, the root holds protocol objects** (this is why `Wayland` has `GammaGlue`,
   `ControlGlue`, ...: the `Dispatch` impls and their objects, and the leaf only its model).

`Many<T, N>` is the by-value answer of a leaf with several independent results (an array of `Option<T>`, no
`Vec`, FAL §1): `Many<Item, 3>` for Shield, `Out { notice, hook, view }` for a struct of `Option`s.

### 2.5 State derived once per pass

`main_loop` keeps `dispatch(timeout)` and ends every pass with **`refresh()`**, a constant list of steps
with its order tested (like `FEED_ORDER`):

```rust
// core/pass.rs
pub(crate) const PASS: [Phase; 9] = [
    Redraw,          // one bar redraw if `dirty`, then flush the OSD pill if its row changed (a callback never draws)
    WindowsFeed,     // the launcher's window list, once, if any compositor message arrived
    DeferredDraws,   // launcher (both buffers were busy), notes, selector, picker: BEFORE the settle, each guarded
    NotifyPass,      // first sync of bubbles and panel from `changed`
    Settle,          // host: keyboard request, popup repaint (last rows), at most one overlay; asks answered
    NotifyPass,      // second: what the settle changed syncs now, not at the next event
    SyncDeadlines,   // arm the one timer at the earliest deadline (§2.10)
    DrainRetired,    // dropped wl_keyboards and popups, AFTER the dispatch (core §0 rule 3)
    RestorePending,  // bars to re-place after a `closed`, always last, once per output until a configure
];
```

Derived (facts read, never commanded): the keyboard request (an overlay is shown or a grabbing popup is
shown), one popup repaint, one bubble and panel sync, one bar redraw, at most one overlay. Idempotent
asks are flags in `Pass` (`dirty`, `quick_refresh`, `osd_dirty`): two in one pass are one (R §7.2). The
idle-spin rule stays: `timeout = Some(0)` while a bus idle is queued, at most `MAX_IDLE_SPINS = 8` in a row.
A dispatch error ends the loop; `end_of_session` is the existing pure function (exit 0 on EPIPE/ECONNRESET
found through calloop's nesting, else 1).

### 2.6 The surface registry

FAL chose a lookup over the owners' `owns*`; the owner has chosen a registry. Its risk (a second copy that
drifts, W §"Side tables") is removed by making the copy impossible to write by hand:

```rust
// alpheus-shell/src/surfaces/registry.rs   (generic over the surface handle so tests use u32)
pub(crate) struct Surfaces<S: Eq> { rows: Vec<(S, SurfaceId)> }           // about 10-40 entries; linear scan, no hashing
pub(crate) enum SurfaceId {
    Bar(BarId), Popup, Box(OverlayKind), Scrim(OverlayKind, OutputId), Backdrop(OutputId),
    Osd, Bubbles, VoicePill, Select(OutputId), Pick(OutputId),
}
impl<S: Eq> Surfaces<S> { pub(crate) fn id(&self, s: &S) -> Option<SurfaceId>; }
```

- **The only constructor of a surface is `Owned::create`** (`surfaces/owned.rs`): it calls
  `compositor.create_surface`, registers the pair, and **deregisters in `Drop`**. A surface that exists
  and is not registered, or is registered after its death, cannot be written. A text test pins that
  `create_surface` appears in that one file.
- A handler is `let Some(id) = self.core.surfaces.id(&s) else { return };` **before any guard** (core
  rule 2), then one exhaustive `match id`. A new kind forgets a handler = compile error.
- Per-kind owners keep what is theirs (a `LayerBox` for the launcher and notes boxes with their scrims, a
  `Pill` for OSD and voice, `Bubbles`, one `Backdrop` per output, `BarSurface`s). `BarId` is a generation
  index, never an output name (core §8: names arrive late and change; a bar is never looked up by name).
- `LayerBox::open(&mut Wayland, Spec)` builds any overlay from a data `Spec { layer, anchor, size, keyboard,
  input_region, output: OutputPick }` that the leaf returned (`Out::Show(Spec)`). This is the answer to the
  asks note's stop case 1: no `SurfaceKit` reaches a leaf; the glue builds from the root's own fields.

### 2.7 The popup and overlay host

`Host` is FAL's Wayland-free state machine, moved with its tests (core §10: 749 lines), with three changes
the new split makes natural:

1. **It never holds a feature's state.** `OpenAsk::Popup { kind, anchor, cells, input }` carries no body:
   the owner keeps its panel and builds the rows when it is told `Opened`. Answers are `Opened(kind)` or
   `Refused { kind, why }`, exactly once per ask (I5); a second ask in a pass answers the first `Superseded`.
   The "body comes back" of FAL is moot because it never left.
2. **Facts come from one sealed trait**, not from getters on the owners:
   ```rust
   pub trait Overlay { fn shown(&self) -> bool; fn keyboard(&self) -> Wanted; }   // Wanted::{No, LauncherOnly, Other}
   ```
   implemented by the launcher, notes, selector and picker leaves; `Facts` is built from them and from the
   popup's `(kind, grabs)` each step, never stored.
3. **Keys route by who is shown** (at most one overlay or popup), not by the old chain "selector, picker,
   then `key_to(launcher_open, notes_open, popup_grabbing)`".

Everything else is as in FAL §3 and ARCHITECTURE "The host": steps **Prepare -> Close -> Open -> Keyboard ->
Paint**, a refused prepare closes nothing, the one failure after the close is the compositor's popup
request; exclusion table (a grabbing popup closes launcher/notes as `ClickOutside`, a tooltip is refused
and closes nothing while the launcher or notes is open, an overlay closes any popup and every other
overlay); `MAX_STEPS = 8`, at the bound release builds log a fixed word and run closes and releases only;
the host rests (`settle` returns at once unless `Host::touch` was called); an overlay makes its pool before
it closes anything; scrims before the box; a close is flush -> drop -> `closed`; a failed close still tells
the owner `closed`; popups are `xdg_popup`s on the bar's layer surface, a pool of their own dropped whole;
**dropped Wayland objects go to `Retired`** (never dropped inside a dispatch); verb debounce 250 ms
(`TOGGLE_DEBOUNCE`), a second toggle inside it is answered `Done` and ignored. The Hyprland rule
(`bar_exclusive_during_grab = false`) is a field of the `Dialect` (§2.9), not an `if` in the host.

### 2.8 The session bus and the notification service

`Bus` (`alpheus-shell/src/bus/`) is **the one session-bus owner**: `Option<SessionConn>` plus `tried`,
opened once by the first client that needs it (start order of core §1 step 11 kept), never reconnected, no
thread (dbus-rs non-blocking, fd level-triggered on the loop, removing itself when the connection goes).
The tray, MPRIS, notifications, portal and failed-user are **clients**: leaves that receive `BusEvent`
data and return `Out::Bus(Call)` (allowlisted data such as `TrayCall`, `MprisCall`); `bus/calls.rs`
executes them with the 2 s deadline. One fan-out, `BUS_ORDER` (core §11: Closed, Portal, Media,
Notifications, UserUnits, Bubbles, TrayIcons, MenuGone, MenuClosed, MenuOpen, MenuChanged, MediaPopup,
Panel, Sync), each step guarded and only if `BusStep::wanted(..)`. `Mail::Bar` has `FEED_ORDER` (Quick, Osd,
Hooks, Privacy, Battery, Auto, Portal, Compositor, Bar, Failed) with the recorded reasons in the constant's
comment. Both orders are `const` arrays; each feeder is `run::<L>`.

`NotifyService` (`features/src/notify/service/`) is the one door for a notice. It holds no connection and
no `Shell`; `post(&mut self, wire: &mut impl NoticeWire, n: Incoming)` and `act(..)` take the wire
(implemented by `SessionConn` in the shell, by a fake in tests), `held() -> bool` is what becomes
`Reads::serving`, and `take_changed()` is read **last** so a panic while routing keeps the change. A
notice that wants its click back carries a closed `NoticeOwner` (`Timer`, `Shield`, `Failed`, `Battery`, ...)
and the click arrives as `NoticeClick { owner, id }` routed to that leaf's `on_notice_click`; the click
checks the id is the shell's own (a bus peer's notice with that id never cancels a shutdown, bar §9
timer). It queues behind another server and never replaces it.

### 2.9 The compositor seam, designed for four

Two seams exist already; the spec keeps both and adds the third.

| Seam | What it is | v1 |
|---|---|---|
| Read | `sources/{sway,mango,hypr,niri}` sessions publish `Option<CompositorState>` through `supervise` (backoff 1 s to 30 s, `None` on every outage, panic caught, 256 KiB stack) | all four moved unchanged; Mango and Sway verified |
| Detection | `alpheus_common::compositor`: the first variable set and non-empty wins (`SWAYSOCK`, `HYPRLAND_INSTANCE_SIGNATURE`, `MANGO_INSTANCE_SIGNATURE`, `NIRI_SOCKET`); an unusable value gives none, never the next | unchanged |
| **Dialect (new)** | what the *shell* does differently per compositor, one `const` row per kind | four rows, two verified |

```rust
// alpheus-features/src/compositor/dialect.rs
pub struct Dialect {
    pub kind: Kind,                         // Sway, Mango, Hyprland, Niri (`Kind::ALL: [Kind; 4]`)
    pub bar_exclusive_during_grab: bool,    // false on Hyprland: Exclusive on a grab closes every menu click (core §9)
    pub focus_id: FocusId,                  // `id:N` (Sway, niri, Mango) or `address:0x..` (Hyprland)
    pub keyboard_layout: bool,              // Sway and Mango only
    pub cast_events: bool,                  // Hyprland and niri add screencast events to privacy
    pub binds: Option<BindsSource>,         // Sway and Mango config files only
    pub press_bind_refires: bool,           // the 250 ms debounce is applied to all; this documents why
}
pub const fn dialect(kind: Kind) -> Dialect;   // an exhaustive match: a fifth kind does not compile
```

The Hyprland detection stays "ask the compositor on the other end" (`hyprland_*` globals), never the
environment (a nested sway under Hyprland would be mistaken). `compositor_requests_are_read_only`, the
per-kind "writes only its request lines" tests and `compositor_sockets_opened_only_in_sources` are ported
as they are. **"Later" for Hyprland and niri means:** they are selected, run and parsed by the same code
(moving them costs nothing), their fixtures replay in `cargo test`, but the shell's acceptance (headless,
memory, CPU, owner's trial) is Mango and Sway only. Whether the v1 binary should *refuse* them is open
question Q1 (§8).

### 2.10 Timers, deadlines, and what is at rest

The inventory counts about 24 `DeadlineTimer`s, each "one calloop timer at the earliest deadline while there
is one, none otherwise" (core §3). The shell replaces them with one `Deadlines` set:

```rust
// core/deadlines.rs
pub(crate) enum Topic { Tooltip, Autosave, Frame, Countdown, Shutdown, Osd, Bubble, ReadDeadline, /* ~24, closed */ }
pub(crate) struct Deadlines { at: [Option<Instant>; Topic::COUNT], armed: Option<RegistrationToken> }
pub trait Deadline { fn deadline(&self) -> Option<Instant>; }   // sealed; implemented by the leaves that wait
```

`SyncDeadlines` (§2.5) reads each waiting leaf's `deadline()`, and arms **one** calloop timer at the minimum
(none when all are `None`). On fire, every topic due becomes one `run::<L>(|l, r| l.on_deadline(..))`.
Why: a table of 24 `Option<Instant>` costs less than 24 sources and removes the per-feature `Timer::sync`
code and its "re-arm in the handler" bugs (FAL §2 last row); it is the Alacritty `Topic` pattern (R §7). It
adds a compare of ~24 words per pass, no allocation, and zero wake-ups at rest. **Fallback if the
measurement at milestone 3 (§7) shows any regression:** keep the old `DeadlineTimer` per leaf, unchanged.

Fixed timers (core §3): the clock (to the next minute plus 20 ms, or second with `%S`; the new source is
inserted before the old is removed; `Msg::Clock(now)` also applied on a compositor or resources message, the
suspend fix), the resources timer only with its module, the bus deadline only while a call is pending, the
socket's per-connection 2 s deadline and its 1 s resume after an `accept` error. Threads at rest: loop,
guard, compositor, font, sound, D-Bus (six). Nothing else is armed at rest; the `nothing_resident_while_the_launcher_is_closed`
table is ported with its reasons.

### 2.11 Start, stop, configuration, names

**Start** is a constant `BOOT: [Boot; 16]` with the test `boot_order_is_the_documented_order`; each line's
reason is in the constant's comment: panic hook first; malloc arenas (`M_ARENA_MAX=2`, `M_MMAP_THRESHOLD`
128 KiB, `RAYON_NUM_THREADS=1`); block `SIGTERM/SIGHUP/SIGINT` before any thread; the lock; the socket
(a failure is logged and the bar runs without a launcher); settings; `Plan::of(&config)` **once, before the
config moves** (a module not shown costs no thread, child, timer or connection); the non-blocking executor;
fonts, connection, bindings, first paint with theme colours; core sources; modules in the order of core §1
step 11 with `theme_changed()` last; sources; wallpaper; **socket watched before `hooks_started`**; the guard
thread last; the loop. **Stop** is `STOP` flag plus `Mail::Stop` plus the watchdog (grace 1 s, 3 s while a
recording runs); **shutdown** is a constant `SHUTDOWN` order (launcher closes with `Cancelled`; notes saves;
selector and picker cancel; capture shutdown before the executor stops; displays restored before the drop;
`exec.stop_running()`; clipboard wiped, pins too; drop `Shell`, then the socket file goes, flush,
`FINISHED`, log `shutdown`), every step guarded. `exec_self` after `run` returns keeps the pid, unblocks
the signals first, fails to code 1. Exit codes 0/1/128+sig are unchanged; the log lines the headless harness
waits for are frozen (core §16 list).

**Configuration**: `bar.toml` once, never watched; invalid or unreadable = defaults plus one warning, said
once on screen; saved settings laid over it key by key (`Applied::{Now, AtNextStart, Restart}`, classes
unchanged); `launcher.toml` at each open; theme files **hot** through one inotify instance (drain every
record, repaint only if roles or shape changed, a bad file keeps the previous colours, the Shield flag a
second watch in the same instance). A guard test pins that no code watches `bar.toml` (§5). **Scale** stays
integer (`scale_factor`, `transform_changed` ignored): written as a decision in `decisions.md` (core Q4).

**Names**: a single `names.rs` table (§7) gives the lock, socket and prefix; nothing else in the crate spells them.

### 2.12 The feature contract, and two leaves

**The shape of a leaf**, the same everywhere: a folder with `mod.rs` as its only front door; private state;
`new(config)`; `on_<event>(&mut self, <event data>, <explicit arguments>) -> Out` with `Out` `#[must_use]`,
`Debug + PartialEq`; optionally the sealed traits (`Overlay`, `Deadline`, `View`); `tests/mod.rs` with one
`check`. No `Shell`, no `QueueHandle`, no loop handle, no sibling, no `Vec` per event, no logging of a
private value. **What stays on the root** (glue, in `wl/`, `surfaces/`, `bus/`, `socket/`, and the leaf's
one file in `core/leaves/`): every `Dispatch` impl and the protocol object it serves; surface creation; the
loop sources and their callbacks; the executor's children; the socket's connections. Folder shape:
`mod.rs config.rs <subject>.rs tests/mod.rs`, constants at the top, a file's tests in `tests.rs` or a
`tests/` folder, never `x.rs` beside `x/`.

**Simple: battery** (bar §2).

```rust
// alpheus-features/src/battery/mod.rs
pub struct Battery { alerts: Alerts, charge: ChargeRules, last: Option<Reading> }     // private

#[must_use] #[derive(Debug, PartialEq, Default)]
pub struct Out { pub notice: Option<Box<Incoming>>, pub hook: Option<HookEvent>, pub charge: Option<ChargeCall>, pub redraw: bool }

impl Battery {
    pub fn new(cfg: &Config) -> Self;
    /// A power reading, fed BEFORE the bar keeps it (bar I1). `serving`: the own server holds the name (bar I2).
    pub fn on_reading(&mut self, r: Option<Reading>, rd: Reads<'_>) -> Out {
        let alert = self.alerts.next(&r, rd.serving);              // an alert stays armed while nothing serves
        let charge = self.charge.on_reading(&r, rd.now);           // one retry after a refused `true`, no loop
        self.last = r;
        Out { notice: alert.map(|a| Box::new(low_battery(a))), hook: hook_for(&self.last), charge, redraw: true }
    }
    pub fn on_server_serving(&mut self) -> Out;                    // a server that starts gets the last reading again
}
```
```rust
// alpheus-shell/src/core/leaves/battery.rs (about 25 lines: pick, map, fail)
impl Leaf for Battery {
    const OWNER: &'static str = "battery";
    type Out = battery::Out;
    fn pick(f: &mut Leaves) -> &mut Self { &mut f.battery }
    fn map(sh: &mut Shell, out: Out) {
        if let Some(n) = out.notice { sh.core.notify.post(&mut sh.core.bus, *n) }       // `if let` on the Out, not on state
        if let Some(h) = out.hook { sh.run::<Hooks>(|h2, r| h2.on_event(h, r)) }
        if let Some(c) = out.charge { sh.core.bus.act(c) }
        if out.redraw { sh.core.pass.dirty = true }
    }
    fn fail(sh: &mut Shell) { sh.f.battery = Battery::new(&sh.core.config.battery) }   // a fresh leaf: the bar goes on
}
```
```rust
// alpheus-features/src/battery/tests/mod.rs
#[test]
fn an_alert_waits_for_the_server_then_is_given_once() {
    let mut t = Check::new(Config::warn([20, 10]));
    assert_eq!(t.reading(discharging(19), serving(false)).notice, None);      // armed, not counted as given
    assert_eq!(t.reading(discharging(19), serving(true)).notice, Some(low(20)));
    assert_eq!(t.reading(discharging(19), serving(true)).notice, None);       // once per crossing
}
```

**Hard: the launcher** (ovl §1). It has a surface, a kept keyboard, a pending reply, a scan thread, a
password prompt that silences another feature, and a panic fail path with an order.

```rust
// alpheus-features/src/launcher/mod.rs
pub struct Launcher { model: Option<Model>, pending: Option<Pending>, kept: Kept, scan: ScanState, opened_at: Option<Instant> }

#[must_use] #[derive(Debug, PartialEq)]
pub struct Out { items: Many<Item, 4> }                       // ORDER MATTERS: a reply first, then the action
pub enum Item {
    Reply(Pending, Reply),                  // answered BEFORE the open, so `alpheus-launch` returns at once
    Show(Spec), Draw, Close(CloseReason),   // the host closes; `on_closed` comes back
    Scan(ScanAsk), Spawn(Launch), Copy(Text), Replay(Verb),
    Shield(ShieldPicked),                   // vocab: sender launcher, receiver shield
    Clipboard(PasswordPrompt),              // vocab: opened/closed, the history goes quiet for 5 s
}

impl Launcher {
    pub fn on_verb(&mut self, v: Verb, rd: Reads<'_>) -> Out {         // `decide` (pure, moved): replace or toggle, debounce 250 ms
        match decide(&self.model, &v, self.opened_at, rd.now) {
            Action::Ignore => Out::reply(Reply::Done),                 // inside the debounce: ignored but answered
            Action::Open(mode) => self.open(mode, v.reply(), rd),      // Reply(Done) first, then Show, Scan
            Action::Close(why) => self.close(why),
        }
    }
    pub fn on_key(&mut self, key: Key, repeat: bool, rd: Reads<'_>) -> Out;
    pub fn on_catalog(&mut self, c: Catalog) -> Out;                   // `catalog_is_current`: generation matches OR no catalog yet
    pub fn on_windows(&mut self, w: &Windows) -> Out;                  // once per pass, only if changed
    pub fn on_closed(&mut self, why: CloseReason) -> Out;              // flush, drop the model, `release_memory` only after
}
impl Overlay for Launcher {
    fn shown(&self) -> bool { self.model.is_some() }
    fn keyboard(&self) -> Wanted {                                     // the kept keyboard (decisions 2026-12-03)
        match (&self.model, self.kept.composing()) { (Some(_), _) => Wanted::Other, (None, false) => Wanted::LauncherOnly, (None, true) => Wanted::No }
    }
}
```
```rust
// alpheus-shell/src/core/leaves/launcher.rs: the arms are single calls; the order of `items` is the Out's
fn map(sh: &mut Shell, out: Out) {
    for item in out.items.into_iter() { match item {
        Item::Reply(p, r) => sh.core.socket.answer(p, r),
        Item::Show(spec) => sh.core.host.ask_open(OpenAsk::overlay(OverlayKind::Launcher, spec)),
        Item::Close(why) => sh.core.host.ask_close(Target::Overlay(OverlayKind::Launcher), why),
        Item::Scan(a) => sh.core.scans.start(a),
        Item::Shield(p) => sh.run::<Shield>(|s, r| s.on_picked(p, r)),
        Item::Clipboard(q) => sh.run::<Clipboard>(|c, r| c.on_password_prompt(q, r)),
        /* Draw, Spawn, Copy, Replay: one call each */
    } }
}
fn fail(sh: &mut Shell) {                                     // `launcher_fail`: take the launcher, THEN release the keyboard, then return early
    let _ = sh.f.launcher.take(); sh.wl.seat.keyboard_release(); sh.core.socket.answer_pending(Reply::Cancelled);
}
```
The traps become tests in the leaf's `check` (`a_stale_catalog_is_dropped_unless_the_open_has_none`,
`a_toggle_within_the_debounce_is_answered_done`, `a_replace_cancels_a_waiting_dmenu`, `a_password_open_silences_the_clipboard`),
and the guard test `launcher_fail_takes_the_launcher_then_releases_the_keyboard_then_returns_early` stays
(ported). The `for` over `items` is the one loop a mapper may hold: it iterates the `Out`, never state
(`maps_only_map` allows `for item in out`).

## 3. Splitting into small projects: the owner's question

The owner's criteria, in order: **(1) context**, how much code an agent or a person must load to change
one feature; **(2) long-term maintainability**; then lightness and cost. Four shapes are compared:
one crate (today), many crates in one repository, separate repositories, separate processes.

### 3.1 The figures that frame it

`alpheus-daemon` today (main 2db909e0): **one crate, 177 k source lines and 53 k test lines**. Its largest
parts (source plus tests): launcher 28.5 k, sources 13.7 k, quick 11.1 k, session_bus 10.7 k, tools 9.9 k,
painter 6.4 k, captures 6.2 k, voice 6.2 k, notes 5.6 k, shell 5.1 k. Nothing in the crate stops a change
to the battery from reading, or from touching, the launcher: the compiler sees one unit. An agent that
changes one feature loads that feature (1 to 28 k lines) **plus whatever it must read to be sure it is not
reaching into a neighbour**, which in an `App` of 67 fields is the root and a dozen siblings.

### 3.2 The recommendation, first: many crates in one repository, per feature

**One crate per feature page, a small closed core, no new repository, no new process.** Target: **at most
10 000 production lines per crate** (tests alongside, at most the same again; the file ceilings of 800 and 1 500
lines stay). A crate over the target is split before it is merged, by mode or by layer:

| Today | Lines (src + tests) | Becomes |
|---|---|---|
| launcher | 28.5 k | a family with a kit, dependencies **downwards only**: `launcher-kit` (rows, keys, the `Mode` enum's data) <- `launcher-calc`, `launcher-symbols` (the tables), `launcher-files` (xbel, mounts, md5, preview), `tools` (9.9 k, the catalog and nav), `processes` <- `launcher` (box, ranking, desktop, history, prefixes, dmenu). The modes are an `enum Mode`, static dispatch |
| quick | 11.1 k | `quick` (panel, rows, keys), `quick-wifi`, `quick-bluetooth`, `quick-vpn` (each a row model over the kit `quick-kit`) |
| sources | 13.7 k | `sources-compositor` (four sessions), `sources-sound`, `sources-dbus` (system, 7 files), `sources-resources` |
| session_bus | 10.7 k | `bus-codec` (wire, menu, MPRIS, notification server's method table, watcher object) |
| painter and the bar model | 6.4 k + | `alpheus-bar` (state, layout, segments, painter, config), at most 10 k, `painter` its own file family |
| captures, voice | 6.2 k each | one crate each |
| notes, notify+dnd, clipboard, timer, and the others in §4 | each under 10 k | one crate each |

About 35 crates in all, under `crates/leaves/<f>/` (`members = ["crates/*", "crates/leaves/*"]`), plus
`alpheus-vocab`, `alpheus-bar`, `alpheus-shell`, `alpheus-sources-*`. "Sibling" means a crate of another
family: a **family** (the launcher's, the quick panel's) has a declared direction (kit, then modes, then the
family's root), which Cargo enforces as acyclic; a leaf of one family never depends on a leaf of another.

### 3.3 The context an agent needs, per crate

An agent changing a leaf loads: **its own crate**; **`alpheus-vocab`**; the foundation APIs it draws with
(`alpheus-surface` 2.5 k lines and `alpheus-paint` 1.7 k, of which it uses `boxed`, `grid`, `Fonts`); and
nothing else. It does **not** load the shell: the shell is not a dependency of a leaf, and the leaf's only
view of it is three words of `Reads` and the `Out` it returns.

| Crate | Own lines (est.) | + core API it must know | Order of magnitude to load |
|---|---|---|---|
| `battery`, `power`, `calendar`, `resources` | 1 to 3 k | `vocab` about 1 k | 3 to 5 k lines (today: the 177 k crate, or at least its `App`) |
| `notify`, `timer`, `media`, `notes` | 4 to 6 k | same | 6 to 8 k |
| `quick` family | up to 10 k (core) + 4 k per row crate | same + the kit | 10 to 15 k |
| `launcher` family | the mode being changed (2 to 10 k) + the kit + the box | same | 10 to 15 k, never the 28 k |

Estimates, to be replaced by `wc -l` at the first split commit; the point is the order: **an agent's load
is bounded by the target (10 k) plus the closed vocabulary, not by the repository.**

### 3.4 How the core's public API stays small and stable

The "core API" a leaf sees is exactly four things, all in `alpheus-vocab` or the foundation:

1. `Reads` (3 fields: `now`, the executor, `serving`);
2. `Many<T, N>` and the shared data types (`Incoming`, `HookEvent`, `PopupKind`, `OverlayKind`, `Wanted`);
3. one file per **cross-feature ask** (`ShieldAsk`, `DndVerb`, `Sharing`, ...), each with a `//!` line naming
   its sender and its receiver (read by `asks_are_a_dag`);
4. three sealed traits: `Overlay`, `Deadline`, `View`.

What keeps it small: `vocab` is **at most 12 files** (the existing folder-width rule; a 13th file does not
pass), one type per file, data only (`vocab_is_data`). What keeps it stable: a change to a `vocab` file
breaks every crate that names it at compile time, so it is visible in the diff and in the build; there is no
second place where the shape of an ask is written. The shell's own API to the leaves (`Leaf`, `run`) is
internal to the shell crate: a leaf author never reads it.

### 3.5 Per-crate documents

Each crate carries an **`AGENTS.md`** of at most 40 lines (with a `CLAUDE.md` of one line, `@AGENTS.md`, as
the repository does): what the crate is; its front door (the `pub` names of `mod.rs`); its `Out` and the
asks it sends and receives (copied from §4's row, which then moves out of this spec); the traps of its
inventory row; the test command (`nix develop -c cargo test -p <crate>`); the product page it implements
(`docs/features/<f>.md`). `every_crate_has_agents_md` (new) fails a crate without one or with a front-door
list that no longer matches its `mod.rs`. The agent's rule "read narrow" then reads the crate's `AGENTS.md`
first, and the root `AGENTS.md` stops listing 14 crates by hand.

### 3.6 Where a cross-cutting change lands

| Change | Lands in | Crates touched |
|---|---|---|
| a new ask between two features | one `vocab` file, the sender's `Out`, the receiver's `on_*`, the sender's mapper arm | vocab, 2 leaves, shell (one arm) |
| a new field of `Reads` | `vocab`, `Shell::run`, the leaves that use it | vocab, shell, users |
| a new surface kind or overlay | the registry (`SurfaceId`), the host's kinds, one glue file | shell (+ the leaf) |
| a new protocol | one `wl/` glue file and one `Out` | shell (+ the leaf) |
| a theme role, a font | `alpheus-common::theme` or `alpheus-paint`, then the painters | foundation (+ bar) |
| a bar style or module | `alpheus-bar` only | bar |
| a new feature | a new crate, its glue file, a `Leaves` field, a row in §4's table | new crate, shell (one file + one field) |

A cross-cutting change touches **at most two or three crates, each by a few lines**, and the compiler names
the rest. Today the same changes land in the one crate, found by grep.

### 3.7 The four shapes compared

| | One crate (today) | **Many crates, one repo** | Separate repositories | Separate processes |
|---|---|---|---|---|
| **Context** (what a change must load) | the repository; boundaries are by convention and by text ratchets | own crate plus the closed `vocab`: 3 to 15 k lines; the compiler hides the rest | same as many crates, but an agent must also fetch and pin the other repositories | one binary's code, but also the IPC contract of every neighbour |
| **Maintenance** | 15 pairs, 108 foreign accesses, ratchets met by moving the problem (asks §a); lists to raise | a sibling import is a compile error; no list to raise (§6); one atomic commit may touch vocab and two leaves | a cross-cutting change is several pull requests, versions and `flake.lock` bumps (the repository's agents may not commit `flake.lock`); the owner is one maintainer | each process has its own protocol and its own failure and upgrade states ("older daemon" exit 3 times N) |
| **Lightness** | the 10.2 MB PSS baseline | **unchanged**: fat LTO and one codegen unit make one binary of N crates (verified in `Cargo.toml`: `lto = true`, `codegen-units = 1`) | unchanged if composed into one binary; nothing gained | **+6 to 12 MB** and more wake-ups (below) |
| **Cost** (to reach it) | none | about 35 `Cargo.toml` and `AGENTS.md`, move commits (§7), a visibility pass | the same plus CI, releases and flake wiring per repository | a protocol per pair, a launcher process, an exclusion service |
| **Release build time** | one big crate | no gain (serial LTO link) | no gain | N links |
| **Debug and test build time** | rebuilds the world | a leaf change rebuilds that crate and the shell; `cargo test -p <leaf>` is small | same | per process |

**Recommendation: many crates in one repository (column 2).** It is the only shape that buys the owner's two
criteria (bounded context, a boundary the build checks) for no runtime cost, and it keeps the repository's
atomic commits, one CI, one flake and one maintainer. Separate repositories add coordination cost without
reducing what an agent loads beyond what crates already do. Separate processes break lightness (below).

### 3.8 When: the crates start at the move, and the old crate is the only obstacle

At step 2 of §7 each moved feature goes **straight into its own crate** when its old glue only calls
the leaf's methods (it compiles with the leaf's fields private; the compiler says). The **old daemon's glue stays in
`alpheus-daemon`** and calls the leaf through its front door. A feature whose old glue reaches its fields,
or whose pair of features names a sibling's type, first moves that type to `vocab` (its own commit) or
joins the residual crate `alpheus-features`, **which shrinks to nothing** by step 9 as old glue goes. Until
then the residual crate carries the text tests of §6.2 (`leaf_imports_no_sibling`) as a stopgap; each
crate that leaves it is under the compiler's check instead. At step 9 the old crate, the shims and the
residual crate are deleted together, and the text tests of crates already split are deleted with them.
(An earlier draft of this spec split only at deletion; the owner's criterion of context says to start sooner
where it costs nothing, so features whose glue is already clean split first.)

### 3.9 Technical check: the orphan rule is not a blocker in this design

The old blocker was "11 `impl Dispatch for App` in features, 37 files naming `QueueHandle<App>`": a
property of `App`, where leaves held protocol objects. Verified against the sources:

- `wayland-client 0.31.15`, `src/event_queue.rs:95`: `pub trait Dispatch<I, UserData, State = Self> where
  State: Dispatch<I, UserData, State>`. A **local delegate type** can implement it for any state:
  `impl<S: GammaHost> Dispatch<ZwlrGammaControlV1, GammaData, S> for GammaDelegate`.
- `event_queue.rs:797` `delegate_dispatch!(Root: [Interface: UData] => Delegate)` writes the one forwarding
  `impl Dispatch<I, U> for Root`, calling `<Delegate as Dispatch<I, U, Self>>::event(..)` and
  `event_created_child`, in the root's crate, where `Shell` is local.
- `smithay-client-toolkit 0.21.1`, `src/dispatch2.rs:5`: `Dispatch2<I, State>` is implemented on the user-data
  type (`SurfaceData<U>`, `GlobalData`, `FrameCallbackData`, `compositor.rs:272,455,482`) with
  `delegate_dispatch2!`; SCTK is built this way.

In the shell **no leaf holds a protocol object**: the `Dispatch` impls and their objects live in `wl/` and
in the `*Glue` objects of `Wayland` (§2.1). The question does not arise. If a protocol file (`wlr`, `control`,
`screencopy`, `gamma`) ever leaves the root, the delegate pattern above is the way. Cost: generic over
`State`, but `Shell` is the only state, so the monomorphised code exists once, in the shell; type-checking in
the delegate's crate, code generation in the shell's; binary size unchanged under LTO; bounds (`S: GammaHost
+ Dispatch<..>`) grow per delegate. Not needed in v1.

### 3.10 Several processes, in figures

From `docs/measurements.md` (pc-simu, release): the whole daemon at start is **about 10.2 MB PSS** with every
module (10.0 to 10.5 over runs; 15 MB firm), of which **file-backed about 8.2 MB** (the stripped binary 8.6 MB,
its libraries, the font file), **anonymous about 1.13 MB**, **shared about 0.66 MB** (the bar's buffers). The
glyph caches are capped (`alpheus-paint` `MAX_CACHE = 2048`); a first launcher or popup open costs +0.4 to
+1.3 MB (0.2 to 0.6 MB of it code and font pages, once). A launcher open takes 0.8 to 1.3 ms to first frame
and the kept keyboard saves about 3 ms of CPU per open (owner's choice, 2026-12-03).

| One process per part | Estimate | Why |
|---|---|---|
| anonymous floor | +1.0 to 1.2 MB each | own heap and arenas, a `FontSystem`, a Wayland connection and queue, glyph caches |
| code pages | +1 to 3 MB each | a Rust binary links its own cosmic-text, SCTK, `png`; nothing is shared between two binaries except libraries and the font file |
| saving | the font file (PSS splits it) | the only one |
| four parts (bar, launcher, notices with OSD, the rest) | **+6 to 12 MB**, to 16 to 22 MB at start | over the 15 MB budget that "has never been raised" (not measured: estimate from the rows above) |
| exclusion | a cross-process protocol | one overlay at a time, the shared keyboard, the exclusive mode, the password quiet window between launcher and clipboard, the notice click routing live in one `Host` today (I2 to I6, I10) |
| latency | a socket hop per verb and per ask; a resident launcher holds its keyboard and Compose table (116 KB) | Super+X reopen is already near the 5 ms spike line; the X230t is a two-core i5-3320M |
| wake-ups | more fds and timers at rest | the budget is 4 in 5 s for everything |

Cosmic can pay this: its applets are not held to 15 MB. The cuts that already pay are made: the control
center, the lock, the card prompts and the polkit resident are separate processes **because they are rare or
must not share a failure with the bar**, and cost nothing closed. A panic in one feature is contained by the guard of §2.3,
which is what a process boundary would give. **Recommendation: no.** Revisit one part only if it is rare,
heavy (more than about 3 MB anonymous when open) and independent of the host's exclusion; the launcher, the
notes and the captures are none of those.

## 4. The features, one row each

Legend. **Split**: L = the pure leaf (moves to `alpheus-features`), G = glue that stays in the root (a file
in `core/leaves/` plus its surface or protocol object in `surfaces/` or `wl/`). **Reused**: moved, with its
tests. **Rewritten**: new in the root or new leaf code. Names of `Out` are the main variants. "Dep" lists
asks, not imports.

### 4.1 The bar and the stateful features (bar §1 to §12)

| Feature | Split, reused, rewritten | Out | Dep | Traps (inventory) |
|---|---|---|---|---|
| **bar** (model, 23 styles, grid, click, wheel, tooltips) | L: `state`, `modules`, `layout` (`REMOVAL`), `segments`, `actions` (`Wheel`), `tooltips`, `placement`, `painter`, `config/`; reused all with snapshots. G: `BarSurface`, `bar_pointer` handler; rewritten: placement, configure, `draw` dedupe, opaque region, pool shrink, hover, press ordering | `Redraw`, `Click(Action)`, `Hover(..)`, `Popup(PopupKind)`, `Place(..)` | every module via `Msg` | `bar_press` order (core §9); `placed_from` hold, second configure ends it; restore once; a zone only for a module that drew; band-relative events; Halo and notch geometry; name never a key |
| **battery** | L: `mod`, `alert`, `charge/mod`, `config`, `chip`, `panel`. G: none. Rewritten: nothing (the UPower reader and the acting connection `charge/act` move to `sources`) | `Notice`, `Hook`, `ChargeCall`, `View` | notify (`serving`), quick (row), auto, hooks | alert fed **before** the bar keeps the message; an alert armed while the server does not serve; a new server gets the last reading; one-shot flag memory only; `charge_limit` change restarts |
| **media** | L: `Players`, `view`, `popup`, `truncate_title`. G: the popup's surface (host). Rewritten: `app`, `media_app`; MPRIS codec to `sources` | `Control(Mpris)`, `View`, `Popup(Ask)`, `Deadline` | notify (card), osd (track), auto (headset pause), tray (the one bus) | pinned player rule; at most 16 players, one connection two names keeps the first; position only while the popup is open; the 1 s tick only while open and playing |
| **notify + dnd** | L: `Center`, `Entry`, `Incoming`, `text`, `bubbles` stack, `dnd`, `NotifyService`. G: `Bubbles` surface, `PanelGlue`, the server's method table. Rewritten: the service's wiring to `NoticeWire`; `notify_pass` | `Bubble(Stack)`, `Dnd(..)`, `Hook`, `Osd`, `Click(NoticeClick)` | everyone posts; privacy sharing; clock tick | the guards in a **fixed order** (replace, critical, DND/32/token bucket); merge within 1 s never swallows an owed bubble; stack moves to the focused output **only when it changes**, on the Overlay layer; flags 0 name request; DND file three forms, wall-clock end, re-checked on the clock tick; DND verbs work with no bus; notices wait for `serving` |
| **osd** | L: pill model, `heard`, `rows`, `bubble_moves`, `pill_size`. G: `Pill` surface (Overlay layer, empty input region). Rewritten: `osd_create`, `osd_sync` as `Out::{Show, Update, Hide}` | `Show(Spec)`, `Update`, `Hide`, `Deadline` | sound, notify (dnd), media, quick (backlight) | baseline at each source start; 1 s grace per stream; whole-percent change; the pill never takes input (an event there is logged); Osd before the bar keeps the message |
| **tray** | L: model, `codec/*`, `menu`. G: the menu popup glue. Rewritten: `bridge`, `menu_app`, the watcher's registration (the **client** of `Bus`) | `Bus(TrayCall)`, `Menu(..)`, `Icons`, `Popup` | bus, media (the one connection) | menu shown only after its first layout, 2 s; a failed Activate opens the menu of the icon pressed; a close rule per button; 300 ms `done` race; a burst redraws once per frame callback |
| **quick** (+Wi-Fi, Bluetooth, VPN rows) | L: `rows`, `keys`, `follow`, `draw`, `state`, `wifi/*`, `bt`, `vpn`, `session`, `dnd`. G: popup hooks. Rewritten: `quick/app/*`, `bt_app`; D-Bus readers `sources/dbus/{wifi,vpn,bt}` move | `Shield(ShieldAsk)`, `Dnd(DndVerb)`, `Notify`, `Cmd(Argv)`, `Bt(Call)`, `Refresh`, `Timer`, `Center(Tab)` | shield, dnd, battery, notify, center, sound tap | the 11k lines are not rewritten, only how they are fed; the allowlist of commands; late answers dropped by the tap's `open` generation; a Wi-Fi attempt outlives the panel; password in one locked buffer, stdin only; the sound thread and the timer let go whatever closes the panel |
| **shield** | L: model, flag logic. G: the thread's mail. Rewritten: `app`, `shield_mail` | `Notice`, `Auto(Moved)`, `QuickListed`, `QuickAllowDone`, `View` | quick, auto, launcher (picker), notify | the flag is not in the config dir; allow ids only from the last listing; a command already running = exit 2; logs name nothing |
| **auto** (power saver, shield, smart audio, night light) | L: `power`, `shield`, `headset`, `night`, `config`. G: `GammaGlue` (`zwlr_gamma_control_v1`). Rewritten: `app` | `Shield(ShieldAsk)`, `Profile`, `Brightness`, `Mpris`, `Gamma(Ramp)`, `Notice` | battery, sound, network uplink, shield, media, notify, clock | what alpheus did is memory only; what the user did is never undone; the SSID never leaves the D-Bus thread; no timer of its own (the clock tick applies the schedule); `Msg::Uplink` fed before the bar keeps anything |
| **privacy** | L: model, `pipewire/graph`. G: the camera inotify (second instance). Rewritten: `app`, `camera_app` | `Sharing(bool)`, `Hook`, `Popup`, `View` | sound, compositor casts, captures, notify (dnd) | graph rules (a muted stream still lights the mic; a running camera with no link lights unnamed); 0.5 s hold; tooltip says only `Capture in progress`; privacy after hooks |
| **portal** | L: machine, `config`. Rewritten: `app` | `Notice`, `Open(Url)` | notify, quick (row) | one bubble per episode; http only; opens only on a click; never logged |
| **failed** | L: model. `sources/dbus/units.rs` moves. Rewritten: `app` | `Notice`, `Hook`, `Open(Tab)` | notify, center, hooks | waits for both managers before the first notice; one property only; a source down is not a state; Failed after the bar |
| **config_errors** | L: `mod`, `out`. Rewritten: none | `Notice(Box<Incoming>)` | notify | two once-only rules; never the command |
| **hooks** | L: `mod` (pure). Rewritten: `app` (runs the argv in a scope) | `Run(Argv, Env)` | every event source | first value seeds; 3 s window except `started`; token bucket 5, +1 per 3 s; **`started` after the socket is watched**; Hooks before Privacy |
| **displays** | L: `model`, `control`. G: `wlr` (the one file that names the protocol; `ManagerGlue`). Rewritten: `app` | `Apply(Config)`, `Keep`, `Revert`, `Hook`, `Reply` | hooks, socket verbs | bound only with the module; trial 15 s; restored before drop; `displays.toml` read at each evaluation; DisplayLink screens capped at 120 Hz |
| **settings** | L: `class`, `file`, `overlay`, `apply`, `clock_tick`. Rewritten: the apply glue (`rebuilt` class needs `Shell::restyle`) | `Applied(..)`, `Restart(why)`, `Reply` | every configured feature | read once; 16 KiB cap, `O_NOFOLLOW`; a value that fails is dropped alone and logged by key name; restart keeps the pid |
| **center** | L: `press`, `managed_argv`. G: the pidfd (via `Children`). Rewritten: `run`, `app` | `Spawn`, `Watch`, `Focus`, `Kill`, `Tab` | quick, tools, every "open tab" click | one `Option<Managed>`; a press under 1 s of a start opens nothing; reaps non-ours |
| **timer** | L: `Timer`, `popup`, `shutdown`, `lockscreen`. G: popup. Rewritten: `app` | `Notice`, `Cmd(poweroff)`, `Deadline`, `Persist` | notify, clock, quick, tools | wall-clock time; the clock tick also calls `timer_check_clock` (monotonic stops in suspend); **never under a lock screen, never without the warning, a shutdown is released not killed**; click on its own notice only |
| **power** | L: rows, `session`, digit map. Rewritten: `app`, `power_app` | `Cmd(Argv)`, `Popup`, `Deadline` | quick, timer, tools | no suspend/hibernate/dpms word anywhere (`bar.toml` invalid); the confirm window 0.4 to 3 s; its own deadline, released whatever closes |
| **calendar** | L: `mod` (render). Rewritten: `app` (keys, wheel) | `Repaint` | clock | locale read at each open; nothing kept |
| **resources** | L: `blocks`, `series`, `figure`, `render`; reader to `sources`. Rewritten: `app` | `Run(Monitor)`, `Repaint` | resources source | the tick applies to the bar first, then repaints only an open popup; mounts found once, network mounts never read; GPU reads once per autosuspend delay |
| **keyboard** (bar module) | L in the bar (`segments`) and the compositor model | none (a view) | compositor | opt-in; Sway and Mango only (`Dialect.keyboard_layout`) |
| **theme** | L: `appearance`, resolver is `alpheus-common::theme`. G: the one inotify instance. Rewritten: wiring | `Roles`, `Repaint` | every painted surface | a bad input keeps the previous colours; resolved again **last** at start |

### 4.2 Overlays and tools (ovl §1 to §12)

| Feature | Split, reused, rewritten | Out | Dep | Traps (inventory) |
|---|---|---|---|---|
| **launcher** (modes, calc, symbols, files, history, dmenu, switcher) | L: `calc`, `matching`, `ranker`, `history`, `desktop`, `symbols` (+tables), `prefix`, `actions`, `files/*`, `queries`, `sources`, `config`, `scan`, `model/*`, `view/*`, the pure fns of `host` (`decide`, `catalog_is_current`, ...). G: `LayerBox` + scrims, the dmenu connection (`Pending`), keyboard repeat callback. Rewritten: `surface/*`, `host` glue, `scan_mail`, `files/show` (watched gdbus) | `Show(Spec)`, `Draw`, `Close`, `Reply(Pending, Reply)`, `Spawn(Launch)`, `Copy`, `Scan`, `Shield(ShieldPicked)`, `Clipboard(PasswordPrompt)`, `Replay(Verb)` | clipboard, shield, tools, processes, notes and captures (exclusion), compositor windows | the **kept keyboard** and `Wanted`; scan generation adoption, `WouldBlock` after 2 s; windows fed once per pass; `moved` selection; password prompt silences the clipboard 5 s; `release_memory` only after the model is dropped; every verb answered before the launcher's guard; a panic closes the launcher, never the reply |
| **tools menu** | L: `catalog`, `nav`, `panel`, `binds`, `diag`, `config`, `read`. G: none (a launcher mode). Rewritten: `app`, `join.rs` (the one file naming the parallel features) | `Replay(Verb)`, `Run(Argv)`, `Level(..)` | quick, notes, timer, captures, wallpaper, voice | a built-in replays the daemon's verb **after the box closed, in the same pass**; every action closes the box; letters only if their capsule is drawn; `state` commands run at each open on the `alpheus-tools` thread |
| **processes (kill list)** | L: `mod` (snapshot, rows, `Signaller`, `send`), launcher model part. Rewritten: `app` (timer, pidfd signaller, ancestry) | `Deadline`, `Signal(Pid, Sig)` | launcher, compositor pid (`sources/peer`) | the exclusion set checked again at signal time; **pidfd first, start time second, signal through the pidfd**; `proc_dir` decides only which pids are listed; a held key never signals; within 0.4 s of a signal do nothing |
| **notes** | L: `text`, `lines`, `keys`, `marks`, `tabs`, `model`, `view`, `store`, `switch`. G: `LayerBox`, `DeviceGlue` (core `wl_data_device`, created before the first commit). Rewritten: `app`, `surface`, `paste` | `Show(Spec)`, `Save`, `Paste(Read)`, `Deadline`, `Close` | launcher (exclusion), clipboard (device owner), captures, popups | saves on every close, at stop, 2 s after the first unsaved edit; read-only files never written; fingerprint guard; a bar press closes it without acting twice; data device made before the first commit |
| **clipboard** | L: `history`, `offer`, the pure planning fns of `device`. G: `ControlGlue` (the one file naming data-control; the one containing `set_selection`). Rewritten: `control` macro over both versions, `app`, the `DataDevice` owner | `SetSelection(Id)`, `Read(Offer)`, `Deadline`, `Wipe` | launcher (rows, password quiet window), voice (offers), settings | **the privacy chain**: sensitive hints never requested (`SENSITIVE`), own marker, 5 s quiet window, never `set_selection(None)`, never the primary selection except voice; wipe on every removal including pins at shutdown; one device shared with voice |
| **voice** | L: `config`, `argv`, `split`, `lexicon`, `reader`, `dictation`, `pill`, `files`. G: `Pill`, children by `Children`. Rewritten: `app/*`, `surface` | `Spawn`, `Watch`, `Kill`, `Show(Spec)`, `Type`, `Copy`, `Deadline`, `Capture(Area)` | clipboard, captures, notify | reading and dictating never overlap; the engine never outlives its reading; paused player woken before it is ended; the wire (`voice-settings`, `voice-set`) frozen |
| **captures** (+selector, picker) | L: `Flow`, `plan`, `Finish`, `select`, `pick`, `paths`, `encode`, `record`, `deliver`, `tools`, `lost`, models of `select_app`/`pick_app`. G: `CopyGlue` (screencopy, the one file), two `LayerBox`es, children. Rewritten: `app` | `Spawn`, `Watch`, `Kill`, `Frame(GrabAsk)`, `Notice`, `Sharing`, `Timer`, `Close` | privacy, notify, launcher/notes (closed first), voice, clipboard none | **settle (`wl_display.sync`) after the selector's surface is gone, then the frame**; a generation on every answer; the 5 s frame deadline; the clipboard touched only by a result in hand; recorder `SIGINT` to **its own group**, let go (never killed) at shutdown, grace 3 s |
| **wallpaper** | L: `mod` (config, listing, `next_after`), `decode`, `job`. G: `Backdrop` per output (6 handles stay in `surfaces/`), the decode thread's shm clone. Rewritten: `surface`, `app` | `Paint(i)`, `Next(intent)`, `Done`, `Spawn(then)` | tools (picker), settings | a Set supersedes, a Refresh never replaces a Set; `repair`; a closed backdrop never recreated until its output returns; the only process it starts is `then` |

The tables have 31 rows: 23 in §4.1 (the last two, keyboard and theme, are views of other code) and 8 in §4.2.

## 5. The implicit rules: where each lives, which test pins it

"(ported)" = exists today under that name and moves with its file; "(new)" = written for the shell, cheap, data driven.

| Rule (inventory) | Lives in | Pinned by |
|---|---|---|
| A panic never reaches the bar; payload never logged (core §0.1, §15) | `Shell::run`, `guarded` (moved `guard.rs`), door-level guards (socket `guarded_progress`/`reply_guarded`, feeders, bus steps, shutdown steps) | `a_panic_inside_guarded_returns_none_and_is_logged`, `the_installed_hook_logs_the_place_never_the_payload`, `the_release_profile_unwinds_so_guarded_can_catch` (ported); `a_panicking_feeder_skips_only_itself`, `a_panicking_step_skips_only_itself` (ported); `leaf_methods_are_called_only_by_run` (new, §6) |
| Surface ownership decided before any guard (core §0.2) | `wl/handlers/*`: `registry.id` first | `a_panicking_overlay_never_makes_a_bar_look_handled` (new, fake surfaces over `Surfaces<u32>`); `every_surface_id_has_an_arm` is the compiler |
| A released `wl_keyboard` is retired, dropped after the dispatch (core §0.3, ovl 0.5) | `wl/seat/keyboard.rs`, `Retired` (alpheus-surface), phase `DrainRetired` | `a_released_keyboard_is_retired_then_dropped_after_the_dispatch`, the `retired` tests over a real loop (ported) |
| `closed` marks, restore after the batch, once per output until a configure (core §0.4, §8) | `surfaces/bar/restore.rs` (pure), phase `RestorePending` | `should_restore_once_bounds_repeated_closures`, `pending_restores_*` (ported); `restore_is_the_last_phase` (new: `PASS.last()`) |
| Nothing resident, nothing at rest (core §0.5) | every source armed by its leaf's `deadline()` or an `Out` | `nothing_resident_while_the_launcher_is_closed` with its reasons table, `at_rest_no_wakeups*` (ported, release suite) |
| Signals blocked before threads; panic hook first (core §1) | `BOOT` array | `boot_order_is_the_documented_order` (new), `the_panic_hook_is_installed_before_anything_else`, `stop_signals_blocked`, `exec_self_unblocks_the_signals_first` (ported) |
| One daemon: lock, then socket (core §1.4-5) | `boot/`, `names.rs` | `only_one_daemon_at_a_time` (headless, ported), `a_stale_file_is_replaced`, `a_stale_socket_left_by_a_dead_listener_is_replaced` (ported) |
| **Socket watched before `started`** (core §1.14) | `BOOT` | `hooks_start_after_the_launcher_socket_watch` (ported) |
| The loop does not block while an idle waits; bounded spins (core §2.1) | `main_loop` | `the_loop_does_not_block_while_an_idle_waits` (ported) |
| End of session is exit 0, dispatch failure 1 (core §2.2) | `end_of_session`, `exit_code`, `ending` (pure, moved) | `end_of_session_traverses_calloop_nesting`, `exit_code_dispatch_failure_returns_1`, `compositor_crash_is_an_end_of_session_exit_code_0` (ported) |
| A callback never draws; one redraw per pass; the OSD once (core §2.3) | `Pass.dirty`, phase `Redraw` | `a_burst_of_messages_redraws_only_once`, `the_osd_is_drawn_once_per_pass_with_or_without_a_bar_redraw` (ported) |
| Windows fed once per pass (core §2.4) | phase `WindowsFeed` | `a_burst_of_compositor_messages_feeds_the_launcher_once` (ported) |
| Deferred draws before the settle; notify pass twice (core §2.5-6) | `PASS` | `pass_order_is_the_documented_order` (new, like `FEED_ORDER`), `one_sync_per_pass` (ported name from FAL I9) |
| Clock skew fix; timed DND and focus timer re-checked by wall clock (core §3) | `core/route/timer.rs` | `the_clock_rechecks_a_timed_dnd`, `the_dnd_tick_fires_before_checking` (ported); `a_compositor_message_also_applies_the_clock` (new) |
| Shutdown order and grace (core §4-5) | `SHUTDOWN` array, `shutdown_grace` | `the_shutdown_ends_the_recording_before_anything_goes`, `the_displays_are_restored_before_the_app_is_dropped`, `the_clipboard_shutdown_wipes_pins_too`, `shutting_down_closes_and_saves_the_pad`, `the_shutdown_grace_covers_the_recorders_stop_while_recording` (ported); `shutdown_order_is_the_documented_order` (new) |
| Restart keeps the pid; a stop wins over a pending restart (core §4) | `ending`, `exec_self` | `a_restart_applies_the_saved_modules_once_with_the_same_pid` (headless, ported) |
| `bar.toml` never watched; invalid = defaults + one warning (core §6) | `config/` (moved), `boot/settings.rs` | `tests/config_errors.rs` (ported); `no_watch_names_bar_toml` (new, text, zero tolerance) |
| A bad theme keeps the previous colours; theme resolved **last** at start (core §6) | `theme/watch.rs` | `the_startup_theme_is_resolved_again_after_the_watch_and_the_portal` (ported) |
| Session bus never reconnected, one owner, start order of clients (core §11) | `bus/` | `a_closed_session_bus_empties_the_tray_once` (ported); `the_session_bus_is_opened_in_one_place` (new, text: one `connect` site) |
| `FEED_ORDER`, `BUS_ORDER` and their reasons (core §11, bar I1) | `const` arrays, comments | `feed_order_is_the_documented_order`, `bus_order_is_the_documented_order` (ported); `a_feeder_sees_the_previous_value` for battery, hooks, OSD (new: a recording `Bar` shows it unchanged when the feeder runs) |
| "Own server serves" gating (bar I2) | `Reads::serving`, `NotifyService::held` | `a_new_server_gets_the_last_battery_reading`, `on_bar_message_feeds_the_battery_alerts` (ported, renamed to the leaf's `check`) |
| Socket limits, uid check, 2 s deadline, 200 ms reply, accept-error resume, `malloc_trim` (core §12) | `socket/` (moved `Server`, glue rewritten) | `launcher_socket.rs`, `only_the_same_uid_is_allowed`, `bind_makes_an_owner_only_socket_removed_on_drop`, `releases_memory_once_consumed` (ported) |
| Every verb is answered before the launcher's guard; exhaustive over `Request` (core §12) | `socket/route.rs` | `adding_a_request_variant_must_update_this_exhaustive_match` becomes the compiler: no `_ =>` arm (`route_has_no_catch_all`, new, text) |
| Press ordering, 300 ms `done` race, the launcher button toggles unless this press closed it (bar I3, core §9) | `wl/handlers/pointer.rs` calls pure `closes_own_menu`, `closed_recently`, `closed_by_done` | `a_press_right_after_a_race_closed_popup_only_closes_too`, `a_press_on_a_module_right_after_its_popup_was_done_does_not_reopen_it`, `a_launcher_button_click_toggles_unless_this_press_just_closed_it`, `closes_only_with_the_opening_button_or_a_right_click` (ported) |
| Wheel semantics (bar I9) | `actions::Wheel` (moved) | its tests (ported); `a_half_notch_never_carries_into_a_popup` (new) |
| Keyboard: bound only if wanted; kept after the launcher; released on keymap change; dead key; release decision (core §9, ovl 0.5) | `wl/seat/keyboard.rs`, `release_decision` (moved) | `a_keymap_change_releases_the_kept_launcher_keyboard`, `a_dead_key_left_pending_does_not_reach_the_next_open`, `at_rest_no_wakeups_with_the_launcher_keyboard_kept`, `a_keyboard_the_seat_removes_is_logged_lost_not_released` (ported) |
| Host: prepare before close, answers once, exclusion, bounded, rests (core §10) | `host/` | the host's 749 lines of tests and the sequence tests over `Op`s (moved); `a_refused_prepare_closes_nothing`, `every_ask_is_answered_once`, `closing_what_is_gone_is_a_no_op`, `refresh_settles` (moved) |
| Pool before close; scrims before the box; overlay layers (core §10) | `surfaces/layer_box.rs` | `an_overlay_makes_its_pool_before_it_closes_anything`, `scrims_are_created_before_the_box_so_it_stacks_above_them`, `the_osd_and_the_bubbles_are_created_on_the_overlay_layer` (ported) |
| Toggle debounce 250 ms, answered `Done` (ovl 0.1) | `debounce.rs` | `a_toggle_within_the_debounce_window_is_ignored_but_still_acked` (ported) |
| Confirmation 0.4 to 3 s; a held key never acts twice (ovl 0.2-0.3) | the leaves' models | `a_held_enter_does_nothing_in_tools`, `a_held_letter_space_or_slash_runs_and_types_nothing` (ported); each leaf's `check` |
| Scan generation adoption; windows feed once; `moved` selection (ovl §1.3) | launcher `host` pure fns, `model` | `a_stale_files_delivery_is_dropped_once_the_open_has_its_own` (ported), `catalog_is_current` tests (ported) |
| **Clipboard privacy chain** (ovl §5, §1.3.9) | `clipboard/offer`, `ControlGlue`, launcher's `Out::Clipboard(PasswordPrompt)` | `clipboard_logs_only_fixed_words` (ported); `a_password_prompt_silences_the_history_for_five_seconds` and `a_sensitive_offer_is_never_requested` (new, over the leaf with a fake offer) |
| **Capture order and generation** (ovl §7) | `captures::Flow`, `Step::Settle` | `the_frame_is_asked_only_after_the_selectors_sync` and `a_late_frame_of_an_earlier_generation_is_dropped_unread` (new on the pure `Flow`); `at_rest_no_wakeups_after_a_screen_capture` (ported) |
| **Signals checked at the last moment** (ovl §3, §7, §9) | `processes` (`Signaller`), `captures::record`, `timer::shutdown` | `the_recording_signal_reaches_only_the_recorder_alpheus_started` (ported); `a_signal_is_sent_by_one_file` (new, text: the signal syscalls appear in `processes/signal.rs` and `captures/record`, nowhere else); `the_exclusion_is_checked_again_at_signal_time` (new, fake `Signaller`) |
| Compositor reads only; sockets only in `sources` (core §13) | `alpheus-sources` | `compositor_requests_are_read_only`, `mango_writes_only_its_request_lines`, `sway_writes_only_its_messages`, `compositor_sockets_opened_only_in_sources`, `the_daemon_only_reads_from_the_compositor` (ported, re-pointed with the canary of §6) |
| D-Bus confined; read-only; broadcast only (core §14) | `alpheus-sources`, `bus/` | `d_bus_is_confined_to_sources_and_read_only`, `start_service_by_name_names_upower_alone` (ported) |
| Protocol names confined (`outputs`, `screencopy`, `data_control`, `dpms`) (core §7) | `wl/` glue files | `outputs_protocol_only_in_wlr_rs`, `screencopy_only_in_screencopy_rs`, `data_control_only_in_control_rs`, `output_power_management_never_appears` (ported) |
| Log words fixed; harness lines frozen (core §16) | `log.rs` (moved) | `no_log_line_names_a_program_an_error_text_or_a_panic_payload`, `eprint_forbidden_outside_tests`, each feature's guardrail (ported); `the_harness_lines_exist` (new: each of the 10 frozen words appears once in the source) |
| State files are hostile; atomic; never through a link (ovl 0.12) | `state_file.rs` (moved) | its tests and each feature's reader tests (ported) |
| Hyprland: no exclusive on a grab; press-bind refire (core §9-10) | `Dialect` | `every_dialect_row_has_a_fixture` (new, over `Kind::ALL`); the debounce test above |
| Memory shaping: arenas, 128 KiB threshold, pool shrink, caps, "dropped on close" (core §17) | `boot/malloc.rs`, `surfaces/`, `alpheus-paint` | `startup_pss_per_source`, `pss_under_budget_and_stable`, `a_capture_cycle_gives_its_memory_back` (ported, release) |

## 6. Guardrails and ratchets from day one

### 6.1 What is ported first, and cannot pass vacuously

Step 1 of the port (§7), before any feature: the `tests/guardrails*.rs` family (30 files) and the log-word
tests move to `alpheus-shell/tests/`, re-pointed to the three new crates. A source-text guardrail on an empty
or renamed tree passes (bar I6: "a path change silently turns them into vacuous passes"). Two cheap
cures, both **without a number to edit**:

1. **Every guardrail is `fn rule(src: &str) -> Vec<Violation>` plus a canary**: a companion test runs the
   rule over a synthetic violating text and asserts it flags it (`bites`). A rule that no longer reads what
   it was written for fails its canary only if the rule is broken; so the second cure covers the path:
2. **`guardrails_read_every_file`**: the helper that feeds all rules walks `**/*.rs` of the three crates
   (minus `tests/` and `#[cfg(test)]`); one test compares that set with what `cargo` lists for the crates
   (`cargo metadata` is not needed: the walk is the `src/` tree). A rule gets its files only from that
   helper, so a new file is read the day it appears and an empty set is `assert!(!files.is_empty())`.

The rules ported: `FakeExecutor` only in tests and `Executor::run` refused on the loop; no `Command::new`
outside `alpheus-common::exec`; compositor read-only and no `dpms`; D-Bus confinement; no `eprintln!`;
no `unwrap`/`expect`/`panic!`/string-range slicing in the files that parse hostile input (the 9 notes
files, the media files, the backends); log words; password buffer (`secret`); `proc_dir` in tests (the
memory note "proc_dir du harnais": an agent once SIGTERMed a real Firefox through a misplaced `proc_dir`:
`a_test_proc_dir_is_under_the_temp_dir` (new, over `processes` and `timer`'s tests)).

### 6.2 New rules, all "the set is empty", none a list

| Rule | What it reads | Why nothing can be raised |
|---|---|---|
| `leaf_names_no_root` | `alpheus-features/Cargo.toml` and `src` for `Shell`, `QueueHandle`, `wayland`, `calloop`, `smithay`, `dbus` | the `Cargo.toml` has none of the crates: it is a compile error before it is a test |
| `leaf_imports_no_sibling` | every `use`/path in a leaf folder: allowed roots are `std`, the foundation crates, `crate::vocab`, `crate::bar` (the model) and its own folder | the allowed set is derived from the folder name; there is no row for an exception |
| `vocab_is_data` | `vocab/*.rs`: no method but `new`/`Default`/`PartialEq`, no field typed with a leaf's type, one type per file, at most 12 files | adding the 13th file fails the folder-width rule that already exists |
| `leaf_front_door_shape` | each leaf's `mod.rs`: every `pub fn` is `new`, `on_*` returning the leaf's `Out`, or an impl of one of three sealed traits (`Overlay`, `Deadline`, `View`); `&self` only in those trait impls; fields private | a getter would have to be an `on_*` returning an `Out`, which then appears in `check` tests and in the mapper |
| `maps_only_map` | `core/leaves/<f>.rs`: `Leaf::map` bodies are one `match out`; an arm is at most 5 lines and holds no `if` (but `if let` on a field of the `Out`), `match` (but the one on the `Out` itself), `while`, `loop` or closure, and a `for` only over the `Out` | the root cannot read a leaf's state (private in another crate), so a "decision" could only be on `core` state; the arm shape forbids it |
| `leaf_calls_only_in_run` | every call of an `on_*` method of a leaf in `alpheus-shell` appears inside `run::<L>(..)`'s closure or in `core/leaves/` | `pick` is the only reader of `Leaves`' fields, and its module is the only one that sees them |
| `leaves_files_match` | the set of fields of `Leaves`, the set of `core/leaves/*.rs` and the set of folders of `alpheus-features/src` (minus `bar`, `vocab`, `compositor`) are equal | derived from the file system: a leaf with no glue file or a glue file with no leaf fails |
| `impl_shell_only_in_core_and_wl` | the files that contain `impl Shell`/`impl Wayland`/`impl Core` | folder-based, not a file list; each file at most 400 lines (`size_ceiling`) |
| `create_surface_in_one_file`, `no_free_fn_over_shell`, `the_session_bus_is_opened_in_one_place`, `a_signal_is_sent_by_one_file`, `route_has_no_catch_all`, `asks_are_a_dag`, `shell_shape` | text | each is "exactly this one place" or "none" |
| the readability set (functions of 60 lines at most, nesting of 4, one type per file, `mod.rs` everywhere, tests in `tests.rs` or `tests/`, never `x.rs` + `x/`, constants at the top, tight visibility, 12 files per folder, 800 and 1 500 line ceilings) | the existing ratchets, over every crate | **`new_crates_have_no_exceptions`**: no offender list of any ratchet names a path under the three new crates; the lists are for the old crate only |

Exceptions, if one is ever justified, are not rows: they are an id in the source (`// rule-exception(R-12): why`)
that must also be a heading in `decisions.md` with the owner's date; `exceptions_are_decided` fails an id with
no heading and a heading with no site. Raising a limit means writing a decision the owner reads.

### 6.3 The gaming patterns of the restructuring, and why each is now impossible

| Pattern seen | How it was done | Why it cannot be done now (not merely counted) |
|---|---|---|
| **`Self` swaps** (`type A = App`, `let s = self`, `Self::` for `App::`) to dodge name scans | the ratchets scanned for the word `App` | a leaf cannot name `Shell` at all: its crate has no dependency on the root (§1); and each leaf that has left the residual crate (§3.8) is its own crate. There is no spelling that reaches it |
| **Lenders** (`with_shield(\|s\| ..)`, `quick_with`) that hand one feature to another | a closure run on a sibling inside an `App` method | `run` gives a closure **one** leaf and nothing else; a leaf has no sibling's type to be handed (`leaf_imports_no_sibling`, then `Cargo.toml`); the ask is an `Out` naming a `vocab` type |
| **Accessors** (`app.quick()`, `fn is_open(&self)` reads) that lend state through a getter | a `pub fn` on `App` or on the leaf | `Leaves`' fields are private to `core/leaves/`; a leaf's state is private; the only `&self` methods are three sealed traits whose results the host and the deadline set consume (`leaf_front_door_shape`); a fact the root needs is an `Out` or an argument |
| **Mappers that decide** (`if self.x.on { .. }` in `map_*`) | a branch on a feature's state in the router | the root cannot read the state; `maps_only_map` forbids a branch in an arm; a decision has nowhere to live but the leaf, where `check` tests it |
| **Relocation to the root** (logic moved from a leaf into `impl Shell`) | the leaf shrinks, `App` grows | logic that needs a leaf's state cannot be written in the root (private); logic that needs only core state belongs to a core service in `core/` or `bus/`, each a file under 400 lines and a `Core` field (`shell_shape`); the root's footprint per feature is one file of 80 lines (`leaves_files_match`) |
| **Raising rows** (a ceiling or a list edited to make a change pass) | every ratchet had a table | the new rules have no table: they are "the set is empty", derived from the file system, or "one place". The old lists are barred from the new crates (`new_crates_have_no_exceptions`); an exception is a decision the owner reads (`exceptions_are_decided`) |
| **A getter named like an event** (`on_get_state`) | the shape test would pass | the shape test also demands an `Out` return and `#[must_use]`; a variant that carries a leaf's whole state shows in the mapper arm (at most 5 lines) and in the leaf's `check`, which a reviewer reads. Honest limit: a reviewer must still refuse it |
| **A skipped guard** (a call outside `run`) | one `with_guard` wrapper forgotten | `leaf_calls_only_in_run`; and `Leaf::fail` is required by the trait: no leaf is reachable without a fail path |

What a test still cannot do (honest list): judge that a name says what a thing does, that an `Out` variant
is a request and not a smuggled state, or that data is not split across two files. These stay in review.

### 6.4 Tests of a leaf

One `check(events, expected)` per leaf in `tests/mod.rs`: it builds the leaf and its explicit arguments
(a `FakeExecutor`, a `Reads` with a chosen `now`) and compares the `Out`s by equality (R §7.11, rust-analyzer's
"data-driven, not the API"). The events are a test-local `enum Ev`, so a change to an argument touches one
function per leaf. Host invariants are tested over **every sequence of up to four `Op`s** (FAL §8), with
no property-test dependency. Only the routers and the glue files need `Shell`, and they are covered by the
headless suite, which now takes the binary and the `Names` as parameters.

## 7. The transition

### 7.1 Names, so two daemons can exist

One table, `alpheus-shell/src/names.rs`; nothing else spells a lock, a socket, a prefix or a state directory:

| | trial (default) | `--takeover` |
|---|---|---|
| lock | `$XDG_RUNTIME_DIR/alpheus-shell.lock` | `alpheus-demon.lock` (the **same** lock as the old daemon: they exclude each other) |
| socket | `alpheus-shell.sock` | `alpheus-launcher.sock` (the wire `alpheus-launcher/1`, byte for byte) |
| log prefix | `alpheus-shell: ` | `alpheus-shell: ` (the harness reads words, not the prefix) |
| state directory | `$XDG_STATE_HOME/alpheus-shell/` (empty: its own notes, timer, DND, settings, history) | `$XDG_STATE_HOME/alpheus/` (the old daemon's) |
| binary | `alpheus-shell` | `alpheus-shell` |

Why the state directory: both daemons write notes, timer, DND and settings files; two writers on one file
is the one real danger of coexisting, and trial mode removes it by giving the shell its own directory.
The names of the wire (`alpheus-launcher/1`), the exit codes of `alpheus-launch` and the TUI are unchanged.

**One seam in a shared crate**: `alpheus_common::launcher_ipc::socket_path` reads an optional
`ALPHEUS_SOCKET` (a bare file name, no `/`, no `..`, otherwise ignored) so that `alpheus-launch` and the
TUI, unchanged, can reach the trial socket (`ALPHEUS_SOCKET=alpheus-shell.sock alpheus-launch --toggle`).
It does not touch the wire. It is the only edit of a crate both daemons share.

### 7.2 Steps

| # | Step | Gate |
|---|---|---|
| 0 | This spec; the owner answers §8 | owner |
| 1 | Skeleton `alpheus-shell`: `names`, `log`, `lock`, the guardrail family and canaries of §6.1 pointed at the three crates. Nothing runs | guardrails green and biting |
| 2 | Moves, one commit each, old daemon shimmed: foundation items, then `vocab`, the bar model, then each leaf **into its own crate** when its old glue needs only its front door (else the residual `alpheus-features`, §3.8), then `sources`. A feature whose pair of features exists first moves the shared type to `vocab` (its own commit). Each crate gets its `AGENTS.md`. Old suite green at each batch | old workspace tests green |
| 3 | Core: loop, boot order, `Shell`, `run`, `Leaf`, registry, `LayerBox`, `Host`, keyboard, the four doors, `Deadlines`. Bar on Sway and Mango with the clock only | `startup_pss_per_source`, `at_rest_no_wakeups`, CPU `start`; **measure `Deadlines` against per-feature timers here** |
| 4 | Features in waves by dependency: (a) battery, power, calendar, resources, timer chip; (b) notify service, osd, dnd, hooks, config_errors, privacy, portal, failed, media, tray; (c) quick and its rows, shield, auto, displays, settings, center; (d) launcher with tools and processes, notes, clipboard; (e) captures, voice, wallpaper | each wave: its `check` tests, its guardrail, its memory and CPU rows against the old daemon on a base build |
| 5 | Headless harness parameterised by binary and `Names` (`tests/common`); the whole headless, private-bus, memory and CPU suites pass on the shell | the suites of `AGENTS.md`, on pc-simu |
| 6 | Packaging: a Nix package `alpheus-shell` beside `alpheus-demon` (`flake.nix`); a unit file example in `contrib/`. The owner's NixOS configuration is a **note**, not an edit | `nix build` |
| 7 | Trial by the owner: `alpheus-shell` in a nested compositor, or with the old daemon stopped (two bars on one output overlap), `ALPHEUS_SOCKET` for the clients; own state directory | owner's trial |
| 8 | **Switch**: Mae changes the unit's `ExecStart` from `alpheus-demon` to `alpheus-shell --takeover`; same lock, socket, state, wire. Rollback is the same line back; the lock refuses a second daemon either way | owner, per machine |
| 9 | Deletion, in one commit series, **after the shell has been the daily daemon on all three machines for a release and the owner says go**: delete `alpheus-daemon`; delete the shims, the `legacy` `pub`s (make fields private, let the compiler list the rest); delete the residual `alpheus-features` (§3.8); the `--takeover` flag and the trial names go, the defaults become the former `--takeover` row; remove `ALPHEUS_SOCKET` if nobody uses it; update `ARCHITECTURE.md`, `AGENTS.md`, the feature pages | the whole suite; owner's go |

The release number of step 9 is the owner's (the repository's practice is patch releases; a minor only on her word).
Merging and pushing are the owner's call at every step.

### 7.3 Safety while building

No agent runs `alpheus-shell` or `alpheus-demon` on the session (AGENTS.md); headless only through the
isolated harness; `FakeExecutor` and private buses in every test; the shell's tests of `Names` run in a temp
`XDG_RUNTIME_DIR`. Two bars on one screen is a visual clash, not a data hazard (state is separate in trial).
The shell queues behind a running notification server (flags 0) and cannot take the `StatusNotifierWatcher`
name from the old daemon (`DO_NOT_QUEUE`), so the tray would act as a host of the other's: trial of the tray
needs the old daemon stopped.

## 8. Out of scope for v1, and the questions left

**Not in v1** (each written down so nobody adds it silently):

- Hot reload of `bar.toml` (owner); a config watcher; `launcher.toml` stays read at each open.
- Verification of Hyprland and niri on a real session, their headless runs and CPU rows (code is shared and
  fixtures replay; §2.9).
- Fractional scale and transform (integer scale, written as a decision), `ext-image-copy-capture` (wlr
  screencopy only: one file to change later), multi-output area capture, `wp_fractional_scale`.
- Several processes (§3.10), separate repositories (§3.7).
- Any feature change: the Tools menu stays a launcher mode (one box, one history, the `/` prefix, `join.rs`);
  the scheduled shutdown stays in `timer`; wallpaper `next` still reads the folder on the loop; the notes' limits;
  the voice wire; the data devices (core `wl_data_device` for the pad, data-control for the history and voice)
  stay two protocol objects, each owned once in `Wayland`; the confirmation windows; every setting's
  `Applied` class; "a restart loses the notification and clipboard histories".
- A new dependency, a new thread, a new timer: none is added. `Deadlines` replaces ~24 timers by one; the
  shell's thread list is the old one.
- The port plan, the crate split's file lists, and any cost figure of the shell: measured at milestones
  3 and 4 of §7, against a base built in its own target directory (`docs/measurements.md`).

**Questions for the owner** (each with my recommendation; none blocks the first steps):

- **Q1. Hyprland and niri in the v1 binary.** "Later" can mean *refused with a fixed word* or *run but not
  promised*. Recommendation: run, not promised (the code is shared, refusing costs a branch, and the
  fixtures keep them honest); say so in `docs/compositors.md`.
- **Q2. The binary and unit name at the end.** `alpheus-shell` is the crate and the trial binary. At step 9
  the process, lock and prefix stay `alpheus-shell` (a rename of the NixOS unit and of any
  `pkill -x alpheus-demon` in the owner's scripts), or the package keeps `alpheus-demon` as its
  name to change nothing outside the repository. Recommendation: `alpheus-shell`, since the old name goes
  with the old crate and the unit is a one-line edit already made at step 8.
- **Q3. Integer scale as a recorded decision.** The old daemon ignores `transform_changed` and binds no
  `wp_fractional_scale`. Recommendation: keep, and write it in `decisions.md` as a decision.

Technical choices left to the implementers, to be reported: the exact fields of each leaf's `Out`; the
file split of a leaf over the readability rules; whether `Deadlines` keeps `Topic` per feature or per
timer; the `BootStep` list's data shape.

## 9. Risks

- **`Deadlines` replaces ~24 timers.** Mitigation: a per-leaf `Deadline` is also what the old
  `DeadlineTimer` armed; step 3 measures it; fallback is the old timers.
- **`run`'s borrow split** (`wl`, `core`, `f` disjoint while the closure reads `Reads`): built first, in step 3,
  with a leaf that needs `&Bar`; if the closure shape fights the borrow checker the arguments are passed as
  values built before the call.
- **Moves that expose `pub`** for the old glue. Bounded by step 9; the new crates' rules do not apply to the
  old crate's glue.
- **The `Dialect` for two unverified compositors** can drift. The `every_dialect_row_has_a_fixture` test keeps
  a replay per kind in `cargo test`.
- **A rule in §6.2 that is wrong in practice** (the 5-line arm, the `on_*` shape). It is changed by a
  decision with the owner's date, never by editing a number.
