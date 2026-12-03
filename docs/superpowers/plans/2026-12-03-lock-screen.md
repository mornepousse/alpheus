# alpheus-lock, second attempt: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (in
> batches, per `AGENTS.md` § Token economy) or superpowers:executing-plans to implement this plan.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** bring the approved 794b9d0 lock crate onto today's `main` and redraw it with a 1×1
viewport-scaled background and one small content subsurface per output, so that it measures better
than hyprlock; otherwise it is not merged.

**Architecture:** `alpheus-lock` stays a short-lived binary (PAM children forked before any thread
or Wayland connection, one `unlock_and_destroy` after the child's OK). Only `session.rs` (surfaces
and buffers), `screen.rs` and `layout.rs` (what is painted, and its size) change in substance; every
other module is ported by renaming only. Each lock surface carries a 1×1 `bar_bg` buffer stretched
by `wp_viewport` to the configured size; a desynchronised `wl_subsurface` with an empty input
region, centred, carries the clock, date, field and Caps Lock line in a buffer sized for its text.

**Tech Stack:** Rust 2024, smithay-client-toolkit 0.21 (`session_lock`), `wp_viewporter`,
`wl_subcompositor`, cosmic-text through `alpheus-paint`, calloop, libpam (raw `extern "C"`).

**Spec:** `docs/superpowers/specs/2026-12-03-lock-screen-design.md`, which defers to the 2026-10-09
design (`git show 794b9d0:docs/specs/2026-10-09-alpheus-lock-design.md`) wherever it is silent.
Executors read both, and the first attempt's plan (`git show 794b9d0:docs/plans/` — its
"Decision N" notes are cited in the code's comments).

## Global Constraints

- Kept only if it beats hyprlock: any acceptance criterion failed → not merged, figures go into the
  audit file (spec § Acceptance).
- PSS locked, 3 outputs, **≤ 10 MB**, locker + its authentication children summed; adding an output
  costs the content buffer only, **≤ 1 MB per output** (spec Acceptance 1).
- Locked and idle (no key held, no message shown): **zero wake-ups between two minute ticks**; CPU
  per 2 s rounds to **0 ms** (Acceptance 2).
- CPU to lock and time to lock **below hyprlock's on the same harness** (Acceptance 3).
- **20 wrong attempts** do not grow memory beyond the warm-up (Acceptance 4).
- Security of the 2026-10-09 design §§ 1 and 3 unchanged: PAM child forked before any thread or
  Wayland connection, 1 KiB `mlock`ed password buffer wiped after use, never logged, no fingerprint;
  a crash or a dead connection leaves the session locked.
- Nothing resident while unlocked. The minute tick stays the `CLOCK_REALTIME` timerfd of 9e3d7502.
- Integer `set_buffer_scale` only (as `crates/alpheus-daemon/src/popup.rs`); no fractional scale.
- No blur, screenshot, wallpaper, animation, avatar, media controls, greeter.
- No new crate dependency. Never edit nixos-config: wiring is a note for the owner.
- Session safety (`AGENTS.md`): only `alpheus-lock-fake` ever runs in a test, only on the isolated
  headless sway; never the real PAM, never the owner's session. Heavy suites at `nice -n 19`, or on
  pc-simu (`flock -o`, see the memory notes on measurements).
- History: the branch's first commit is the verbatim copy of `crates/alpheus-lock` from 794b9d0; a
  move or rename is its own commit; one logical change per commit, English, attribution trailers.

## Review Focus

1. **A scale-2 output**: the content is not clipped and stays centred; the background still covers
   the whole output. Test in Task 7 (`the_content_is_whole_at_scale_2`).
2. **An output whose mode changes while locked** (a new configure): the background follows the new
   size at once, the content is recentred. Test in Task 6 (`a_resized_output_stays_covered`).
3. **An output smaller than the content** (400×300): the lock still covers it, the content is placed
   at a non-negative position (clipped at worst, never off the top-left), nothing panics. Test in
   Task 7 (`a_tiny_output_is_covered_and_the_locker_lives`).
4. **A click on the content area**: the subsurface's empty input region means the keyboard focus
   stays on the lock surface, and typing still reaches the field. Test in Task 7
   (`a_click_on_the_clock_keeps_typing_in_the_field`).
5. **Both content buffers still held by the compositor** when the minute fires: no third buffer is
   made, the repaint waits for a release (no growth, no lost minute). Unit test in Task 5
   (`plan_buffer` cases) and the no-growth bound of Task 9.

---

## Branch and workspace

- Execution branch: `feat/lock-v2`, from `docs/lock-spec` (this spec and plan travel with it), in
  the worktree `.worktrees/lock-v2`. Never on `main`.
- `git update-ref refs/archive/lock-v1 794b9d0` (local only, never pushed) before anything else.

## File map

| File | Role | Change |
|---|---|---|
| `crates/alpheus-lock/**` | the crate, copied from 794b9d0 | Task 1 copy, Task 3 port |
| `Cargo.toml` (workspace) | members | Task 3 adds `crates/alpheus-lock` |
| `flake.nix` | package `alpheus-lock`, `pkgs.pam` in build inputs and dev shell | Task 3 |
| `crates/alpheus-daemon/tests/common/sway.rs` | the headless sway, its keyboard, pointer, `Ppm` and screenshot, `TempDir`, `GroupChild` | Task 2 move out of `mod.rs` |
| `crates/alpheus-daemon/tests/session_lock_viewport.rs` | the go/no-go protocol probe | Task 2 |
| `crates/alpheus-lock/src/layout.rs` | the content box's size and the stack inside it | Task 5 |
| `crates/alpheus-lock/src/screen.rs` | painting the content buffer | Task 5 |
| `crates/alpheus-lock/src/session.rs` | lock surfaces, background, content subsurfaces, buffers | Tasks 6, 7 |
| `crates/alpheus-lock/tests/memory.rs` | the acceptance bounds | Task 9 |
| `crates/alpheus-lock/tests/acceptance.rs` | lock CPU and time, printed for the comparison | Task 9 |
| `docs/superpowers/audits/2026-12-03-lock-screen.md` | the figures, back to back with hyprlock | Task 10 |
| `docs/features/lock.md`, `docs/features/README.md`, `CHANGELOG.md`, `docs/measurements.md` | docs | Task 10 |

---

- [x] **Lot 1 : la porte (copie verbatim, preuve du viewport)**

  Done 2026-12-03 (2f14878e..ab685edc). Beyond the plan: `session.rs` (912 lines) split under
  `size_ceiling` right after the copy (78bbb223, code moved only; the copy commit alone is red);
  the probe takes an opt-in `ALPHEUS_PROBE_WAYLAND_SOCKET` (+ `ALPHEUS_PROBE_OUTPUT`) to target a
  nested compositor, refusing the live session (ab685edc). Mango check: passed 2026-12-03 on the
  owner's go, against Mango 0.19.6 run headless and isolated (`WLR_BACKENDS=headless`, throwaway
  `XDG_RUNTIME_DIR`, `HOME` and empty `-c` config, `ALPHEUS_PROBE_OUTPUT=HEADLESS-1`): locked, no
  protocol error, colours right; a wrong output name makes it fail, so the colours were checked.

### Task 1: The first attempt's crate, as it was

**Files:** Create `crates/alpheus-lock/**` (copy only).

- [ ] **Step 1:** `git update-ref refs/archive/lock-v1 794b9d0`; create `feat/lock-v2` and its
  worktree as above.
- [ ] **Step 2:** `git archive 794b9d0 crates/alpheus-lock | tar -x -C <worktree>`. Do not add it to
  the workspace members (the build of `main` is untouched; the crate does not compile yet).
- [ ] **Step 3:** `git diff --cached --stat` shows only `crates/alpheus-lock/` (22 files). Commit:
  `chore(lock): the first attempt's crate as of 794b9d0, unchanged`; the body names 794b9d0 and its
  `fix(lock):` commits (39edbcc5, 20a18248, 9e3d7502, c1864925, 96f5c1aa, e8b2726f, ccf06502),
  which this copy already contains.

### Task 2: Prove the compositor accepts a viewport-scaled lock surface

The go/no-go gate (spec § "First task"). It is a protocol probe, not the locker: it lives beside the
headless harness it needs and stays there as the regression check of the compositor's behaviour.

**Files:**
- Create: `crates/alpheus-daemon/tests/common/sway.rs` (moved out of `common/mod.rs`, re-exported:
  `mod sway; pub use sway::*;`) — its own commit, so that Task 3's harness can include the file by
  `#[path]` without `mod.rs`'s `env!("CARGO_BIN_EXE_alpheus-demon")` and `alpheus_daemon` uses.
- Create: `crates/alpheus-daemon/tests/session_lock_viewport.rs`

**Interfaces:** Produces `sway.rs` exporting `Sway` (`start`, `start_with_config`, `offers`,
`keyboard`, `command`, `click`, `screenshot`, `kill`), `VirtualKeyboard`, `Ppm`, `TempDir`,
`GroupChild`, unchanged.

- [ ] **Step 1: Move.** Move those items with their private helpers; the headless suite compiles
  unchanged (`cargo test -q -p alpheus-daemon --test headless_session --no-run`). Commit
  `test(harness): the headless sway in its own file`.
- [ ] **Step 2: Write the probe** `a_viewport_sized_lock_surface_is_accepted` (`#[ignore]`d,
  headless). In the test process, on `Sway::start("lock-viewport", 1)`: skip unless
  `offers("ext_session_lock_manager_v1")` and `offers("wp_viewporter")`; lock through sctk's
  `SessionLockState`, create one lock surface, on its configure attach a 1×1 ARGB buffer of a
  marker colour (`0xff_c0_10_80`), `set_destination(w, h)` of the configure, `ack`+commit; add a
  `wl_subsurface` with an empty input region and a 64×32 buffer of a second colour, position
  `((w-64)/2, (h-32)/2)`, desync. Assert, within `DELAY`: the lock's `locked` event, no protocol
  error on the connection, `screenshot("HEADLESS-1")` has the marker colour at (0,0) and at
  (w-1,h-1) and the second colour at the centre. Then `unlock_and_destroy`, roundtrip, and
  disconnect.
- [ ] **Step 3: Make it bite.** Replace `set_destination(w, h)` with `(w, h-1)`: the probe must
  fail (sway raises `dimensions_mismatch`). Restore.
- [ ] **Step 4: Run** `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test session_lock_viewport -- --include-ignored`. Expected: PASS.
  **On FAIL for the protocol's reason: stop the plan.** Write the finding into
  `docs/superpowers/audits/2026-12-03-lock-screen.md`, commit it, and report to the owner (spec:
  no plan B).
- [ ] **Step 5:** `pgrep -u "$USER" -f lock-viewport` prints nothing. Commit
  `test(lock): the compositor accepts a viewport-sized lock surface`.
- [ ] **Step 6: The owner's check on Mango.** Write in the batch report the one command for the
  owner (run the probe's binary against a nested Mango, or a manual `cargo test` under Mango's
  socket in a throwaway VT). It is his to run; the lot is done without it, but Lot 3 does not start
  until he answers.

- [x] **Lot 2 : le portage (compile et passe sur main d'aujourd'hui, dessin encore plein écran)**

  Done 2026-12-03 (a37e3fc0..e5d6f320). Depends on `alpheus-daemon` as a library; NEEDED: libpam,
  libxkbcommon, libgcc_s, libm, libc. 140 tests then and now; headless 22/22. Before figures (old
  drawing): PSS 1 output ≈ 8.5 MB, 3 outputs ≈ 15.6 MB (over the 10 MB bound, Lot 3's job), 20
  attempts 8453 → 8493 KB, 4 wake-ups in 120 s. Beyond the plan: the sway debug log in the shared
  harness, the timing and typing helpers moved into `sway.rs`, kills checked against the ppid.

The port changes names, not behaviour: every unit, headless and guardrail test of 794b9d0 passes at
the end of this lot, with the old drawing. That is the baseline the new drawing is measured against.

### Task 3: The crate builds on today's workspace

**Files:** Modify `crates/alpheus-lock/Cargo.toml`, `src/*.rs`, `tests/common/mod.rs`,
`tests/guardrails.rs`; root `Cargo.toml` (member); `flake.nix` (package `alpheus-lock` with
`pkgs.pam` in `buildInputs`, `pkgs.pam` in the dev shell, the crate in `nix flake check`).

**Interfaces — the renames** (old path → today's):

| 794b9d0 | today |
|---|---|
| `alpheus_commun::{paths, theme}` | `alpheus_common::{paths, theme}` |
| `alpheus_demon::config::FontConfig` | `alpheus_common::config::font::FontConfig` |
| `alpheus_demon::config::BarConfig::load` | wherever `bar.toml`'s `[font]` loads today (`grep -n 'fn load' crates/alpheus-common/src/config`) |
| `alpheus_demon::painter::Fonts` | `alpheus_paint::fonts::Fonts` |
| `alpheus_demon::painter::FrameInk` | `alpheus_paint::frame::{Frame, Ink}` |
| `alpheus_demon::popup::box_size` | `alpheus_paint::overlay::box_size` |
| `alpheus_demon::{clock, keys, deadline, retired, state_file, text, grid, list}` | `alpheus_daemon::…` (same modules) |

- [ ] **Step 1:** Apply the renames and sctk 0.21's API changes; `cargo build -q -p alpheus-lock
  --features fake-auth`. Whether the crate depends on `alpheus-daemon` or only on `alpheus-paint`
  + `alpheus-common` is the builder's call (spec § Left to the builder); record it and the
  `readelf -d` NEEDED list of the release binary in the commit body. `libdbus` in NEEDED is
  acceptable only if Task 9's PSS bound still holds.
- [ ] **Step 2:** `tests/common/mod.rs` includes `#[path = "../../../alpheus-daemon/tests/common/sway.rs"]`.
  The `proc_dir` rule of the kill list: the harness only ever reads `/proc/<pid>` of a PID it
  spawned, never a pattern; check the old `children()` against it.
- [ ] **Step 3:** `nix develop -c cargo test -q -p alpheus-lock` and
  `--test guardrails`: PASS, same test count as 794b9d0 (count them both and write the two numbers
  in the commit body). Clippy `-D warnings` and fmt on the crate's files.
- [ ] **Step 4:** Commit `build(lock): the first attempt's crate on today's workspace`.

### Task 4: The headless and memory suites green on the old drawing

**Files:** Modify `crates/alpheus-lock/tests/{headless_lock,memory}.rs` (names, harness only).

- [ ] **Step 1:** `nice -n 19 nix develop -c cargo test -q -p alpheus-lock --test headless_lock -- --include-ignored`: every test of 794b9d0 passes. A failure caused by
  today's sway or sctk is fixed in the locker in its own `fix(lock):` commit with a test that bit
  first; a failure in the test's own assumptions is fixed in the test.
- [ ] **Step 2:** Run the memory suite in release once and write its three figures (PSS on 1 and 3
  outputs, growth over 20 attempts, wake-ups over 2 min) in the commit body: the before figures.
- [ ] **Step 3:** `pgrep -u "$USER" -f alpheus-lock-fake` prints nothing. Commit
  `test(lock): the headless suite on today's harness`.

- [x] **Lot 3 : le nouveau dessin**

  Done 2026-12-03 (9df5a88d..92718d21, review approved, its 5 Minor fixed). Content box 438×295 at
  scale 1 (517 KB per buffer), 876×588 at scale 2; unit 102, guardrails 17, headless 29/29.
  Beyond the plan: `content_size`/`stack_in` take logical rows, the cell advance and the top
  margin; `MARGIN_Y` = 8 logical px; `Painter::band` removed (a key repaints the small box);
  a repaint with both buffers held marks `stale`, retried after each dispatch (no timer); a
  keyboard enter on a content subsurface maps to its output; the empty input region is pinned by
  a text guardrail (a headless click cannot tell). Owner decisions (2026-12-03): `DATE_CELLS` 32
  (40 broke the bound; dates are ≤ 23 cells in practice); the Caps Lock row stays reserved, so the
  visible stack sits ~14 px above centre and nothing jumps on Caps Lock; Acceptance 1's
  "≤ 1 MB per output" is read at scale 1, scale 2 is measured and recorded only. Open for Lot 4:
  one unidentified headless failure in ~7 full runs (the rest 29/29); the acceptance runs repeat
  the suite and name the test if it comes back.

Starts only after the owner's Mango answer from Task 2 Step 6.

### Task 5: The content box

**Files:** Modify `crates/alpheus-lock/src/layout.rs`, `src/screen.rs`, `src/session.rs`
(`plan_buffer` only).

**Interfaces:**
- Produces `layout::content_size(sizes: &Sizes, field_w: u32, field_h: u32, scale: i32) -> (u32, u32)`:
  physical size of the content buffer, the same on every output (active or not), depending on the
  fonts and the scale only — never on the output's size.
- Produces `layout::stack_in(content_h: u32, …) -> Stack` (the old `stack`, laid out from the top
  of the content box instead of centred in the output).
- Produces `screen::Painter::content(&mut self, px: &mut [u8], w: u32, h: u32, scale: i32, view: &View)`
  (fills `bar_bg`, then clock, date and, on the active output, field and Caps Lock) and keeps
  `band(...)` for a key's partial repaint. `full(...)` is removed.
- Produces `screen::Painter::content_size(&mut self, scale: i32) -> Option<(u32, u32)>`; None
  without fonts (the lock then shows its colour only, as before).

- [ ] **Step 1: Failing tests** in `screen.rs`'s test module:
  - `the_content_size_ignores_the_output`: `content_size(1)` is the same whatever the old tests'
    output heights; at scale 1 with the default `[font]`, `w * h * 4 ≤ 512 * 1024` (two buffers
    then fit the 1 MB per output).
  - `scale_two_doubles_the_content_box`: `content_size(2) == (2 * w1, 2 * h1)` within 2 px.
  - `no_text_is_clipped_at_scale_1_and_2`: paint the widest case (`23:59`, the longest date of the
    locale names in `date.rs`, the field full of dots, "Account refused by the system" and its
    detail, Caps Lock on); no ink pixel (≠ `bar_bg`) touches the buffer's outer row or column.
  - The old `the_clock_and_date_are_centred_on_bar_bg`, `band_repaints_only_the_field_rows`,
    `caps_lock_shows_in_warn_on_the_active_output_only`, `the_field_shows_only_on_the_active_output`
    rewritten against `content(...)`.
  - `plan_buffer` (in `session.rs`): with two buffers both busy, the plan is "wait", never "create".
- [ ] **Step 2:** Run `cargo test -q -p alpheus-lock screen::` → FAIL (no `content_size`).
- [ ] **Step 3:** Implement. Margin around the stack: one text row at the top and bottom, one text
  cell left and right, so that a row of `DATE_CELLS` and the field both fit.
- [ ] **Step 4:** PASS; mutate (drop the margin, or size from the output height) and see
  `no_text_is_clipped_at_scale_1_and_2` or `the_content_size_ignores_the_output` fail; restore.
- [ ] **Step 5:** Commit `feat(lock): a content box sized for its text, not for the output`.

### Task 6: The background is a 1×1 buffer the viewport stretches

**Files:** Modify `crates/alpheus-lock/src/session.rs`; test `tests/headless_lock.rs`.

**Interfaces:** `App` binds `WpViewporter` (version 1) and `WlSubcompositor`. **Without either
global (owner, 2026-12-03):** the locker still locks, with one whole-output `bar_bg` buffer per output and no text, and logs the fixed line
`wp_viewporter missing: a full-size background` (or `wl_subcompositor missing: no clock`); a lock
that does not lock is worse than a heavy one, and neither sway nor Mango lacks them, so the
acceptance is unaffected. Test: `without_a_viewporter_it_still_locks` (a sway config that blocks the
global is not available: a unit test on the decision function `background_plan(viewporter: bool,
subcompositor: bool) -> Background` instead).
One 1×1 `bar_bg` buffer, from one 4-byte pool, shared by every lock surface; each `LockSurface`
gains `viewport: WpViewport`, destroyed before its surface.

- [ ] **Step 1: Failing test** `a_resized_output_stays_covered`: lock on 1 output, then
  `sway.command("output HEADLESS-1 mode 1024x600")`; within `DELAY`, the shot is 1024×600 and every
  pixel outside the content's rectangle is `bar_bg`. Keep `the_lock_covers_every_output_in_the_theme_background`
  and `an_output_plugged_in_while_locked_is_covered_at_once`.
- [ ] **Step 2:** Run → FAIL (or PASS on the old drawing: then mutate Step 3's destination update
  away later to prove it bites).
- [ ] **Step 3:** On each configure: `viewport.set_destination(w, h)` of `configure.new_size`,
  attach the shared buffer (once per surface), `damage_buffer(0, 0, 1, 1)`, ack, commit. The
  surface's buffer scale stays 1. Remove the whole-output pool and buffers.
- [ ] **Step 4:** Headless suite PASS; mutation: skip `set_destination` on a reconfigure → Step 1's
  test fails. Restore.
- [ ] **Step 5:** Commit `feat(lock): the background is one pixel the viewport stretches`.

### Task 7: The content subsurface

**Files:** Modify `crates/alpheus-lock/src/session.rs`; tests `tests/headless_lock.rs`.

**Interfaces:** each `LockSurface` gains `content: Content { surface: WlSurface, sub: WlSubsurface,
pool: Option<SlotPool>, buffers: Vec<Painted>, size: (u32, u32) }`, created in `cover()`;
destroyed (subsurface, then its surface) before the lock surface in `output_destroyed`. Uses
Task 5's `content_size` and `content`.

- [ ] **Step 1: Failing tests:**
  - `the_content_is_centred`: on 1280×720, the bounding box of non-`bar_bg` pixels has its centre
    within 2 px of (640, 360).
  - `the_content_is_whole_at_scale_2`: `output HEADLESS-1 scale 2` before locking; the clock's ink
    is present, its bounding box does not touch the content rectangle's edge, and the corners of the
    output are `bar_bg`.
  - `a_tiny_output_is_covered_and_the_locker_lives`: `output HEADLESS-1 mode 400x300`; (0,0) and
    (399,299) are `bar_bg` or ink, the locker is alive after 2 s, and the right password still
    unlocks.
  - `a_click_on_the_clock_keeps_typing_in_the_field`: `sway.click(640, 300, "left")`, then type a
    wrong password + Enter: "authentication failed" in the log; then the right one unlocks.
  - Kept: `the_clock_shows_on_every_output_and_the_field_on_the_first`, `the_clock_turns_with_the_minute`,
    `the_field_follows_when_its_output_goes`, `idle_locked_it_does_not_wake`, every password test.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement. Subsurface: `set_desync()`; input region = an empty `wl_region`
  (`compositor.wl_compositor().create_region()`, set, destroyed); `set_buffer_scale(e)` from the
  output scale; position `((w_logical - cw_logical) / 2).max(0)`, same for y, set on configure and
  applied by the parent's commit. The minute and keys repaint and commit the content surface only;
  a configure or scale change sets the position, repaints the content, then commits the parent.
  Buffers: one pool per content surface sized for two content buffers; `plan_buffer` as in Task 5.
- [ ] **Step 4:** PASS; mutations: drop the empty input region (the click test fails); drop
  `.max(0)` (the tiny-output test fails or the content goes off-screen). Restore.
- [ ] **Step 5:** `pgrep` clean; commit `feat(lock): the clock and field on a small centred subsurface`.

### Task 8: Comments and guardrails follow the new drawing

**Files:** `crates/alpheus-lock/src/session.rs` module comment ("full-size shm buffers, at most two
per surface" → the new rule), `src/screen.rs` header, `tests/guardrails.rs`.

- [ ] **Step 1:** Add guardrail `no_buffer_is_sized_from_the_output`: in `session.rs`'s production
  text, `create_buffer(` appears only with the content size or `1, 1`; make it bite by pasting the
  old `pw as i32, ph as i32` call into a fixture string.
- [ ] **Step 2:** Run the guardrails, clippy, fmt; commit
  `test(lock): a guardrail against whole-output buffers`.

- [x] **Lot 4 : l'acceptation et la doc**

  Done 2026-12-03 (99bfb0c2..2a4860c0, final review pending). X230t medians against hyprlock in
  the same headless harness: lock 13.7 ms of CPU / 808 ms / PSS 5 327 KB (3 outputs 5 843 KB, 260 KB
  per output, idle 0 wake-ups) against 204.5 ms / 2 213 ms / 112 631 KB; the four criteria pass.
  The harness flake (an exit reported before the locker's last lines were read) is fixed in
  2d9a94d5. Step 3 (the X230t's real session) is left to the owner as boxes in the audit file.
  Final review of the whole branch: one blocker (`session.rs` over its 800-line ceiling, so
  `cargo test --workspace` was red) and three Minor (the walker's crate list, a path in the lock
  file's log lines, the probe's refusal of the live runtime directory), fixed in
  6e3ac4e0..8666d55d and re-reviewed: ready to merge. Workspace tests, clippy, fmt, `nix build`
  of the four packages and `nix flake check` green; the branch is 0 commits behind `main`.

### Task 9: The acceptance as tests

**Files:** Modify `crates/alpheus-lock/tests/memory.rs`, `tests/common/mod.rs`; create
`tests/acceptance.rs`.

**Interfaces:** `Locker::pss_total_kb() -> u64` (the locker's `smaps_rollup` Pss plus each PID of
`children()`), `Locker::runtime_ns() -> u64` (sum of `/proc/<pid>/task/*/schedstat` field 1),
`Locker::wakeups()` kept. Only PIDs this test spawned.

- [ ] **Step 1: Tests** (release only, `#[ignore]`, `--test-threads=1`):
  - `pss_locked_3_outputs_within_10_mb`: `pss_total_kb() ≤ 10 * 1024` on 3 outputs.
  - `an_output_costs_its_content_only`: `(pss(3) - pss(1)) / 2 ≤ 1024` KB.
  - `twenty_wrong_attempts_do_not_grow`: the old test, bound unchanged (≤ 256 KB after warm-up).
  - `idle_between_minutes_it_never_wakes`: `away_from_the_minute()`, then over the next 40 s (no
    minute crossed): `wakeups()` delta `== 0` and `runtime_ns()` delta `< 500_000` (rounds to 0 ms
    per 2 s).
  - `acceptance.rs::lock_cpu_and_time` prints `lock-cpu-ms`, `lock-wait-ms` (spawn to "session
    locked") and `pss-kb` on 1 output, the same fields as the hyprlock test of `feat/cpu-spikes`
    (`crates/alpheus-daemon/tests/cpu/outside.rs::hyprlock_lock_and_unlock`); asserts only
    `lock-wait < 2400 ms` and `lock-cpu < 400 ms` (hyprlock's documented figures), the real
    comparison is Task 10's.
- [ ] **Step 2:** Run each; a total-PSS failure is rerun alone three times with `--exact`.
  Mutation: a full-size `create_buffer` reinstated → `an_output_costs_its_content_only` fails.
- [ ] **Step 3:** Commit `test(lock): the acceptance bounds against hyprlock`.

### Task 10: Measured back to back, then documented

**Files:** Create `docs/superpowers/audits/2026-12-03-lock-screen.md`, `docs/features/lock.md`;
modify `docs/features/README.md`, `docs/measurements.md`, `CHANGELOG.md` (Unreleased).

- [x] **Step 1: On pc-simu** (one dedicated agent, budget stated, lock and leftovers checked first):
  in one sitting, `nix develop -c cargo test -q --release -p alpheus-lock --test acceptance --test memory -- --include-ignored --test-threads=1 --nocapture`, then from `.worktrees/cpu-spikes`
  `ALPHEUS_HYPRLOCK_CONF=<the owner's hyprlock.conf> … --test cpu hyprlock_lock_and_unlock`, then
  the lock again. Three runs each; medians.
- [x] **Step 2:** The audit file: a table lock vs hyprlock (PSS locked 1 and 3 outputs, CPU locked
  per 2 s, wake-ups, CPU to lock, time to lock, CPU of the unlock), the commit hashes, the
  harness, and a verdict line per acceptance criterion. Any failure → stop here: the branch is not
  merged, the audit file is the deliverable.
- [x] **Step 3: The X230t, by hand (the owner's).** A short procedure in the audit file: nested
  sway or Mango, `alpheus-lock` vs `hyprlock`, `ps -o pss`, `pidstat -w 1 60`. Left as a box for
  him to fill.
- [x] **Step 4: Docs.** `docs/features/lock.md` (what, use, configuration: none beyond `bar.toml`'s
  `[font]` and the theme, construction, the rules the tests enforce, cost with the audit's
  figures), its line in the features index, `docs/measurements.md`'s row, CHANGELOG. The wiring
  note for the owner (2026-10-09 § 4 for Mango by default and sway as fallback: `security.pam.services.alpheus-lock`,
  hypridle's `lock_cmd`, the package in his flake) goes at the end of `lock.md` under "Wiring, for
  the owner", not into nixos-config.
- [x] **Step 5:** Commit `docs(lock): the measured comparison with hyprlock and the feature page`.
  Then the fresh final review of the whole branch in its own session (spec § "The first attempt's
  fixes"); merge only on the owner's go.
