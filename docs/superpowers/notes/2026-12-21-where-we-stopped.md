# Where the architecture work stopped (2026-12-21)

The owner paused the work here. This note is the restart point: read it before anything else.

## State of the branches

- `refactor/architecture-pass` (worktree `.worktrees/archi-pass`), tip 644f6971: Lots 0 to 9 of `docs/superpowers/plans/2026-12-21-architecture-pass.md` are integrated (Lot 10 to 12 are not done and are superseded, see below). Not merged into `main`, not pushed. Figures: `APP_METHODS` 404, `APP_FREE_FNS` 143, `APP_FIELDS` 36.
- `docs/effects-spec` (worktree `.worktrees/effects-spec`), from ca486475 plus five docs commits: the first "context and effects" spec and plan (7487ea52, acf32be6), their revision after an adversarial review (995b2860, beb24099), and the three studies (75647209). Its base lacks Task 25 (644f6971); rebase it before use.
- `main` at 11e0ac8c, pushed. Nothing of this pass is in it.

## The owner's decisions, in order

1. "App 447 → 431 stays monstrous": method-by-method moves are over. Chosen: features own their state and logic; the root is wiring.
2. "A large number of methods called on App is the symptom of badly structured code": cure the causes, the counts follow.
3. A past estimate (2.8M tokens for Lots 0 to 12) bought too little: diagnose causes before estimating, a cheap decisive pilot, then the owner's go before any large budget.
4. "Do not fixate on a quick result; look upstream and downstream; read the architecture of large, well-structured projects": done, see the three notes below.
5. Restructuring rule: do not test at every small step (no per-commit `--exec`, no mutation proof per move, no headless or CPU run per task). Clippy and workspace tests at the end of a batch, the headless suite once per batch or two, CPU and memory only at milestones. Identical behaviour is not required: the end architecture matters; note behaviour changes, ask the owner only for visible, doubtful ones.
6. Pilot first, small: the popup and overlay host only. The owner decides after seeing it.

## What the studies found

- `2026-12-21-daemon-map.md`: four structural defects. Two hidden fan-outs (`on_bar_message`; `tray_output` and `link_output`, duplicated) carry most feature-to-feature coupling as ordering. No surface registry: every Wayland handler asks five overlay kinds "is it yours?". The notification server has no handle of its own, so seven features need the whole `App` to post a bubble. A few shared resources (`bar`, `loop_handle`, `exec`, `qh`, `fonts`, `popup`) reach 12 to 31 features. Eighteen two-way feature pairs, fifteen invisible to the `PAIRS` ratchet. Five places where `docs/ARCHITECTURE.md` disagrees with the code.
- `2026-12-21-study-wayland-projects.md`: every peer has a large root (niri about 270 methods). Healthy projects keep feature logic in leaf objects that never see the root; the root is wiring. State is derived once per loop pass (niri's refresh) instead of sent as commands. Modules return small typed requests mapped by the root in one `match` (ironbar, ashell, alpheus's `LinkOutput`).
- `2026-12-21-study-large-rust-projects.md`: GPUI applies direct updates at once and queues only side effects, flushed at the outermost level, idempotent ones collapsed. Helix defers only popup push and pop. rust-analyzer enforces boundaries with crates and writes invariants down, each with its test. Alacritty builds a per-event context of separate borrows and mocks it in tests.

## The design to write next (not yet written)

The spec on `docs/effects-spec` predates the studies and is to be rewritten, not patched, along these lines:

1. The leading rule: a feature never names `App` and never touches another feature's state. `APP_METHODS` is reported, not targeted; the 60-method goal is dropped.
2. Derived state per loop pass (extend `after_dispatch`, `keyboard_wanted()`): keyboard focus, bar redraw, popup repaint, at most one overlay open.
3. Each feature returns its own small typed `Out`, mapped by the root in one `match`. A shared effect type only for what truly targets a host. Explicit arguments over a fat context.
4. Cure the four defects: one documented routing table with its order and one session-bus owner; a surface registry; a notification service with its own handle; shared resources passed explicitly.
5. Where requests remain queued: collapse repeats, a written rule for a gone target, never drop silently, a token on popup opens.
6. Tests: one `check(events, expected_out)` helper per feature; host invariants over hand-written sequences of operations.
7. End state: features in their own crate so the compiler enforces the boundary; invariants written in `docs/ARCHITECTURE.md`, each naming its test; its five disagreements with the code fixed.
8. Pilot: the popup and overlay host with derived state and the surface registry; then the notification service. Show the owner, get his go, then estimate the rest honestly under rule 5.

## Not to do

- Do not resume moving methods one by one or turning them into free functions over `App`.
- Do not merge `refactor/architecture-pass` into `main` or push without the owner's go.
- Do not start the pilot before the rewritten spec is shown to the owner.
