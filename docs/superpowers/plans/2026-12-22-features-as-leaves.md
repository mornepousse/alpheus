# Features as leaves: implementation plan

> For agents: read `docs/superpowers/specs/2026-12-21-features-as-leaves.md` first (the leading rule, the four defects, the host, the registry, the invariants). This plan **replaces** the first plan of this file's history (old name `2026-12-22-context-and-effects.md`; its `Ctx`/`Effect` tasks K0 to K5 are gone). Steps use `- [ ]`. Commands run in `nix develop -c`.

**Goal:** features are leaf objects that never name `App` and never touch another feature's state; the root is wiring plus one refresh pass; the four defects are cured; at the end features live in their own crate and the invariants are written in `docs/ARCHITECTURE.md`, each naming its test. `APP_METHODS` (404), `APP_FREE_FNS` (143), `APP_FIELDS` (36) are **reported** in each batch's report, never targeted.

**Branch:** from `refactor/architecture-pass`, one worktree per batch `.worktrees/leaf-<batch>`, branch `refactor/leaf-<batch>`. Batches run in series (they share `shell/host/`, the root and the routers).

## Rules for this restructuring (the owner's, 2026-12-21)

1. **Test at the end of a batch, not at every step.** No per-commit `--exec`, no mutation proof per move, no headless or CPU run per task. At the end of a batch: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `fmt --check` on touched files, `RUSTDOCFLAGS="-D warnings" cargo doc`. The headless suite once per batch or two (`nice -n 19`). CPU and memory only at the **milestones** marked M below.
2. **Behaviour need not be identical.** The end architecture matters. Each batch's report lists every behaviour change (what, why, visible or not). The owner is asked only about a visible, doubtful one.
3. **New design logic is tested first** (the host, the registry, the service, the routing table): tests written before the code, mutations proved once at the batch end. A move of feature code is not re-proved.
4. A move or rename is its own commit. Commits end with the two trailers (`Co-Authored-By`, `Claude-Session`).
5. Never touch the user's session; fakes (`FakeExecutor`), private buses in `#[ignore]` tests, headless only through `tests/common`; `pgrep` afterwards. Never loosen a guardrail: update its path, not its check. No new dependency, thread, timer or poll. English.
6. Each agent stays under about 250k tokens. A task that will pass it is split before it starts.

## The leaf template (used by every leaf task from Batch R on)

For a feature `X`:

- [ ] **T1.** List `X`'s entry points (rows in `APP_METHODS_BY_FILE`, free functions over `App`, timers, popup hooks, mail, socket verbs) in the report.
- [ ] **T2.** Move state and logic to the leaf `XApp` with explicit arguments (`now`, `&dyn Executor`, `serving: bool`, `&Bar`, only what it reads). Each handler returns `X::Out`. A call to another feature becomes a variant of `Out`; a read of another feature's state becomes an argument the root passes. A bubble is `Out::Notice(Box<Incoming>)`, a popup `Out::Popup(PopupAsk)`; no other shared type.
- [ ] **T3.** The root maps `X::Out` in one `match` (arms at most five lines). `impl App` methods of `X` disappear, or stay as one-line routers while a caller is not yet migrated.
- [ ] **T4.** One `check(events, expected_out)` helper in `X`'s tests; port the tests that need no `App` to it; keep a few `App`-level tests for the router.
- [ ] **T5.** `X` joins the text ratchet `features_do_not_name_app` (removed when the crate exists); lower and delete its rows in `APP_METHODS_BY_FILE`; remove stale `PAIRS`.

---

## Pilot (alone): the popup and overlay host, with derived state and the surface registry

Worktree `.worktrees/leaf-p`. The pilot proves that the design's hardest part holds: ordered replace, answers by token, derived keyboard and repaint, one registry. It touches no feature's own logic beyond the **call shape** of its popup and overlay opens.

### Task P1 (implementer A, about 220k): the host, Wayland-free

**Files:** new `shell/host/{mod.rs,step.rs,tests.rs}`; `shell/popup/{mod.rs,open.rs,keyboard.rs}` (the old open and close become the applier of the host).

- [ ] **Tests first** (`shell/host/tests.rs`), against a fake surface applier with no Wayland: the `Op` driver over **every sequence of up to four ops** (`AskPopup(kind)`, `AskOverlay(kind)`, `Close(kind)`, `SurfaceGone`, `Refuse`, `Refresh`), asserting after each refresh: I2 at most one overlay, and no overlay with a grabbing popup; I3 keyboard iff an overlay or grabbing popup; I4 close order flush, drop, closed; I5 every ask answered exactly once; I6 closing a gone target is a no-op; I11 settles within `MAX_STEPS` (8). Plus named cases: `quick_over_quick_closes_the_old_one_first_and_answers_the_new_token`, `two_asks_in_one_pass_answer_the_first_superseded`, `a_refused_open_tears_nothing_down` (the old `popup_open` refused after closing; this is a bug the review found), `repaint_twice_paints_once`.
- [ ] **Code:** `Host`, `Step`, `Token`, `OpenAsk`, `Answer`, `next_step` (pure over facts and asks), `settled`. Keyboard acquire/release become the derived `Step::Keyboard`; `keyboard_wanted()` reads the host's facts.
- [ ] **The applier** `refresh_host` in the root, run from `main_loop` after `after_dispatch` (the spec, section 3). `flush_owner`, `closed_owner`, `deliver_answer` are one `match kind` each, calling the existing feature methods; the `static POPUPS` table of fn pointers goes (the `opened` and `refused` hooks are arms, not a table column).
- [ ] **Commit order:** `test(host): the sequences and the invariants`, `feat(host): the step machine`, `refactor(popup): the applier follows the host`.

### Task P2 (implementer B, about 220k): the callers and the surface registry

**Files:** `shell/registry.rs`; `wayland/{layer,outputs,pointer,seat}.rs`; the ten `popup_open` callers (calendar, media, notify panel, power, privacy, quick, resources, timer, tray menu); `features/launcher/surface/open.rs`, `features/notes/surface.rs`, `features/captures/*/open*.rs`, `startup/stop.rs`.

- [ ] **Registry, tests first** (`shell/registry/tests.rs`): `entries_follow_the_surfaces` (add, remove, gone surface), `find` of an unknown surface is `None`, a destroyed surface is removed in the step that retires it. Then the code, and the handlers of `wayland/layer.rs`, `outputs.rs`, `pointer.rs`, `seat.rs` become: translate to a `SurfaceEvent`, `registry.find`, one `match SurfaceId` (exhaustive; test `every_surface_id_has_an_arm`). The five "owns X?" chains and the `*_guarded` closures they feed go for each handler. Each surface owner registers at creation.
- [ ] **Callers:** the ten `popup_open(..) -> bool` callers call `host.ask_open` and keep the token; the code they ran after a `true` moves to the owner's `opened(token)` arm, the stale-token compare first; the `false` branch to `refused`. `popup_close`, `popup_paint` and `keyboard_release` callers call `ask_close`, `repaint`, and nothing (the keyboard is derived). The overlay openers (launcher, notes, select, pick) drop their "close the others" lines and call `ask_open(Overlay(kind))`; the `SelectClose::Replaced`/`Cancelled` sites at `launcher/surface/open.rs:44`, `notes/surface.rs:408`, `startup/stop.rs:34` become one `ask_close`.
- [ ] **Commit order:** `test(registry): ...`, `feat(registry): ...`, `refactor(wayland): handlers route by surface id`, `refactor(popup): open answers by event, the keyboard is derived`, `refactor(overlays): exclusivity is the host's`.

### Task P3 (the same implementer as P2 if tokens remain, else a third, about 80k): the end of the pilot

- [ ] **Gates at the end of the batch:** clippy, workspace tests, fmt, doc; **the headless suite once** (`nice -n 19`), `pgrep` after.
- [ ] **Mutations, once, proving the new tests bite** (each one temporary, restored): `next_step` yields `Open` before `Close` on a replace: red; `closed` before the drop: red; `flush` after the drop: red; a refused open still answers `Opened`: red; a superseded ask is not answered: red; the keyboard step omitted on a close: red; a surface not removed from the registry on destroy: red.
- [ ] **Docs, same batch:** `docs/ARCHITECTURE.md`: the host and registry paragraphs, invariants I2 to I7, I10, I11 each naming its test; fix disagreement 5 (the `shell/` line, the host's state is the host's by design). `docs/decisions.md`: "popups and overlays are asks answered by event" and "the keyboard, the repaint and the overlay exclusion are derived".
- [ ] **Report** the figures: `APP_METHODS`, `APP_FREE_FNS`, `APP_FIELDS` before and after; lines removed from the five `owns` chains; the number of `keyboard_acquire`/`release` call sites (6, now 0); behaviour changes.

### Milestone M1: measurement of the pilot (own agent, about 50k)

Protocol of `docs/measurements.md`: base and tip in two target directories on pc-simu-vpn (lock and leftovers checked first, `flock -o`), `cpu` suite 3 runs each (gestures table, SPIKE budgets, wake-ups at rest = 0), `memory` suite 3 runs each (total PSS, anonymous memory), stripped sizes of the three binaries. Commit `docs(measurements): leaf architecture, the pilot`. A figure past the spread stops the batch.

### STOP: the owner decides

The orchestrator stops and reports to the owner, in French: (1) what the pilot shows in the code (the `owns` chains gone, the sequence tests, the order of a replace); (2) the measured figures; (3) the behaviour changes list; (4) what bent in the design. **No later batch starts without the owner's go**, and the estimate below is revised from the pilot's real token count.

**Pilot cost:** P1 220k, P2 220k, P3 80k, review 100k, M1 50k, orchestration 40k: **about 700k** (range 550 to 850k).

**What the pilot buys, honestly:** nothing on screen, except that three latent hazards go (a refused open that had already closed the launcher; a stale answer after a fast quick-to-quick replace; a keyboard grab left by a missed release). What the owner sees in the code: eleven invariants with tests that check four thousand sequences, six handlers whose five-way "yours?" chain is one `match`, and the keyboard bound or released in one place.

---

## Batch N: the session bus owner and the notification service

Worktree `.worktrees/leaf-n`. Starts only after the owner's go. Two agents.

### Task N1 (about 220k): one `SessionBus` (the pass's Lot 10, Tasks 29 to 31)

- [ ] **Pin first** (Task 29, unchanged: private-bus `#[ignore]` tests for the tray and the link paths).
- [ ] **Code:** `SessionBus` owns the one connection (opened once, at the first client, never reconnected). Media, notifications, portal, failed are clients inside it; the tray becomes a client. `tray_output` and `link_output` collapse to one `bus_output` with one fan-out (the four `match link::host` sites go). One documented order for the fan-out, as a constant `BUS_ORDER` and a test against the table in `ARCHITECTURE.md`.
- [ ] Docs: disagreement 4 (the two owners). Invariant I8's bus half.

### Task N2 (about 230k): `NotifyService` with its own handle

- [ ] **Tests first:** `post` then `take_changed` is true once per pass (`one_sync_per_pass`); `held` follows the name; a click arrives as `NoticeClick { owner, id }` routed to the owner; a late click on a closed notice does nothing (exists, keep).
- [ ] **Code:** `features/notify/service.rs`. The 21 `notify_act` sites in 9 features change to `Out::Notice(Box<Incoming>)` or, for a feature not yet a leaf, one `self.notify.post(..)` line; the tail of `notify_act` (`bubbles_sync`, `panel_refresh`) is read once in `refresh`. `notifications()` has no caller outside the service and the root. `NoticeOwner` for the click-backs (timer, shield, failed).
- [ ] **Gates** at the end: clippy, tests, headless once, private-bus suites (`--test '*_private_bus'`). Mutations once: a notice posted twice syncs twice: red; a click routed to the wrong owner: red.
- [ ] Docs: I9. `decisions.md`: "a bubble is posted only through the service".
- [ ] **Milestone M2** (measurement, about 50k): as M1, with the notice gestures. Commit `docs(measurements): leaf architecture, the notification service`.

Cost: 220 + 230 + review 110 + M2 50 = **about 610k**. Buys: one bus owner (the daemon's two session-bus code paths become one), a notice posted by returning a value (the seven features no longer need the whole `App`); visible result: none, except a bubble and its panel refresh once per pass, not twice.

## Batch R: the routing table, and the feed leaves

Worktree `.worktrees/leaf-r`. One agent, about 220k.

- [ ] **Tests first:** `feed_order_is_the_documented_order` (a recording feeder; the order read from the table in `ARCHITECTURE.md`).
- [ ] `on_bar_message` becomes `route::bar_message` over `FEED_ORDER`, each arm calling a leaf and mapping its `Out` (the template T2/T3).
- [ ] Leaves: **battery** (the spec's before/after), **auto**, **portal**, **privacy** feed, **hooks**, **osd** feeds. Each has its `check`.
- [ ] Gates at the end; headless once. Docs: the routing table in `ARCHITECTURE.md`, I8.

Cost: 220 + review 60 = **about 280k**. Buys: the ordering that today hides in ten calls is one table, read by a test.

## Batch L1: the module popups (timer, power, resources, calendar, media)

One agent about 230k, then a second about 200k if the first reaches 220k at timer. Each panel's state leaves `PopupBody`; the `match kind` arm calls the leaf; `PopupBody::<Kind>` is deleted. Timer: `NoticeOwner::Timer`; timers arm through the leaf's `deadline()` read in `refresh` (decide here whether it costs; measure at M3). Guardrail files `guardrails_power.rs` and the like: update the names they pin, never the check. Cost with review: **about 450k**.

## Batch L2: the quiet features (dnd, displays, clipboard, failed, config_errors, shield, voice)

One agent about 230k + review 80k = **about 310k**. Shield is the first leaf that edits the quick panel: it returns `Out::QuickListed(..)`, which the root maps into the quick object (a call from the root, never from shield).

## Batch L3: overlays and surfaces

- **L3-a** (osd, wallpaper, notes; about 230k): each registers in the registry; the notes' paste through the data device, the save timer, the wallpaper's decode generation stay in their leaf.
- **L3-b** (captures: select, pick, capture; about 230k each, two agents; the first takes `select_app` and `pick_app`, the second `app.rs` and the capture flow): the close reasons are `SelectSurface::closes_on` (the Task 23 residue). Captures need SCTK and screencopy handles: they are passed as explicit arguments in a small `CaptureHandles` struct of the feature; if one needs more than the root can lend, stop and write the design for the owner.
- Review 130k, **milestone M3** (50k). Total **about 870k**.

## Batch L4: tray, menu, hover

One agent about 200k + review 70k = **about 270k**. The tray is a client of `SessionBus` (done in N1); its menu state leaves `App`; `menu.recently_closed` moves with it.

## Batch L5: launcher, tools, processes

Two agents, about 230k and 200k, review 110k = **about 540k**. The launcher's three loose `App` fields become one object (disagreement 2); tools and processes are modes the launcher routes by a small `Mode` enum, removing the two-way pairs without a trait object.

## Batch L6: quick and the notify panel (the last sinks)

Two agents about 230k each, review 120k, **milestone M4** (50k) = **about 630k**. They start from Task 25's notes (`APP_METHODS` 404). Quick's bluetooth and shield-listing arms are the last forwarders; the panel state of both leaves `PopupBody`, which is then deleted.

## Batch L7: the root, the guides, the invariants

One agent about 200k + review 80k = **about 280k**. `App` is regrouped (Wayland handles, `host`, `registry`, `notify`, `bus`, one object per feature); `draw/` created or dropped from the layout (disagreement 1); `PAIRS` and the text ratchets that the crate will replace marked for removal; `ARCHITECTURE.md` holds I1 to I11 with their tests; the guides (`docs/adding-a-module.md`, `docs/tour.md`) describe the leaf and `Out`. All five disagreements closed (list in the report).

## Batch Z: features in their own crate

Decision point at the start: an agent (about 60k) lists what a feature names outside `features/` (`Bar`, `Msg`, `Incoming`, `Boxed`, `crate::log`, the config) and what must move to a shared crate for features to stand alone. **The owner reads that list and decides the extent before the move.** Then one agent about 250k moves `features/` into `alpheus-features` (a move is its own commit, with SCTK as a dependency where a feature owns a surface); the text ratchets `features_do_not_name_app` and `PAIRS` are deleted (the compiler enforces I1). Review 100k, **milestone M5** (final measurement, 60k, with the stripped sizes and the incremental build time). Total **about 470k**.

## Final

Whole-branch review in its own session (about 300k); the owner merges. `CHANGELOG.md` and `docs/measurements.md` closed.

---

## Tokens (honest, thousands)

Implementer agents counted separately, each under about 250k; the owner's rule 1 (tests at batch end only) is already taken off the old figures, about a fifth.

| Step | Implementer | Review | Measure | Total |
|---|---|---|---|---|
| **Pilot** (P1, P2, P3, orchestration 40) | 560 | 100 | 50 | **700** |
| N (bus, service) | 450 | 110 | 50 | 610 |
| R (routing, feed leaves) | 220 | 60 | | 280 |
| L1 module popups | 400 | 50 | | 450 |
| L2 quiet features | 230 | 80 | | 310 |
| L3 overlays and captures | 690 | 130 | 50 | 870 |
| L4 tray, menu, hover | 200 | 70 | | 270 |
| L5 launcher, tools, processes | 430 | 110 | | 540 |
| L6 quick and notify panel | 460 | 120 | 50 | 630 |
| L7 root, guides, invariants | 200 | 80 | | 280 |
| Z crate split | 310 | 100 | 60 | 470 |
| **Subtotal** | | | | **5 410** |
| Whole-branch review | | | | 300 |
| Fix rounds (about 10 % of implementer tokens) | | | | 400 |
| Orchestration (11 sessions at about 50) | | | | 550 |
| **Total** | | | | **about 6 600** |

Range **5 to 7.5 million**. The pilot is about **0.7 million** (0.55 to 0.85). The first plan said 6.6M for a design the studies then rejected; this one lands in the same range because the crate split and the registry add what the lighter per-task testing removes. The honest read: the pilot is a tenth of the whole, and it tests the one decision that matters (the host and derived state), so the owner decides there, with a real figure, before the other nine tenths. If the pilot costs more than 0.85M, the estimate is multiplied by the same ratio and the owner told.

## What each step buys, visible result

| Step | In the code | On screen or in use |
|---|---|---|
| Pilot | Popup and overlay host as a tested state machine; one surface registry; keyboard and repaint derived | Three latent faults gone (refused open that closed the launcher, stale answer, grab left behind); otherwise nothing |
| N | One session-bus owner; a notice posted by returning a value | A bubble and the panel redraw once per pass |
| R | The bus-message order written and tested | Nothing |
| L1 to L6 | Features are leaves with `check` tests; `PopupBody` and `POPUPS` gone | Nothing; each leaf is testable alone; new features are cheaper to add |
| L7 | Root is wiring; invariants and five doc fixes | Nothing; the docs match the code |
| Z | The compiler enforces the boundary | Nothing; faster incremental builds are possible, measured |

Honest: none of this is visible to the user of the shell. It is paid for by maintainability and by the tests that catch the focus and replace bugs that were the daemon's past regressions.

## Risks and what stops a batch

- A measurement at a milestone past the spread or a burst past its budget: stop, write the figure, ask the owner. A budget is never raised to pass.
- The pilot's sequence tests finding a case the design cannot settle: stop at the gate with the case, never loosen a test.
- A feature that needs more from the root than a few explicit arguments (clipboard's data device, captures' screencopy): stop, write the design for the owner; no root-in-disguise struct.
- A shared ask type needed beyond `PopupAsk`, `Incoming`, `HookEvent`: a line in `docs/decisions.md` first.
- A guardrail test failing because a file moved: update its path, never loosen it.
- A behaviour change that is visible and doubtful: list it, ask the owner before the batch ends.
