# Context and effects: breaking up `App`

Date: 2026-12-21, revised after an adversarial review (verdict: sound with changes) and re-checked against `refactor/architecture-pass` ca486475. Status: design for the owner's review. Branch `docs/effects-spec`, from `refactor/architecture-pass`.
Plan: `docs/superpowers/plans/2026-12-22-context-and-effects.md`.

## Root causes

431 methods is a symptom. The owner asked: why does every feature need `App`? Six causes were tested against the code (figures from `crates/alpheus-daemon/src` on ca486475, `grep` and the Task E0 script). Each cause is confirmed or refuted, and the part of the design that removes it is named. The plan cures the causes; the counts fall as a consequence.

| # | Cause | Verdict and figure | Removed by |
|---|---|---|---|
| 1 | No ownership boundary: the host owns what a feature should own | **Confirmed, but rediagnosed.** 34 `body_mut()` sites in `features/`, and only **3** edit a body that is not the caller's own (shield edits the quick panel's body: `features/shield/app/mod.rs`, 3 `PopupBody::Quick`). The other 31 are owners editing their own panel state through the host, because the host (`Popups`, `PopupBody`) holds it. Plus 294 calls from one feature's `App` methods to another's (`quick_refresh`, `shield_notice` are asks written as method calls). | Two cures. **The feature owns its panel state; the host keeps only the surface and the kind** (`PopupBody` shrinks variant by variant to zero); its hooks (key, pointer, flush, closed) work on that state. And `Effect` for the real cross-feature asks (the 3 shield sites become `Effect::Quick(ShieldListed)`). R3 and R2. |
| 2 | Shared services are loose `App` fields | **Confirmed.** 36 fields; at least 8 are services, not features (`exec`, `mail`, `loop_handle`, `qh`, `roles`, `theme`, `fonts`, `dirty`), reached as `self.x` from 51 files that take `&mut App` (150 mentions of `&mut App` in `features/`). Because the services are on `App`, so is anything that touches one. | `Shared` (the services object) and `Ctx` (a borrow of exactly the services a handler may use). R4: a new `App` field must be a feature object or `Shared`. |
| 3 | Wayland handler glue drags every surface's logic onto `App` | **Partly confirmed.** 22 `impl Trait for App` blocks (9 in `wayland/`); they must stay on `App` (SCTK), but the logic they hold for a surface (configure, closed, frame, pointer cell) sits in `impl App` methods of the surface's feature (captures 30+13+9, launcher surface 20, notes surface 10, osd 6, bubbles 21). The glue is not the cause; the logic put behind it is. | `on_surface(id, event)` router: the glue translates a callback to a `SurfaceEvent`; the surface's owner object handles it with a `Ctx`. R6: glue bodies at most 15 lines. |
| 4 | The popup host and its `fn(&mut App)` hooks invert control | **Confirmed.** `PopupOps` has 5 `fn(&mut App, ..)` hooks x 8 rows = 40 entry points that receive all of `App`; `popup_close` is called 34 times and `popup_paint` 18; 73 calls into the popup is the largest column of the inventory; 9 features call `popup_open` and act on its bool. | The popup host is an applier of `PopupFx`; hooks are reached by one `match kind` router that calls the owner with a `Ctx`; the open's answer comes back as an event. R2, R3, R8. |
| 5 | Cross-feature queries have no read-only view | **Confirmed.** `launcher_is_open` has 18 call sites in 8 files; `notes_is_open` 10; plus `quick_shown`, `timer_shown`, the shield and DND state. Each is an `App` method, so each caller is. | `Views`: a `Copy` snapshot in `Ctx`; the bar model for the rest. R5: no `*_is_open` / `*_shown` App method. |
| 6 | Timers and loop callbacks get `&mut App` | **Confirmed.** 12 `App::<x>_tick` callbacks registered (`DeadlineTimer::sync_opt(.., App::shield_tick)`), each a free function or method over `App`; 6 `fn(&mut App..)` field types in the popup row alone. | `Tick` enum and one `on_tick` router; the feature's tick takes `&mut Ctx`. R2, R6: no `fn(&mut App` type outside the routers. |

Two causes the owner did not list, found in the inventory:

7. **Notices are the universal side channel.** Notify is the target of 43 calls, from many callers. Every feature reports through `App::notifications`/`notify_act`/`*_notice`. Removed by `Effect::Notice` and `NoticeOwner` for the click back.
8. **Free functions over `App`.** The 144 free `fn(app: &mut App, ..)` (and `&App`) (timer callbacks, hook rows, `tell_auto`, `shield_devices_verb`) were not counted by `APP_METHODS`, so they absorbed what the method ratchet pushed out. Counted since ca486475 by `APP_FREE_FNS_BY_FILE`; removed by the same migration. That counter **is** R1; no second one is written.

### Guards against relapse

Each cause has a ratchet that catches it coming back, not only the method count. All are source-reading tests in `tests/ratchets/effects.rs` in the style of the pass's ratchets, each with parser unit tests (a brace-grouped `use`, a path in a comment, a `#[cfg(test)]` module):

| Ratchet | Catches | Rule |
|---|---|---|
| R1 `app_methods`, `app_free_fns` (both exist) | any cause | `APP_METHODS` falls to 60; `APP_FREE_FNS` to at most 10. |
| R2 `migrated_no_app` | 1, 2, 6 | A feature folder in `MIGRATED` has no `impl App`, no `App` or `&mut App` in a signature, no `crate::wayland` import, no `fn(&mut App`. |
| R3 `no_foreign_state` | 1, 4 | A feature folder names no other feature's object, state type or private path (`crate::features::<g>::` beyond data types re-exported for effects); no `popup.body_mut()` outside `shell/popup/` and the body's owner. The pass's `feature_pairs` falls toward 0. |
| R4 `app_fields` | 2 | `App`'s fields are only: Wayland protocol objects (a listed set), `shared`, `f` (the features object), `bar`, `popup`. A new field fails with "a feature's object goes in `Features`, a service in `Shared`". |
| R5 `ctx_capabilities` | 2, 5 | `Ctx` has at most 8 fields; `Views` at most 16; the `Bar` fields read through `Views` are a listed set; a `Views` field is a `Copy` value, never a reference to a feature object (only `&Bar`). No new `*_is_open` or `*_shown` method on `App`. |
| R6 `routers_only` | 3, 6 | `drain()` is called only in the routers; routers at most 8 plus a list; each SCTK handler body at most 15 lines; `DeadlineTimer` registrations take a `Tick`, not a fn pointer to `App`. |
| R8 `forwarders_and_arms` | 2, 4, 7 | Appliers marked `// forwards:` counted, falling to 0 by Batch H (no lasting halfway state); each `apply` arm at most 5 lines. |
| R9 `features_not_named` | 1, 4 | `Features` is named only in `wayland/`, `startup/`, `shell/`. |
| R7 `effect_vocabulary` | 7 | Variants 12 top-level, 60 leaves, `size_of::<Effect>() <= 48`; a rise needs a line in `docs/decisions.md`. A feature that posts a notice names `Effect::Notice`, never `notify::` internals. |

A relapse is then a red test with a sentence that says what to do instead, not a number creeping up unnoticed.

## Why

After Lot 8 of the architecture pass, `App` (`crates/alpheus-daemon/src/wayland/mod.rs`) still has **431 methods** over 52 files, 36 fields, and **144 free functions that take `&App` or `&mut App`** (`tests/ratchets/app_free_fns*.rs`, counted per file). Moving methods one at a time has hit its limit. The reason is measurable: a script over the daemon's `impl App` blocks finds **294 calls from one feature's App methods to another feature's App methods**, and the targets are always the same few sinks.

| Target of the call | Calls into it | Typical call |
|---|---|---|
| popup host | 73 | `popup_close` 34, `popup_paint` 18, `popup_open` 9, `keyboard_release` 6 |
| notify | 43 | `notifications` 11, `notify_act` 11, `shield_notice` 6 |
| launcher | 25 | `launcher_guarded` 8, `launcher_is_open` 5 |
| tray (mpris) | 21 | `mpris_do` 9, `tray_output` 4 |
| quick | 13 | `quick_refresh` 5 |
| link (session bus) | 12 | `buses`, `open_link`, `link_output` |
| tools, notes, hooks, dnd | 12, 10, 7, 7 | |

Callers, by calls made out of the feature: notify 28, launcher 22, captures 21, tools 18, timer 16, quick 16, tray 15, shield 13, media 12. A method that reaches the popup, a notice, the bar or the loop needs `&mut App`, so it stays on `App`. The owner's decision (2026-12-21): each feature keeps its state and handlers on its own object, receives a small shared context and **returns effects** that a small dispatcher applies.

The inventory command (kept in the plan, Task E0) is a 40-line script over the `impl App` blocks; the plan turns it into a test so the figures cannot drift.

## Prior art

Opened from memory of these sources; the implementer of Task E0 re-reads each page and writes any correction in `docs/decisions.md`. None needs a dependency.

- **Elm architecture** (https://guide.elm-lang.org/architecture/): `update : Msg -> Model -> (Model, Cmd Msg)`. State changes and effects are separated; the runtime applies the `Cmd`. This is our shape, without the single global `Model`.
- **iced** (https://docs.rs/iced/latest/iced/struct.Task.html, https://book.iced.rs/): `update` returns a `Task<Message>`, a boxed stream of future messages. Takes: the update function owns no I/O. Leaves: `Task` is boxed futures and an async runtime; we have a calloop and no executor. Our `Effect` is plain data.
- **relm4** (https://relm4.org/book/stable/): each component has its own model and `update`; a component sends **output messages** to its parent, who maps them to its own input. Takes: component-local state and typed outputs. Leaves: the parent-maps-every-output wiring would put 25 `forward` closures on `App`. We route by a closed enum instead.
- **cosmic-applets / cosmic-panel** (https://github.com/pop-os/cosmic-applets, https://github.com/pop-os/cosmic-panel): each applet is an iced application with its own `Message` and `update`; the panel talks to applets through a protocol, not shared state. Takes: the applet owns its state and its messages. Leaves: one process per applet.
- **ironbar** (https://github.com/JakeStanger/ironbar) and **ashell** (https://github.com/MalpenZibo/ashell): ironbar gives each module its own state, a `WidgetContext<TSend, TReceive>` (`src/modules/mod.rs`, checked: event channels, the popup, a controller channel) handed to it; ashell is iced-based, each module has `update` returning `Task`. Takes: the **context struct handed to a module** (ironbar's `WidgetContext`) and per-module message types. Leaves: ironbar's `Rc<RefCell>`, channels per module and GTK; ours would wake threads and allocate.
- **Sans-IO** (https://www.firezone.dev/blog/sans-io): state machines that take events and return actions, with the caller doing I/O, are tested without a network. It is the testing gain we want.

What all of them agree on: state stays local, a handler never reaches into a sibling, and cross-module work is a message. What none of them has is our constraint: no thread, no timer, no allocation per event, one `calloop` loop. So `Effect` is `Copy`-sized data in a reused `Vec`, not a boxed future or a channel.

## Inventory: what a feature reaches

Counted with `grep` and the script of Task E0 on `refactor/architecture-pass` 3091e477. "Other-feature" is calls to App methods defined in another feature's files. A feature's direct reach into fields (`self.popup`, `self.bar`, `self.dirty`, `self.mail`, `self.loop_handle`, `self.exec`, `self.qh`, `self.seat`...) is counted by text, so it overstates a little.

| Feature (impl App methods) | popup | bar, dirty, surfaces | mail, loop | exec | Wayland (qh, seat, layers, shm...) | Other features (calls out) |
|---|---|---|---|---|---|---|
| captures (57) | 1 | 11 | 5 | 3 | 19 | popup 7, launcher 4, notes 4, privacy 2, notify 2 |
| quick (38) | 10 | 13 | 5 | 0 | 2 | popup 8, shield 4, notify 2 |
| tools (23) | 0 | 4 | 2 | 2 | 0 | launcher 7, quick 2, timer 2 |
| timer (23) | 7 | 11 | 9 | 1 | 1 | notify 9, popup 5, quick 2 |
| shield (21) | 4 | 5 | 2 | 1 | 1 | notify 6, quick 5, hooks 1, launcher 1 |
| notify (36) | 1 | 15 | 3 | 1 | 10 | popup 7, tray 6, media 3, dnd 3, link 3 |
| launcher (38) | 4 | 7 | 2 | 1 | 8 | tools 12, processes 5, popup 2, clipboard 2 |
| media (12) | 1 | 3 | 1 | 0 | 0 | popup 6, tray 4 |
| notes (20) | 2 | 12 | 8 | 0 | 8 | popup 3, launcher 2 |
| wallpaper (18) | 0 | 0 | 1 | 1 | 12 | none |
| power, privacy, resources, calendar (12, 9, 8, 4) | 5, 1, 0, 0 | 3, 8, 0, 0 | 2, 1, 0, 0 | 1, 0, 0, 0 | 0 | popup 7, 6, 6, 5 |
| tray, menu, bridge (14) | 3 | 11 | 3 | 0 | 4 | popup 6, notify 3, media 2, link 2 |
| the core files: wayland, watch, startup, link, appearance, bar_pointer | | | | | | popup 5, launcher 4, link, appearance |

The sizing of the effect vocabulary follows from the columns: what a feature needs of the rest is a handful of verbs, not 294 distinct calls. The 25 most repeated callees are 15 distinct verbs: close/open/repaint a popup, hold/release the keyboard, post a notice, act on a notice, set DND, refresh the quick panel, open/guard the launcher, a media command, a tray output, a hook, a redraw of the bar.

### What stays direct, and is not an effect

Four things every feature uses are handles to the outside, not to other features. They go in the context and are called directly, as `exec` is today: the **executor** (`Arc<dyn Executor>`), the **mail sender** (`channel::Sender<Mail>`, to start a worker thread that reports back), the **loop handle** (to arm a `DeadlineTimer`), and the **clock** (`now`). Making them effects would turn a function call into data for nothing and put a queue between a feature and its own timer.

### The hard cases

1. **The popup's `fn(&mut App)` hooks.** `PopupOps` (`shell/popup/mod.rs`) has `toggle`, `key`, `pointer`, `flush`, `closed` as `fn(&mut App, ...)`, 8 rows; `popup_close` (34 callers) calls `flush` before the body goes and `closed` after. They become methods of the owning feature object taking `&mut Ctx`, reached by one `match kind` router (no `fn(&mut Features, ..)` pointers and no `Features` type named in a feature, see "Popup hooks").
2. **Re-entrancy, and the one inline call.** Applying a `PopupClose` runs the owner's `closed` hook, which may emit `Notice` or `Hook` effects; applying a notice may close a popup. Rule: **an applier never calls a feature handler**, with **one exception written down: the popup close**. `Popups::close` is one atomic step run inline by its applier: `flush(owner)` with the state still readable, drop, `closed(owner)`; the effects those hooks emit join the queue's tail. Everything else is queued. The dispatcher is one loop over a FIFO with a re-entrancy flag: a `drain` called while a drain runs is a no-op (the outer loop picks up what it queued), with a test. Depth is 1 by construction; the bound of 64 is a seatbelt.
3. **Ordering.** "The popup closes before the launcher opens" is the emit order, because the queue is FIFO and `Effect::Launcher(Open)` is pushed after `Effect::Popup(Close)`. A handler that needs a different order emits in that order. No priorities.
4. **Click-backs.** A notice carries a click that comes back to its owner later (`warning_clicked`, `shutdown_notice_clicked`, `notify_act`). The notice carries a `NoticeOwner` tag (a closed enum, data). The click arrives as an event and is routed to the owner's `on_notice`.
5. **Two-way pairs.** launcher and tools/processes (modes of the box) are two-way by nature; the plan's Lot 4 note left them to Lot 12. With effects, a mode returns `LauncherFx` data and the launcher routes the mode's keys through a small `Mode` closed enum. That removes the pairs without a trait object.
6. **Wayland handler glue.** The SCTK traits (`CompositorHandler`, `LayerShellHandler`, `SeatHandler`, `KeyboardHandler`, `PointerHandler`, `OutputHandler`, `ShmHandler`, `DelegateXxx`) must be `impl Trait for App`. They stay, are not `impl App` blocks and are not counted by the ratchet, but must be thin: translate the callback to an event value and call one router method. A ratchet watches their length (rule: at most 15 lines each).
7. **Timers on the calloop.** Today `sync_opt(handle, deadline, App::shield_tick)` registers a `fn(&mut App, Instant)` (12 such `App::*tick` callbacks). They become `ctx.arm(&mut timer, deadline, Tick::Shield)` (see "Timers"): the daemon's `static` table of fn pointers each calls `on_tick(Tick::X, now)`, a `match` that calls the owner with a `Ctx`. Same count of timers, same wake-ups, one `Tick` enum of about 20 variants, none in the shared crate.
8. **Mail adoption rules** (generations, tokens, `catalog_is_current`) stay inside the feature that owns them; `Mail` stays one enum read by one `on_mail` router.
9. **The session bus (Lot 10).** See "Session bus".
10. **Paint.** `PaintCtx::split` and `BubbleCtx::split` exist because painting needs `&mut Fonts` next to `&mut Popups`. They stay as the **paint context**, and a feature's rows builder takes `&PaintCtx`. See "Contexts".

## Design

### Contexts: two, not one

- **`Ctx<'a>`**, for events (a key, a mail, a tick, a verb, a click). Borrowed from `App` for the length of one handler call, never stored:

  ```rust
  pub(crate) struct Ctx<'a> {
      pub exec: &'a Arc<dyn Executor>,
      pub mail: &'a channel::Sender<Mail>,
      timers: Timers<'a>,                        // the loop handle, real or recording; see "Timers"
      pub now: Instant,
      pub view: Views<'a>,                        // read-only facts about the rest
      fx: &'a mut Effects,                        // the sink
  }
  ```

  Methods: `ctx.emit(Effect)`, plus shorthands (`ctx.notice(..)`, `ctx.redraw()`). A handler cannot reach anything else.
- **`PaintCtx<'a>`**, for drawing (exists, `shell/popup/popups/paint.rs`): `&mut Fonts`, `&Roles`, the bar's row height and band offset. `BubbleCtx` folds into it when the bubbles move. A rows builder is `fn rows(&self, p: &PaintCtx) -> Boxed`, pure over the feature's state.

Why two: painting needs `&mut Fonts` (glyph caches change) and must not be mixed with event handling (a handler that holds `&mut Fonts` can paint, and we want handlers that cannot). One fat context with everything would be `&mut App` under another name, which rule 3 of the pass forbids ("a method moved onto an object that now takes `&mut App` in disguise").

The context is **not built by a macro or a 6-field destructure at every call**. `App` is regrouped (Task E2) into three fields it already almost has:

```rust
pub struct App {
    sctk: Sctk,           // registry, outputs, seats, shm, compositor, layers, pool, surfaces, pointer, wheel...
    shared: Shared,       // exec, mail, loop_handle, qh, fx (the sink), roles, theme, fonts, dirty
    f: Features,          // one field per feature object; the 25 today
    bar: Bar,
    popup: Popups,
}
```

`self.f.shield.on_mail(&mut Ctx::new(&mut self.shared, views), m)` borrows two disjoint fields, so the compiler accepts it with no destructure. Alternatives in "Rejected".

### Timers

A timer is armed through the context: `ctx.arm(&mut self.timer, deadline: Option<Instant>, Tick::Shield)`. `Timers` is a small enum, `Real(Option<&LoopHandle<'static, App>>)` or `Recording(&mut Vec<(Tick, Option<Instant>)>)`; the fake context uses the second. `arm` calls the existing `DeadlineTimer::sync_opt` (`crates/alpheus-surface/src/deadline.rs:63`), which takes `fire: fn(&mut D, Instant)`: the daemon passes a per-`Tick` fn pointer taken from one `static` table (`fn(&mut App, Instant)` that calls `app.on_tick(Tick::X, now)`). **`Tick` lives in the daemon; `alpheus-surface` gets no change and no `Tick`.** The `DeadlineTimer` stays a field of the owning feature (its `armed` bookkeeping stays testable). Same number of timers, same wake-ups.

### Views: reading another feature

A handler needs a few facts about the rest (is the quick panel shown, is the launcher open, which module popup is open, the bar's shield view). They are **read-only, by value, taken once at entry**:

```rust
#[derive(Clone, Copy)]
pub(crate) struct Views<'a> {
    pub popup: Option<ModulePopup>,   // which module popup is open
    pub quick_shown: bool,
    pub launcher_open: bool,
    pub notes_open: bool,
    pub bar: &'a Bar,                 // the model the bar already publishes (bar.shield, bar.sound...)
    // a dozen more, each a bool or a small enum; the ratchet caps the field count
}
```

Rules: a view is a plain value; it states the world **as it was when the event arrived**, not after the effects the handler has queued (Elm semantics, written in the type's doc). A fact that needs more than a small value is published to the `Bar` model like `bar.shield` is today (the bar is already the shared read model). That channel is **capped**: the `Bar` fields that features publish for others to read through `Views` are listed in `ratchets/effects_lists.rs` (R5), and a new one needs a line in `docs/decisions.md`; otherwise `bar` would become the new loose-state bag. A fact that needs a fresh answer after an effect (rare, none found in the 294 calls except `popup_close` then `popup_open` in one handler) is an event round trip: the handler emits the effect, the applier posts the answer as an event to the owner. **Queries are not effects**: no reply plumbing.

Building `Views` is a dozen loads and compares, no allocation, once per routed event. Not per frame.

### Effects: closed, small, data-only

```rust
#[derive(Debug, PartialEq)]
pub(crate) enum Effect {
    Bar(BarFx),             // Redraw; Set(BarField)
    Popup(PopupFx),         // Open { kind, anchor, cells, input, body: Box<PopupBody> }, Close(PopupClose), Repaint(ModulePopup)
    Keyboard(KeyFx),        // Acquire(Owner), Release(Owner)
    Notice(Box<Incoming>),  // post; Incoming is data (moves to shell/); NoticeOwner is NEW (the click-back tag)
    NoticeClose(NoticeId),
    Dnd(DndFx),
    Launcher(LauncherFx),   // Open(Mode), Close, Redraw, Guard
    Quick(QuickFx),         // Refresh, Show(Section), ShieldListed(..), BtDone(..)
    Tray(TrayFx),           // Mpris(Command), Output(..)
    Hook(HookEvent),
    Loop(LoopFx),           // Stop, Restart
    Overlay(OverlayFx),     // create or close an overlay surface: Open(kind), Close(kind, reason); ordered with the closes
}
```

`Notice` is boxed: `Incoming` is large (`size_of` fails the 48-byte test) and a notice already allocates its strings, so the box adds **one small allocation per notice**, a rare event, and nothing at rest. `Popup::Open` boxes the body for the same reason, once per open (a gesture), while bodies still live in the host; when the last body moves into its feature (Task A1, I1) `Open` carries only `kind, anchor, cells, input` and the box goes.

Targets: **12 top-level variants, at most 60 leaves in all**, a ratchet counts both (`effect_vocabulary`). `size_of::<Effect>() <= 48` is a test; a payload bigger than that is boxed or kept in the owner (e.g. a popup's rows are not carried: `Repaint(kind)` makes the applier ask the owner to build them with a `PaintCtx`). Nothing carries a closure, a `Box<dyn>` or a borrowed reference: effects derive `Debug` and `PartialEq` so a test compares them.

Each effect has **one receiver**, a method on the sink's object (`Popups::apply`, `Bar::apply`, `Notifier::post`...), not an `impl App` method. The receivers are what is left on `App` (about 15 appliers).

Where a feature asks "what happened" (a notice's id, a launcher's answer), the answer is an event later, not a return value.

### Opening a popup: the answer comes back

Nine callers (calendar:43, media:72, notify panel:68, power:168, privacy:72, quick:241, resources:65, timer:376, tray menu:148) call `popup_open(...) -> bool` and act on the answer (paint the rows, log "shown"). An effect cannot return. The design: the feature emits `Effect::Popup(PopupFx::Open { kind, anchor, cells, input, body })` and **the applier delivers `on_popup(kind, PopupAnswer::Opened | Refused)` as a queued event** to the owner, which then emits its `Repaint(kind)` and logs. A refusal (no xdg_wm_base, a second open racing) runs the owner's refused branch. Tests: the owner's `on_popup(Opened)` emits one repaint and the log line; `Refused` emits none; opening with the same kind already open (quick to quick) takes the **replace** path: the old body's `flush`, drop and `closed` run (the atomic close, reason `Replaced`), then the new one opens; opening another kind does the same with the other owner's hooks; the order of the two owners' hooks is asserted. The capture close reasons are already shared (7452996c) and are not redone.

### Opening an overlay surface is an effect, in order

A launcher, a notepad, a selector or a picker opens by first closing the others (today `launcher/surface/open.rs:40-46`: close notes `Replaced`, `select_close(Replaced)`, `pick_close(Replaced)`, `popup_close(Launcher)`). If creating the surface were direct while the closes are queued, a queued `Launcher(Close)` could be overtaken and keyboard focus could invert. Settled: **creation is `Effect::Overlay(Open(kind))`, applied by the dispatcher in queue order** (it owns the layer shell, the seat and the keyboard grab); the opener emits the closes first and the open after, so the order the code shows is the order that happens. The keyboard grab is a pair of effects with the surface: `Keyboard(Acquire(Owner))` after the open, `Release(Owner)` on the close; key repeat reaches the owner through the `Ctx` (a tick event), not a callback on `App`.

### Collecting: a reused sink

`Effects` is one `Vec<Effect>` in `Shared`, drained by the dispatcher after each routed event and **cleared, never freed**: its capacity (16 × 48 B = 768 B) is reached once and kept. Handlers push; they do not return `Vec`. At rest there is nothing. Cost per event: a push and a pop of a 48-byte value per effect, which is below the noise of the 0.2 ms the lightest gesture takes. Effects that carry a `String` (a notice's text) allocate exactly what the notice allocates today.

Return-value alternative (`-> Vec<Effect>`) was rejected: one heap allocation per event, and early returns lose the effects queued before (`?` in a handler that already pushed). A handler that also produces a value (`shield_readable -> Option<Edge>`) keeps it as its return; the effects ride the sink.

### The dispatcher

In `shell/effects/mod.rs`, `impl App { fn drain(&mut self) }` (the one place that touches all sinks):

```rust
fn drain(&mut self) {
    let mut done = 0;
    while let Some(e) = self.shared.fx.pop_front() {      // FIFO, a head index over the Vec
        done += 1;
        if done > MAX_EFFECTS_PER_EVENT { log("effects: too many"); self.shared.fx.clear(); break; }
        match e { Effect::Popup(p) => self.popup_apply(p), Effect::Notice(n) => self.notify.post(..), ... }
    }
}
```

- **Order**: FIFO, the emit order. No priority, no merging, except one: consecutive `Bar(Redraw)` collapse to the existing `dirty` flag (already how `on_message` works; a redraw is a flag, not a queue entry).
- **Re-entrancy is bounded**: an applier may push effects (a closed hook that posts a notice), they join the queue's tail; none runs inside another. `MAX_EFFECTS_PER_EVENT = 64`, a fixed log word, the rest dropped. A test pins a self-feeding effect to the bound. The depth is 1 by construction (appliers do not call handlers), the counter is a seatbelt.
- **When**: after each routed event (`on_mail`, `on_tick`, `on_key`...): the router calls `self.drain()` as its last line. One function owns this, so a handler cannot forget to drain (a ratchet: no `drain` call outside the routers).
- **Re-entrancy flag**: `Shared.draining`. A `drain()` that finds it set returns at once, so a router reached from inside an applier cannot start a second loop; a test calls `drain` from a fake applier and sees one pass.
- **Applier arms stay short**: each arm of `apply` is at most 5 lines (a call to the sink's receiver); R8 counts it, as it does for the SCTK glue.
- **Forwarders expire**: until its sink migrates, an applier arm may forward to an old `App` method. Each such arm is marked `// forwards:` and **counted by R8; the count must reach 0 by Batch H** (and falls at each batch). No lasting halfway state.
- **Free of panics**: no `unwrap` in the applier (existing guardrail style).

### Routing events

No giant `Event` enum. Each source already has a typed event; one router per family on `App`:

| Router (on `App`) | Event | Does |
|---|---|---|
| `on_mail(Mail)` | the loop's mailbox | `match` to the owning feature's `on_mail(ctx, ..)` |
| `on_tick(Tick, Instant)` | a calloop timer | `match Tick` to the owner |
| `on_key(Key)` | the keyboard | the popup / the launcher / the notes / an overlay by `Views`, one call |
| `on_pointer(..)`, `on_click(..)` | the bar and popups | bar zone → feature, or popup body → owner |
| `on_verb(Request, Conn)` | the launcher socket | `match` the verb's domain |
| `on_surface(SurfaceId, SurfaceEvent)` | configure, closed, frame, enter, leave | the owner of that surface |
| `on_notice(NoticeOwner, Click)` | a notice's click | the owner |
| `drain()` | after any of them | applies effects |

That is 8 router methods plus the appliers. A new feature adds a `match` arm to the routers it uses, nothing else on `App`.

### Popup hooks

The host keeps only the surface and the kind (cause 1). Each module popup's state lives in its feature (`QuickApp` holds its panel, `TimerApp` its popup, and so on); `PopupBody` shrinks by one variant per migrated feature. The hooks are methods of those objects:

```rust
impl QuickApp {
    pub(super) fn key(&mut self, ctx: &mut Ctx, k: Key);
    pub(super) fn pointer(&mut self, ctx: &mut Ctx, cell: Option<(u16, u16)>, kind: PopupPointer);
    pub(super) fn flush(&mut self, ctx: &mut Ctx);    // state still there
    pub(super) fn closed(&mut self, ctx: &mut Ctx);   // surface gone
}
```

One router in `shell/popup/` reaches them: `match kind { ModulePopup::Quick => f.quick.closed(ctx), ModulePopup::Timer => f.timer.closed(ctx), ... }`, 8 arms per hook, in `shell/` where `Features` is allowed. **The `Features` type is named only in `wayland/`, `startup/` and `shell/`; a ratchet (R9) forbids naming it inside any `features/<x>/` folder**, so a feature cannot reach a sibling through it. The `static POPUPS` table of fn pointers goes (one table fewer; the `match` is greppable and checked for exhaustiveness by the compiler, which the 8-row array order test only imitated). `Popups::close` is the atomic step of hard case 2: flush, drop, closed, inline. `menu.recently_closed` moves with the tray's menu object. Keyboard repeat (for the popup that takes keys) arrives as an event with the `Ctx`.
### Session bus (Lot 10 folds in)

Lot 10's goal, one owner of the session connection, is the same cut: the connection is a **handle**, like the executor, not a feature. Plan: `Shared.bus: SessionConn` (opened once, at the first client that needs it, never reconnected; Q3 holds). A feature calls it directly through `ctx.bus` (`ctx.bus.media()`, `ctx.bus.notifications()`: `Option<&mut Client>` that is `None` when the bus is off or gone). Its incoming messages become `Mail`-like `BusEvent`s routed by `on_bus` to the feature that owns each client (media, notify, failed, appearance, tray). The tray stops owning the connection: it becomes a client, like the others. So Task 30 of the pass is done **after** tray, notify and media are migrated, on top of `Shared`, and loses its four `match link::host` sites by construction. Task 29 (pin the behaviour with private-bus tests) runs first, now, unchanged. Reconnection stays out.

### Testing: the big win

A feature handler becomes a pure function of (state, ctx, event) with an observable result. A `FakeCtx` (in `shell/effects/testing.rs`, `#[cfg(test)]` and the `testing` feature for integration tests) holds a `FakeExecutor`, a dummy mail channel, a recording `Timers`, a fixed `now`, chosen `Views`, and the sink. No Wayland, no `App`, no calloop.

```rust
#[test]
fn a_failed_switch_notices_and_tells_auto() {
    let mut shield = ShieldApp::new(&config()).unwrap();
    let mut t = FakeCtx::new().with_view(|v| v.quick_shown = true);
    shield.finish(&mut t.ctx(), Finish::SwitchFailed(true, Reason::Refused));
    assert_eq!(
        t.effects(),
        [Effect::Notice(Incoming::shield(NoticeKind::SwitchFailed)), Effect::Quick(QuickFx::ShieldListed(Err(())))],
    );
    assert!(t.timers().is_empty());
    assert_eq!(t.executor().calls(), 0);
}
```

Today the same assertion needs an `App` with a Wayland-less shell (`App` test builders in `wayland/tests.rs`) and reads fields of three other objects. Also testable now without `App`: **ordering** ("close then open"), **bounded re-entrancy** (a dispatcher test with a fake applier), **"does not reach"** (a handler emits nothing it should not), and each feature's guardrail ("the effect is emitted, no log line carries the SSID"). The existing `App`-level tests stay for the routers, as integration.

### Cost (lightness)

No new thread, timer, poll, dependency or wake-up. Expected cost, to be measured per batch:

- CPU: one `Vec` push/pop per effect, one `Views` build per routed event, one `match` in a router. Expected below 1 % of every gesture in the `cpu` suite, inside its noise; at rest nothing changes (0 wake-ups in 10 s stays).
- Memory: `Effects` capacity 768 B resident; `Ctx` and `Views` live on the stack. No change expected in the `memory` suite beyond its spread; the `PopupOps` and `Tick` tables are `static`.
- Binary: code moves; a small rise from monomorphic appliers is possible. Measured in stripped size.
- Measured by: `cpu` suite gestures, base against tip, back to back on pc-simu-vpn, built in separate target directories (`docs/measurements.md`); `memory` suite; `startup_tray` and the headless suite. A gain or a loss is claimed only with the figure.

## Ratchets and targets

The relapse guards R1 to R7 are in "Root causes". The figures and lists below are their detail.

Final: `APP_METHODS` from 431 to **at most 60**; `APP_FIELDS` from 36 to at most 8 (`sctk`, `shared`, `f`, `bar`, `popup`, and a few Wayland leftovers); `APP_FREE_FNS` (free functions over `&App` or `&mut App`, 144 today, the existing ratchet) to **0 in migrated features, at most 10 overall** (startup builders and SCTK glue).

New tests in `tests/ratchets/effects.rs` (written first, Task E1, with parser unit tests as the pass requires):

1. `APP_FREE_FNS`: exists (`tests/ratchets/app_free_fns.rs`); reused as R1, its rows lowered per migrated file.
2. `MIGRATED: &[&str]`: for each feature folder listed, **no `impl App`, no `&mut App` or `App` parameter in a signature, no `crate::wayland` import**. Each batch adds its features; removing a name is a failure ("a migrated feature stays migrated"). A feature folder is also forbidden to name another feature's object type in a handler signature.
3. `EFFECT_VOCABULARY` (R7): top-level variants (12) and leaves (60) may not rise without a line in `docs/decisions.md`; `size_of::<Effect>() <= 48`.
4. `ROUTERS`: `drain()` is called only from the routers; routers are at most 8 plus listed; each SCTK handler glue body at most 15 lines.
5. The pass's per-file table `APP_METHODS_BY_FILE` keeps working: a migrated feature's row goes to 0 and is removed.
6. `feature_pairs`: the 19 pairs fall as effects replace calls; the batch that removes a pair removes it from the list (stale-pair rule already in place). Target 0 to 3.

Readability rules stay as they are: functions at most 60 lines, nesting at most 4, `mod.rs`, tests per Burin's rule (foot of file at most 80 lines, else `tests.rs`/`<subject>_tests.rs`), tight visibility (no bare `pub` in a feature's non-`mod.rs` files; the effects' receivers are `pub(crate)`). A migration commit may not add to any list in `ratchets/`; it lowers the ones its files hold.

## Decisions and reasons

1. **Effects as data in a reused queue, not closures or futures.** Testable by `assert_eq!`, no allocation at rest, no executor.
2. **Two contexts, `Ctx` and `PaintCtx`.** Painting needs `&mut Fonts`; events must not.
3. **A regrouped `App` (`sctk`, `shared`, `f`, `bar`, `popup`)** so a context borrows disjoint fields by plain syntax.
4. **I/O handles stay direct** (executor, mail, loop, bus, clock). They are not features.
5. **Views are by-value snapshots at entry.** No query round trips, no `&Feature` held across a handler.
6. **Appliers forward first.** In Task E3 each `Effect` is applied by calling the existing `App` method; later batches replace the forward by the sink's own method. This lets effects ship before the sinks migrate, and any order of batches works.
7. **Pilot: shield** (see the plan). **Order: leaves first, sinks last**, because a sink's callers already speak effects by then.
8. **Lot 10 folds into this** after tray, notify and media are migrated; Lot 8's Task 24 is integrated (ca486475) and its remainder (launcher host 11 methods, free functions, `SelectClose::Replaced`/`Cancelled` at `launcher/surface/open.rs:44`, `notes/surface.rs:408`, `startup/stop.rs:34`) is Batch E; Task 25 (notify, quick) is landing separately and Batches F and G start from its notes; Lots 11 and 12 stay (Lot 12 shrinks: each migration carries the readability residue of its files).

9. **Popup close is atomic and inline** (flush, drop, closed): the one applier-to-owner call, because the order is the contract. Every other applier queues.
10. **A popup's state belongs to its feature**; the host keeps surface and kind. No `fn(&mut Features, ..)` anywhere; one `match kind` router.
11. **`Open` answers by event** (`on_popup(kind, Opened | Refused)`), `Open` boxes the body while bodies still sit in the host.
12. **Overlay creation is an effect**, in queue order with the closes.
13. **Timers through `ctx.arm` over `sync_opt`**; `Tick` stays in the daemon.
14. **Forwarding appliers expire** (R8, zero by Batch H); the popup host's real appliers land in Batch A, not last.
15. **`APP_FREE_FNS` is the existing ratchet**, reused as R1.

## Rejected

- **One `Ctx` that holds everything (`&mut App` renamed).** Same coupling, nothing gained. Breaks the pass's rule 3.
- **A macro or a destructure at each call** to split `App` into `(&mut Feature, Ctx)`: 25 near-copies, hides the borrow. Regroup fields instead.
- **`Effect::Do(Box<dyn FnOnce(&mut App)>)`.** Gives back `&mut App` to every feature through the side door; untestable by equality; one allocation per effect. Not justified: every call counted has a data shape.
- **`-> Vec<Effect>` return values.** One allocation per event and lost effects on early return.
- **An async `Task` à la iced.** Pulls an executor; we have calloop and threads on `Mail`.
- **Message-bus between features (publish/subscribe).** Adds indirection and wake-ups for what is a direct, ordered call.
- **`fn(&mut Features, &mut Ctx, ..)` rows in `PopupOps`.** Gives every feature a path to every other through `Features`; the `match kind` router replaces them.
- **A trait `Feature` with `dyn` dispatch for everything.** Virtual calls and `Box<dyn>` per feature, an open set; our set is closed and `match` is cheaper and greppable. The `PopupOps` static row stays the one table of fn pointers.
- **Moving more methods one at a time** (the pass's method). The 294 cross calls show where it stops.

## Open questions for the owner

None changes what the owner sees on screen. Two are about scope and cost:

1. **Go/no-go after the pilot.** The pilot is shield **plus a spike on the popup** (Open with its answer, and the quick-to-quick replace): the shape of the hard part, not only the easy one. Do you want the batches to stop for your word after it, before the roughly 5M-token rollout? Recommendation: yes.
2. **Lot 8's Task 25** (notify, quick; `APP_METHODS` toward 404) is being rebased and lands soon. Batches F and G start from its notes and do only what is left. Recommendation: yes, no new method-moving work for those two beyond Task 25.

Technical choices made here, not for you to decide: the two contexts, the regrouped `App`, FIFO with a bound of 64, the `Tick` enum, `Views` by value, the session bus as a handle.

## Risks

- **A hidden ordering** in an old `App` method that relied on the call order across features. Mitigation: each migration starts by pinning the old behaviour with a test on the `App` (characterization), then ports it; the effect order is asserted.
- **The effect vocabulary growing** into 100 variants. Mitigation: the ratchet and a decisions line per rise.
- **Churn across 25 features in one branch.** Mitigation: batches, each green and measured; the appliers' forward step makes any batch independent.
- **A handler that smuggles `&mut App`** through `Ctx`. Mitigation: `Ctx` has private fields, a fixed list of capabilities, a ratchet on its field count (at most 8).
