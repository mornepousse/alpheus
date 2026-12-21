# Features as leaves: the daemon's architecture

Date: 2026-12-21. Status: design for the owner's review; nothing is built. Branch `docs/effects-spec`, on `refactor/architecture-pass` 644f6971.
Plan: `docs/superpowers/plans/2026-12-22-features-as-leaves.md`.

This **replaces** the first spec of this file's history ("Context and effects: breaking up `App`"; same folder, old name `2026-12-21-context-and-effects.md`; renamed because its design is gone). It was written before the three studies and the owner's decisions of 2026-12-21. Read first: `notes/2026-12-21-where-we-stopped.md` (decisions), `notes/2026-12-21-daemon-map.md` (the four defects), `notes/2026-12-21-study-wayland-projects.md` and `notes/2026-12-21-study-large-rust-projects.md` (what large projects do).

## What changed, and what is kept

The first spec put one `Ctx` (a borrow of services), one `Views` snapshot and one global `Effect` queue between every feature and the rest, to bring `APP_METHODS` to 60. The studies and the owner say that was the wrong target:

- No studied project has a small root. niri has about 270 methods and stays readable, because the code that matters sits in **leaves that never see the root**. The count is a symptom; the boundary is the cure.
- niri and cosmic-comp do not send commands for what they can **derive**: focus, keyboard, redraw are computed once per loop pass. alpheus already does this in two places (`keyboard_wanted()`, `after_dispatch`) and fights it everywhere else (`keyboard_acquire`/`keyboard_release` called from six places).
- ashell and ironbar, and alpheus's own `LinkOutput`, return **small typed outcomes** that the root maps in one `match`. That needs no sink, no `Ctx`, and loses nothing on an early return.

| First spec | This spec |
|---|---|
| Goal: `APP_METHODS` at most 60 | Goal: the boundary. `APP_METHODS` is **reported, not targeted** |
| One `Ctx` + `Views` + `Effects` queue for all | Explicit arguments; each leaf returns its own `Out` |
| One global `Effect` enum (12 variants, 60 leaves) | No global enum. Three shared ask types for what truly targets the host |
| Commands: `Keyboard(Acquire)`, `Bar(Redraw)`, `Popup(Repaint)` | Derived state, computed once per pass |
| FIFO queue everywhere | A queue only where one is needed, with written rules |
| Pilot: shield plus a popup spike | Pilot: the popup and overlay host with the surface registry |
| Ratchets R1 to R9 over text | A crate boundary at the end; invariants in `ARCHITECTURE.md`, each naming its test |

Kept from the first spec and its review: the root-cause inventory (the table below), the replace-order and open-answer findings of the review (now tokens and ordered steps), `PartialEq` outcomes for tests, FIFO with tail-joining where a queue remains, the rule that dropped Wayland objects go through `retired/`.

## The leading rule

> **A feature never names `App`, and never touches another feature's state.**

Everything else follows. A feature is a leaf object: it owns its state, takes what it needs as **explicit arguments**, and **returns** what it wants done. It does not call a sibling, post a bubble, open a popup, bind a keyboard or arm a timer on its own. The root (`wayland/`, `startup/`, `shell/`) is wiring: it calls the leaf, maps the answer in one `match`, and runs one refresh pass.

`APP_METHODS`, `APP_FREE_FNS` and `APP_FIELDS` keep being reported (the pass's ratchets stay, and only go down). They are not goals and no task is sized to them.

## The causes, retested against the code

The map found four structural defects. The first spec's six causes are kept where they still hold.

| # | Defect or cause | Evidence (`crates/alpheus-daemon/src`) | Cured by |
|---|---|---|---|
| D1 | **Two hidden fan-outs carry the ordering.** `on_bar_message` (`startup/mod.rs:195`) feeds ten features in an order a comment defends ("Hooks first"); `tray_output` (`features/tray/bridge/mod.rs:33`) and `link_output` (`link.rs:477`) repeat one fan-out for every session-bus event. The session bus has two owners. | 3 fan-out functions, 2 bus owners | One routing table with its order written and tested; one `SessionBus` owner (Batch N) |
| D2 | **No surface registry.** `wayland/layer.rs` asks five overlay kinds "yours?" in turn (`owns_box`, `owns_surface`, `owns`) in `scale`, `closed`, `configure`, and the same in `outputs.rs`, `pointer.rs`, `seat.rs`. | 5 kinds x 6 handlers | `SurfaceRegistry` and one `match SurfaceId` (the pilot) |
| D3 | **The notification server has no handle.** `notifications()` (`features/notify/app.rs:81`) resolves through the tray or the link; `notify_act` (`bubbles_surface.rs:144`) has 21 call sites in 9 features, each needing all of `App` to post a bubble. | 21 sites, 9 features | A `NotifyService` with its own handle; leaves return `Out::Notice`; bubble and panel sync are derived |
| D4 | **A few shared resources reach many features.** `bar` 31 features, `loop_handle` 24, `exec` 16, `popup` 16, `qh` 14, `fonts` 12. | map, section 4 | Passed as explicit arguments; the popup becomes the host |
| C1 | The host owns what a feature should own: `PopupBody` holds eight panels' state; 31 of 34 `body_mut()` sites in `features/` are owners editing their own state through the host. | first spec, cause 1 | The feature owns its panel; the host keeps surface and kind |
| C2 | Free functions over `&mut App` (143) absorbed what the method ratchet pushed out. | `APP_FREE_FNS` | They disappear with the leaf; no rule of their own |
| C3 | The popup's `fn(&mut App)` hooks (`PopupOps`, 5 hooks x 8 rows) invert control. | `shell/popup/mod.rs:268` | One `match kind` in the host; hooks become leaf methods |

Eighteen two-way pairs between features go through `App` methods; fifteen are invisible to the `PAIRS` ratchet (it sees only `crate::features::x` paths). They are what the leading rule removes; the ratchet cannot see them, so the end-state crate boundary does (below).

## Design

### 1. A leaf and its `Out`

A leaf's handler takes the event, plus only what it reads, and returns an outcome. No `Ctx`, no sink.

Before (`features/battery/app/mod.rs:73`, an `impl App` method; it reads the notification server's state, builds a closure that runs on the server, then syncs bubbles and the panel through `notify_act`):

```rust
impl App {
    pub(crate) fn battery_deliver(&mut self, reading: Option<Option<Battery>>) {
        let serving = self.notifications().is_some_and(|n| n.held());
        let Some(alert) = self.battery.alert(reading, serving) else { return };
        let n = alert_notification(alert);
        self.notify_act(move |s| { s.act(|c| { c.notify(n, Instant::now(), minute_now()); c.take_effects() }); });
        log(&format!("battery: alert at {} %", alert.threshold));
    }
}
```

After. The leaf is a plain object; it never sees the server, the bubbles or `App`:

```rust
// features/battery/app/mod.rs
pub(crate) enum Out {
    Nothing,
    /// A bubble to post; `Incoming` is data the notify service understands.
    Notice(Box<Incoming>),
}

impl BatteryApp {
    /// A power reading. `serving`: this daemon holds the notification name (read by the root).
    pub(crate) fn on_reading(&mut self, reading: Option<Option<Battery>>, serving: bool) -> Out {
        let Some(alert) = self.alert(reading, serving) else { return Out::Nothing };
        log(&format!("battery: alert at {} %", alert.threshold));
        Out::Notice(Box::new(alert_notification(alert)))
    }
}
```

and in the root, the one `match` (in `startup/route.rs`):

```rust
fn map_battery(&mut self, out: battery::Out) {
    match out {
        battery::Out::Nothing => {}
        battery::Out::Notice(n) => self.notify.post(*n),   // NotifyService; bubbles and panel follow in refresh
    }
}
```

Shield is the same shape (`shield_notice`, `tell_auto`, the quick panel edit): `shield::Out { Notice(..), Auto(Moved), QuickListed(..) }`, three arms. A test is one call:

```rust
#[test]
fn a_failed_switch_notices_and_tells_auto() {
    check(&mut shield(), Finish::SwitchFailed(true, Reason::Refused),
          [Out::Notice(shield_notice(SwitchFailed)), Out::Auto(Moved::Failed)]);
}
```

Rules for `Out`:

- **Per feature, small.** A leaf returns its own enum (or a struct of `Option`s when the answers are independent, like `LinkOutput`). A handler that can answer several things returns a small `SmallVec`-free array or a struct, never a heap `Vec` per event.
- **Shared vocabulary only for what truly targets the host**: three types, `PopupAsk` (open, close, repaint), `Incoming` (a notice) and `HookEvent`. A leaf's `Out` may embed them. No global `Effect` enum. A fourth shared type needs a line in `docs/decisions.md`.
- **Explicit arguments.** A handler takes what it reads: `now: Instant`, `exec: &dyn Executor`, `serving: bool`, `&Bar`. A needed fact is passed; if a handler needs more than four arguments, its inputs are grouped in a small named struct of the feature, never a root-wide context.
- **Early return cannot lose an answer**: the return value is the answer.
- **The root maps**: one `match` per leaf in the router, at most five lines per arm. Orchestration lives in the root, as in niri; it is explicit and greppable.

### 2. Derived state per loop pass

`main_loop` already calls `after_dispatch` (one bar redraw if `dirty`), the deferred draws, `popup.drain_retired`, `restore_pending` after each `dispatch`. These become one named `refresh()` pass with a written order. Facts are state; the refresh computes what follows from them.

| Today (command) | Derived (fact read by `refresh`) |
|---|---|
| `keyboard_acquire()` / `keyboard_release()` from 6 sites | `keyboard_wanted()`: an overlay is shown or a grabbing popup is shown. `refresh` binds or releases, once |
| `popup_paint(rows)` from 10 features (several per event) | the last rows of the pass are kept; `refresh` paints once |
| `bubbles_sync()` + `panel_refresh()` after every `notify_act` | the notify service sets `changed`; `refresh` syncs once |
| `dirty = true` | stays; the bar redraws once per pass |
| the overlay closes written at the top of each opener (`launcher/surface/open.rs:40-46`) | one fact: **at most one overlay is shown**; `refresh` closes the others |
| a feature's deadline timer re-armed in each handler | (later, Batch L1) a leaf exposes `deadline()`; `refresh` arms |

A request that must happen **in order** stays a request, held in a slot of the host (below). Nothing is queued twice.

### 3. The popup and overlay host (the pilot)

The host is `shell/host/`, a Wayland-free state machine plus a thin applier. It replaces `Popups`' open/close logic (`shell/popup/open.rs`, `popup_close` in `shell/popup/mod.rs`), the overlay exclusion written in each opener, and the keyboard commands. Its state is **what is shown** (facts) and **what is asked this pass** (one slot per kind of ask):

```rust
// shell/host/mod.rs, no Wayland type in this file
pub(crate) struct Token(u32);                 // a counter; one per ask

pub(crate) enum Shown { Nothing, Popup(PopupKind, Token), Overlay(OverlayKind) }
// a popup and an overlay never both: the second ask closes the first (today's `close_launcher_and_notes`)

pub(crate) struct Host {
    shown: Shown,
    ask_open: Option<(OpenAsk, Token)>,       // one slot: the last ask of the pass wins
    ask_close: Option<(Target, Why)>,         // one slot
    rows: Option<Boxed>,                      // the last rows of the pass; painted once
    next: u32,
    answers: [Option<Answer>; 4],             // delivered by the root, then cleared
}

pub(crate) enum OpenAsk { Popup { kind: PopupKind, anchor: Anchor, cells: (u16, u16), input: Input }, Overlay(OverlayKind) }
pub(crate) enum Answer { Opened(Token), Refused(Token, Refusal), Superseded(Token) }

/// One step of the pass, in the only order the host allows.
pub(crate) enum Step {
    Close { target: Target, why: Why },       // 1. flush the owner, drop, then the owner's `closed`
    Open(OpenAsk, Token),                      // 2. create the surface
    Keyboard(bool),                            // 3. derived: bind or release
    Paint(Boxed),                              // 4. once
}

impl Host {
    pub(crate) fn ask_open(&mut self, ask: OpenAsk) -> Token;    // a later ask supersedes: its predecessor is answered Superseded
    pub(crate) fn ask_close(&mut self, target: Target, why: Why);
    pub(crate) fn repaint(&mut self, rows: Boxed);
    /// The next step, or None when the facts and the asks agree.
    pub(crate) fn next_step(&mut self) -> Option<Step>;
    /// What the applier found: the surface was made, or refused.
    pub(crate) fn settled(&mut self, step: &Step, ok: Result<(), Refusal>);
}
```

`next_step` is a pure function of `(shown, asks)`. The order is the whole design: an open that finds something exclusive on screen first yields `Close{.., Replaced}`, then, on the next call, `Open`. **Replace is two steps, never one inline call**, so the old owner's `flush` and `closed` run with the old state and before the new surface exists.

The root's refresh runs it:

```rust
fn refresh_host(&mut self) {
    for _ in 0..MAX_STEPS {                                   // 8: a seatbelt; debug_assert on reaching it
        let Some(step) = self.host.next_step() else { break };
        let done = match &step {
            Step::Close { target, why } => { self.flush_owner(*target); self.surfaces_drop(*target); self.closed_owner(*target, *why); Ok(()) }
            Step::Open(ask, tok)        => self.surfaces_open(ask, *tok),
            Step::Keyboard(on)          => { self.keyboard_set(*on); Ok(()) }
            Step::Paint(rows)           => { self.popup_paint_now(rows); Ok(()) }
        };
        self.host.settled(&step, done);
    }
    for a in self.host.take_answers() { self.deliver_answer(a); }   // one match over kind: the owner's `opened` / `refused`
}
```

`flush_owner`, `closed_owner`, `deliver_answer` are the `match kind` over the eight owners that replaces the `static POPUPS` table; until a feature is a leaf they call its existing method (the pilot keeps the feature code as it is).

**The popup replace, quick to quick, before and after.** Before, `popup_open` (`shell/popup/open.rs:103`) closes the open popup inline, in the middle of the opener's own call, after the opener built the new body from state that the old popup's `closed` hook is about to change; a refusal returns `false` after some things were already torn down.

After:

```rust
// the quick panel's toggle, still on App in the pilot
fn quick_toggle(&mut self, anchor: Anchor, target: &Target) {
    if self.host.shows(PopupKind::Quick) { self.host.ask_close(Target::Popup, Why::Activated); return }
    let token = self.host.ask_open(OpenAsk::Popup { kind: PopupKind::Quick, anchor, cells: quick_cells(&self.quick), input: Input::Grab });
    self.quick.waiting_for = Some((token, target.section()));        // the owner remembers what it asked
}
// the answer, by event, from the refresh
fn quick_opened(&mut self, token: Token) {
    if self.quick.waiting_for.take().map(|w| w.0) != Some(token) { return }  // a stale answer: ignored
    self.host.repaint(self.quick.rows(..));
    log("quick: shown");
}
```

and the host test, with a fake surface applier (no Wayland):

```rust
#[test]
fn quick_over_quick_closes_the_old_one_first_and_answers_the_new_token() {
    let mut h = Fake::host();
    let a = h.ask_open(quick());  h.refresh();
    let b = h.ask_open(quick());  h.refresh();
    assert_eq!(h.log(), [Open(a), Opened(a), Close(Popup(Quick), Replaced), Open(b), Opened(b)]);
}
```

Three asks in one pass (a second press racing the first): the first is answered `Superseded` and never reaches the compositor; nothing is dropped silently.

**Overlays** (launcher, notepad, selector, picker) are asked the same way (`OpenAsk::Overlay(kind)`). The "close the others" lines at the top of each opener go: `next_step` closes whatever is shown that is not the asked kind, in the order popup, then overlays. `SelectClose::Replaced` and `Cancelled` calls at `launcher/surface/open.rs:44`, `notes/surface.rs:408`, `startup/stop.rs:34` become one `ask_close`. The owner's flow (what is typed in the launcher) is untouched.

**What the pilot does not do**: move a panel's state out of `PopupBody`, or a feature to `Out`. Those come with each leaf (the plan's batches).

### 4. The surface registry

```rust
// shell/registry.rs
pub(crate) enum SurfaceId {
    Bar(OutputKey), Popup, Launcher, Notes, Select, Pick, Wallpaper(OutputKey), Osd, Bubbles, VoicePill,
}
pub(crate) struct SurfaceRegistry { slots: Vec<(ObjectId, SurfaceId)> }   // at most about 12 entries; a linear scan

impl SurfaceRegistry {
    pub(crate) fn find(&self, surface: &WlSurface) -> Option<SurfaceId>;
    pub(crate) fn add(&mut self, surface: &WlSurface, id: SurfaceId);
    pub(crate) fn remove(&mut self, surface: &WlSurface);
}
```

A Wayland handler (`wayland/layer.rs`) becomes: translate the callback to a `SurfaceEvent`, `let Some(id) = self.registry.find(surface) else { return }`, then one `match id` with the owner's method in each arm. The five "owns X?" chains in each of `scale`, `closed`, `configure`, `outputs`, `pointer`, `seat` go. The `match` is exhaustive, so a new surface kind that forgets a handler fails to compile. A surface is added when its owner creates it and removed in the same step that retires it (through `retired/`: a Wayland object dropped by the host is retired, never dropped inside a dispatch). Cost: a `Vec` of 12 pairs, a scan of at most 12 pointer compares; the five `owns` chains it replaces compare as much.

### 5. The notification service

`NotifyService` (in `features/notify/service.rs`) owns what `notifications()` resolves today: the server, held name, view and the list of bubble and panel facts. It has its own handle; no other feature reaches the session bus for a notice.

```rust
pub(crate) struct NotifyService { /* server state, `changed`, the id of the bubble shown, ... */ }
impl NotifyService {
    pub(crate) fn post(&mut self, bus: &mut SessionBus, n: Incoming);        // one entry for a bubble
    pub(crate) fn held(&self) -> bool;                                       // passed to leaves as `serving: bool`
    pub(crate) fn take_changed(&mut self) -> bool;                           // read by `refresh`: sync bubbles and panel once
    pub(crate) fn clicked(&mut self, id: u32, revision: u32) -> Option<NoticeClick>;   // routed to the owner by a tag
}
```

A notice that wants its click back carries `NoticeOwner` (a closed enum: `Timer`, `Shield`, `Failed`, ...); the click arrives as `NoticeClick { owner, id }` and the root maps it to the owner's `on_notice_click`. The seven features that needed the whole `App` to post a bubble now return `Out::Notice`; `notify_act`'s tail (`bubbles_sync`, `panel_refresh`) is the derived `changed` read in `refresh`.

### 6. One routing table and one session-bus owner

`on_bar_message` order is a table in `docs/ARCHITECTURE.md` and one constant in the code:

```rust
// startup/route.rs
pub(crate) const FEED_ORDER: [Feeder; 10] = [Quick, Osd, Hooks, Privacy, Battery, Auto, Portal, Compositor, Bar, Failed];
```

The order has a reason for each step (hooks before privacy, so a source going down is known when the indicators it clears are read). A test fills a fake `Msg` and asserts the order seen by recording feeders against the doc table's rows (the test reads the table in `ARCHITECTURE.md`). A new feature adds a row and a variant; it cannot be put in the middle by accident.

`SessionBus` is the one owner of the session connection: opened once, at the first client that needs it, never reconnected (the existing rule), with the media, notification, portal and failed clients inside. The tray stops owning it: it becomes a client. `tray_output` and `link_output` collapse into one `bus_output` with one fan-out. That is the pass's Lot 10, Tasks 29 to 31.

### 7. Rules for any queued request

The host uses slots and a bounded step loop, not a queue. Where something is queued (the `Mail` channel, a deferred answer), these rules hold. Each names its test.

1. **Collapse repeats.** An idempotent ask (repaint, redraw, sync) is a flag or a last-wins slot; two in one pass are one.
2. **A gone target is a no-op, never an error.** Closing what is not shown, painting a closed popup, releasing a keyboard not held: nothing changes, and a test per applier pins it.
3. **Never drop silently.** A superseded ask is answered `Superseded`; a refused open is answered `Refused`; hitting a bound is a `debug_assert!` and, in release, a fixed-word log line, after which only closes and releases still run (a grab is never left behind).
4. **A token on every popup open.** The owner compares the answer's token with the one it waits for; a stale answer is ignored.
5. **FIFO, and an answer joins the tail.** What a step produces runs after the steps already pending.

### 8. Tests

- **One `check(events, expected_out)` per feature** (alacritty's mock context, rust-analyzer's data-driven tests): the single place that builds the leaf and its arguments, so a change to an argument touches one function. Tests assert the returned `Out` by equality, the timers asked, the executor calls (a `FakeExecutor`).
- **Host invariants over hand-written sequences.** niri's best tests check invariants over sequences. The host is Wayland-free, so a test drives an `Op` enum (`AskPopup(kind)`, `AskOverlay(kind)`, `Close(kind)`, `SurfaceGone(id)`, `Refuse`, `Refresh`) over **every sequence of up to four ops** (8 ops: 4096 sequences; a millisecond each), with no new dependency, and checks after each refresh the invariants of the next section.
- Feature tests that need `App` stay for the routers (integration) and the headless suite stays for the surfaces.

### 9. End state

- **Features in their own crate**, `alpheus-features`, depending on `alpheus-common`, `alpheus-paint`, `alpheus-surface` and smithay-client-toolkit where a feature owns a surface; the daemon depends on it. Then a feature cannot name `App`, `Features` or `crate::wayland`: the compiler enforces what a text ratchet only approximates (matklad: a boundary is real when the build checks it). Zero runtime cost. The prerequisite is that the data features share (`Bar`, `Msg`, `Incoming`, the host's ask types) sit in a crate they can name; the plan's last batch decides how much moves, with the owner, from a measured list.
- **Architecture invariants written in `docs/ARCHITECTURE.md`**, each with an `**Architecture invariant:**` line naming its test (the repository's pattern in the existing 30).
- **The five disagreements of `ARCHITECTURE.md` with the code fixed**, each by changing the code or the doc, whichever the end state makes true:

| Disagreement today | Fix |
|---|---|
| The target layout's `draw/` folder does not exist | Create it (bar drawing leaves the root) or drop it from the layout; decided in the last batch from what the code looks like then |
| "One field per feature": 36 of 67 `App` fields are not feature objects; the launcher is three loose fields | `App` fields are Wayland handles, `host`, `registry`, `notify`, `bus` and one object per feature; the launcher is one object (Batch L5) |
| "A feature does not reach into its host": 39 two-way pairs against 16 listed | The leading rule and the crate boundary; the `PAIRS` ratchet goes with the pairs |
| `layout.rs` is a folder; the session bus has two owners | The doc names the folder; one `SessionBus` (Batch N) |
| "`shell/` is never a feature's state", yet `shell/popup` holds the popup's state, the keyboard and the dispatch table | `shell/host/` holds the host's state **by design** and the doc says so; the dispatch table is the `match kind`; each panel's state is its feature's (L1, L6) |

### Invariants (to be written in `ARCHITECTURE.md`; each with its test)

| # | Invariant | Test (name to be written) |
|---|---|---|
| I1 | A feature never names `App` and never touches another feature's state | compile error once the crate exists; before it, `features_do_not_name_app` (text) |
| I2 | At most one overlay is shown, and a popup that grabs is never shown with one | `host::at_most_one_overlay` over the op sequences |
| I3 | The keyboard is bound iff an overlay or a grabbing popup is shown, after every refresh | `host::keyboard_follows_the_facts` |
| I4 | A close runs the owner's `flush` with the state, then drops, then the owner's `closed` | `host::close_is_flush_drop_closed` |
| I5 | Every open ask is answered exactly once (`Opened`, `Refused` or `Superseded`); a stale token is ignored by its owner | `host::every_ask_is_answered_once`, `quick::a_stale_answer_is_ignored` |
| I6 | Closing a gone target changes nothing | `host::closing_what_is_gone_is_a_no_op` |
| I7 | The registry holds exactly the live surfaces; a handler routes by one `match SurfaceId` | `registry::entries_follow_the_surfaces`, `layer::every_surface_id_has_an_arm` |
| I8 | A bus message reaches the feeders in the documented order | `route::feed_order_is_the_documented_order` |
| I9 | Only `NotifyService` posts a bubble; a posted bubble is synced once per pass | `notify::one_sync_per_pass`, `guardrails_notify` |
| I10 | A Wayland object dropped by the host is retired, never dropped inside a dispatch | `a_released_keyboard_is_retired_then_dropped_after_the_dispatch` (exists) |
| I11 | A refresh settles within its step bound | `host::refresh_settles` |

## Cost (lightness)

No new thread, timer, poll, dependency or wake-up. Per pass: the refresh adds a few compares of facts (a step loop that usually ends at once), no allocation, no `Vec` per event. The registry is a `Vec` of about 12 pairs. `Out` values are small enums returned by value; the boxed `Incoming` allocates once per notice, as a notice allocates today. At rest nothing changes; the refresh runs only after a dispatch that woke the loop. Measured at milestones only (the owner's rule): after the pilot, after the notification service, after the last leaf batch, at the end: the `cpu` and `memory` suites on pc-simu-vpn, base against tip, back to back (`docs/measurements.md`). A figure not measured is not claimed.

## Rules for the restructuring itself (the owner's, 2026-12-21)

- No per-commit `--exec`, no mutation proof per move, no headless or CPU run per task.
- Clippy and the workspace tests at the **end of a batch**; the headless suite once per batch or two; CPU and memory at the milestones above.
- The new host logic is new design: its tests are written first, and its mutations (below, in the plan) are proved **once, at the end of the pilot**.
- **Identical behaviour is not required**; the end architecture matters. A behaviour change is listed in the batch's report. The owner is asked only about a visible, doubtful one.
- A move or rename is its own commit.
- Never merge `refactor/architecture-pass` or push without the owner's go.

## Not to do

- No more method-by-method moves, and no turning methods into free functions over `App`.
- No `Ctx` or `Views` that gives a leaf the root back in a different shape.
- No global `Effect` enum, no `Box<dyn FnOnce(&mut App)>`, no async `Task`, no publish/subscribe between features.
- No second owner of the session bus.

## Rejected (and why)

| Option | Why not |
|---|---|
| The first spec's `Ctx` + `Views` + `Effect` for every feature | A fat context is `&mut App` renamed; the studies show peers keep leaves pure and the root as wiring |
| `-> Vec<Effect>` per event | One heap allocation per event; `Out` by value has none |
| Queue every host change (the first pilot's `Effect::Popup`) | Repeats, a gone target and the order are cheaper as slots and a pure `next_step`; the keyboard and the repaint are facts |
| GPUI's entity map, Helix's closure callbacks, iced `Task`, a full ECS | Allocation per effect, dynamic subscribers, an executor; we have `calloop` and a closed set of features |
| One process or thread per module (cosmic, ironbar, Waybar) | Resident memory and wake-ups times N |
| A `Feature` trait with `dyn` dispatch | Open set, virtual calls; our set is closed and a `match` is exhaustive and greppable |
| A text ratchet as the final boundary | rust-analyzer and Helix use crates; text scans have gaps (15 of 18 pairs were invisible) |

## Open questions

None is product-visible. Two are scope, answered by the plan's stops:

1. **Go after the pilot** (the plan stops there): the host, the registry, derived keyboard and repaint, the tokens, the invariant tests, its mutations. Recommendation: yes if the pilot's sequence tests and the removed `owns` chains read cleanly.
2. **The crate split** (last batch): how much of `state`, `modules` and `Bar` must move for features to stand alone; decided from a measured list at the start of that batch.

Technical choices made here, not the owner's: slots over a queue for the host, `Out` per leaf, three shared ask types, the `FEED_ORDER` constant, bounded exhaustive sequences instead of a property-test dependency, `SessionBus` as one owner.

## Risks

- **A hidden ordering** in an old `App` method. Each leaf batch lists the entry points it moves in its report; the host's order is tested; the headless suite runs once per batch or two.
- **`Out` enums multiplying** into a second `Effect`. The shared vocabulary is three types; a fourth needs a line in `docs/decisions.md`.
- **The host's step loop not settling** on a case not foreseen. `debug_assert!` at the bound makes every test that hits it fail; I11 pins it over all short sequences.
- **Behaviour drift** accepted by the owner's rule 5; reported per batch, never silent.
