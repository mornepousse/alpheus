# CPU spikes: measure every heavy gesture, budget it, fix the worst — design

Date: 2026-12-01. Status: for the owner's validation.

## Intent

Memory is in good shape (daemon ≈ 11.7 MB PSS, 0 wake-ups at rest) and is guarded by the release
memory suite. What the owner fears now is the other cost: **spikes of computation** that make the
machine hesitate for a moment — a gesture that burns tens or hundreds of milliseconds of CPU at
once. Today nothing feels slow, but nothing *measures* it either: the suites check memory and
wake-ups at rest, never the CPU a gesture costs. "It feels fine" is unverified, and a future
feature could bring a spike that no test sees.

The answer has two halves (option C of the conversation): **measure first**, so the gestures
carry a CPU budget that a test enforces the way the memory suite enforces RAM; **then hunt** the
worst ones with a profiler and fix them.

The scope is the whole on-screen ecosystem: alpheus's three programs and its children
(`pw-dump`, the wallpaper setter it starts), plus the user's lock screen (hyprlock) as an outside
piece that is measured and advised on, never replaced (decision of 2026-10-11: no more
replacement of system pieces; the lock is paused).

## Goals

1. **Every heavy gesture has a measured CPU cost** (list below), recorded in
   `docs/measurements.md`, on pc-simu, release, three runs.
2. **A lasting guard**: a release, headless, `#[ignore]`d suite asserts a CPU budget per gesture,
   so a regression fails a test instead of being felt.
3. **The worst gestures are fixed**: a profiler pass (`perf`) on the gestures that cost most,
   then fixes, each measured back to back against its base.
4. **The outside pieces are known**: hyprlock and the wallpaper setters (swaybg, wbg, swww)
   measured in the same disposable compositor; a written recommendation (settings, which setter)
   in the docs.
5. **A reference machine**: budgets are meant for the X230t (Ivy Bridge, 2012), the weakest of
   the owner's three machines. Tests run on pc-simu; one measured factor converts pc-simu figures
   to the X230t.

## Non-goals

- No product-visible change: features, keys, defaults, renderings stay. A fix that would change
  something visible stops and goes to the owner.
- No counter or instrumentation inside the resident daemon (option 2 of the approaches): the
  binary must not grow for this.
- No rewrite of hyprlock, no wallpaper drawn by alpheus (features/wallpaper.md: alpheus never
  draws, scales or decodes the image).
- Memory work is out of scope, except that a fix must not raise RAM or wake-ups.

## Anti-goals (failure even if it "works")

- Flaky CPU budgets that fail on a loaded machine and get loosened over time. A budget that
  bites only on noise is worse than none.
- A fix that trades a spike for resident memory, a thread, a timer or polling.
- Calling a session tool for real or touching the owner's running session to measure (AGENTS.md).

## The gestures

| # | Gesture | Processes measured |
|---|---|---|
| 1 | Daemon start: config, fonts, first paint on 3 outputs | daemon |
| 2 | Launcher: open, then typing on a 2,000-line dmenu and on `:` emoji | daemon (`alpheus-launch` client too) |
| 3 | Volume key held: a burst of `pw-dump` batches, OSD shown | daemon + `pw-dump` (fake) |
| 4 | Theme change: every output repainted (3 outputs) | daemon |
| 5 | Output plugged and unplugged | daemon |
| 6 | Burst of notifications (e.g. 20 in a second) | daemon |
| 7 | Quick settings, Wi-Fi detail with 40 access points | daemon |
| 8 | Super+X panel, `alpheus-surface` and the TUI: open | surface / `alpheus` |
| 9 | Wallpaper change: the setter decodes a 4K image | daemon + setter |
| 10 | hyprlock: lock and unlock | hyprlock (outside piece) |

The builder may add a gesture the profiler shows to be heavy; removing one goes to the owner.

## Approaches considered

1. **Budgets in tests + one profiler hunt** (chosen). A release headless suite measures each
   gesture's CPU time on processes the harness started itself, children included, and asserts a
   budget; `perf` on pc-simu finds the worst, which are fixed. Costs nothing in the binary;
   guards the future.
2. **A counter in the daemon** (longest loop iteration, read by a command). The only way to see
   spikes of the real session, but code in the resident binary and one more interface to keep.
   Rejected: lightness first, and the tests cover the gestures that matter.
3. **One-off audit only** (`perf`, a report, fixes, no lasting test). Cheapest, but protects
   nothing afterwards, which is exactly the owner's fear. Rejected.

## Design

### What is measured

For each gesture, on the processes the harness started (never the owner's session):

- **CPU time**: run time in nanoseconds summed over every thread, from
  `/proc/<pid>/task/*/schedstat` (first field), read before and after the gesture. The existing
  `cpu_ticks` (`tests/common/mod.rs`, utime + stime) has 10 ms resolution, too coarse for budgets
  of a few milliseconds; it stays for its present use.
- **Children**: a child's own `/proc/<pid>` is read while it lives (the fake `pw-dump` writes its
  PID; the setter's PID comes from the harness). A child that exits during the gesture is counted
  through the parent's `cutime`/`cstime` (ticks, coarser, noted as such).
- **Longest burst**: a sum hides one long loop iteration, which is the spike itself. The harness
  samples each thread's `schedstat` every 5 ms during the gesture and keeps the longest run of
  busy samples (test side only; nothing in the daemon).
- **Longest wait seen**: wall time from the gesture's trigger to the frame or answer the test
  already waits for, where the harness can see it (launcher open, OSD shown, panel drawn). This
  is the "hesitation" the owner would feel.

### What counts as a spike (owner's decision, 2026-12-01)

**A spike is a burst of computation longer than 16 ms on the X230t**: one frame at 60 Hz, past
which a stutter can be seen. Every burst over that line is a defect to fix, and the hunt stops
when no gesture has one. A gesture's total CPU time is a regression guard only (measured median
plus margin), not an absolute ceiling. On pc-simu the line is 16 ms divided by the X230t factor;
until that factor is measured, the builder uses a provisional factor and says so.

### The suite

- A new integration test target, `crates/alpheus-daemon/tests/cpu.rs` (and a module per group
  under `tests/cpu/`, as `memory` does), `#[ignore]`d, release only (it refuses debug builds
  like the memory suite), started through `tests/common`'s disposable sway. The surface and TUI
  gestures go in the crate that owns the program if the harness is there, following
  `launch_memory`'s precedent.
- Each budget is the measured median on pc-simu plus a margin wide enough not to fail on noise,
  with its reason written next to it (as memory bounds are). A failing budget is rerun alone
  three times with `--exact`; only a repeated failure is a regression (same rule as the memory
  suite, added to AGENTS.md).
- Runs under `flock -o` on pc-simu like the memory suite; never in parallel with another heavy
  suite.

### The hunt

- `perf record` on the release daemon in the disposable compositor, gesture by gesture, the
  heaviest three to five first. Findings and flame summaries go in
  `docs/superpowers/audits/2026-12-01-cpu-spikes.md`.
- Each fix is its own commit, with the gesture's figure before and after, back to back against
  its base built in its own target directory (`docs/measurements.md` method), and the memory
  suite's figures unchanged within noise.

### Outside pieces

- **Wallpaper setters**: swaybg, wbg and swww each started in the disposable sway on the same 4K
  image; CPU time of the change and resident memory at rest. A recommendation in
  `features/wallpaper.md` (which setter is lightest, image size advice).
- **hyprlock**: started in the disposable sway (ext-session-lock), lock then unlock; CPU time,
  longest wait, resident memory while locked, with the owner's own `hyprlock.conf` copied into
  the test's temporary directory (owner's go, 2026-12-01; read only, never edited; any image or
  path it names that holds private data is replaced by a neutral fixture). A
  recommendation written as a note for the owner (blur passes, screenshot, fade), never an edit
  of the owner's configuration.

### The X230t factor

Once the X230t is up to date, one gesture set is run there (release suite, its own checkout, no
session touched) and on pc-simu; the ratio per gesture is recorded in `docs/measurements.md`, and
the budgets' comments say what each means on the X230t.

## Constraints

- AGENTS.md session-safety rules: fakes, private buses, own process group, `pgrep` after, kill
  only own PIDs, `proc_dir` inside the test's runtime directory.
- No new dependency in the shipped crates. A test-only dependency needs a written reason.
- Every fix keeps memory and wake-up budgets green.
- Prerequisite, owner's side: the X230t's NixOS update, interrupted twice by a suspend, is
  finished before the factor is measured. Its `nixos-config` was brought to `c7f3e68` and its
  alpheus clone repaired on 2026-12-01; building from the P16 with `--target-host` avoids the
  X230t's missing GitLab/GitHub and `pugin.ovh` keys.

## Calls made in writing (owner may correct)

- The X230t is the reference machine; pc-simu runs the tests.
- The gesture list above (the owner handed the choice over).
- `schedstat` run time over `cpu_ticks` for budgets.
- hyprlock and the setters are measured and advised on, not replaced.
- No instrumentation in the daemon.
- Delivery in phases: the harness and three or four gestures first, then the rest, then the hunt.
- A test that needs an outside tool (hyprlock, swaybg, wbg, swww) skips when the tool is absent,
  as the existing `skip()` tests do; the plan checks first which are installed on pc-simu.
- `perf` runs on pc-simu over ssh (the heavy-checks machine); if `perf_event_paranoid` forbids
  it, the builder says so and falls back to the 5 ms sampling above.
- The surface and TUI gestures get their own small harness in their crate, as `launch_memory`
  did; `tests/common` is not turned into a shared crate for this.
- A fake NetworkManager with 40 access points: reuse the memory suite's if it has one, else build
  it on the private bus.

## Left to the builder

- The exact budgets and margins, from the measured medians.
- How each gesture is driven in the harness (fake `pw-dump` bursts, theme reloads, output
  plugs already exist in the memory suite: reuse them).
- Which gestures the profiler hunt covers first, from the figures.
- Whether hyprlock runs in the headless sway at all; if it cannot, measure it once by hand on
  pc-simu in a nested compositor and say so.

## Success

- Every gesture has a figure in `docs/measurements.md` and a budget in a test that bites
  (shown by a mutation: an injected busy loop fails it).
- No gesture has a burst over 16 ms on the X230t, measured, with no RAM or wake-up regression.
- A written recommendation for the wallpaper setter and hyprlock.
- The X230t factor recorded once the machine is updated.
