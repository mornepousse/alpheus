# Features as leaves: the daemon's architecture

Date: 2026-12-21. Status: design for the owner's review; nothing is built. Branch `docs/effects-spec`, on `refactor/architecture-pass` 644f6971.
Plan: `docs/superpowers/plans/2026-12-22-features-as-leaves.md`.

This **replaces** the first spec of this file's history ("Context and effects: breaking up `App`"; same folder, old name `2026-12-21-context-and-effects.md`; renamed because its design is gone). It was written before the three studies and the owner's decisions of 2026-12-21. Read first: `notes/2026-12-21-where-we-stopped.md` (decisions), `notes/2026-12-21-daemon-map.md` (the four defects), `notes/2026-12-21-study-wayland-projects.md` and `notes/2026-12-21-study-large-rust-projects.md` (what large projects do).

## What changed, and what is kept

The first spec put one `Ctx` (a borrow of services), one `Views` snapshot and one global `Effect` queue between every feature and the rest, to bring `APP_METHODS` to 60. The studies and the owner say that was the wrong target:

- No studied project has a small root. niri has about 270 methods and stays readable, because the code that matters sits in **leaves that never see the root**. The count is a symptom; the boundary is the cure.
- niri and cosmic-comp do not send commands for what they can **derive**: focus, keyboard, redraw are computed once per loop pass. alpheus already does this in two places (`keyboard_wanted()`, `after_dispatch`) and fights it everywhere else (`keyboard_acquire`/`keyboard_release`: 16 call sites).
- ashell and ironbar, and alpheus's own `LinkOutput`, return **small typed outcomes** that the root maps in one `match`. That needs no sink, no `Ctx`, and loses nothing on an early return.

| First spec | This spec |
|---|---|
| Goal: `APP_METHODS` at most 60 | Goal: the boundary. `APP_METHODS` is **reported, not targeted** |
| One `Ctx` + `Views` + `Effects` queue for all | Explicit arguments; each leaf returns its own `Out` |
| One global `Effect` enum (12 variants, 60 leaves) | No global enum. Three shared ask types for what truly targets the host |
| Commands: `Keyboard(Acquire)`, `Bar(Redraw)`, `Popup(Repaint)` | Derived state, computed once per pass |
| FIFO queue everywhere | A queue only where one is needed, with written rules |
| Pilot: shield plus a popup spike | Pilot: the host, the keyboard request, quick, calendar, tooltip and the launcher |
| Ratchets R1 to R9 over text | One strong text ratchet with a shrinking list of Wayland-glue files; invariants in `ARCHITECTURE.md`, each naming its test; a crate only for the Wayland-free leaves, decided at the end |

Kept from the first spec and its review: the root-cause inventory (the table below), the replace-order and open-answer findings of the review (now: prepare before close, and an answer by event; tokens only if an open ever takes more than one pass), `PartialEq` outcomes for tests, FIFO with tail-joining where a queue remains, the rule that dropped Wayland objects go through `retired/`.

## The leading rule

> **A feature never names `App`, and never touches another feature's state.**

Everything else follows. A feature is a leaf object: it owns its state, takes what it needs as **explicit arguments**, and **returns** what it wants done. It does not call a sibling, post a bubble, open a popup, bind a keyboard or arm a timer on its own. The root (`wayland/`, `startup/`, `shell/`) is wiring: it calls the leaf, maps the answer in one `match`, and runs one refresh pass.

`APP_METHODS`, `APP_FREE_FNS` and `APP_FIELDS` keep being reported (the pass's ratchets stay, and only go down). They are not goals and no task is sized to them.

## The causes, retested against the code

The map found four structural defects. The first spec's six causes are kept where they still hold.

| # | Defect or cause | Evidence (`crates/alpheus-daemon/src`) | Cured by |
|---|---|---|---|
| D1 | **Two hidden fan-outs carry the ordering.** `on_bar_message` (`startup/mod.rs:195`) feeds ten features in an order a comment defends ("Hooks first"); `tray_output` (`features/tray/bridge/mod.rs:33`) and `link_output` (`link.rs:477`) repeat one fan-out for every session-bus event. The session bus has two owners. | 3 fan-out functions, 2 bus owners | One routing table with its order written and tested; one `SessionBus` owner (Batch N) |
| D2 | **No surface lookup.** `wayland/layer.rs` asks five overlay kinds "yours?" in turn (`owns_box`, `owns_surface`, `owns`) in `scale`, `closed`, `configure`, and the same in `outputs.rs`, `pointer.rs`, `seat.rs`. | 5 kinds x 6 handlers | One `surface_id` lookup over the existing `owns*` methods and one exhaustive `match SurfaceId` (Batch B1) |
| D3 | **The notification server has no handle.** `notifications()` (`features/notify/app.rs:81`) resolves through the tray or the link; `notify_act` (`bubbles_surface.rs:144`) has 21 call sites in 9 features, each needing all of `App` to post a bubble. | 21 sites, 9 features | A `NotifyService` with its own handle; leaves return `Out::Notice`; bubble and panel sync are derived |
| D4 | **A few shared resources reach many features.** `bar` 31 features, `loop_handle` 24, `exec` 16, `popup` 16, `qh` 14, `fonts` 12. | map, section 4 | Passed as explicit arguments; the popup becomes the host |
| C1 | The host owns what a feature should own: `PopupBody` holds eight panels' state; 31 of 34 `body_mut()` sites in `features/` are owners editing their own state through the host. | first spec, cause 1 | The feature owns its panel; the host keeps surface and kind |
| C2 | Free functions over `&mut App` (143) absorbed what the method ratchet pushed out. | `APP_FREE_FNS` | They disappear with the leaf; no rule of their own |
| C3 | The popup's `fn(&mut App)` hooks (`PopupOps`, 5 hooks x 8 rows) invert control. | `shell/popup/mod.rs:268` | One `match kind` in the host; hooks become leaf methods |

Eighteen two-way pairs between features go through `App` methods; fifteen are invisible to the `PAIRS` ratchet (it sees only `crate::features::x` paths). They are what the leading rule removes; the ratchet cannot see them, so the glue-list text ratchet does (section 9).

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

Shield is the second worked leaf (below): its calls into other features become the variants of `shield::Out`. A test is one call:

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

#### The second worked leaf: shield

Shield's glue (`features/shield/app/mod.rs`) reaches into four other features today. Each call becomes a variant of its `Out`; the root maps it.

| Today (a call in `shield/app`) | Variant of `shield::Out` | The root's arm |
|---|---|---|
| `shield_notice(NoticeKind::..)` (on, off, switch failed, allowed, allow failed, nothing blocked) | `Notice(NoticeKind)` | build the bubble, `notify.post(..)` |
| `tell_auto(app, edge)`: `auto.shield_moved(edge, state)`, then `auto_run(orders)` | `Auto(Moved { edge: Option<Edge>, state })` | call `auto.shield_moved`, map `auto::Out` |
| `self.auto.shield_refused()` | `AutoRefused` | call `auto.shield_refused()` |
| `shield_panel_listed(..)`: `popup.body_mut()` quick, `q.shield.set_listing`, `quick_refresh` | `QuickListed(Result<Vec<UsbDevice>, ()>)` | hand the list to the quick leaf as an argument; the repaint is derived |
| `shield_panel_allow_done(id, failed)`: the same body edit | `QuickAllowDone { id, failed }` | the quick leaf takes it; it sets its own `read_wanted` |
| `shield_publish()`: `bar.shield = Some(view)`, `dirty = true`, `quick_refresh()` | `View(ShieldView)` | set `bar.shield`; `dirty` and the panel repaint follow in the refresh pass |

```rust
// features/shield/app/mod.rs: several answers are possible in one event, so a small array, not a Vec
pub(crate) struct Out { pub(crate) items: [Option<Item>; 3] }   // at most notice, auto and one of the rest
pub(crate) enum Item { Notice(NoticeKind), Auto(Moved), AutoRefused, QuickListed(Result<Vec<UsbDevice>, ()>), QuickAllowDone { id: u32, failed: bool }, View(ShieldView) }
```

The quick panel's Shield state (`q.shield`, today in `features/quick/shield/`) is the quick leaf's: Shield never edits it, so it never reads `popup.body_mut()`. Whether the panel is open (`popup.quick().is_some()`, which decides if a list is kept) is a fact the root passes as an argument (`panel_open: bool`). The exact shape (a struct of `Option`s or an array) is the implementer's, as long as it is returned by value, with no `Vec`.

### 2. Derived state per loop pass

`main_loop` already calls `after_dispatch` (one bar redraw if `dirty`), the deferred draws, `popup.drain_retired`, `restore_pending` after each `dispatch`. These become one named `refresh()` pass with a written order. Facts are state; the refresh computes what follows from them.

| Today (command) | Derived (fact read by `refresh`) |
|---|---|
| `keyboard_acquire()` / `keyboard_release()`, 16 call sites by grep at 644f6971 (the map said six) | the **request** only: `keyboard_wanted()` (an overlay is shown or a grabbing popup is shown). `refresh` hands it to `Keyboard`, which keeps its own rules (below) |
| `popup_paint(rows)` from 10 features (several per event) | the last rows of the pass are kept; `refresh` paints once |
| `bubbles_sync()` + `panel_refresh()` after every `notify_act` | the notify service sets `changed`; `refresh` syncs once |
| `dirty = true` | stays; the bar redraws once per pass |
| the overlay closes written at the top of each opener (`launcher/surface/open.rs:40-46`) | one fact: **at most one overlay is shown**; `refresh` closes the others |
| a feature's deadline timer re-armed in each handler | (later, Batch L1) a leaf exposes `deadline()`; `refresh` arms |

**The keyboard keeps its own decisions.** What is derived is whether anything *wants* the keyboard. Keeping, deferring and composing stay in `Keyboard` (`shell/popup/keyboard.rs`): `release(wanted)` already decides `Keep`, `Defer` or `Now` from `release_decision(wanted, keys_down, focus_alive)` (a key still down defers the release to its key-up), and `keep()` cancels a deferred release. The launcher's kept keyboard is a settled decision (`docs/decisions.md`, "The launcher keeps its keyboard after a close": 3 ms less CPU per Super+X after the first open, a dead key reset at the next open). The refresh step is therefore `Keyboard::set_wanted(bool)`, which calls `keep()`/`release(wanted)` exactly as `keyboard_acquire`/`keyboard_release` do today; the launcher's close leaves the keyboard bound by the same rule it uses now.

A request that must happen **in order** stays a request, held in a slot of the host (below). Nothing is queued twice.

### 3. The popup and overlay host (the pilot)

The host is `shell/host/`, a Wayland-free state machine plus a thin applier. It replaces the open and close logic of `shell/popup/open.rs` and `popup_close`, the overlay exclusion written in each opener, and the keyboard commands.

**Facts are read, not stored.** What is shown is already held by its owners (`launcher_is_open`, `notes_is_open`, `select.is_open`, `pick.is_open`, `popup.body()`). The host takes them as a small `Facts` value each pass and holds only the **asks** of the pass. Less bookkeeping, nothing to drift.

**Kinds.** A popup is one of `PopupKind { Module(ModulePopup), Menu, Tooltip }` (the eight module popups, the tray menu, the tooltip: the real `PopupBody` variants). Overlays are `OverlayKind { Launcher, Notes, Select, Pick }`. Rules that today live in `close_launcher_and_notes` (`shell/popup/open.rs:21-35`) are the host's, per kind, and are **not** "the second closes the first":

| Asked | Shown | Result |
|---|---|---|
| a grabbing popup (module popup, menu) | the launcher or the notepad | they close (`ClickOutside`), then it opens |
| a grabbing popup | another popup | the old one closes (`Replaced`) first |
| a **tooltip** | the launcher or the notepad | **refused**; nothing is closed |
| a tooltip | a popup | replaces it (as today) |
| an overlay | a popup, another overlay | they close first |

```rust
// shell/host/mod.rs, no Wayland type in this file
pub(crate) struct Facts { popup: Option<(PopupKind, bool /* grabs */)>, launcher: bool, notes: bool, select: bool, pick: bool }

pub(crate) struct Host {
    ask_open: Option<OpenAsk>,           // one slot: the last ask of the pass wins
    ask_close: Option<(Target, Why)>,    // one slot
    rows: Option<Boxed>,                 // the last rows of the pass; painted once
    answers: [Option<Answer>; 4],        // delivered by the root, then cleared
}

pub(crate) enum OpenAsk {
    /// The owner builds the body and the cells (columns, rows) from its own state, as `popup_open`'s callers do today.
    Popup { kind: PopupKind, anchor: Anchor, cells: (u16, u16), input: Input, body: PopupBody },
    Overlay(OverlayKind),
}

pub(crate) enum Answer {
    Opened(PopupKind),
    /// The body comes back: the owner drops it or reuses it (a menu's session ends, a quick panel's state stays its own).
    Refused { kind: PopupKind, why: Refusal, body: PopupBody },
}

pub(crate) enum Step {
    Prepare,                                  // 1. every fallible part, with nothing torn down
    Close { target: Target, why: Why },       // 2. flush the owner, drop, then the owner's `closed`
    Open,                                     // 3. create the popup from what Prepare made
    Keyboard(bool),                           // 4. the request, derived
    Paint(Boxed),                             // 5. once
}

impl Host {
    pub(crate) fn ask_open(&mut self, ask: OpenAsk);           // a later ask in the pass refuses the earlier one (Refusal::Superseded)
    pub(crate) fn ask_close(&mut self, target: Target, why: Why);
    pub(crate) fn repaint(&mut self, rows: Boxed);
    pub(crate) fn next_step(&mut self, facts: &Facts) -> Option<Step>;   // pure over (facts, asks)
    pub(crate) fn settled(&mut self, step: &Step, done: Result<(), Refusal>);
}
```

**Open is synchronous within the pass; there are no tokens.** An ask is applied by the `refresh` that ends the same loop pass, before anything else can run, so no answer can arrive late or for an old ask. The first spec's review asked for a token against a stale answer after a fast replace; that matters only if an open takes more than one pass (an asynchronous configure, a roundtrip). It does not here, so a token would be a counter nobody can read a difference from. **If a later change adds asynchrony, the token comes with it.** (A second ask in the same pass supersedes the first, which is answered `Refused { Superseded }` with its body: never silently dropped.)

**Prepare before Close.** `Step::Prepare` does every step that can fail while the old surface is still shown, as `popup_open` does at `open.rs:103-126`: the xdg shell exists, the output's bar surface is configured, the shared-memory pool, the positioner. If one fails, the ask is `Refused` and **nothing is closed** (a popup that cannot open closes neither the launcher nor the popup on screen). Only then `next_step` yields `Close`, then `Open`. The one failure left after the close is `create_popup` (the compositor's xdg popup request); it was already after the close in `popup_open` and stays so: the ask is answered `Refused` and the old popup is gone. That is honest, and rare.

The root's refresh runs it. Every call into an owner is guarded as today (`guarded(what, ..)`, `launcher_guarded`, `notes_guarded`, `select_guarded`): a panic closes that feature's surface with its own fail path (`launcher_fail`, `notes_fail`, `select_close(Error)`), never the bar.

```rust
fn refresh_host(&mut self) {
    for _ in 0..MAX_STEPS {                                     // 8: a seatbelt; debug_assert on reaching it
        let facts = self.facts();
        let Some(step) = self.host.next_step(&facts) else { break };
        let done = match &step {
            Step::Prepare   => self.surface_prepare(),          // fallible; tears nothing down
            Step::Close { target, why } => { self.close_guarded(*target, *why); Ok(()) }   // flush, drop, closed: each owner call guarded
            Step::Open      => self.surface_open(),
            Step::Keyboard(wanted) => { self.popup.keyboard_mut().set_wanted(*wanted); Ok(()) }
            Step::Paint(rows) => { self.popup_paint_now(rows); Ok(()) }
        };
        self.host.settled(&step, done);
    }
    for a in self.host.take_answers() { self.deliver_answer_guarded(a); }   // `match kind`: the owner's `opened` / `refused`
}
```

`flush_owner`, `closed_owner`, `deliver_answer_guarded` are the `match kind` over the owners that replaces the `static POPUPS` table; until a feature is a leaf each arm calls its existing method. A not-yet-converted caller of `popup_open(..) -> bool` keeps a **synchronous facade**, `popup_open_now`: ask, run `refresh_host`, return whether `Opened`. Each facade is marked `// facade:` and counted; the count reaches 0 when its feature converts.

**The popup replace, quick to quick, before and after.** Before, `popup_open` (`shell/popup/open.rs:103`) closes the open popup inline, in the middle of the opener's own call, and the old popup's `closed` hook runs there with the new body already built.

After:

```rust
// the quick panel's toggle, still on App in the pilot
fn quick_toggle(&mut self, anchor: Anchor, target: &Target) {
    if self.host.shows(PopupKind::Module(ModulePopup::Quick)) { self.host.ask_close(Target::Popup, Why::Activated); return }
    let (q, cells) = self.quick.build(target);                  // the owner's state and its cells, as today
    self.host.ask_open(OpenAsk::Popup { kind: quick_kind(), anchor, cells, input: Input::Grab, body: PopupBody::Quick(Box::new(q)) });
}
// the answer, by event, from the refresh of the same pass
fn quick_opened(&mut self) { self.host.repaint(self.quick.rows(..)); log("quick: shown"); }
fn quick_refused(&mut self, body: PopupBody) { drop(body); }   // nothing was shown, nothing to undo
```

and the host test, with a fake applier (no Wayland):

```rust
#[test]
fn quick_over_quick_prepares_closes_the_old_then_opens() {
    let mut h = Fake::host();
    h.ask_open(quick());  h.refresh();
    h.ask_open(quick());  h.refresh();
    assert_eq!(h.log(), [Prepare, Open, Opened(Quick), Prepare, Close(Popup(Quick), Replaced), Open, Opened(Quick)]);
}
#[test]
fn a_refused_prepare_closes_nothing() { /* launcher open, a grabbing ask with a failing pool: log is [Prepare, Refused], the launcher is still shown */ }
```

**Overlays** (launcher, notepad, selector, picker) are closed by the host when something that excludes them is asked; the "close the others" lines at the top of each opener go. In the pilot **only the launcher** is converted, and its opener uses the facade (its socket verbs reply synchronously, see the risks); notes, select and pick keep their openers and are read as facts. The owner's flow (what is typed in the launcher) is untouched.

**What the pilot does not do**: move a panel's state out of `PopupBody`, or a feature to `Out`; the six other module popups, the tray menu and the other overlays; the surface lookup. Those come with the batches.

### 4. The surface lookup

Not a stored registry. A stored table of surfaces would be a second copy of what each owner already knows, and every create and destroy would have to keep it in step. Instead:

```rust
// wayland/surfaces.rs
pub(crate) enum SurfaceId { Bar(usize), Popup, Launcher, Notes, Select, Pick, Wallpaper, Osd, Bubbles, VoicePill }

impl App {
    /// Which of our surfaces `surface` is. One place that asks each owner's existing `owns*`.
    pub(crate) fn surface_id(&self, surface: &WlSurface) -> Option<SurfaceId> { /* the five owns chains, once */ }
}
```

A Wayland handler (`wayland/layer.rs`) becomes: translate the callback to a `SurfaceEvent`, `let Some(id) = self.surface_id(surface) else { return }`, then one exhaustive `match id`. The five "owns X?" chains in `scale`, `closed`, `configure`, `outputs`, `pointer`, `seat` become one function and one `match` each; a new surface kind that forgets a handler fails to compile. Cost: the same compares the chains do today, once per callback, no table, no bookkeeping. Moves to Batch B1 (not the pilot).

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

### 6. Two routing tables and one session-bus owner

There are two fan-outs, each with its order written as one commented constant and a test. The order is the contract; each position says why it is there, or says plainly that its reason was not recorded.

```rust
// startup/route.rs: the Mail::Bar fan-out (`on_bar_message`)
pub(crate) const FEED_ORDER: [Feeder; 10] = [Quick, Osd, Hooks, Privacy, Battery, Auto, Portal, Compositor, Bar, Failed];
```

| Position | Why, from the code's comments | 
|---|---|
| Quick | takes a sound message's sink list first (`quick_take`) |
| Osd | reads every sound message and a passive kind's before the bar keeps it: its trigger rules compare it with the last one |
| Hooks | first of the readers: a sound or compositor source going down must be known when the privacy indicators it clears reach `hooks_capture` |
| Privacy | reads sound and compositor messages after the hooks |
| Battery, Auto, Portal, Compositor | order kept as found, reason not recorded |
| Bar | `on_message`, the bar's own handling, after the feeders so they see the previous value |
| Failed | settles the system count after the bar applied `Msg::Units`; `failed_units_read` for `Msg::UnitsRead` runs before the bar (comment: the user manager's own link) |

The quick panel's refresh when `quick_take` took something is the tail of the pass, after `Failed`.

```rust
// startup/route.rs or sources/bus: the session-bus fan-out (today `tray_output` and `link_output`, two copies)
pub(crate) const BUS_ORDER: [BusStep; N] = [ /* the order of `bus_output`, below */ ];
```

| Position (today's `link_output`; `tray_output` differs, see below) | Why |
|---|---|
| bus closed: drop the link, log which clients lost it | order kept as found, reason not recorded |
| portal mode, media view, notifications view, user units | order kept as found, reason not recorded |
| bubbles sync | after the notification view: the view says what to show (one sync per pass, I9) |
| media popup refresh, panel refresh, link sync | order kept as found, reason not recorded |
| tray only: icons redraw, then menu closed before menu opened | commented in `tray_output`: a close and an open can arrive in one batch; handling the open first would let the old request's close end the new one |

`tray_output` handles `bus_closed` after the portal mode; `link_output` handles it first. N1 picks one order and records the difference in its report; the owner is asked only if it is visible.

A test per constant feeds a fake message through recording feeders and asserts the order equals the constant; neither parses `ARCHITECTURE.md`. A new feature adds a row and a variant; it cannot be put in the middle by accident.

`SessionBus` is the one owner of the session connection: opened once, at the first client that needs it, never reconnected (the existing rule), with the media, notification, portal and failed clients inside. The tray stops owning it: it becomes a client. `tray_output` and `link_output` collapse into one `bus_output` with one fan-out. That is the pass's Lot 10, Tasks 29 to 31 (batch N1).

### 7. Rules for any queued request

The host uses slots and a bounded step loop, not a queue. Where something is queued (the `Mail` channel, a deferred answer), these rules hold. Each names its test.

1. **Collapse repeats.** An idempotent ask (repaint, redraw, sync) is a flag or a last-wins slot; two in one pass are one.
2. **A gone target is a no-op, never an error.** Closing what is not shown, painting a closed popup, releasing a keyboard not held: nothing changes, and a test per applier pins it.
3. **Never drop silently.** A superseded ask is answered `Refused { Superseded }` with its body; a refused open is answered `Refused` with its body; hitting a bound is a `debug_assert!` and, in release, a fixed-word log line, after which only closes and releases still run (a grab is never left behind).
4. **Tokens only with asynchrony.** An open is applied in the pass that asked, so an answer cannot be stale and carries no token. A change that makes an open span passes adds a token on the ask and the owner compares it (the first review's finding).
5. **FIFO, and an answer joins the tail.** What a step produces runs after the steps already pending.

### 8. Tests

- **One `check(events, expected_out)` per feature** (alacritty's mock context, rust-analyzer's data-driven tests): the single place that builds the leaf and its arguments, so a change to an argument touches one function. Tests assert the returned `Out` by equality, the timers asked, the executor calls (a `FakeExecutor`).
- **Host invariants over hand-written sequences.** niri's best tests check invariants over sequences. The host is Wayland-free, so a test drives an `Op` enum (`AskPopup(kind)` for module, menu and tooltip kinds, `AskOverlay(kind)` for the four overlays, `Close(target)`, `SurfaceGone`, `FailNextPrepare`, `FailNextOpen`, `Refresh`: about 14 ops once the kinds are parameters, so the exclusion rules between kinds are covered) over **every sequence of up to four ops** (about 40 000 sequences, a few milliseconds each batch of a thousand), with no new dependency, and checks after each refresh the invariants of the next section.
- Feature tests that need `App` stay for the routers (integration) and the headless suite stays for the surfaces.

### 9. End state

- **No full crate split.** A crate of all features cannot work: 11 `impl Dispatch<..> for App` sit in features (displays' wlr, clipboard's data-control, auto's gamma), and 37 files name `QueueHandle<App>`; the orphan rule keeps a `Dispatch` impl for `App` in the crate that owns `App`. The boundary is two **strong text ratchets** instead, written in the pilot's P3 with their first lists: `features_name_app_only_in_glue` (no `App`) and `features_touch_no_foreign_state` (no foreign state). The first is: outside a listed set of Wayland-glue files (the `Dispatch` impls and the files whose signatures take `QueueHandle<App>`), no file under `features/` names `App`, `crate::wayland` or another feature's object. The list is today's measured set and only shrinks (a new entry is a failure, as in the pass's other ratchets). The second, `features_touch_no_foreign_state`, counts per feature, in a feature's folder, any access to another feature's object through `App` (`app.<other>.`, `self.<other>.` where `<other>` is a feature field) and any `crate::features::<other>::` path beyond that feature's front door (its `mod.rs` re-exports). Counted per feature, only down, target 0; its first list is what P3 measures.
- **Optionally**, at the end and only if a measured list says it pays, a crate for the **Wayland-free pure leaves** (models and `Out` types with no `App`, no SCTK): there the compiler enforces I1 for free, and the ratchet shrinks to the glue. Decided then, with the owner, not planned now.
- **Architecture invariants written in `docs/ARCHITECTURE.md`**, each with an `**Architecture invariant:**` line naming its test (the repository's pattern in the existing 30).
- **The five disagreements of `ARCHITECTURE.md` with the code fixed**, each by changing the code or the doc, whichever the end state makes true:

| Disagreement today | Fix |
|---|---|
| The target layout's `draw/` folder does not exist | Create it (bar drawing leaves the root) or drop it from the layout; decided in the last batch from what the code looks like then |
| "One field per feature": 36 of 67 `App` fields are not feature objects; the launcher is three loose fields | `App` fields are Wayland handles, `host`, `notify`, `bus` and one object per feature; the launcher is one object (Batch L3) |
| "A feature does not reach into its host": 39 two-way pairs against 16 listed | The leading rule and the glue-list ratchet (which, unlike `PAIRS`, sees `QueueHandle<App>` and `Dispatch` uses); `PAIRS` goes with the pairs |
| `layout.rs` is a folder; the session bus has two owners | The doc names the folder; one `SessionBus` (Batch N) |
| "`shell/` is never a feature's state", yet `shell/popup` holds the popup's state, the keyboard and the dispatch table | `shell/host/` holds the host's state **by design** and the doc says so; the dispatch table is the `match kind`; each panel's state is its feature's (B1, L4) |

### Invariants (to be written in `ARCHITECTURE.md`; each with its test)

| # | Invariant | Test (name to be written) |
|---|---|---|
| I1a | A feature's logic never names `App`. The one exception is its Wayland glue (a `Dispatch` impl, a `QueueHandle<App>` parameter), in a listed file | `features_name_app_only_in_glue` (text, shrinking list) |
| I1b | A feature never touches another feature's state: no `app.<other>.` or `self.<other>.` access, no `crate::features::<other>::` path beyond its front door | `features_touch_no_foreign_state` (text, per feature, target 0) |
| I2 | At most one overlay is shown; a popup that grabs is never shown with one; a tooltip is refused, not closing anything, while the launcher or the notepad is open | `host::at_most_one_overlay` and `host::a_tooltip_never_closes_an_overlay`, over the op sequences with the kinds as parameters |
| I3 | The keyboard is never bound while nothing wants it and no key is down, except the launcher's kept keyboard (`decisions.md`, "The launcher keeps its keyboard after a close"); the host only derives the request, `Keyboard` keeps, defers and composes | `host::the_keyboard_request_follows_the_facts`; `keyboard::a_key_down_defers_the_release` and the launcher's memory test (exist) |
| I4 | A close runs the owner's `flush` with the state, then drops, then the owner's `closed` | `host::close_is_flush_drop_closed` |
| I5 | Every open ask is answered exactly once (`Opened` or `Refused` with its body); a refused prepare closes nothing | `host::every_ask_is_answered_once`, `host::a_refused_prepare_closes_nothing` |
| I6 | Closing a gone target changes nothing | `host::closing_what_is_gone_is_a_no_op` |
| I7 | `surface_id` names the owner each `owns*` names; a handler routes by one exhaustive `match SurfaceId` | `surfaces::surface_id_agrees_with_owns`, `layer::every_surface_id_has_an_arm` |
| I8 | A `Mail::Bar` message reaches the feeders in the order of `FEED_ORDER`, and a session-bus message in the order of `BUS_ORDER` | `route::feed_order_is_the_documented_order`, `bus::bus_order_is_the_documented_order` (no doc parsing) |
| I8b | An owner's call from the refresh is guarded: a panic closes that feature, never the bar | `host::a_panicking_owner_closes_itself_only` |
| I9 | Only `NotifyService` posts a bubble; a posted bubble is synced once per pass | `notify::one_sync_per_pass`, `guardrails_notify` |
| I10 | A Wayland object dropped by the host is retired, never dropped inside a dispatch | `a_released_keyboard_is_retired_then_dropped_after_the_dispatch` (exists) |
| I11 | A refresh settles within its step bound | `host::refresh_settles` |

## Cost (lightness)

No new thread, timer, poll, dependency or wake-up. Per pass: the refresh adds a few compares of facts (a step loop that usually ends at once), no allocation, no `Vec` per event. The surface lookup is the compares the five `owns` chains make today, once. `Out` values are small enums returned by value; the boxed `Incoming` allocates once per notice, as a notice allocates today. At rest nothing changes; the refresh runs only after a dispatch that woke the loop. Measured at two milestones only: after the pilot (M1) and at the end: the `cpu` and `memory` suites on pc-simu-vpn, base against tip, back to back (`docs/measurements.md`). A figure not measured is not claimed.

## Rules for the restructuring itself (the owner's, 2026-12-21)

- No per-commit `--exec`, no mutation proof per move, no headless or CPU run per task.
- Clippy and the workspace tests at the **end of a batch**; the headless suite once per batch or two; CPU and memory at the two milestones (the pilot, the end).
- The new host logic is new design: its tests are written first, and its mutations (below, in the plan) are proved **once, at the end of the pilot**. Panic guards are kept: every owner call from `refresh_host` stays under `guarded` with the feature's own fail path.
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
| A crate of all features | The orphan rule: 11 `impl Dispatch for App` and 37 files naming `QueueHandle<App>` must stay with `App`. A shrinking text ratchet over a measured glue list instead; a crate only for Wayland-free leaves, later |
| A stored surface registry | A second copy of what each owner knows, to keep in step on every create and destroy; a lookup over the existing `owns*` is enough |
| Tokens on popup opens | An open is applied in the pass that asked; no answer can be stale. Added if an open ever spans passes |

## Open questions

None is product-visible. Two are scope, answered by the plan's stops:

1. **Go after the pilot** (the plan stops there): the host, the keyboard request, quick, calendar, tooltip and the launcher, the invariant tests and their mutations. Recommendation: yes if the sequence tests and the open risks below come out clean.
2. **The Wayland-free crate** (optional, at the end): decided from a measured list.

Technical choices made here, not the owner's: slots over a queue for the host, synchronous opens without tokens, a lookup instead of a registry, a text ratchet with a glue list instead of a crate, `Out` per leaf, three shared ask types, the `FEED_ORDER` constant, bounded exhaustive sequences instead of a property-test dependency, `SessionBus` as one owner.

## Risks

- **A hidden ordering** in an old `App` method. Each leaf batch lists the entry points it moves in its report; the host's order is tested; the headless suite runs once per batch or two.
- **`Out` enums multiplying** into a second `Effect`. The shared vocabulary is three types; a fourth needs a line in `docs/decisions.md`.
- **The host's step loop not settling** on a case not foreseen. `debug_assert!` at the bound makes every test that hits it fail; I11 pins it over all short sequences.
- **Behaviour drift** accepted by the owner's rule 5; reported per batch, never silent.
- **Open risks, to prove first in the pilot:**
  1. **Socket verbs need a synchronous open result.** `launcher_request` (`features/launcher/host/mod.rs:360`) replies to a waiting client from the open; if the answer must come from `refresh_host`, the reply moves with it. The pilot converts the launcher through the facade and records what the verbs need.
  2. **Features that hold `Dispatch` impls** (displays' wlr, clipboard's data-control, auto's gamma, screencopy) cannot be leaves in the strict sense; they are the glue list. The pilot does not touch them; Batches L1 and L2 decide how little of each stays in glue.
  3. **A panic inside `refresh_host`'s owner calls** must close the owner only; I8b tests it.
  4. **`create_popup` can still fail after the close** (the one failure Prepare cannot cover); the ask is answered `Refused`, the old popup is gone, as today.
