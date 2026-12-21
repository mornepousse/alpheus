# Context and effects: implementation plan

> For agents: read `docs/superpowers/specs/2026-12-21-context-and-effects.md` first (root causes, design, ratchets R1 to R7). Steps use `- [ ]`. Commands run in `nix develop -c`.

**Goal:** `App` (crates/alpheus-daemon/src/wayland/mod.rs) falls from 431 methods (ca486475; about 404 once Task 25 lands), 36 fields and 144 free functions over `&App`/`&mut App` to at most 60 methods, 8 fields and at most 10 free functions. Each feature keeps its state and handlers, gets a `Ctx`, returns `Effect`s that one dispatcher applies. The causes are cured (spec, "Root causes"); the counts fall as a consequence.

**Branch:** work from `refactor/architecture-pass`, one worktree per batch in `.worktrees/fx-<batch>`, branch `refactor/fx-<batch>`. Batches run **in series** (they share `Features`, `Shared`, `shell/effects/`), except where a batch says otherwise.

**Constraints (from the pass, unchanged):** no behaviour, `bar.toml` key, log line, text, drawing or `.snap` change; no new dependency, thread, timer or poll; `docs/STYLE.md` rules (functions at most 60 lines, nesting at most 4, `mod.rs`, test placement, tight visibility); no new entry in any `ratchets/` list; a move is its own commit; English; commits end with the attribution trailers. Never touch the running daemon; fakes only (`FakeExecutor`), private buses in `#[ignore]` tests; headless only through `tests/common`.

## Where the pass's lots go

| Lot of the pass | Fate |
|---|---|
| 0 to 7, 9, P (done or independent) | Unchanged. Lot P (painting, launcher caches) continues in parallel; it touches painters, not handlers. |
| 8, Task 23 (popup as an object, done) | Stands: `Popups` is the host the `PopupFx` applier calls. |
| 8, Task 24 (launcher) | Integrated (ca486475). Its remainder is **Batch E**: launcher host 11 methods and its free functions, and the overlay `SelectClose::Replaced`/`Cancelled` calls at `launcher/surface/open.rs:44`, `notes/surface.rs:408`, `startup/stop.rs:34`. The capture close reasons are done (7452996c): not redone. |
| 8, Task 25 (notify, quick; `APP_METHODS` toward 404) | Being rebased, lands soon. **Batches F and G start from its notes** and do only what remains; no further method-moving for those two. |
| 10 (session bus), Task 29 | **Kept as is, first**, in Batch 0 (pin the behaviour). |
| 10, Tasks 30, 31 | **Folded** into Batch H: `Shared.bus` after tray, notify and media are migrated. |
| 11 (guides) | Kept last; grows (Task H4). |
| 12 (residue) | Kept; shrinks: each migration lowers the readability lists of the files it touches. |

## Measurement protocol (every batch ends with it)

A measurement task is its own agent (45 minutes, `nice -n 19`), after the batch's review and fix round, on pc-simu-vpn (check lock and leftovers first, `flock -o`, follow at 30 minutes).

1. Build base (the commit before the batch) and tip in two target directories, `--release`.
2. `cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1` on both, 3 runs each, the gestures table back to back. A burst past its SPIKE budget stops the batch; a budget is never raised to pass. A test that fails once is rerun alone three times with `--exact`.
3. `--test memory -- --include-ignored --test-threads=1`, 3 runs each: total PSS and anonymous memory. Rise past the base's spread stops the batch.
4. Wake-ups at rest (the `cpu` suite's settle rounds): must stay 0.
5. Stripped size of `alpheus-demon`, `alpheus`, `alpheus-launch`.
6. Writes `docs/measurements.md`, section "Context and effects, batch X", commit `docs(measurements): context and effects, batch X`. A figure not measured is not claimed.

Expected result of every batch: all within spread. The one thing to watch is the first batch that routes frequent events through the dispatcher (the pointer, the clock tick): Batch 0 measures an empty drain in the hot path to bound the cost before any feature uses it.

## Migration template (used by every feature task)

For a feature `X` whose files are `features/X/`:

- [ ] **M1, characterization first.** On the current `App`, list `X`'s entry points (its rows in `APP_METHODS_BY_FILE`, its free functions over `App`, its timers, its popup hooks, its mail). Add or confirm a test for each observable outcome (what it logs, notices, redraws, spawns, replies). They run against `App` and must be green before any move. A gap is filled now, in its own commit, `test(X): ...`.
- [ ] **M2, the `Ctx` handlers, one commit.** Move each method to `XApp` taking `&mut Ctx` (and `&PaintCtx` for rows). A call to another feature becomes `ctx.emit(Effect::..)`; a read of another feature's state becomes a `Views` field or a bar-model read; a timer takes a `Tick`. Where a needed effect or view does not exist, add it (the vocabulary ratchet R7 asks for a line in `docs/decisions.md`). Old `impl App` methods become one-line routers or disappear. Tests of M1 still pass through `App`.
- [ ] **M3, ports to the fake.** Port the M1 tests that need no `App` to `FakeCtx`: assert the returned and emitted effects, the timers asked, the executor calls. Keep a few `App`-level tests for the router.
- [ ] **M4, the ratchet.** Add `X` to `MIGRATED` (R2, R3), lower its rows in `APP_METHODS_BY_FILE` to 0 and remove them, lower `APP_METHODS`, `APP_FREE_FNS`, `APP_FIELDS` as they fall, remove stale `feature_pairs`.
- [ ] **M5, mutations that prove it bites.** Each feature task names its own. Always, at least: (a) drop the `ctx.emit` of the main effect: the fake-ctx test goes red; (b) re-add an `impl App` in `X`'s folder: R2 goes red; (c) swap two emits of an ordered pair: the ordering test goes red. Restore after each.
- [ ] **M6, gates.** `cargo test -q -p alpheus-daemon` (targeted first, the workspace once), clippy `-D warnings`, `fmt --check` on touched files, `RUSTDOCFLAGS="-D warnings" cargo doc`, the feature's guardrails, the headless suite for batches that touch a surface.

Commit order per feature: tests, handlers, ports, ratchet. Subject `refactor(X): ...`.

---

## Batch 0: foundations (Tasks K0 to K5), then the pilot

Implementer: one agent for K0 to K4 (about 300k, split in two agents if it passes 250k at K3), then the pilot agent. K5 is measured after the pilot. Worktree `.worktrees/fx-0`.

### Task K0: inventory as a test, prior art, Lot 10's pin

**Files:** Create `crates/alpheus-daemon/tests/ratchets/effects.rs` (module in `tests/ratchets.rs`); Modify `docs/decisions.md`.

- [ ] **Step 1: Test first.** The Root-causes figures as a test with a parser (unit tests for a brace-grouped `use`, a path in a comment, a `#[cfg(test)]` module): cross-feature App calls (294), `body_mut()` sites that edit a body the caller does not own (3 of 34), calls into the popup (73) and notify (43), `popup.body_mut()` outside the host (18), `*_is_open` callers. Lock today's figures; they only fall. (`APP_FREE_FNS`, 144, already exists in `tests/ratchets/app_free_fns*.rs`.) Red check: add a cross-feature call: the counter fails. ironbar's context type is `WidgetContext` (checked on master, `src/modules/mod.rs`); the spec says so.
- [ ] **Step 2: Prior art.** Open each URL of the spec, correct the spec in place where a claim was wrong (they were written from memory), add one `docs/decisions.md` entry "Context and effects" (the design in ten lines, the alternatives rejected). **Commit** `docs(decisions): context and effects`.
- [ ] **Step 3: Lot 10, Task 29** exactly as the pass's plan says (pin the session-bus behaviour in `tests/tray_private_bus.rs`: tray on, tray off, tray bus closed then a client asked for: no new connection). Mutation: swap `OnTray` and `OnLink` in `link::host`: red. Private-bus suites listed in the notes. **Commit** `test(session): the bus's routing pinned before it moves`.

### Task K1: the ratchets, before the code

**Files:** `tests/ratchets/effects.rs`, `tests/ratchets/effects_lists.rs`.

- [ ] **Step 1:** Write R2 to R9 of the spec (R1 is the existing `APP_METHODS`/`APP_FREE_FNS` pair, 431 and 144: reused, no second counter) with empty `MIGRATED`, `APP_FIELDS` 36, the forwarder count R8 (counts `// forwards:` arms; limit falls to 0 by Batch H), `Features` named outside `wayland/`, `startup/`, `shell/` (R9), the listed `Bar` fields read through `Views`, the router and glue length rule, `Ctx` field cap 8, `Views` cap 16, the vocabulary caps. R2 to R7 pass trivially now (nothing migrated, `shell/effects/` absent): write each with parser unit tests that **fail** on a planted violation in a string fixture. Run: green on the tree, red on fixtures.
- [ ] **Step 2:** Mutation: temporarily put `impl App` in a folder listed in a test fixture `MIGRATED`; R2 red. Add `Effect` variant over the cap; R7 red.
- [ ] **Commit** `test(ratchets): the guards against App growing back`.

### Task K2: `App` regrouped (a move)

**Files:** `wayland/mod.rs` and every file that names `self.fonts`, `self.roles`, `self.exec`, `self.mail`, `self.loop_handle`, `self.qh`, `self.theme`, `self.dirty`; the `PaintCtx::split`/`BubbleCtx::split` callers.

- [ ] **Step 1:** Mechanical, its own commits: (a) `Shared { exec, mail, loop_handle, qh, roles, theme, fonts, dirty }` and `self.x` becomes `self.shared.x`; (b) `Features { ... }` takes the 25 feature objects (`self.shield` becomes `self.f.shield`); (c) the Wayland protocol fields into `Sctk` only if the diff stays reviewable, otherwise left for Batch H. No logic change, no snapshot change. Ratchet R4 (the allowed field list) is switched on in (b).
- [ ] **Step 2:** Whole-frame checksums of the pass (flat bar, island bar, boxed panel) unchanged; `cargo test --workspace`. Mutation: none (moves); R4 red if a field is added to `App`.
- [ ] **Commits** `refactor(app): the services in one object`, `refactor(app): the features in one object`.

### Task K3: `Ctx`, `Views`, `Effect`, the dispatcher

**Files:** Create `src/shell/effects/mod.rs`, `ctx.rs`, `views.rs`, `effect.rs`, `apply.rs`, `tick.rs`, `tests.rs`; Modify `startup/mod.rs` (the routers), `wayland/mod.rs`, `src/shell/mod.rs`. `Incoming` and `NoticeOwner` move from `features/notify` to `shell/effects/notice.rs` (data only; a move commit first).

- [ ] **Step 1: Tests first** (`shell/effects/tests.rs`, over a fake applier trait used only in tests): FIFO order; consecutive redraws collapse; an applier that pushes effects has them applied after the queue's current tail, never inside; a self-feeding effect stops at 64 with the fixed log word and an empty queue; `size_of::<Effect>() <= 48`; the buffer's capacity is kept after a drain (`capacity()` unchanged, no realloc after warm-up). Red: the module does not exist.
- [ ] **Step 2:** Implement `Effect` with its first variants only: `Bar(Redraw)`, `Notice(Box<Incoming>)`, `Popup(Close | Repaint)`, `Quick(Refresh)`, `Hook(HookEvent)`. **Appliers forward to the existing `App` methods** (`notifications`, `popup_close`, `popup_paint`, `quick_refresh`, `hooks_fire`): no sink migrates here. `Ctx::new(&mut Shared, Views)`, `Views` with `popup`, `quick_shown`, `launcher_open`, `notes_open`, `bar`. `Tick` and `on_tick`. `Timers` (real or recording) and `ctx.arm(&mut DeadlineTimer, Option<Instant>, Tick)` over the existing `DeadlineTimer::sync_opt` (alpheus-surface/src/deadline.rs:63) with a per-`Tick` fn pointer from one `static` table in the daemon; **no change in `alpheus-surface`, no `Tick` there**. R6 forbids new `App::*_tick` registrations. `Shared.draining` re-entrancy flag: a nested `drain()` is a no-op (test: a fake applier calls `drain`, one pass). Each applier arm is a forwarder marked `// forwards:` (R8) or at most 5 lines.
- [ ] **Step 3:** `drain()` and the routers `on_mail`, `on_tick` (the first two) in `startup/`; an `App` test that a mail carrying an effect applies it. Mutations: apply LIFO (FIFO test red); remove the 64 bound (self-feed test hangs: run it with a 5 s timeout, red); a clone of `Vec` per drain (capacity test red); drop the `draining` check (the nested-drain test red).
- [ ] **Commit** `feat(effects): the context, the effects and the dispatcher`.

### Task K4: `FakeCtx`, the testing kit

**Files:** Create `src/shell/effects/testing.rs` (`#[cfg(any(test, feature = "testing"))]`).

- [ ] **Step 1:** `FakeCtx` with `FakeExecutor`, a dummy `channel::Sender<Mail>` and its receiver, a recording `Timers` (`armed()`), a fixed `now`, `with_view(..)`, `effects()`, `ctx()`. Test it with a toy handler: emits, arms, reads a view. Mutation: `effects()` returns `Vec::new()`: the toy test red.
- [ ] **Commit** `test(effects): a fake context for handlers`.

### Task K5: cost of the foundations (runs after the pilot's P5, so it can measure a real effect path)

- [ ] **Step 1:** Measurement protocol, tip = end of P5. Focus: the pointer motion and clock-tick gestures with an empty `drain()`, **and the shield toggle through its real effect path** (handler, `Effect::Notice`, `Effect::Quick`, `Effect::Bar` redraw) against its pre-pilot cost. A rise past the spread stops the batch and the cost is written for the owner. **Commit** `docs(measurements): context and effects, foundations`.

### Task P (pilot): shield

**Why shield.** 21 `App` methods (`features/shield/app/mod.rs`) and every hard case but the popup (covered by the P6 spike, so the gate tests both) in a feature small enough to review in one sitting: mail from a worker thread (`ShieldMail`), a deadline timer (`shield_tick`), the executor, a socket verb that keeps a `Conn` (`shield_verb`), notices with a click (`shield_notice`), edits of the quick panel's body by a foreign feature (4 `popup.body_mut()` sites, 5 `quick_refresh`), the bar model (`bar.shield`), the `auto` feature (`tell_auto`) and `hooks`. It has its own test files (`shield/app/tests.rs`, `tests/guardrails_shield.rs`). Timer is the other candidate: it adds the `PopupOps` hooks and notice clicks but at 23 methods with 9 notify calls it is the **second** feature (Batch A, first task), because the pilot should prove the contexts and effects before the popup row changes shape.

**Files:** `features/shield/app/*`, `features/quick/` (a `ShieldNote` receiver for the panel), `shell/effects/` (new variants: `Quick(ShieldListed | AllowDone)`, `Auto(ShieldMoved)` if auto is not yet migrated, otherwise a forward), `startup/` routers (`on_mail` arm), `tests/ratchets/effects_lists.rs`.

- [ ] **P1:** M1 on shield: the existing tests plus any gap (`shield_finish` for each `Finish`, `shield_verb` waiting/answering, `shield_tick` rescheduling, `tell_auto`). Green on `App`.
- [ ] **P2:** M2: `ShieldApp::{start, readable, finish, mail, tick, verb, ask, before_panel, panel_sync, publish}` with `&mut Ctx`. The quick panel's edit becomes `Effect::Quick(QuickFx::ShieldListed(..))` applied by a new `QuickApp::shield_note` (quick keeps its body; quick's code gets a method, not an `impl App`). `quick_shown()` becomes `ctx.view.quick_shown`. `shield_notice` becomes `ctx.emit(Effect::Notice(incoming(..)))`. The deadline timer arms `Tick::Shield`.
- [ ] **P3:** M3: port the finish/verb/tick tests to `FakeCtx`; one example: `a_failed_switch_notices_and_tells_auto` (spec, "Testing").
- [ ] **P4:** M4, M5 with these mutations: (a) `Finish::Allowed` does not retain-remove the id: the fake test "the allowed device is not offered twice" red; (b) `shield_before_panel` emits `Refresh` before the listing: the order test red; (c) the timer arms the wrong `Tick`: the tick routing test red.
- [ ] **P5:** Measurement of the pilot (shield gestures: toggle, list, panel open). **Commit** `docs(measurements): context and effects, shield pilot`.
- [ ] **P6: the popup spike, real code.** The hard part, before the owner's go. In `Popups` and the dispatcher, for the **quick panel only** (its state moves into `QuickApp`; the host keeps surface and kind for it): (a) `PopupFx::Open { kind, anchor, cells, input, body: Box<PopupBody> }` applied by `Popups::open`, which queues `on_popup(Quick, Opened | Refused)`; (b) `QuickApp::on_popup` emits `Repaint(Quick)` and the log line on `Opened`, nothing on `Refused`; (c) the atomic close (flush, drop, closed inline, effects to the tail) and the **replace**: quick opened while quick is open (flush/closed of the old state run, new opens), and quick opened while another kind is open (the other owner's hooks run in order); (d) the shield effects of P2 reach the panel through this path. Tests first, against the old `popup_open`/`popup_close` (characterization), then ported to `FakeCtx` and a fake host. Mutations: `closed` before the drop: red; `flush` after: red; the answer posted before the body is installed: red (`Opened` seen with no body); a refused open still repaints: red. If the spike shows the design does not hold, the gate reports it with the figures instead of a go. **Commit** `refactor(popup): open answers by event, close is one step`.
- [ ] **Gate:** the orchestrator stops and reports to the owner (spec, question 1). Contents: (1) the shield figures: `APP_METHODS` 431 minus its 21, `APP_FREE_FNS` minus shield's share, the diff of shield's handlers against the old; (2) the **popup spike** (P6): the open's answer event, the quick-to-quick and quick-to-other replace, the atomic close, with the tests and their mutations; (3) the shield toggle's real effect path measured (K5), the empty drain measured; (4) the count of forwarding appliers (R8) and the effect vocabulary count; (5) anything in the design that bent. The owner says go or no-go for Batches A to H.

Pilot cost: K0 to K4 about 300k (implementer), P with the spike about 280k, a reviewer 120k, K5 and P5 measurements 60k each.

---

## Batch A: the popup host for real, then the module popups (timer, power, privacy, resources, calendar)

Worktree `.worktrees/fx-a`. The host's applier is real **here**, not in Batch G: open, close, paint, keyboard. Five features at 23 + 12 + 9 + 8 + 4 = 56 methods, the five of the eight `POPUPS` rows that are leaves. Hard cases: each feature takes its panel state out of `PopupBody` into its own object (cause 1); the `static POPUPS` table goes for a `match kind` router.

### Task A1: the host's appliers, and the `match kind` router

- [ ] **Step 1: Tests first** (`shell/popup/tests.rs`, extending P6's): close flushes with the state still readable, then drops, then `closed`; `closed`'s effects apply after the close's; `Dismissed` sets the closed-by-done memory; a `Replaced` close does not end a menu; replace with the same kind and with another kind; the keyboard is acquired and released in pairs (`Effect::Keyboard`), including on a replace; key repeat arrives as an event. Run against the current code first (green), then they drive the change.
- [ ] **Step 2:** `Popups::open`, `close`, `paint` and the keyboard acquire/release are applied by the dispatcher (`PopupFx`, `KeyFx`): the 34 `popup_close`, 18 `popup_paint`, 9 `popup_open` and 6 `keyboard_release` callers in migrated features emit effects; callers in not-yet-migrated features keep calling thin `App` methods that push the same effect and drain (each marked `// forwards:`, counted by R8). `static POPUPS` becomes the `match kind` router in `shell/popup/` (8 arms per hook); the three kinds whose state is still in the host (media, notify panel, quick before Batch G) have arms that forward to the old methods (`// forwards:`). Mutation: call `closed` before the body is dropped: red; `flush` after: red; replace skips the old `closed`: red.
- [ ] **Commit** `refactor(popup): the host applies its own effects`.

### Tasks A2 to A6: timer, power, privacy, resources, calendar

Each by the template, plus: the feature's panel state moves into its object (`TimerApp`, `PowerApp`, ...), `PopupBody::<Kind>` is deleted, its `OPS` row becomes arms in the router (no `Features` named in the feature, R9).

- [ ] **A2 timer** (23 methods; notify 9, popup 5, quick 2; the shutdown flow with a command, a clock-jump check, two deadlines): `Tick::Timer`, `Tick::Shutdown`; `timer_chip`, `warning_clicked` become `NoticeOwner::Timer` clicks. Mutations: the shutdown step runs before the warning: ordering test red; `timer_check_clock` ignoring a jump: red.
- [ ] **A3 power** (12; popup 7): `power_closed`, `power_spawn` are pinned by name in `guardrails.rs`/`guardrails_power.rs`: update those guards to name the new methods, never loosen them. Mutation: the 3 s confirm timer does not disarm on close: red.
- [ ] **A4 privacy and camera** (9; popup 6): the off-delay timer `Tick::Privacy`. Mutation: the delay ignores the popup being open: red.
- [ ] **A5 resources** (8) and **A6 calendar** (4): one commit each; calendar proves a row with no hooks.
- [ ] **A7: measurement**, protocol, plus the timer's and the power menu's gestures, and the popup open/close/replace gestures (the opening of any popup now takes the effect path).

Expected `APP_METHODS` after A: about 431 - 21 - 56 = 354 (404-based after Task 25: about 330). Agents: A1 + A2 for one implementer (about 220k), A3 to A6 for a second (about 180k): each under 250k.

## Batch B: the quiet features (battery, auto, hooks, portal, failed, config_errors, dnd, displays, clipboard)

Worktree `.worktrees/fx-b`. No popup, mostly notices, hooks and the executor; 2 + 2 + 8 + 1 + 8 + 1 + 8 + 8 + 15 = 53 methods. They are the biggest **callers of the notify sink** and of `hooks`; hooks and dnd become effect receivers (`Effect::Hook`, `Effect::Dnd`) so they are first.

- [ ] **B1 hooks** (8): `HooksApp` receives `Effect::Hook`; its trigger becomes a receiver, not `app.hooks_fire`. Mutation: a hook fired twice for one effect: red.
- [ ] **B2 dnd** (8; `dnd_apply`, timer `Tick::Dnd`): `Effect::Dnd(Set | Toggle)`; the 4 `set_dnd` callers change to emit. Mutation: a timed DND does not restore: red.
- [ ] **B3 battery, auto, portal, config_errors** (6): `auto_run(orders)` becomes `Effect::Auto(Orders)` or a direct `AutoApp` call inside `Features` where the caller is already in the router; no notify import (R3).
- [ ] **B4 failed** (8; `link` calls 4: left as forwards until Batch H) and **B5 displays** (8), **B6 clipboard** (15; launcher 2, data-device, `seat`): clipboard needs the seat and the data-device manager: they are Wayland protocol objects, so the handler gets them by the **protocol request** `SurfaceFx`/`WaylandFx::DataSelection(..)`; first confirm whether the 6 Wayland touches fit a `SeatView` in `Views` (read) plus one effect (write). If not, stop: this is a design question for the owner (a `Ctx.wl` capability), not a quiet choice.
- [ ] **B7: measurement.** Notice paths and the clipboard's gestures; wake-ups at rest.

Expected `APP_METHODS` about 320. Cost: about 200k + 100k + 60k.

## Batch C: overlays and surfaces (osd, wallpaper, notes; then captures, two agents)

Worktree `.worktrees/fx-c`. Surface features: configure/closed/frame events through `on_surface`. 6 + 18 + 20 + 57 = 101 methods. The heaviest on Wayland (captures: wl 19, wallpaper: wl 12, notes: wl 8).

- [ ] **C1: the surface seam.** `SurfaceEvent { Configure, Closed, Frame, PointerEnter, PointerLeave, ... }` and `on_surface(SurfaceId, SurfaceEvent)` on `App`; the SCTK glue in `wayland/layer.rs`, `outputs.rs`, `pointer.rs` shrinks to translate and call it (R6: bodies at most 15 lines). The owner of a surface is found by a closed `SurfaceId` enum (one arm per overlay). Tests: a fake router feeds each event and asserts the owner got it (one test per arm). Mutation: route `Closed` to the wrong owner: red. **Closes the Task 23 residue:** the capture close reasons become `SelectSurface::closes_on` (the pass's Lot 8 note).
- [ ] **C2 osd** (6), **C3 wallpaper** (18; its decode thread and `WallpaperMail`; mutation: a stale decode generation adopted: red), **C4 notes** (20; paste through the data-device; the save timer `Tick::Notes`; the notes' keyboard ownership: `Effect::Keyboard(Acquire(Owner::Notes))`), **C5 captures** (select 9, pick 13, capture 30 + 1: three objects, three batches of commits; `CaptureMail`; the close reasons; the privacy and launcher effects). C5 may take two implementers if it passes 200k: stop after the third object and hand over.
- [ ] **Split.** C-a (one implementer, about 230k): C1 (the surface seam, with I4's `Effect::Overlay(Open|Close)` ordered with the closes), C2, C3, C4. C-b (two implementers, about 230k each): C5 captures, the first takes `select_app` and `pick_app` (22 methods), the second `app.rs` and the capture flow (31); the review and the measurement follow the pair.
- [ ] **C6: measurement**, plus the headless captures suite (`screencopy_headless`) and `tests/memory` startup. Gestures: the capture, the picker, the wallpaper decode (loop thread 5 ms must not rise).

Expected `APP_METHODS` about 220. Cost: the largest batch, about 300k implementer, 130k reviewer, 70k measurement.

## Batch D: the tray, the menu and the media (tray, menu_app, bridge, hover, media)

Worktree `.worktrees/fx-d`. Needs the session bus as a client only; the bus stays where it is until Batch H. 9 + 5 + hover + 12 methods. `mpris_do` (9 calls) becomes `Effect::Tray(Mpris(Command))`; `tray_output` (4) an effect. The media popup's OPS row finishes its conversion (Batch A left forwards). The tooltip's `menu.tooltip_owner` pairing with the popup (set and cleared together) is pinned first by a test (M1), since it relies on order.

- [ ] **D1 media**, **D2 tray + bridge**, **D3 menu_app** (`recently_closed` moves out of `popup_close`), **D4 hover** (the timer `Tick::Hover`; `hover_apply` 4 callers), **D5 measurement** (the `startup_tray` suite and the media tick gesture).

Expected `APP_METHODS` about 190. Cost: about 180k + 90k + 50k.

## Batch E: the launcher's modes (tools, processes), the launcher host and Task 24's remainder

Worktree `.worktrees/fx-e`. Takes **Task 24's remainder** (Task 24 itself is integrated at ca486475): launcher host 11 methods and its free functions, the surface (`launcher/surface`), tools 23, processes 6. Today tools and processes are modes of the box (12 + 5 calls from the launcher, 7 + 2 back): two-way by nature. The overlay mutual exclusion at `launcher/surface/open.rs:40-46` (close notes, `SelectClose::Replaced`, `PickClose::Replaced`, `popup_close(Launcher)`), `notes/surface.rs:408` and the shutdown's `SelectClose::Cancelled` at `startup/stop.rs:34` become ordered effects (`Overlay(Close(kind, reason))`, then `Overlay(Open(Launcher))`): the order the code shows is the order that happens.

- [ ] **E1: the mode seam.** `Mode` closed enum (Apps, Files, Tools, Processes, Windows, ...); the launcher routes a key or a result to `Mode`'s object by `match`; a mode answers with `LauncherFx` (Rows, Close, Run). Test: a fake mode and the launcher: key in, `LauncherFx` out, no `App`. Mutation: Tab routed to the previous mode: red. The pairs launcher–tools, launcher–processes leave `feature_pairs`.
- [ ] **E2 tools** (`ToolState`, `ToolChoices`, `ToolStatesDone` mail with generations; the question timer; mutation: a stale generation adopted: red), **E3 processes** (timer, signal seam), **E4 launcher host and surface** (`launcher_guarded` 8 callers become `shell::guard` plus an effect; `launcher_is_open` 18 callers in 8 files become `Views.launcher_open`; scan generations; the three overlay-closing sites above; mutation: open launcher before the closes: the order test red), **E5 measurement** (launcher open/close, query, tools menu, kill list; the Lot P figures must hold).

Expected `APP_METHODS` about 120 (about 100 after Task 25). Two implementers (E1 to E3, then E4), each under 250k; reviewer about 120k; measurement 60k.

## Batch F: the sinks 1: notify, dnd done, the bubbles and the panel

Worktree `.worktrees/fx-f`. Starts from Task 25's notes and does only what remains of notify. Notify 36 (+ bubbles surface 21 counted there) + panel 7. It receives `Effect::Notice` for real: the forward is replaced by `Notifier::post`. Hard cases: `notify_act` (11 callers) and the click back to a `NoticeOwner`; `BubbleCtx::split` folds into `PaintCtx`; the bubbles' surface events through `on_surface`; the notification D-Bus server stays on the bus (until H).

- [ ] **F1** the `NoticeOwner` click router `on_notice` with every owner of Batches A to E already in it (a test per owner). **F2** `Notifier` (post, close, act, expiry `Tick::Bubbles`) and the panel; **F3** bubbles surface; **F4** the forwards of Batches A to E removed (grep: no `App::notifications` left); **F5** measurement (a burst of 20 notices, the bubble expiry, the panel).

Expected `APP_METHODS` about 80. Cost: about 200k + 100k + 60k.

## Batch G: the sinks 2: quick (with Bluetooth)

Worktree `.worktrees/fx-g`, from Task 25's notes (it moved `bt_app` onto the Bluetooth part of `QuickApp` where it could; do only what remains). Quick (about 26 + `bt_app` 11 + `more` 1) takes its panel state fully out of the host (the spike of P6 already did the open path). `quick_refresh` (5 callers) and `ShieldNote` are already receivers. The popup host's appliers are **not** in this batch (Batch A); G removes the last `// forwards:` arms of the router for quick and notify. After this batch no `PopupBody` variant is left except menu and tooltip (owned by tray and hover in Batch D).

- [ ] **G1** what remains of bt, **G2** quick panel, **G3** the forwarders of the router for quick gone (R8 count down), **G4** measurement (the quick panel open, a toggle, Bluetooth connect with `FakeExecutor`, the popup repaint gestures: 25 to 45 % of any panel is painting, so a loss here is visible).

Expected `APP_METHODS` about 45 to 60 (routers and appliers). Cost: one implementer about 220k, reviewer 110k, measurement 60k.

## Batch H: the core, the session bus, the end

Worktree `.worktrees/fx-h`. Wayland leftovers (`wayland/`, `watch/`, `startup/`, `appearance`, `bar_pointer`, `link`), Lot 10's Tasks 30 and 31, the guides.

- [ ] **H1: the session bus as a handle** (Task 30 of the pass, now cheap): `SessionConn` in `Shared.bus`, the tray a client, `link.rs` gone, the four `match link::host` sites replaced by `ctx.bus.<client>()`. The `*_private_bus` suites and Task 29's pins pass at every commit; no second connection; no reconnection; same log lines. Mutation: open a second connection when the tray is off: the pin red.
- [ ] **H1b: the forwarders reach 0.** R8's count of `// forwards:` arms is 0 and its limit is set to 0: no halfway state is left. Every arm of `apply` is at most 5 lines.
- [ ] **H2: the leftovers.** `watch` and `appearance` handlers (`ThemeState` events through `on_watch`), `bar_pointer`, `wayland/pointer.rs`, `placing.rs`, `surfaces.rs`, `restore.rs` onto their objects (`Sctk`, `Outputs`), `startup` builders (the free functions over `App` that remain are listed, at most 10). `APP_FREE_FNS` at most 10, `APP_METHODS` at most 60, `APP_FIELDS` at most 8: the ratchets reach their final figures and the rows of `APP_METHODS_BY_FILE` are the routers' and appliers' files only.
- [ ] **H3: measurement of the whole**, base = `refactor/architecture-pass` before this plan (3091e477), tip = end of H2; cpu, memory, startup, wake-ups, size, `startup_tray`, headless suites, all `#[ignore]` suites through `tests/ignored.sh`.
- [ ] **H4: the guides** (replaces Lot 11's Task 32): `docs/ARCHITECTURE.md` ("Who may call whom" rewritten: a feature returns effects; the contexts; the routers; how to add a feature; the ratchets R1 to R7), `docs/STYLE.md`, `docs/tour.md` (one event walked through router, handler, effect, applier, read against the code), `docs/adding-a-module.md`, `AGENTS.md`, `CONTRIBUTING.md`, `docs/GLOSSARY.md` (Ctx, Views, Effect, Tick, router, applier), `CHANGELOG.md` (one line under "Internal"). **Commit** `docs: the layout with contexts and effects`.
- [ ] Then the whole-branch review, in its own session; the owner merges.

Cost: about 250k + 120k + 70k.

---

## Per-batch table

| Batch | Features | Methods today | `APP_METHODS` after (about, from 431) | Order reason |
|---|---|---|---|---|
| 0 + pilot + spike | foundations, shield, quick open/replace | 21 | 410 | prove the shape, including the popup |
| A | popup host appliers, timer, power, privacy, resources, calendar | 56 | 350 | the host real once, before its callers |
| B | hooks, dnd, battery, auto, portal, failed, config_errors, displays, clipboard | 53 | 300 | big callers of the sinks; hooks and dnd become receivers |
| C | osd, wallpaper, notes; captures (two agents) | about 105 | 200 | the surface events and the overlay effects |
| D | tray, menu, hover, media | about 30 | 170 | |
| E | tools, processes, launcher (Task 24's remainder) | about 55 | 115 | the modes seam |
| F | notify (after Task 25's notes) | about 40 | 75 | sink, after its callers speak effects |
| G | quick (after Task 25's notes) | about 40 | 50 | last sink |
| H | core, session bus, forwarders to 0, guides | about 30 | at most 60 (final) | |

(Estimates include the new routers and appliers, about 15 + 20 methods that did not exist; each batch writes its real figure. If Task 25 lands first, subtract its roughly 27 from the "today" column and from every later figure.)

## Tokens (honest, thousands)

Each batch is sized so no agent passes about 250k; a batch that does is split before it starts. Implementer (several agents count separately) + reviewer + measurement:

| Batch | Implementer | Reviewer | Measure | Total |
|---|---|---|---|---|
| 0 foundations (K0 to K4) | 300 | 80 | 50 (K5) | 430 |
| pilot + popup spike | 280 | 120 | 60 | 460 |
| A | 220 + 180 | 120 | 60 | 580 |
| B | 220 | 100 | 60 | 380 |
| C-a | 230 | 100 | 60 | 390 |
| C-b (captures) | 230 + 230 | 130 | 70 | 660 |
| D | 200 | 100 | 50 | 350 |
| E | 230 + 200 | 120 | 60 | 610 |
| F | 230 | 110 | 60 | 400 |
| G | 220 | 110 | 60 | 390 |
| H | 250 | 130 | 80 | 460 |
| **Subtotal** | | | | **5 110** |
| Whole-branch final review | | | | 300 |
| Orchestration (reports, fix rounds' reading, 12 sessions at about 60) | | | | 700 |
| Fix rounds (about 15 % of implementer tokens) | | | | 550 |
| **Total** | | | | **about 6 600** |

The first review's estimate was 4.5 to 5M; this plan counts the added popup work (Batch A), the captures split, the review fix rounds and the orchestration, and lands at about **6.6M tokens** (range 5.5 to 7.5M). The owner's stop after the pilot spends about 1.5M (foundations, pilot, spike, reviews, measurements) before the larger cost.

## Risks and what stops a batch

- A measurement past the spread or a burst past its budget: stop, write the figure, ask the owner.
- A feature that needs a context capability not in `Ctx` (clipboard's data device, captures' screencopy): stop and write the design for the owner; no `&mut App` in disguise.
- An `Effect` that needs a closure or a payload over 48 bytes: stop; boxing or owner-built is the answer, never a closure.
- A guardrail test that fails because a file moved: update its path, never loosen the check.
- The vocabulary past 12 top-level variants: stop; decide in `docs/decisions.md`.
- A forwarding applier (`// forwards:`) still present at Batch H: the batch is not done; there is no lasting halfway state.
- The pilot's spike (P6) showing that `Open` with its answer or the replace cannot be ordered: stop at the gate with the figures.
