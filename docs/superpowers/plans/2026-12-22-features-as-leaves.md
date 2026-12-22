# Features as leaves: implementation plan

> For agents: read `docs/superpowers/specs/2026-12-21-features-as-leaves.md` first (the leading rule, the four defects, the host, the surface lookup, the invariants). This plan **replaces** the first plan of this file's history (old name `2026-12-22-context-and-effects.md`; its `Ctx`/`Effect` tasks K0 to K5 are gone). Steps use `- [ ]`. Commands run in `nix develop -c`.

**Goal:** features are leaf objects that never name `App` and never touch another feature's state; the root is wiring plus one refresh pass; the four defects are cured; at the end a shrinking text ratchet keeps features off `App` outside their Wayland glue, and the invariants are written in `docs/ARCHITECTURE.md`, each naming its test. `APP_METHODS` (404), `APP_FREE_FNS` (143), `APP_FIELDS` (36) are **reported** in each batch's report, never targeted.

**Branch:** from `refactor/architecture-pass`, one worktree per batch `.worktrees/leaf-<batch>`, branch `refactor/leaf-<batch>`. Batches run in series (they share `shell/host/`, the root and the routers).

## Rules for this restructuring (the owner's, 2026-12-21)

1. **Test at the end of a batch, not at every step.** No per-commit `--exec`, no mutation proof per move, no headless or CPU run per task. At the end of a batch: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `fmt --check` on touched files, `RUSTDOCFLAGS="-D warnings" cargo doc`. The headless suite once per batch or two (`nice -n 19`). CPU and memory only at **two milestones**: the pilot (M1) and the end (M2).
2. **Behaviour need not be identical.** The end architecture matters. Each batch's report lists every behaviour change (what, why, visible or not). The owner is asked only about a visible, doubtful one.
3. **New design logic is tested first** (the host, the lookup, the service, the routing table): tests written before the code, mutations proved once at the batch end. A move of feature code is not re-proved.
4. A move or rename is its own commit. Commits end with the two trailers (`Co-Authored-By`, `Claude-Session`).
5. Never touch the user's session; fakes (`FakeExecutor`), private buses in `#[ignore]` tests, headless only through `tests/common`; `pgrep` afterwards. Never loosen a guardrail: update its path, not its check. No new dependency, thread, timer or poll. English.
6. Each agent stays under about 250k tokens. A task that will pass it is split before it starts.

## The leaf template (used by every leaf task from Batch N on)

For a feature `X`:

- [ ] **T1.** List `X`'s entry points (rows in `APP_METHODS_BY_FILE`, free functions over `App`, timers, popup hooks, mail, socket verbs) in the report.
- [ ] **T2.** (keep every call into the host under the existing `guarded` panic guard and the feature's fail path.) Move state and logic to the leaf `XApp` with explicit arguments (`now`, `&dyn Executor`, `serving: bool`, `&Bar`, only what it reads). Each handler returns `X::Out`. A call to another feature becomes a variant of `Out`; a read of another feature's state becomes an argument the root passes. A bubble is `Out::Notice(Box<Incoming>)`, a popup `Out::Popup(PopupAsk)`; no other shared type.
- [ ] **T3.** The root maps `X::Out` in one `match` (arms at most five lines). `impl App` methods of `X` disappear, or stay as one-line routers while a caller is not yet migrated.
- [ ] **T4.** One `check(events, expected_out)` helper in `X`'s tests; port the tests that need no `App` to it; keep a few `App`-level tests for the router.
- [ ] **T5.** `X` leaves the glue list of `features_name_app_only_in_glue` except for its Dispatch/QueueHandle files, and its count in `features_touch_no_foreign_state` goes to 0; lower and delete its rows in `APP_METHODS_BY_FILE`; remove stale `PAIRS`.

---

## Pilot (alone): the host, the keyboard request, quick, calendar, tooltip, the launcher

Worktree `.worktrees/leaf-p`. The pilot proves the design's hardest parts on a narrow slice: derived keyboard request, **prepare before close**, ordered replace, answers by event, the tooltip rule, and the launcher through a synchronous facade. It touches no other feature's own logic.

**In scope:** `shell/host/` (the step machine); the keyboard request (`Keyboard::set_wanted`, replacing the 16 acquire/release call sites, with `keep`, `defer` and compose untouched); the **quick** and **calendar** popups as asker and owner (open, answer, close); the **tooltip** (`wayland/pointer.rs`); the **launcher** as an overlay asked through the facade; the `match kind` arms for those; every owner call under its panic guard. **Out of scope** (batch B1): the other six module popups and the tray menu (they keep `popup_open`, now a `// facade:` over the host), notes, select, pick openers, the surface lookup.

### Task P1 (implementer A, about 200k): the host, Wayland-free

**Files:** new `shell/host/{mod.rs,step.rs,tests.rs}`; `shell/popup/{mod.rs,open.rs,keyboard.rs}`.

- [ ] **Tests first** (`shell/host/tests.rs`), with a fake applier and `Facts` (no Wayland): an `Op` driver over **every sequence of up to four ops**, ops parameterised by kind (`AskPopup(Module(Quick|Calendar) | Menu | Tooltip)`, `AskOverlay(Launcher|Notes|Select|Pick)`, `Close(target)`, `SurfaceGone`, `FailNextPrepare`, `FailNextOpen`, `Refresh`), asserting after each refresh: I2 (at most one overlay; a grabbing popup never with one; a tooltip refused, closing nothing, while the launcher or notes is open); I3's request (the keyboard request equals the facts); I4 close order flush, drop, closed; I5 every ask answered once with its body, and **a refused prepare closes nothing**; I6 closing a gone target is a no-op; I11 settles within `MAX_STEPS` (8). Named cases: `quick_over_quick_prepares_closes_the_old_then_opens`, `two_asks_in_one_pass_refuse_the_first_superseded_with_its_body`, `a_failed_open_after_the_close_answers_refused` (the one residual), `repaint_twice_paints_once`, `a_panicking_owner_closes_itself_only` (I8b).
- [ ] **Code:** `Host`, `Facts`, `Step`, `OpenAsk` (carrying its body), `Answer`, `next_step` (pure), `settled`. `Step::Prepare` runs the fallible parts of `popup_open` (xdg, bar surface, pool, positioner: `open.rs:103-126`) before any close. `Keyboard::set_wanted(bool)` calls `keep()`/`release(wanted)` as the old call sites did; `release_decision` and the launcher's kept keyboard stay as they are (`decisions.md`, "The launcher keeps its keyboard after a close").
- [ ] **The applier** `refresh_host` in the root, run from `main_loop` after `after_dispatch`; every owner call guarded (`launcher_guarded`, `notes_guarded`, `select_guarded`, `guarded`). The `match kind` arms for quick and calendar replace their `POPUPS` rows; the six other rows stay in the table until B1 (the table shrinks by two).
- [ ] **Commits:** `test(host): the sequences and the invariants`, `feat(host): the step machine`, `refactor(popup): the applier follows the host`.

### Task P2 (implementer B, about 180k): the pilot's callers

**Files:** `features/quick/app/mod.rs`, `features/calendar/app.rs`, `wayland/pointer.rs` (tooltip), `features/launcher/surface/open.rs`, `features/launcher/host/mod.rs` (`launcher_request`), the 16 keyboard call sites.

- [ ] Quick and calendar: `popup_open(..) -> bool` becomes `host.ask_open(OpenAsk::Popup{..})` with the body and cells built by the owner as today; the code after a `true` moves to `opened`, the `false` branch to `refused(body)`. Their `popup_close`, `popup_paint` calls become `ask_close` and `repaint`.
- [ ] Tooltip: asked as a tooltip kind; the launcher-or-notes refusal is the host's.
- [ ] Launcher: its opener drops the "close the others" lines (`open.rs:40-46`) and asks `Overlay(Launcher)` through the facade `ask_open_now` (ask, run `refresh_host`, return the result). **Prove early:** that `launcher_request`'s synchronous reply to a waiting socket client still works (the headless suite's launcher tests, run once), and write what the verbs need into the report. If it cannot, stop at the gate with the case.
- [ ] The 16 `keyboard_acquire`/`keyboard_release` call sites go; the keyboard is a request in the refresh. Callers outside the pilot (the six other popups, notes, select, pick) keep working through the facade.
- [ ] **Commits:** `refactor(popup): quick, calendar and tooltip ask the host`, `refactor(launcher): its open asks the host`, `refactor(keyboard): the request is derived`.

**Progress, pilot done (P1 to P3; review and M1 left).** `APP_METHODS` 404 to 416 (reported only: the applier and the facades live on `App` until B1), `APP_FREE_FNS` 143 to 141, `APP_FIELDS` 36 to 36; keyboard acquire/release call sites 16 to 4 (launcher_fail's release, update_keymap's release, the seat's capability retry, the applier's bind); `POPUPS` rows 8 to 6; two facades (`popup_open`, `ask_open_now`). The leading ratchets' first lists: I1a 342 lines naming `App` outside the glue in 73 files, 28 glue files (voice 47, launcher 55, quick 30 lines heaviest); I1b 107 accesses to another feature's object and 40 deep paths (the launcher 25 and 5, notify 15 and 7, tools 13 and 5, auto 13). All eight mutations went red; two (the real close's order) stayed green first and got a source-order pin.

**Fix round P4 (after the pilot's review).** Done: the overlays' pool before any close, guards on every owner call, ranked asks (tooltip last, withdrawn with its pointer, `quick_closed` unless a panel replaces a panel), the answer loop (three rounds), repaints and closes tagged by `PopupKind`, "keyboard lost", `Popups::prepared` released at the bound, `quick_closed` after a panicking flush, host/mod.rs split (refusal.rs, types.rs). Figures: `APP_METHODS` 416 to 413 (not the 404 asked), `APP_FREE_FNS` 141, I1a 342 lines in 73 files, I1b 107 accesses and 40 deep paths (unchanged). **Left for B1:** the five `module_*` arms (kinds.rs) and `quick_opened` stay on `App`: they call `App`-level owner methods (`calendar_toggle`, `quick_action`, `quick_bt_sync`, `shield_panel_sync`), which must move first; turning them into functions over `&mut App` would only move them to `APP_FREE_FNS`. The notepad's layer surface and a failing `create_popup` after the close remain the residual of Open. Mutations of this round: guard of Prepare, the tooltip rank, the answer loop's second round, the kind of a repaint, the release at the bound: all red.

**Ratchets hardened (after P4).** I1a counts occurrences of `App` and `wayland`, not lines (342 lines to 382 occurrences, 73 files; launcher 58, voice 52, quick 33); `app_is_never_renamed` (no alias, zero); I1b sees `let App { .. }` destructuring and names typed `App` (107 to 122 accesses: quick 7 to 17, notify 15 to 18, media 2 to 4; deep paths 40); `app_hands_out_no_feature_object` (accessors, zero). The new baselines are the ones to shrink in B1 onward. Open gaps: a receiver rebound by `let s = &mut *app;`, a parameter destructuring pattern, a free function returning a feature's object.

**B1a done (lookup and overlays; B1b left).** `wayland/surface_id.rs`: `SurfaceId`, `identify` (pure, tested) and `App::surface_id`; the chains of `scale_factor_changed`, `closed`, `configure`, `pointer_frame` and the keyboard's `leave` are one `match` each (layer.rs 193 to 184 lines with the restore comment untouched; pointer.rs 291 to 317 with `bar_event` split out; `wayland/small.rs` deleted, 91 lines). `App::index` became `bar_index` over the slice, `Surface::apply_configure` took the bar's configure. The notepad, the selector and the picker ask `OpenAsk::Overlay` after their pool; `notes_clear_the_way` and the other hand-written close chains are gone, and `an_overlay_makes_its_pool_before_it_closes_anything` covers the four overlays. Figures: `APP_METHODS` 413 (one in, `index` out), `APP_FREE_FNS` 141 to 136, I1a 382 to 381 occurrences in 73 files, I1b 122 accesses (unchanged) and 40 to 38 deep paths (the notepad's two into the launcher are gone). `tests/common/mod.rs` lost its fake NetworkManager to `network_manager.rs` (ceiling 2133 to 1791). Left for B1b: the six `module_*` arms and the tray menu, the `POPUPS` table, the calendar and quick answers, the facades; the overlays still open themselves after the host's answer (the pad's and the capture overlays' layer surfaces are the residual of Open, as the launcher's).

**B1b done (the six popups and the menu ask; the answers leave `App`).** The media, panel, power, privacy, resources and timer popups and the tray menu build `OpenAsk::popup` and are answered in `route_answers`, one `match` on what was asked (arms of at most 5 lines; the quick panel's is `QuickApp::opened` plus the root's calls; the calendar's handlers are functions over `Popups` and the host; the panel, power and resources logs are functions taking the popup). `POPUPS`, `PopupOps`, `no_hook`, `popup_open`, `module_key`, `module_pointer` and `module_flush` are gone (arms in `popup_key`, `popup_pointer`, `popup_close`); the five `*_shown` helpers moved to `Popups`; one facade is left, `ask_open_now`. Lightness: `settle` returns at once unless the host was woken (`Host::touch` by every ask and by the owners where a surface is installed or dropped), `#[cold]` on the toggles, `refresh`, `route_answers`, `popup_prepare` and `popup_show`. Figures: `APP_METHODS` 413 to 399 (not past the 404 asked), `APP_FREE_FNS` 136 to 135, I1a 381 to 375 occurrences in 72 files (eight files left the glue list: their only glue was a `QueueHandle<App>` parameter that nothing used), I1b unchanged (122 accesses, 38 deep paths), facades 2 to 1. Left on `App`: `module_toggle` and `module_closed` (they call owners that need the loop handle, the shield and the session bus), `route_answers`, the facade; the toggles, keys and pointers of the six popups are still `App` methods (B2 and later move them with their features). On pc-simu-vpn: the headless suite 405 of 405 on the tip (one fix found by it: a `--power` pressed twice at once, now debounced through `Host::is_asking`); startup PSS 11.25 MB base, 11.40 MB tip (+150 KB, against +260 to 350 KB at the pilot: about half taken back, the rest is code added to the binary; `docs/measurements.md`, "B1b"). Mutations of the new logic all red (the early-out, the calm, the ask's wake, the panel's mark in a refusal, the touch of `take`, the quick `opened` guard, which needed a test).

### Task P3 (about 60k): the end of the pilot

- [ ] **Gates at the end of the batch:** clippy, workspace tests, fmt, doc; the headless suite once (`nice -n 19`), `pgrep` after.
- [ ] **Mutations, once, proving the new tests bite** (each temporary, restored): `Close` yielded before `Prepare`: red; `closed` before the drop: red; `flush` after the drop: red; a refused open still answers `Opened`: red; a superseded ask unanswered: red; a tooltip closing the launcher: red; the keyboard request omitted on a close: red; an owner panic not guarded: red.
- [ ] **Docs, same batch:** `docs/ARCHITECTURE.md`: the host paragraph and invariants I2 to I6, I8b, I10, I11 each naming its test; I3 as written in the spec (with the launcher exception); fix disagreement 5. `docs/decisions.md`: "popups and overlays are asks answered in the same pass; the keyboard request, the repaint and the overlay exclusion are derived; Prepare runs before Close".
- [ ] **The two leading ratchets, with their first lists** (this task writes them): `features_name_app_only_in_glue` (I1a: files under `features/` naming `App`, `crate::wayland` or `QueueHandle<App>`, outside the Wayland-glue list) and `features_touch_no_foreign_state` (I1b: per feature, any `app.<other>.` or `self.<other>.` access to another feature's field, and any `crate::features::<other>::` path beyond its front door; only down, target 0). Both lists are measured from the code at the end of the pilot and recorded in the report; the glue list is what the pilot's report says stays glue.
- [ ] **Report** the figures: `APP_METHODS`, `APP_FREE_FNS`, `APP_FIELDS` before and after; keyboard call sites (16, now 0); `POPUPS` rows left (6); facades counted; the **open risks** (below) with what was found; behaviour changes.

### Milestone M1: measurement of the pilot (own agent, about 40k)

Protocol of `docs/measurements.md`: base and tip in two target directories on pc-simu-vpn (lock and leftovers first, `flock -o`); `cpu` suite 3 runs each (gestures, SPIKE budgets, wake-ups at rest 0; **Super+X reopen watched specially**, the launcher keeps its keyboard), `memory` suite 3 runs each (the launcher-keyboard test included), stripped sizes. Commit `docs(measurements): leaf architecture, the pilot`. A figure past the spread stops the batch.

### Open risks, proved early in the pilot

1. **Socket verbs need a synchronous open result** (`launcher_request` replies to a waiting client). P2 tests it first through the facade.
2. **Features that hold `Dispatch` impls** (displays' wlr, clipboard's data-control, auto's gamma, screencopy: 11 impls in 3 files, plus 37 files naming `QueueHandle<App>`). Not touched by the pilot; the pilot's report lists what stays glue, from which the ratchet's list is set.
3. **A panic in an owner call during the refresh** must close that owner only (I8b).
4. **`create_popup` failing after the close**: the old popup is gone and the ask is refused; same as today, now answered.

### STOP: the owner decides

The orchestrator stops and reports to the owner, in French: (1) what the pilot shows in the code; (2) the measured figures; (3) the behaviour changes; (4) the four risks and what was found; (5) what bent. **No later batch starts without the owner's go**; the estimate below is revised from the pilot's real token count.

**Pilot cost:** P1 200k, P2 180k, P3 60k, review 70k, M1 40k, orchestration 10k: **about 560k by agent ceilings, 400k expected** (range 0.35 to 0.6M).

**What the pilot buys, honestly:** nothing visible on screen. The refusal fault is already fixed in `popup_open` (it prepares before it closes), except a failing `create_popup`; what the pilot adds is that this order stops being a comment and becomes a tested rule, and that the keyboard is requested in one place (16 call sites gone) while keeping the launcher's kept keyboard. What the owner sees in the code: a Wayland-free host with invariants checked over about 40 000 op sequences, and one `match kind` replacing two rows of the fn-pointer table.

---

## Batch B1: the surface lookup and the remaining popups

Worktree `.worktrees/leaf-b1`; one agent, about 200k. Starts after the owner's go.

- [x] `surface_id(&WlSurface) -> Option<SurfaceId>` over the existing `owns*`; the handlers of `wayland/{layer,outputs,pointer,seat}.rs` become translate, lookup, one exhaustive `match`. Tests: `surface_id_agrees_with_owns`, `every_surface_id_has_an_arm` (B1a; `outputs.rs` and `seat.rs` hold no surface chain, the keyboard's `leave` did).
- [x] The six other module popups (media, notify panel, power, privacy, resources, timer) and the tray menu: ask and answer; their `POPUPS` rows become `match kind` arms; the table is deleted. Notes, select and pick open through the host (their "close the others" lines go) (done in B1a: the notepad, the selector and the picker).
- [ ] Facades down to the ones a socket verb needs. Gates at the end; headless once. Review shared with Batch N.

## Batch N: the session bus, the notification service, the routing table

Worktree `.worktrees/leaf-n`. Three tasks, three agents (or two), each under 250k; one review.

- [x] **N1 (about 180k): one `SessionBus`** (the pass's Lot 10, Tasks 29 to 31). Pin first (private-bus `#[ignore]` tests for the tray and link paths), then one owner, the tray a client, one `bus_output` with a commented `BUS_ORDER` constant (each position's reason from the code's comments, or "order kept as found, reason not recorded"; the two copies' order difference reported), and `bus::bus_order_is_the_documented_order`. Disagreement 4.

**N1 done (one session-bus owner).** `SessionConn` (`session_bus/conn.rs`; the wire type `bus::SessionBus` keeps its name, so the owner is not called `SessionBus`) owns the connection and the five clients; `router::Tray` is a client (it holds no connection, no flush, no deferred output); `link.rs` and `TrayApp`'s connection, timer and idle flags are gone, replaced by `BusApp` (`startup/bus/`: `open_bus`, one timer, one deferred and one ready claim) and one `bus_output` driven by `BUS_ORDER` (`startup/bus/order.rs`, 14 steps; `bus_order_is_the_documented_order`). The pins were already there: the five `*_private_bus` suites cover each client on the tray's connection and on a link, a dead bus, the settle bound and the deferred output (49 tests, all kept, moved to `SessionConn`); the fan-out itself is `App` and has no private-bus test, only the order test and the source guardrail on `bus_sync`. Closed-bus order: the link's (first), recorded in decisions.md with the other behaviour changes. Figures: `APP_METHODS` 399 to 397, `APP_FREE_FNS` 135 to 134 (row sum), `APP_FIELDS` 36 (`link` out, `bus` in), `ROOT_FILES` 20 to 19, I1a 378 to 376 occurrences, I1b 122 to 108 accesses (38 deep paths in the rows; the deep-path ratchet 98 to 97), no new thread, timer or dependency; one timer and one fd source fewer at rest in the guardrail list. Left for N2: the `notify_do` and `mpris_do` call sites are the same 21 and 6 (one path each, now through `BusApp`).

- [x] **N2 (about 200k): `NotifyService`.** Tests first (`one_sync_per_pass`, `held`, `NoticeClick` routed to its owner, a late click does nothing). The 21 `notify_act` sites become `Out::Notice` or one `notify.post` line; the tail of `notify_act` is the derived `changed`. Mutations once: a notice synced twice: red; a click routed to the wrong owner: red.
**N2 done (`NotifyService`).** `features/notify/service/` (`mod.rs`, `types.rs`: `NoticeOwner`, `Posting`; `click.rs`: `NoticeClick`): `post`, `act` take the `BusApp` handle, never `App`; the server itself stays in `SessionConn` (it answers the bus; moving it out would have cut through the 49 private-bus tests), the service owns `changed` and the live notice of each owner. Tests first in `service/tests.rs` (`one_sync_per_pass`, the name not held, a click routed to its owner, a late click) on a server over `FakeOutbox`; `guardrails_notify` (I9: only the service posts, one sync in `main_loop`, the click's match). Sites: of the 21 `notify_act` ones, 1 became `Out::Notice` (battery, `on_reading`, posted by the root through the router), 11 post through the router `App::notify_post` (timer 3, captures, voice, auto, config_errors, notify 3 incl. the shield's and the failed units', portal) and 9 act through `notify_act` (the timer's and portal's closes, dnd, settings, the panel's remove, Clear all, the bubbles' click, dismiss and expiry); the old tail is gone. Deviation: the service lives in `BubbleSurface` (`bubbles.service()`), not in a new `App` field, because the field and constructor-length ratchets allow no growth (a field is 71 over 70, `new` 83 over 82); a leaf-by-leaf move to `Out::Notice` removes the router. Closes `forget` out: a replaced notice loses its owner, a closed one is rejected by the owner's own state. Figures unchanged: `APP_METHODS` 397 (`notify_do` out, `notify_post` in), `APP_FREE_FNS` 134, `APP_FIELDS` 36, I1a 376, I1b 108: no row fell, the routers keep the posting features' accesses where they were. Left for N3: the feed order; for the leaf batches: the other posters to `Out::Notice`.

**Nc done (fixes after the N1+N2 review).** One sync per pass for real (the fan-out marks, `notify_pass` syncs, guarded per bus step; `one_sync_per_pass` counts across a post, an act and a bus output), the loop does not block on a queued idle and runs the pass after the settle, `NotifyService` in `BusApp` taking `SessionConn`, `Host`/`BusUser` in `session_bus::hosting`, `notify_post` gone, battery a leaf (the root maps `Out`), a `crate::startup` ratchet (7). Figures: `APP_METHODS` 395, `APP_FREE_FNS` 134, I1a 375, I1b 108 and 38, startup-in-features 7.
**N3 done (`FEED_ORDER`, the feed leaves).** `startup/route/mod.rs`: `Feeder`, `FEED_ORDER` (Quick, Osd, Hooks, Privacy, Battery, Auto, Portal, Compositor, Bar, Failed) with a reason per position or "order kept as found, reason not recorded" (battery, auto, portal, compositor), `through` runs each feeder under `guarded("bar feed", ..)`; tests `route::feed_order_is_the_documented_order` and `a_panicking_feeder_skips_only_itself` (both mutated red). `on_bar_message` is one closure over a `match (feeder, msg)`, arms of 5 lines at most (the OSD's and auto's are 5). Leaves: hooks (`HooksApp::on_message`, `fire`; `hooks_msg` stays a 3-line shim for `failed_user`), the OSD (`OsdSurface::heard` answers a pill; `osd_passive` stays a shim for media and notify, which never pass the feed), auto (`AutoApp::on_message` answers orders, the players come in as a closure over `BusApp::read_players`; `auto_run` stays on `App`: it needs the shield switch, the media consumer and the service, and Shield calls it), privacy (`Bar::privacy_at` answers changed or not; `privacy_changed` and the timer stay on `App`: popup, dnd and hooks), battery (as before). Portal does not become a leaf: its orders need the service (`post`, `given`) and `notify_act`, and `notify_view` feeds it too, so its mapper `portal_feed` moved from the feature to the root (`route/mod.rs`) with the feature's `impl App` gone. Failed: `failed_after_bar(read, units)` replaces `failed_units_read` and the inline settle. Figures: `APP_METHODS` 391 (395 before: `auto_feed`, `privacy_feed`, `osd_sound`, `hooks_event`, `failed_units_read` out, `failed_after_bar` in; `portal_feed` and `on_bar_message` moved to the root), `APP_FREE_FNS` 134, `APP_FIELDS` 36, I1a 374 (portal 5 to 4), I1b 107 accesses (auto 13 to 12) and 38 deep paths, no row of `features_name_startup` (none of these features named `crate::startup`: 7 rows kept). Behaviour changes in `docs/decisions.md` ("The feed order is one constant, each feeder guarded"): a feeder's panic no longer takes the bar's handling with it; `UnitsRead`'s user read runs after the bar; smart audio's read of the players is a read with no bus sync. The old guardrails that read `on_bar_message`'s text now read `FEED_ORDER` and the `match` (same properties, none loosened).
- [x] **N3 (about 180k): the routing table and the feed leaves.** `FEED_ORDER` as a commented constant with a reason per position or "order kept as found, reason not recorded" (the spec's table), `route::feed_order_is_the_documented_order` (no doc parsing). Leaves by the template: battery (the spec's before/after), auto, portal, privacy feed, hooks, osd feeds.
- [ ] Gates at the end (clippy, tests, `--test '*_private_bus'`, headless once). Docs: I8, I9, the routing table by hand in `ARCHITECTURE.md`.

## Batch L1: module popups and the quiet features

Two agents, about 280k together split by feature (timer, power, resources, calendar, media; then dnd, displays, clipboard, failed, config_errors, shield, voice), one review for L1 and L2 with N. Each panel's state leaves `PopupBody`. Timers: decide here whether a leaf's `deadline()` is read in `refresh`. Shield returns `Out::QuickListed(..)`; the root calls quick. Guardrail files naming methods are updated, never loosened.

**L1a done (the five module popups are leaves; dnd, displays, clipboard, failed, config_errors, shield, voice are L1b).** Calendar, resources, power, timer and media hold their panel's state (`CalendarApp`, `ResourcesApp`, `PowerApp`, `TimerApp` `popup`, `MediaApp`) and answer with their small `Out`; `PopupBody`'s variants for them are unit markers; the root maps each answer in one `match` (`calendar_out` on `Popups`, `resources_action`, `power_action`, `timer_action`, `media_action`; arms of at most 5 lines). Gone from `App`: `timer_key`, `timer_pointer`, `timer_flush`, `power_key`, `power_pointer`, `power_with`, `resources_key`, `resources_pointer`, `resources_with`, `media_with`, `media_key`, `media_pointer`, and the calendar's free functions. Kept on `App`, as mappers or because they need the loop handle, the bus or the verb's anchor: `*_toggle`, `*_closed`, `*_action`, `timer_refresh`, `timer_do`, `power_tick`, `media_popup_refresh`, `module_toggle`, `module_closed`. The B1b widening narrows back for `timer_key`, `timer_pointer`, `timer_flush`; `timer_action` is `pub(crate)` for the popup's key arm. **Timers:** each leaf keeps its calloop timer; a leaf's deadline is not read in `refresh` (decisions.md). **Left:** the calendar's and resources' leaves are held by `Popups` because `App` is at its field ratchet (72 over 70 with two fields; the N2 deviation, same cause). Figures: `APP_METHODS` 391 to 379, `APP_FREE_FNS` 134, `APP_FIELDS` 36, I1a 374 to 370 occurrences (media 7 to 5, resources 4 to 3, timer 9 to 8), I1b 107 accesses and 38 deep paths (unchanged), startup rows 7. Behaviour changes in decisions.md ("The five module popups are leaves"). Mutations of the new logic: see the report.

## Batch L2: overlays and captures

Three agents under 250k each: osd, wallpaper, notes; `select_app` and `pick_app`; the capture flow. The close reasons are `SelectSurface::closes_on`. Captures' screencopy and data-device stay Dispatch glue and are listed; if a leaf needs more than a few arguments from the root, stop and write the design. Review shared with L3.

## Batch L3: tray, menu, hover, launcher, tools, processes

Two agents (tray, menu, hover and media; then launcher with tools and processes through a `Mode` enum, the launcher as one object instead of three fields). Review for L2 and L3.

## Batch L4: quick, the notify panel, the root, the invariants

Two agents (quick with Bluetooth, the notify panel; then the root and the docs). Starts from Task 25's notes (`APP_METHODS` 404). `PopupBody` is deleted. `App` fields are Wayland handles, `host`, `notify`, `bus` and one object per feature; `draw/` created or dropped from the layout; `features_name_app_only_in_glue` set to its final glue list; `ARCHITECTURE.md` holds I1 to I11 with tests; the guides describe the leaf and `Out`; the five disagreements closed (list in the report). Then **M2** (final measurement, about 60k: the two suites, wake-ups, sizes) and the whole-branch review.

## Optional, decided at the end: a crate for the Wayland-free leaves

An agent (about 60k) lists, from the code, which leaves have no `App`, no SCTK and no `QueueHandle`, and what they name outside `features/`. The owner decides from that list. No full crate split: 11 `impl Dispatch for App` and 37 files naming `QueueHandle<App>` stay with `App`.

---

## Tokens (honest, thousands)

Per-agent figures are ceilings (each under about 250k); real agents usually land lower, and tests at batch end only are already counted.

| Step | Implementer (ceilings) | Review | Measure | Total |
|---|---|---|---|---|
| **Pilot** (P1, P2, P3, orchestration) | 450 | 70 | 40 | **560** |
| B1 | 200 | | | 200 |
| N | 560 | 100 (B1 and N) | | 660 |
| L1 (popups, quiet) | 560 | 100 (L1 with N's review) | | 660 |
| L2 | 620 | | | 620 |
| L3 | 560 | 130 (L2 and L3) | | 690 |
| L4 (quick, panel, root) | 600 | 100 | 60 (M2) | 760 |
| Whole-branch review | | 250 | | 250 |
| Fix rounds (about 8 %) | | | | 300 |
| Orchestration (about 7 sessions) | | | | 280 |
| **Ceiling total** | | | | **about 5 000** |

**Expected total about 3.8 to 4.0 million** (range 3.5 to 4.5M): the ceilings assume every agent fills its budget; the reviewer's estimate was 3.7M without a crate split. The pilot is **about 0.4M expected (0.56M ceiling)**, a tenth of the whole, and tests the decisions that matter. If it costs more than 0.6M, the estimate is multiplied by the same ratio and the owner told. The crate split is gone from the total; the optional Wayland-free crate would add about 0.3M.

## What each step buys, visible result

| Step | In the code | On screen or in use |
|---|---|---|
| Pilot | A tested host (prepare, close, open as ordered steps); the keyboard requested in one place; the launcher's open through it | Nothing visible. A rule already true by comment becomes tested |
| B1 | One surface lookup; the `POPUPS` table gone | Nothing |
| N | One session-bus owner; a notice posted by returning a value; the bus order a constant | A bubble and its panel refresh once per pass |
| L1 to L4 | Features are leaves with `check` tests; `PopupBody` gone; invariants and the five doc fixes | Nothing; each leaf is testable alone, a new feature is cheaper to add |

Honest: none of this is visible to the user of the shell. It is paid for by maintainability and by tests on the focus, replace and refusal paths that were the daemon's past regressions.

## Risks and what stops a batch

- A measurement past the spread or a burst past its budget (M1, M2): stop, write the figure, ask the owner. A budget is never raised to pass; the Super+X reopen is watched because of the kept launcher keyboard.
- A sequence test finding a case the design cannot settle: stop at the gate with the case; never loosen a test.
- A feature that needs more from the root than a few explicit arguments (clipboard's data device, captures' screencopy): stop, write the design for the owner; no root-in-disguise struct.
- A shared ask type beyond `PopupAsk`, `Incoming`, `HookEvent`: a line in `docs/decisions.md` first.
- A guardrail test failing because a file moved: update its path, never loosen it.
- A visible, doubtful behaviour change: list it, ask the owner before the batch ends.

**B1c done (review fixes).** I1a now counts `Self` inside an `impl App` or `impl X for App` (outside glue lines); the two `Self::` swaps are back to `App::`, so the honest I1a figure is 378 occurrences in 72 files (not 375: the swaps hid two, quick is 20 and privacy 5). `settle` compares `Wanted::of(&facts)` with the host's request when not dirty (`a_change_without_touch_still_gets_the_keyboard_request`, red without the check); the launcher's, the notepad's, the selector's and the picker's deferred draws run before `settle`; the quick arm of `route_answers` guards `quick_action` on its own. Gates: fmt, clippy, workspace tests green; no headless run (only an order and a check changed).
