# Study: how large Rust applications split state and effects

Date: 2026-12-21. Input to the spec `docs/superpowers/specs/2026-12-21-context-and-effects.md`,
whose "Prior art" was written from memory. Every source below was fetched on this date; the
excerpts are copied from the files, at most 15 lines each. Line numbers are those of the fetched
revision of the default branch and will drift.

## Sources fetched

| Project | Files |
|---|---|
| GPUI (Zed) | https://raw.githubusercontent.com/zed-industries/gpui/main/crates/gpui/src/app.rs, `.../src/app/context.rs`, `.../src/app/entity_map.rs` (GPUI now lives in its own repository, `zed-industries/gpui`; `crates/gpui` is gone from `zed-industries/zed`) |
| Helix | https://raw.githubusercontent.com/helix-editor/helix/master/helix-term/src/compositor.rs, `.../helix-term/src/job.rs`, `.../helix-term/src/commands.rs`, `.../docs/architecture.md` |
| rust-analyzer | https://raw.githubusercontent.com/rust-lang/rust-analyzer/master/docs/book/src/contributing/architecture.md, `.../crates/rust-analyzer/src/main_loop.rs`, `.../crates/rust-analyzer/src/global_state.rs` |
| matklad | https://matklad.github.io/2021/02/06/ARCHITECTURE.md.html, https://matklad.github.io/2021/08/22/large-rust-workspaces.html |
| Bevy | https://raw.githubusercontent.com/bevyengine/bevy/main/crates/bevy_ecs/src/system/commands/mod.rs |
| Alacritty | https://raw.githubusercontent.com/alacritty/alacritty/master/alacritty/src/event.rs, `.../alacritty/src/input/mod.rs`, `.../alacritty/src/scheduler.rs` |
| iced / Elm | https://raw.githubusercontent.com/iced-rs/iced/master/runtime/src/task.rs, `.../runtime/src/lib.rs`, `.../runtime/src/window.rs`, `.../winit/src/lib.rs`, `.../src/lib.rs`; https://guide.elm-lang.org/effects/http.html |

## 1. GPUI (Zed)

**Central state.** One `App` owns every entity in an `EntityMap` (type-erased boxes keyed by
`EntityId`). Code holds `Entity<T>` handles, not references. Updating an entity **leases** it: the
box is moved out of the map onto the stack for the length of the closure, then put back.

```rust
// crates/gpui/src/app.rs:3514
fn update_entity_erased(&mut self, handle: &AnyEntity, entity_type: &str,
                        update: &mut dyn FnMut(&mut dyn Any, &mut App)) {
    self.update(|cx| {
        let mut lease = cx.entities.lease_erased(handle, entity_type);
        update(lease.entity.as_deref_mut().unwrap(), cx);
        cx.entities.end_lease_erased(handle.entity_id, lease);
    });
}
// crates/gpui/src/app/entity_map.rs:311
fn double_lease_panic(operation: &str, entity_type: &str) -> ! {
    panic!("cannot {operation} {entity_type} while it is already being updated")
}
```

**Reaching shared services.** `Context<'a, T>` is `&mut App` plus the entity's own weak handle, and
it `Deref`s to `App` (`context.rs:19-36`). A GPUI entity therefore sees *everything*: GPUI does
not restrict capabilities at all. Its boundary is ownership (handles, leases), not reach.

**Cross-entity effects.** Two kinds, and the split is the lesson:

- *Mutations are immediate.* `other.update(cx, |o, cx| ..)` runs now, nested, synchronously. Re-entry
  into the entity already on the stack is a runtime panic (the double lease above).
- *Notifications are deferred.* `cx.notify()`, `cx.emit(event)`, `cx.defer(f)`, entity creation
  push an `Effect` on `pending_effects: VecDeque<Effect>`; observers and subscribers run when the
  queue is flushed.

```rust
// crates/gpui/src/app.rs:1596
pub(crate) fn update<R>(&mut self, update: impl FnOnce(&mut Self) -> R) -> R {
    self.start_update();
    let result = update(self);
    self.finish_update();
    result
}
pub(crate) fn finish_update(&mut self) {
    if self.pending_updates == 1 {
        self.flush_effects();
    }
    self.pending_updates -= 1;
}
```

**Ordering and re-entrancy.** Only the *outermost* update flushes (the `pending_updates` counter),
so nested updates queue and never flush mid-handler. `flush_effects` is a FIFO loop "until all
effects are processed"; effects raised by observers join the tail. There is **no bound** on the
loop. Inside the flush, appliers *do* call user handlers (observers, subscribers): GPUI does not
forbid applier-to-handler calls; it makes them safe by (a) flushing only at depth 0 and (b) the
per-entity lease.

**Coalescing.** `push_effect` deduplicates: a second `Notify` for the same entity in one cycle is
dropped through a `HashSet` (`pending_notifications`), removed again when applied.

```rust
// crates/gpui/src/app.rs:2427
pub(crate) fn push_effect(&mut self, effect: Effect) {
    match &effect {
        Effect::Notify { emitter } => {
            if !self.pending_notifications.insert(*emitter) { return; }
        }
        // NotifyGlobalObservers: same; Emit, RefreshWindows, Defer, EntityCreated: no dedup
        ..
    };
    self.pending_effects.push_back(effect);
}
```

**Deferred drops.** Each turn of the flush loop first runs `release_dropped_entities()` and
`release_dropped_focus_handles()`: things dropped during handlers are released between effects, not
inside them. This is the rule alpheus already has for the keyboard ("retired, then dropped after
the dispatch").

**Escape hatch.** `Effect::Defer { callback: Box<dyn FnOnce(&mut App)> }` exists because an entity
on the stack cannot be reached; `cx.defer` hands back the whole `App` later. The spec rejects
exactly this (`Effect::Do`); GPUI shows why it gets added: when a handler needs to touch the thing
that is currently leased.

**Testing.** GPUI tests run a real headless `App` (`GpuiMode::Test`); `flush_effects` even draws
dirty windows in test mode (`app.rs:2491-2505`). Isolation comes from the headless platform, not
from a narrow context.

## 2. Helix

**Central state.** `Editor` (helix-view) holds documents, views, config, language servers: the
global, fat state. `Compositor` (helix-term) holds a `Vec<Box<dyn Component>>` of layers (editor
view, pickers, popups, prompts). `architecture.md` states the layering by crate: `helix-core`
"functional", `helix-view` "imperative shell", `helix-term` the terminal front end.

**Reaching shared services.** Every component and every command gets `&mut Editor` through a
`Context`; there is no capability restriction on the editor either.

```rust
// helix-term/src/compositor.rs:9, 24
pub type Callback = Box<dyn FnOnce(&mut Compositor, &mut Context)>;
pub struct Context<'a> {
    pub editor: &'a mut Editor,
    pub scroll: Option<usize>,
    pub jobs: &'a mut Jobs,
}
pub enum EventResult { Ignored(Option<Callback>), Consumed(Option<Callback>) }
```

**Cross-component effects.** Editor changes are immediate. Changes to the **compositor** (push or
pop a layer, replace a picker) are deferred, as boxed callbacks, because the component asking is
itself borrowed out of `compositor.layers`: the deferral is forced by the borrow, exactly where
alpheus's popup host has its problem.

```rust
// helix-term/src/compositor.rs:144 (handle_event, abridged)
let mut callbacks = Vec::new();
for layer in self.layers.iter_mut().rev() {
    match layer.handle_event(event, cx) {
        EventResult::Consumed(Some(cb)) => { callbacks.push(cb); consumed = true; break; }
        EventResult::Consumed(None) => { consumed = true; break; }
        EventResult::Ignored(Some(cb)) => callbacks.push(cb),
        EventResult::Ignored(None) => {}
    };
}
for callback in callbacks { callback(self, cx) }
```

Commands do the same through `commands::Context { editor, callback: Vec<Callback>, jobs, .. }`
(`commands.rs:104`); `cx.push_layer(c)` just pushes a closure (`commands.rs:116`).

**Ordering.** Callbacks run after propagation, in the order collected (front layer first). A popup
replace is `replace_or_push(id, layer)`: the old component is overwritten in place, with no
close hook. Helix has no `flush`/`closed` hooks: dropping the component is the close.

**Async work.** `Jobs` holds futures (tokio) that finish with a `Callback` sent through a channel
to the main loop (`job.rs:12-40`); `dispatch_blocking` sends a closure from any thread. That is
alpheus's `Mail` with closures instead of data.

**Testing.** Components are tested through integration tests that drive a whole `Application`;
the closure effects cannot be compared by equality.

## 3. rust-analyzer and matklad

**Central state.** `GlobalState` in the `rust-analyzer` crate is one big mutable struct, like our
`App`. The project accepts that at the outer shell and keeps the discipline *below* it:
`main_loop` has one closed `Event` enum (8 variants: Lsp, Task, DeferredTask, Vfs, Flycheck, ...)
and one `handle_event` that matches it, then runs a single post-event phase.

```rust
// crates/rust-analyzer/src/main_loop.rs:500 (abridged)
let event_handling_duration = loop_start.elapsed();
let ((state_changed, changes_cancellation_time), memdocs_added_or_removed) =
    if self.vfs_done {
        if let Some(cause) = self.wants_to_switch.take() { /* switch workspaces */ }
        (self.process_changes(), self.mem_docs.take_changes())
    } else { ((false, None), false) };
if self.is_quiescent() { /* refresh diagnostics, semantic tokens... once */ }
```

Handlers set flags (`wants_to_switch`, `state_changed`, op queues with `request_op`); derived work
happens **once per event, after it**. That is our `dirty` flag generalised.

**Read-only views.** Read requests get a `GlobalStateSnapshot` ("an immutable snapshot of the
world's state at a point in time", `global_state.rs:211`) and run in the background; requests that
modify state run on the main thread. The `ide` crate exposes `AnalysisHost` (mutable, "transactionally
`apply_change`") and `Analysis` ("an immutable snapshot").

**Boundaries and invariants.** `architecture.md` marks **API Boundaries** and **Architecture
Invariants**, "which often talk about things which are deliberately absent in the source code".
The boundaries are crates, so the compiler enforces them:

```text
Architecture Invariant: `syntax` crate is completely independent from the rest of
rust-analyzer. It knows nothing about salsa or LSP.
Architecture Invariant: `ide` crate's API is build out of POD types with public fields.
Architecture Invariant: `rust-analyzer` is the only crate that knows about LSP and JSON
serialization.
Architecture Invariant: all code invariants are tested by `#[test]` tests. There's no
additional checks in CI, formatting and tidy tests are run with `cargo test`.
```

**Testing.** "Three interesting system boundaries to concentrate tests on"; and:

```text
Architecture Invariant: tests are data driven and do not test the API.
Tests which directly call various API functions are a liability, because they make
refactoring the API significantly more complicated.
#[track_caller]
fn check(input: &str, expect: expect_test::Expect) {
    // The single place that actually exercises a particular API
}
```

**matklad, ARCHITECTURE.md (2021-02-06).** Keep it short, "only specify things that are unlikely
to frequently change"; a codemap answering "where's the thing that does X?"; "explicitly call-out
architectural invariants. Often, important invariants are expressed as an absence of something";
"good boundaries have measure zero" (you cannot find them by reading code, they must be written).

**matklad, Large Rust workspaces (2021-08-22).** Flat `crates/*`, one folder per crate named as the
crate, virtual manifest at the root, automation in Rust (`xtask`). Crates are the unit that makes a
dependency rule checkable ("It makes it easier to check that things in libs/ don't use things from
crates/").

alpheus already uses the rust-analyzer form: `docs/ARCHITECTURE.md` has 15 "**Architecture
invariant:**" lines, each naming its test, and the ratchets run in `cargo test`.

## 4. Bevy ECS (brief)

State is the `World` (entities, components, resources). A system declares what it touches in its
signature (`Res<T>`, `ResMut<T>`, `Query<..>`, `Commands`): capabilities by type, checked by the
scheduler for conflicts. Structural changes are **deferred**:

```rust
// crates/bevy_ecs/src/system/commands/mod.rs:41, 1279
/// A [`Command`] queue to perform structural changes to the [`World`].
/// Since each command requires exclusive access to the `World`,
/// all queued commands are automatically applied in sequence
/// when the `ApplyDeferred` system runs ...
/// Due to their deferred nature, an entity you're trying to change with an [`EntityCommand`]
/// can be despawned by the time the command is executed.
/// All deferred entity commands will check whether the entity exists at the time of execution
/// and will return an error if it doesn't.
```

Two lessons: deferred effects need a **stale-target rule** (the target may be gone when the effect
applies), and the queue grows an escape hatch (`commands.queue(|w: &mut World| ..)`). The ECS
itself (archetypes, scheduler, type-erased command buffers) is far too heavy for alpheus.

## 5. Alacritty (brief)

`Processor` owns windows; for each event it builds an `ActionContext` of **disjoint `&mut`
borrows** of its fields (`event.rs:672`: terminal, clipboard, mouse, display, scheduler,
`dirty: &'a mut bool`, ...). The input handler is generic over a trait, so tests pass a mock:

```rust
// alacritty/src/input/mod.rs:77
pub struct Processor<T: EventListener, A: ActionContext<T>> {
    pub ctx: A,
    _phantom: PhantomData<T>,
}
pub trait ActionContext<T: EventListener> {
    fn write_to_pty<B: Into<Cow<'static, [u8]>>>(&self, _data: B) {}
    fn mark_dirty(&mut self) {}
    fn size_info(&self) -> SizeInfo;
    fn copy_selection(&mut self, _ty: ClipboardType) {}
    // ... about 40 methods; tests implement it on a struct of fakes (input/mod.rs:1170)
}
```

Effects are **immediate method calls** on the context; order is call order and re-entrancy cannot
happen because the context never calls back into a handler. Redraw is a flag (`*self.dirty = true`)
turned into one `request_redraw` per loop turn. Timers are a closed enum, `Topic {
SelectionScrolling, DelayedSearch, BlinkCursor, BlinkTimeout, Frame }`, firing an `Event` into the
loop (`scheduler.rs:26`): the spec's `Tick` enum, already proven.

## 6. iced and Elm: checking the spec's reading

- Elm: `update : Msg -> Model -> (Model, Cmd Msg)` (guide, effects/http) — **correct**.
- iced's `update` takes `&mut State` and returns a `Task` (`src/lib.rs` examples; returning
  nothing is allowed): Elm without the immutable model, which is our shape too.
- `Task<T>` is `Option<BoxStream<Action<T>>>` (`runtime/src/task.rs:24`) — **"boxed futures"
  is correct**. But the spec misses that the runtime's `Action<T>` is a **closed enum** of
  runtime effects (`Output`, `Widget`, `Clipboard`, `Window`, `System`, `Font`, `Image`, ...,
  `runtime/src/lib.rs:34`), close to our `Effect`; the future is only the transport.
- "The update function owns no I/O": iced does not enforce it; it is a convention (`update` can
  block). Our `Ctx` would enforce more than iced does.
- Ordering, `winit/src/lib.rs:1233`: `update` drains all messages; each returned task is polled
  once with a no-op waker; ready `Output`s are queued and **re-enter `update` in the same turn**
  (a loop until no message is left, unbounded), other ready actions are collected and applied
  afterwards by `run_action`. That is the spec's FIFO drain, with answers coming back as messages.
- Answers: `window::open(settings) -> (Id, Task<Id>)` (`runtime/src/window.rs:260`) returns the
  **id now** and the completion as a message later. The spec's `on_popup(kind, Opened | Refused)`
  is the same idea; the id-now part is worth copying (see below).

## 7. Comparison with the spec

### What the spec gets right (confirmed by the sources)

- **A narrow context of disjoint borrows** (Alacritty's `ActionContext` is exactly this, built per
  event, zero cost). The regrouped `App` (`shared`, `f`, `bar`, `popup`) is how Alacritty makes it
  compile.
- **FIFO, effects raised during the drain join the tail, only the outermost level drains**: GPUI's
  `pending_updates == 1` and iced's message loop. The spec's `draining` flag is the same guard.
- **Deferral where the borrow forces it**: the popup host holding the body is Helix's compositor
  holding the component. Deferring popup/overlay changes is the established answer.
- **Data effects, not closures**: Helix (`Box<dyn FnOnce>`), GPUI (`Defer`) and Bevy
  (`queue(closure)`) all pay for closures with an allocation and with tests that cannot compare
  effects. The spec's `PartialEq` effects are better for alpheus's tests.
- **Timers as a closed enum** (Alacritty `Topic`), **one closed event enum per source with one
  router** (rust-analyzer `Event`).
- **Answers as events**, not return values (iced `Task<Id>`, Helix job callbacks).

### What the spec gets wrong or leaves out

1. **Views: "taken once at entry" is ambiguous inside the drain.** Handlers are also called *from*
   the drain (popup `flush`/`closed`, `on_popup`, `on_notice`). If `Views` were built once per
   routed event, those hooks would see the world before the earlier effects of the same drain
   (e.g. "quick shown" after the quick panel was closed). GPUI's reads are always current; Bevy's
   queries see pre-command state only within one system. Fix: **`Views` is built for each handler
   call, including each call the drain makes**, never held across effects; state it as an
   invariant and test it (close then a hook that reads `views.popup` sees `None`).
2. **No coalescing except `Bar(Redraw)`.** GPUI deduplicates `Notify` per entity per cycle.
   Idempotent effects (`Popup(Repaint(kind))`, `Quick(Refresh)`, `Launcher(Redraw)`, `Bar(Redraw)`)
   should be **marked idempotent and deduplicated at push** with a small bitset in `Effects`
   (8 bytes, no allocation). This is a lightness gain: two repaints of the same popup in one drain
   become one.
3. **No stale-target rule.** Bevy writes it down: the target may be gone when the effect applies.
   For us: `Repaint(kind)` of a popup closed earlier in the same drain, `Launcher(Close)` when it is
   not open, `Keyboard(Release(owner))` for an owner that does not hold it. Rule: **an applier whose
   target is absent does nothing, silently, and a test per applier pins it**.
4. **The overflow policy drops effects.** After 64, "the rest dropped" could drop a
   `Keyboard(Release)` or an `Overlay(Close)` and leave a grab or a surface behind. GPUI and iced
   have no bound at all. Better: `debug_assert!` (so a self-feeding loop fails every test that hits
   it) and, in release, log the fixed word and **keep applying only release/close effects** before
   clearing. Or justify the drop with an argument that no release can be in the tail.
5. **"An applier never calls a handler" is stricter than needed, and the stated reason is not the
   real one.** GPUI calls observers from its flush safely. What makes it safe is (a) only depth 0
   drains and (b) a handler cannot hold a sibling. Both are already in the spec (`draining`, R9).
   Rewriting the rule as "**handlers run from the drain are ordinary handlers: they get a fresh
   `Ctx` and their effects join the tail**" removes the need to call the popup close a special
   exception, and covers `on_popup` and `on_notice`, which the drain also delivers.
6. **The popup open answer could carry an id now.** iced's `window::open` returns the `Id`
   synchronously. Giving the opener a token (`PopupToken`, a counter) at emit time, and echoing it
   in `on_popup(token, Opened | Refused)`, lets the owner ignore a stale answer after a fast
   quick-to-quick replace (a refused or replaced open answering late). The spec's `kind` alone
   cannot tell two opens of the same kind apart.
7. **Deferred drops are not tied to the existing rule.** GPUI releases dropped entities between
   effects. The spec's atomic close drops the popup surface inside the drain, which runs inside a
   Wayland dispatch. It should say the dropped Wayland objects go through `retired/` (the existing
   invariant `a_released_keyboard_is_retired_then_dropped_after_the_dispatch`), not dropped inline.
8. **Immediate effects are a real alternative for sinks without callbacks.** Alacritty and Helix
   (for `Editor`) apply most effects immediately through context methods, tested with a mock
   context. In the spec, `Notice`, `Hook`, `Tray(Mpris)` and `Bar(Set)` never run a feature's code
   when applied, so they cannot cause an ordering problem. The spec may keep them queued for one
   uniform rule and `assert_eq!` tests; it should say that this is the reason, so a later reader
   does not "optimise" them into direct calls inconsistently. (No change recommended; a sentence.)
9. **Boundaries by ratchet where a crate would be a compile error.** rust-analyzer and Helix draw
   their boundaries as crates; matklad's point is that boundaries "have measure zero" unless the
   build checks them. R2 (no `App` in a migrated feature) and R9 (`Features` not named in a
   feature) are text scans that a crate split makes impossible to break: **once every feature is in
   `MIGRATED`, move `features/` plus `Ctx`, `Effect`, `Views`, `Mail` into a crate
   (`alpheus-features`) that the daemon depends on**; the features then cannot name `App`,
   `Features` or `crate::wayland`, and R2, R9 and part of R3 are deleted. Zero runtime cost; one more
   crate to compile (incremental builds of the daemon probably improve). It is an end state, not a
   step: features that own surfaces (captures, launcher, notes, osd, wallpaper) still need SCTK
   types, so that crate depends on `smithay-client-toolkit` or those surfaces stay in the daemon.
   Until then the ratchets are right; the spec should name the crate as their planned replacement.
10. **Invariants belong in `docs/ARCHITECTURE.md`, not only `docs/decisions.md`.** The spec writes
    rules into ratchets and decisions; the repository's own pattern (rust-analyzer's) is an
    "**Architecture invariant:**" line next to the module, naming its test. Proposed lines:
    "a feature never names `App` or `Features`"; "effects are applied only by `drain`, in FIFO
    order, at depth 0"; "every handler, including those the drain calls, gets a fresh `Ctx` and
    `Views`"; "an applier whose target is absent does nothing"; "Wayland objects dropped by an
    applier are retired".
11. **Tests: one `check` per feature, not the API in every test.** rust-analyzer's invariant "tests
    are data driven and do not test the API" fits the migration: the spec's example calls
    `shield.finish(&mut t.ctx(), ..)` directly; with ~25 features and a `Ctx` that will change
    shape during the batches, each feature should have one `check(events, expected_effects)` helper
    (the single place that builds `FakeCtx` and calls the handler), so a change to `Ctx` touches one
    function per feature, not every test.
12. **The prior-art section is from memory.** This note replaces it; GPUI and Helix (both closer to
    our problem than relm4 or cosmic) are missing from it, and GPUI's repository moved.

### What would cost lightness (rejected for alpheus)

- GPUI's entity map (type-erased `Box<dyn Any>` per entity, `HashMap` of observers, event arena,
  `Box<dyn FnOnce>` defers): allocations per entity and per effect; dynamic subscription lists.
- Helix's closure callbacks and tokio `Jobs`: one box per effect, an async runtime and threads.
- Bevy's scheduler and command buffers: a whole ECS.
- iced's `Task` streams and executor; rust-analyzer's snapshot-on-thread model (threads, `Arc`s).
- No cost: Alacritty's borrowed context, the `Topic`-style timer enum, rust-analyzer's post-event
  flags, GPUI's dedup (as a bitset, not a `HashSet`), the stale-target rule, the crate split
  (compile time only), the `check` helpers.
