# CPU spikes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (in batches, AGENTS.md "Token economy") or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every heavy gesture a measured CPU cost and a budget a release headless test enforces, then find and fix the bursts over one 60 Hz frame on the X230t.

**Architecture:** A test-only CPU probe in `tests/common/cpu.rs` reads `/proc/<pid>/task/*/schedstat` (run time in ns) before and after a gesture, and a sampler thread reads it every 5 ms to find the longest burst. A new `#[ignore]`d, release-only target `crates/alpheus-daemon/tests/cpu.rs` (modules under `tests/cpu/`) drives each gesture through the existing harness and asserts a total-CPU budget and a burst ceiling. Nothing changes in the shipped binaries until the hunt (Lot 5), whose fixes are measured back to back.

**Tech Stack:** Rust integration tests, headless sway, private dbus-daemon, fake `pw-dump`, `perf` (dev shell, test-only).

**Spec:** `docs/superpowers/specs/2026-12-01-cpu-spikes-design.md`

**Branch:** `feat/cpu-spikes` in `.worktrees/cpu-spikes` (never `main`).

## Global Constraints

- A spike is a burst of computation longer than **16 ms on the X230t**; on pc-simu the line is `16 ms / X230T_FACTOR`. Provisional factor **4** (Ryzen 9 5900X against an i5-3320M, single thread), named `X230T_FACTOR` and said to be provisional until Lot 6.
- A gesture's total CPU time is a regression guard only: budget = `max(2 × median, median + 20 ms)` of three pc-simu release runs, its reason written next to the constant.
- Release only (`require_release`, as `tests/memory.rs`); every test `#[ignore = "headless sway and dbus-daemon (nix develop)"]`.
- Only processes the harness started: never the owner's session, never a session tool for real; `proc_dir`-style paths stay inside the test's runtime; kill only own PIDs; `pgrep` after.
- No instrumentation, counter, thread, timer or dependency in the shipped crates. Test-only tools go in the dev shell with a written reason.
- A failing CPU budget is rerun alone three times with `--exact`; only a repeated failure is a regression.
- Heavy suites at `nice -n 19`, on pc-simu under `flock -o` (the memory suite's lock), never in parallel with another heavy suite.
- No product-visible change: a fix that would change a feature, key, default or rendering stops and goes to the owner.
- Every fix keeps the memory suite and wake-up budgets green.

## Facts found while planning (corrections to the spec)

- **`alpheus-surface` no longer exists** (`905222c9 refactor: remove alpheus-surface`). Gesture 8 becomes: the Super+X panel in the daemon (`Request::Tools`, as `memory/tools.rs`) and the TUI `alpheus --managed <token>` in a pty (`crates/alpheus/tests/memory.rs`'s harness).
- **pc-simu has none of the outside tools** on its PATH or in the dev shell: hyprlock, swaybg, wbg, swww, perf absent (checked 2026-12-01 over `pc-simu-vpn`). `perf_event_paranoid` is 2: user-space profiling of our own processes (`-e cycles:u`) is allowed. Lot 4 adds them to the dev shell, test-only.
- The gesture drivers the spec says to reuse are private functions of `tests/memory.rs` and its modules; Task 1 moves the ones needed into `tests/common`.

## Review Focus

1. **A sampler that measures itself or the machine, not the daemon**: the burst must be run time of the measured PID's threads only; a loaded pc-simu must not inflate it. Test: `longest_burst_ignores_idle_wall_time` (Task 2) — a thread descheduled for 30 ms of wall time with 1 ms of run time is no burst.
2. **A thread born or gone during the gesture** (the `alpheus-capture` thread, the D-Bus thread): its run time must not vanish from the total nor panic the reader. Test: `runtime_sum_survives_a_thread_that_exits` (Task 2).
3. **A child that exits during the gesture** (a fake `pw-dump` restart, a setter replaced): counted through the parent's `cutime`/`cstime`, in ticks. Test: `children_ticks_reads_fields_16_and_17` (Task 2), and gesture 9 asserts the replaced setter's ticks are seen (Task 10).
4. **A budget that only bites on noise**: medians from three runs, margin rule above, and each budget proven by a mutation (an injected busy loop) that fails it while the unmutated code passes three times. Step in Task 11.
5. **An outside tool absent or unable to run headless** (hyprlock needs EGL): the test skips with `common::skip`, never fails, and the docs say how it was measured instead. Tests in Tasks 13–14.

---

- [x] Lot 1 : the probe and the first two gestures (Tasks 1–4)

  Done 2026-12-01. After review: sampling every 1 ms (a 5 ms interval hid a burst over `SPIKE` split across two samples), `check` refuses a gesture that measured nothing, the start sampled from spawn. Measured on pc-simu: start 8.1–8.8 ms total, burst 6.3–8.5 ms (in `KNOWN_SPIKES`); theme change 0.3–0.4 ms, burst 0.

  **Owner's call, 2026-12-01: calibrate on the X230t before Lot 2** ("to test properly on a potato"). Its NixOS update is done; it is on the owner's LAN. The two gestures of Lot 1, three runs there, give a first measured `X230T_FACTOR` so Lots 2–3 record against it; Lot 6 still measures every gesture at the end.

  Calibration done 2026-12-01: `X230T_FACTOR` = 2 (median ratio 1.6; start burst only 1.1x, theme change total 2.8x on under 2 ms). Figures in `docs/measurements.md`, section CPU, "X230t factor, first measure"; `SPIKE` is now 8 ms.

### Task 1: Move the shared gesture drivers into `tests/common` (move only)

**Files:**
- Create: `crates/alpheus-daemon/tests/common/drive.rs` (declared `pub mod drive;` in `common/mod.rs`)
- Modify: `crates/alpheus-daemon/tests/memory.rs` (root helpers `start`, `notify`, `wait_for_the_notification_server`), `tests/memory/quick.rs` (`forty_networks`, `detail_read`, `wifi_bar`, `fake_backlight`), `tests/memory/res_priv_disp.rs` (`hotplug_profiles`, `hotplug`), `tests/memory/tools.rs` (`tools_mem_start`, `tools_mem_config`, `tools_mem_script` from the root)

**Interfaces:**
- Produces: `common::drive::{start, notify, wait_for_the_notification_server, forty_networks, detail_read, wifi_bar, fake_backlight, hotplug_profiles, hotplug, tools_mem_start, tools_mem_config, tools_mem_script}`, names and signatures unchanged (a rename would be its own commit).

- [x] **Step 1:** Move the functions verbatim, make them `pub`, import them from `common::drive` in the memory suite. No body changes.
- [x] **Step 2:** `nix develop -c cargo test -q --release -p alpheus-daemon --test memory --no-run 2>&1 | tail -3` → builds; `--test memory -- --list | wc -l` equals the count before the move.
- [x] **Step 3:** `nix develop -c cargo clippy -q --workspace --all-targets -- -D warnings 2>&1 | tail -3` → clean (other test targets that `mod common;` must not warn about unused functions: follow the file's existing `#![allow(dead_code)]` convention if there is one, else add it to `drive.rs` with its reason).
- [x] **Step 4: Commit** `refactor(tests): move the gesture drivers the CPU suite shares into common` (move-only commit).

### Task 2: The CPU probe

**Files:**
- Create: `crates/alpheus-daemon/tests/common/cpu.rs` (`pub mod cpu;`)

**Interfaces:**
- Produces:
  - `pub fn runtime_ns(pid: u32) -> u64` — sum of the first field of `/proc/<pid>/task/*/schedstat`; a task that vanished between `read_dir` and the read counts 0.
  - `pub fn runtime_ns_under(proc_root: &Path, pid: u32) -> u64` — the same against a fake root (what the unit tests use; `runtime_ns` calls it with `/proc`).
  - `pub fn children_ticks(stat: &str) -> u64` — `cutime + cstime`, fields 16 and 17 of a `/proc/<pid>/stat` line (parsed after the last `)`, as `cpu_ticks`).
  - `pub fn longest_burst(samples: &[(Duration, u64)]) -> Duration` — samples are (elapsed since start, cumulative run time ns) of ONE thread.
  - `pub struct Sampler` with `pub fn start(pid: u32) -> Sampler` (a test thread reading every thread's schedstat every 5 ms) and `pub fn stop(self) -> Gesture`.
  - `pub struct Gesture { pub cpu: Duration, pub burst: Duration, pub threads: usize }` — `cpu` = run time delta of the whole process, `burst` = max `longest_burst` over its threads.
  - `pub const X230T_FACTOR: u32 = 4;` and `pub const SPIKE: Duration` = `16 ms / X230T_FACTOR` (doc comment: provisional until the X230t is measured, spec "The X230t factor").

Burst rule (not determined by the signature): between two consecutive samples, the interval is *busy* when the run time grew by at least half the wall time between them. A burst is a maximal run of consecutive busy intervals; its length is the run time accumulated over them. One isolated busy interval is a burst too.

- [x] **Step 1: Write the failing tests** in a new non-ignored target `crates/alpheus-daemon/tests/cpu_probe.rs` (`mod common;`), since a `common` module's tests would run in every target:

```rust
#[test] fn longest_burst_of_a_steady_spin() {
    // 10 samples 5 ms apart, the thread on CPU the whole time: one 45 ms burst.
    let s: Vec<_> = (0..10u64).map(|i| (ms(5 * i), 5_000_000 * i)).collect();
    assert_eq!(longest_burst(&s), ms(45));
}
#[test] fn longest_burst_keeps_the_longest_of_two() { /* 10 ms busy, 20 ms idle, 25 ms busy → 25 ms */ }
#[test] fn longest_burst_ignores_idle_wall_time() {
    // 30 ms of wall time, 1 ms of run time: never busy.
    assert_eq!(longest_burst(&[(ms(0), 0), (ms(30), 1_000_000)]), Duration::ZERO);
}
#[test] fn longest_burst_of_nothing_is_zero() { assert_eq!(longest_burst(&[]), Duration::ZERO); }
#[test] fn runtime_sum_survives_a_thread_that_exits() {
    // fake root: task/1/schedstat "7000 0 0", task/2 directory without schedstat → 7000
}
#[test] fn children_ticks_reads_fields_16_and_17() {
    let stat = "42 (a b) S 1 42 42 0 -1 0 0 0 0 0 10 20 3 4 20 0 1 0 0";
    assert_eq!(children_ticks(stat), 7);
}
#[test] fn sampler_sees_a_spin_in_this_process() {
    // Sampler::start(std::process::id()), spin 40 ms on a thread, stop: burst ≥ 30 ms, cpu ≥ 35 ms.
}
```

- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon --test cpu_probe 2>&1 | tail -5` → FAIL (functions not defined).
- [x] **Step 3:** Implement the interfaces above. The sampler thread uses `Instant` for elapsed time (never assumes the sleep was exactly 5 ms) and keeps per-TID sample vectors (a TID seen late starts its own series).
- [x] **Step 4:** Same command → PASS. Mutation that must bite: change the busy threshold from 1/2 to 0 → `longest_burst_ignores_idle_wall_time` fails; revert.
- [x] **Step 5: Commit** `test(cpu): a schedstat probe and a 5 ms burst sampler for the harness`.

### Task 3: The `cpu` target, gestures 1 (start) and 4 (theme change)

**Files:**
- Create: `crates/alpheus-daemon/tests/cpu.rs` (module doc: what is measured, release only, the run command, the three-rerun rule; `require_release` copied from `memory.rs` with its unit test), `crates/alpheus-daemon/tests/cpu/startup_theme.rs` (`#[path]` module like `memory.rs`)

**Interfaces:**
- Consumes: `common::cpu::{Sampler, Gesture, SPIKE}`, `common::drive::start`.
- Produces: in `cpu.rs`, `fn report(what: &str, g: &Gesture)` (one `eprintln!` line `cpu <what>: total X.X ms, burst Y.Y ms, threads N`, the format every later gesture uses and Task 11 greps), and `fn check(what: &str, g: &Gesture, total_max: Duration)` asserting `g.cpu <= total_max` and `g.burst <= SPIKE` with messages that give both figures and the rerun rule. Also `const KNOWN_SPIKES: &[(&str, Duration)]` (empty now): a gesture listed there is asserted against its recorded burst + 20 % instead of `SPIKE`, so a known defect cannot grow while the hunt removes it; Lot 5 empties it.

- [x] **Step 1: Tests** `startup_cpu_on_three_outputs` (sampler started on the daemon's PID right after spawn; stopped once `bar placed on HEADLESS-3` is logged — `drive::start` needs a variant that returns before waiting, or the sampler starts from the `Daemon` returned by `start_daemon_with` before the wait: implementer picks, says which) and `theme_change_repaints_three_outputs_cpu` (3 outputs, rest 2 s, sampler, `write_atomically(... "theme = \"gruvbox\"...")`, wait for `theme reloaded: gruvbox, dark`, 500 ms settle, stop). Budget constants start at `Duration::MAX` with a `// set in Task 11` comment; the burst check is live.
- [x] **Step 2:** `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --ignored --test-threads=1 2>&1 | tail -8` → both run and print their `cpu` line (a burst over `SPIKE` fails: record the figure, add the gesture to `KNOWN_SPIKES` with the measured burst and a comment naming the date; that list is the hunt's input).
- [x] **Step 3:** `pgrep -u "$USER" -f 'sway|alpheus-demon' ` lists nothing of the test's (compare with before; never kill by pattern).
- [x] **Step 4: Commit** `test(cpu): a release CPU suite, daemon start and theme change`.

### Task 4: Run instructions and the rerun rule

**Files:**
- Modify: `docs/measurements.md` (new `## CPU` section: method — schedstat, 5 ms sampler, `SPIKE`, factor; how to run; an empty table with one row per gesture of the spec), `AGENTS.md` (Commands: the `cpu` suite's command at `nice -n 19`; the three-rerun `--exact` rule extended to CPU budgets), `docs/features/README.md` only if it lists the suites.

- [x] **Step 1:** Write the sections; the command is `nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1`.
- [x] **Step 2:** `git diff --stat` shows only these files; `AGENTS.md`'s uncommitted "Token economy" hunk of the owner is NOT staged with this commit (stage with `git add -p` or after the owner committed it; ask if it is still uncommitted).
- [x] **Step 3: Commit** `docs(cpu): how the CPU suite measures and runs`.

- [x] Lot 2 : launcher, volume burst, notifications, hotplug (Tasks 5–8)

  Done 2026-12-01 (X230t calibration first: factor 2, SPIKE 8 ms). Every Lot 2 burst is under SPIKE on pc-simu, nothing added to `KNOWN_SPIKES`; figures in `docs/measurements.md`. Review fixes: hotplug end state read once after `stop()`, probe series derived from `SPIKE`. Two review findings moved to Task 16 (the unplug's head move) and Task 19 (factor from burst ratios). Owner's request added as Task 15b (the polkit agent).

Every gesture test follows Task 3's shape: rest, `Sampler::start`, trigger, wait for the line the memory suite already waits for, settle 500 ms, `stop`, `report`, `check`. A wait the owner would feel is also measured: `Daemon::wait_for_since(&self, pattern: &str, t0: Instant, timeout: Duration) -> Option<Duration>` (add to `common/mod.rs` in Task 5, polling every 1 ms instead of `wait_for`'s 20 ms) and printed as `wait X.X ms` on the `cpu` line (add an `Option<Duration>` field `wait` to `Gesture`'s report, not to the probe).

### Task 5: Gesture 2, the launcher (`tests/cpu/launcher.rs`)

- [x] Test `launcher_dmenu_2000_lines_cpu`: `Request::Dmenu` of 2,000 lines (`entry-{i}`) through `alpheus_launch::exchange` on a thread, as `large_dmenu_pss_is_reported`; measure open (to `launcher shown on`, with `wait`), then typing `entry-1999` with `wtype -d 30` as a second gesture; Escape; the menu thread returns `Reply::Cancelled`.
- [x] Test `launcher_emoji_typing_cpu`: open the launcher, type `:` then `smile` (`wtype -d 30`), one gesture; Escape.
- [x] The `alpheus-launch` client's own CPU: the dmenu test also spawns the release `alpheus-launch --dmenu` binary (as `launch_memory.rs` finds it) on 2,000 lines from a file and reads its `runtime_ns` before it exits; printed, budgeted like the rest.
- [x] Run, record, commit `test(cpu): the launcher on 2,000 lines and on emoji`.

### Task 6: Gesture 3, a held volume key (`tests/cpu/sound.rs`)

- [x] Test `volume_key_held_burst_cpu`: `PwDump::Fifo`, OSD bar (the `OSD_BAR` constant of `memory/bar_modules.rs`, moved to `common::drive` in this task as its own small move commit if needed); wait `osd: sound baseline`; sampler on the daemon AND on the fake `pw-dump` (its PID from `<runtime>/pw-dump.pid`, `wait_for_pid_file`); 30 `pw_dump_send(volume_delta(AG06_SINK, 50 + i, false))` 33 ms apart (a key repeat at 30 Hz); wait `osd surface on` (the `wait`); stop 500 ms after the last delta. Report daemon and `pw-dump` separately.
- [x] Run, record, commit `test(cpu): a held volume key, daemon and pw-dump`.

### Task 7: Gesture 6, a burst of notifications (`tests/cpu/notifications.rs`)

- [x] Test `twenty_notifications_in_a_second_cpu`: private session bus, `wait_for_the_notification_server`, `Peer::connect`, 20 `notify(...)` 50 ms apart (mixed urgencies 0/1/2, 5 s expiry, anonymised summaries `Message {i}`); wait until the log counts the bubbles shown (the memory test's `shown_after` pattern); stop.
- [x] Run, record, commit `test(cpu): twenty notifications in a second`.

### Task 8: Gesture 5, an output plugged and unplugged (`tests/cpu/displays.rs`)

- [x] Test `output_plug_and_unplug_cpu`: `drive::hotplug` one cycle as two gestures (plug: to the new bar's `bar placed on`; unplug: to the line the memory test waits for).
- [x] Run, record, commit `test(cpu): an output plugged and unplugged`.

- [x] Lot 3 : Wi-Fi, Super+X and TUI, wallpaper, budgets set (Tasks 9–12)

  Done 2026-12-02. Every gesture has a budget from three pc-simu runs (`### CPU budgets (2026-12-01)` in `docs/measurements.md`, the reference table). `KNOWN_SPIKES`: startup 8.6 ms, Super+X panel open 9.7 ms (total 16.8 ms, the heaviest gesture: first target of the hunt). Review fixes: the wallpaper setter burns CPU so the children ticks are proven (60 ticks), the TUI Tab walk window holds the Diag refresh (6.3 ms, budget 27 ms), `check` reports total and burst together. Task 12: the memory suite has 3 failures that fail identically on base a3a15b39 (`shield_kill::at_rest_no_wakeups_after_a_recording`, `small_features::launcher_calc_pss_open_and_closed` and `launcher_prefixes_pss_open_and_closed`, open ≈ 2.0 MB over 1.5 MB) and one flake (`backends::at_rest_no_wakeups_with_the_keyboard_module`, 1 of 3): not this branch's, reported to the owner. The `record-rest` tests left 8 orphan `fake-record` scripts on pc-simu (killed by PID): the harness leak is still open.

### Task 9: Gesture 7, Wi-Fi detail with 40 access points (`tests/cpu/quick.rs`)

- [x] Test `wifi_detail_forty_networks_cpu`: `FakeNetworkManager::serve(&bus, forty_networks(), vec![])`, `wifi_bar`, quick panel opened as `quick_wifi_pss_detail_open_and_closed` does; two gestures: panel open, detail open (until `detail_read(&nm, 40)`).
- [x] Run, record, commit `test(cpu): quick settings and the Wi-Fi detail with 40 networks`.

### Task 10: Gestures 8 and 9 (`tests/cpu/tools.rs`, `crates/alpheus/tests/cpu.rs`)

- [x] Test `super_x_panel_open_cpu` (daemon): `tools_mem_start`, `launcher(&sway, &Request::Tools)` → `Reply::Done`, to its shown line.
- [x] Test `the_control_center_tui_open_cpu` in **`crates/alpheus/tests/cpu.rs`** (its own small harness, the pty and fakes of `crates/alpheus/tests/memory.rs` via `#[path = "support/..."]` or a copied minimal opener; no shared crate): `runtime_ns` of the `alpheus --managed` child from spawn until the first full frame the memory test waits for, then one Tab walk. Its own `require_release`. The probe functions are copied as a small `support/cpu.rs` (they are 40 lines; a shared test crate is out of scope, spec "Calls made").
- [x] Test `wallpaper_change_cpu` (daemon): the fake setter of `memory/tools.rs` (`wallpaper_mem_setup`, moved to `drive`), one change; daemon CPU plus the replaced setter's ticks through the daemon's `children_ticks` (Review Focus 3: assert the children delta is read, even if 0, and that the old setter PID is gone).
- [x] Run both suites, record, commit `test(cpu): Super+X, the control center TUI and a wallpaper change`.

### Task 11: Budgets from three runs, and the proof they bite

**Files:** every `tests/cpu/*.rs`, `crates/alpheus/tests/cpu.rs`, `docs/measurements.md`

- [x] **Step 1:** On pc-simu (`ssh pc-simu-vpn`, the owner's checkout per memory "pc-simu", under `flock -o` of the memory lock, `nice -n 19`), three runs of both suites; collect every `cpu` line.
- [x] **Step 2:** Each `*_MAX` constant = `max(2 × median, median + 20 ms)`, rounded up to the ms, comment: `// median M ms of three runs on pc-simu (2026-12-..), twice it or +20 ms: catches a doubling, not noise`. `KNOWN_SPIKES` gets every gesture whose median burst exceeds `SPIKE`.
- [x] **Step 3 (mutation):** in a scratch copy of the tree (never committed), add a 30 ms spin (`let t = Instant::now(); while t.elapsed() < Duration::from_millis(30) {}`) to the theme reload handler; the theme test fails on the burst check; also double the work (spin 2 × median) to fail the total; revert. Record both failures in the commit body.
- [x] **Step 4:** Unmutated, three full runs pass.
  Note: the burst mutation used a 15 ms spin (not 30) because `check` asserted the total first; fixed by evaluating both limits (`check` reports the total and the burst together).
- [x] **Step 5:** Fill the `## CPU` table in `docs/measurements.md` (median and range of total, burst, wait; pc-simu, release, three runs).
- [x] **Step 6: Commit** `test(cpu): budgets from three runs on pc-simu`.

### Task 12: Memory suite unchanged

- [x] Full memory suite once on pc-simu (`--include-ignored --test-threads=1`, `flock -o`): same pass count as on `main`; any failure rerun alone three times with `--exact` (it moved helpers in Task 1). No commit unless a doc figure changes.

- [x] Lot 4 : outside pieces, setters and hyprlock (Tasks 13–15)

  Done 2026-12-02. `swww` is `awww` in the pinned nixpkgs (alias renamed). Setters on a 4K image
  (pc-simu): swaybg ~140 ms and 4.0 MB, wbg ~112 ms and 8.4 MB, awww ~165 ms and 12.0 MB. hyprlock
  0.9.6 runs headless on software GL with the owner's config (copy with `cmd[...]` labels neutralised
  and fingerprint off): ~0.4 s to lock, 199 MB locked, ~60 frames/s while locked; animations off cut
  the unlock from ~470 to 39 ms. Still for the owner: hyprlock measured by hand on the X230t (nested
  sway), and the `grace` option hyprlock 0.9.6 calls unknown. polkit-gnome on the X230t: 20 ms CPU per
  10 min at rest, PSS 17.3 MiB (7.2 MiB anonymous); recommendation in the audit's `#polkit-agent`.

### Task 13: Test-only tools in the dev shell

- [x] `flake.nix` devShell: `pkgs.swaybg pkgs.wbg pkgs.swww pkgs.hyprlock pkgs.perf` (or `pkgs.linuxPackages.perf` if `pkgs.perf` is missing in the pinned nixpkgs), each with a `# test-only:` comment (the CPU suite's outside pieces, never in a package). `flake.lock` unchanged (`git diff --stat flake.lock` empty). `nix flake check` passes.
- [x] Commit `build(nix): the outside pieces and perf in the dev shell, test-only`.

### Task 14: Wallpaper setters compared (`tests/cpu/outside.rs`)

- [x] Fixture: a 3840 × 2160 PNG generated by the test into the runtime dir (no committed image; a plain gradient written with the `png` crate only if it is already a dev-dependency, else a PPM converted by nothing: setters that refuse PPM get a PNG written by a minimal stored-deflate encoder in the test — implementer picks the cheapest and says which).
- [x] Test `wallpaper_setters_compared`: for each of swaybg, wbg, swww (`swww-daemon` then `swww img`): `skip` if absent; start on the headless sway, CPU of setting the image (spawn to `exit` or to steady state 2 s), then PSS at rest 3 s later; print one line per setter. No budget (outside piece), the figures go to the docs.
- [x] Commit `test(cpu): the wallpaper setters compared on a 4K image`.

### Task 15: hyprlock, and the written recommendations

- [x] Test `hyprlock_lock_and_unlock`: `skip` unless `ALPHEUS_HYPRLOCK_CONF` names a readable file; copy it into the runtime dir (read only, the source never touched), replace every `path =` value with a neutral generated image and `screenshot` left as is; start hyprlock on the headless sway (`offers("ext_session_lock_manager_v1")` else skip); CPU and wait until locked (sway reports the lock), PSS while locked, unlock (`hyprlock` killed by its own PID with SIGUSR1, its documented unlock signal), CPU of the unlock. If hyprlock cannot start headless (no EGL), the test skips with that reason and the measure is done once by hand on pc-simu in a nested sway; the doc says so.
- [x] Docs: `docs/features/wallpaper.md` gets a "Which setter" paragraph from Task 14's figures; a note for the owner `docs/superpowers/audits/2026-12-01-cpu-spikes.md#hyprlock` (blur passes, screenshot, fade) — never an edit of the owner's config.
- [x] Commit `test(cpu): hyprlock lock and unlock` then `docs(wallpaper): which setter is lightest`.

### Task 15b: The polkit agent at rest (owner's request, 2026-12-01)

The owner wants to know what `polkit-gnome-authentication-agent-1` costs, as a step towards leaving the GNOME pieces; Xwayland, fwupd, cups, udisks, greetd and the other services are out of scope (owner, 2026-12-01).

- [x] On the X230t, read only: PSS (`/proc/<pid>/smaps_rollup`, the agent runs as the owner's user, no root needed) and CPU over 10 minutes at rest (`/proc/<pid>/stat` utime+stime before and after) of the running polkit agent. Never signal it, never register another agent on the real system bus (that would replace the owner's).
- [x] Prior art, no install: the running GNOME agent and the lighter agents (e.g. lxqt-policykit, mate-polkit, soteria, hyprpolkitagent): toolkit, the libraries the running agent actually maps (`/proc/<pid>/maps`, its own user's process), dependency closure size from `nix path-info -rS` of the nixpkgs attribute (a store query, nothing started), maintenance state.
- [x] The minimum an agent needs (owner, 2026-12-01: "there is a world where rewriting it is very interesting"): the D-Bus calls (`RegisterAuthenticationAgent`, `BeginAuthentication`, `CancelAuthentication`), how the password reaches PAM (`polkit-agent-helper-1`, or its socket-activated form in recent polkit: check the pinned version), what an alpheus prompt would reuse (zbus, the launcher's keyboard-exclusive surface) and what it would add. Input for a later `/flow conception`, no design here.
- [x] A section `#polkit-agent` in `docs/superpowers/audits/2026-12-01-cpu-spikes.md`: the figures, the alternatives, a recommendation for the owner (a swap is a nixos-config change the owner makes; an agent inside alpheus would be a system replacement, against the 2026-10-11 refocus: only on the owner's explicit decision).
- [x] Commit `docs(audit): the polkit agent at rest and lighter alternatives`.

- [x] Lot 5 : the hunt (Tasks 16–18)

  Task 16 done 2026-12-02 (`0cba8c3c` hook, `63ef8ac9` audit `#heavy-gestures`). Owner's calls on the
  audit, 2026-12-02: glyph hinting untouched (no atlas, no hinting off); Super+X states stay read
  before the first frame; the unplug's apply to (0,0) is wanted (layout normalised by `geometry.rs`):
  only the wrong "sends nothing" comments and `drive::hotplug`'s wait are fixed. Task 17 findings, in
  order: keep the keyboard bound between launcher opens (Compose table parsed once), font inventory
  filtered by file name before parsing, the ranker lowercases each entry once, the hotplug wait.

  Lot 5 done 2026-12-03. Task 17: `a42b66b9` keyboard kept after a launcher close and no Compose
  parse on a seat without a keyboard (Super+X open 17.4 -> 15.9 ms, reopen 17.1 -> 14.2, burst 7.9 ->
  5.0), released at a keymap change while closed (`a66d350a`); `7f7f1fe4` fonts parsed by file name
  (start 8.4 -> 4.9 ms, burst 7.6 -> 3.9); `6ad16a18` ranker ASCII fold (~0.08 ms a key); hotplug
  waits and profiles fixed (`9bf06e6c`, `d58c2bcc`). `KNOWN_SPIKES` is empty. **Open for the owner:**
  the kept keyboard holds ~116 KB resident after the first launcher open (Task 17 said "RAM not
  raised"; ARCHITECTURE invariant 3, `decisions.md` ~1664 and the guardrails row still say a closed
  launcher owns no keyboard): keep it and amend those texts, or revert to the release at close.
  **Owner's call, 2026-12-03: keep it;** the texts are amended (`decisions.md`, "The launcher keeps
  its keyboard after a close").
  Task 18 on pc-simu: both CPU suites green (22 and 5); memory suite 110/113, the two launcher PSS
  failures known on base, `res_priv_disp::at_rest_no_wakeups_after_the_resources_popup` a flake that
  fails 1 in 5 on base b384f5cc and on the branch alike. Found for the owner: with the old hotplug
  layout, PSS grew ~100 KB from 20 to 40 cycles on base too; it disappears when the unplug sends no
  apply, so the displays apply path keeps memory (not fixed here).

### Task 16: Profile the heaviest gestures

Also an input from Lot 2's review (2026-12-01): after an unplug, HEADLESS-1 moves from (1920,0) to (0,0) at the end of the 500 ms displays debounce, although `drive.rs:132` and `memory/res_priv_disp.rs:525-526` say the lone profile "sends nothing", and `control.rs`'s `is_noop` branch says "nothing sent" yet returns `self.send(...)`. Find which side moves the head (daemon or sway); if the daemon sends a needless apply, it is a Task 17 finding. `drive::hotplug` waits for (1920,0) after the unplug: true only before the debounce ends, a latent flake on a slow machine; fix the wait with the finding.

- [x] On pc-simu, from the `## CPU` table: the three to five gestures with the highest burst (then total). For each, `perf record -e cycles:u -g --call-graph dwarf -p <daemon pid>` around one gesture driven by its test (a `CPU_PERF=1` env read by the test only, which prints the PID and waits for Enter before and after; never the owner's session). `perf report --no-children --stdio | head -60` summaries.
- [x] Write `docs/superpowers/audits/2026-12-01-cpu-spikes.md`: per gesture, the figure, the top frames, the suspected cause, the proposed fix and whether it is visible to the user. Any fix visible to the user: stop and ask the owner.
- [x] Commit `docs(audit): where the CPU of each heavy gesture goes`.

### Task 17: One fix per finding (repeat per finding)

- [x] Write or extend the gesture's test so that it fails for the right reason (the `KNOWN_SPIKES` entry removed: the burst check then fails on `SPIKE`).
- [x] Fix in the daemon; no thread, timer, polling or dependency added; RAM not raised.
- [x] Measure back to back against the base commit built in its own target dir (`docs/measurements.md` method): the gesture's total and burst before/after, three runs each, in the commit body and the `## CPU` table.
- [x] Commit `perf(<scope>): <what the fix does>`.

### Task 18: The hunt's end

- [x] `KNOWN_SPIKES` is empty, or each remaining entry has the owner's written decision next to it.
- [x] Full memory suite and both CPU suites on pc-simu: green (three-rerun rule for a single failure).
- [x] Commit any figure update to `docs/measurements.md`.

- [x] Lot 6 : the X230t factor (unblocked 2026-12-01: update done; first factor from Lot 1's gestures, see the note under Lot 1)

  Lot 6 measured 2026-12-03 on the X230t: `X230T_FACTOR` is **3** (median burst ratio 2.2), so `SPIKE`
  will be 16 / 3 = 5 ms. Not committed yet. The Super+X open is over it (burst 15.1 ms on the X230t,
  6.3 ms on pc-simu). Owner's call 2026-12-03: hunt that open now. Result: profiled on the X230t
  (audit, "2026-12-03: the first open on the X230t"): a cold glyph cache in the first frame (hinting,
  shaping) plus the request's launcher.toml parse; no invisible fix lowers the merged burst under
  5 ms on pc-simu without raising resident RAM or adding start work, so no code change and the
  decision is back with the owner (options in the audit). Pending: pc-simu rerun of both CPU suites
  and the memory suite, then `X230T_FACTOR` = 3 and the Lot 6 measurements section.

  **Owner's calls, 2026-12-03 evening:** the Super+X first open goes into `KNOWN_SPIKES` with that
  decision written next to it (once per session, nothing visible; the reopen is under the line). A
  `LauncherConfig` cache by mtime was tried and dropped: on the X230t the open moved from 32.1-37.4 to
  26.7-35.8 ms total and 7.0-8.4 to 7.1-15.2 ms burst, within noise, for ~21 KB resident filled at start.

  **Final review (of `main..08d3961a`) fixed the same evening**, reviewed again (no Critical, no
  Important): kept-keyboard texts (`08d3961a`, `ce246146`); the two headless crash tests release
  through a popup's close (`6daa0c8a`, `933b02bc`); a half-typed dead key is reset at the next open
  (`acee8cbc`, `2e7fc708`); the nothing-measured guard per half (`07a05f17`); `CPU_PERF` own-process
  hang (`ca462374`); the keyboard capability pre-check (`bc4fa6a5`); the hotplug memory test renamed
  plug/unplug only (`f84d1332`) and a `Pss_Anon` bound on the apply path (`f699c49a`; the earlier
  ~100 KB growth not reproduced in anonymous memory, the unplug-side apply not covered); docs
  (`c9649398`, `adabae17`). Measured on the P16 and the X230t only.

  **Done the night of 2026-12-03 without pc-simu (unreachable):** `8deefbe4` sets `X230T_FACTOR` = 3
  (median of twelve burst ratios 2.2, highest 4.7 for the notifications), `SPIKE` 5 ms, the Super+X
  first open in `KNOWN_SPIKES` at 6.8 ms (pc-simu's Lot 5 high) with the owner's decision, each
  budget's comment with the X230t median, and `docs/measurements.md` "X230t factor, every gesture"
  plus the reference table's stale rows. Checked on the P16: fmt, the non-ignored tests of both CPU
  suites and `cpu_probe` (`SAMPLE_EVERY <= SPIKE / 4` holds at 5 ms). Not run: clippy, the suites.

  **Done 2026-12-03, pc-simu still unreachable (owner: go on the P16):** clippy and fmt clean;
  both CPU suites six times and the memory suite three times on the P16 (`fc0cfae6`, measurements
  "The factor 3 on the P16"): every median burst under 5 ms, the Super+X reopen failed once at
  5.1 ms and passed three times alone; the memory suite's three repeated failures fail the same way
  on the base `a3a15b39`, so they belong to the P16. One reviewer on `8deefbe4` and `fc0cfae6`: no
  Critical, no Important; the minor wording fixes applied. Still due when pc-simu is back: both CPU
  suites there with the factor 3, before the budgets are read again (the reopen sits at the line).
  `main` merged into the branch (`44f9aee9`), no conflict; on the merge, on the P16: fmt, clippy,
  workspace tests, the headless suite (358), both CPU suites three times and `nix flake check` pass.
  Memory suite: the three P16 failures above, plus `quick::osd_kinds_pss_off_and_on` (anonymous
  memory at the default bimodal, ~1,050 or ~1,150 KB, so 92-100 KB kept against 64 KB), which fails
  alone two runs in three on the merge and one in three on `main` itself: unstable on the P16
  before this branch, left for the owner. Next: the merge into `main` on the owner's go.

### Task 19: Measure the factor

- [x] On the X230t (its own clone, built from the P16 with `--target-host` if needed, no session touched): the daemon's CPU suite once, three runs. Ratio per gesture = X230t median / pc-simu median; record per gesture in `docs/measurements.md`.
- [x] `X230T_FACTOR` = the lowest whole number ≥ the median of the per-gesture **burst** ratios (Lot 2 review: a compute-bound burst may scale nearer 2.8 than the start's 1.6; check the highest ratio too and say if one gesture alone would cross a frame); `SPIKE` follows; budgets' comments say what each means on the X230t. If a gesture now has a burst over `SPIKE`, it returns to Task 17.
- [x] Commit `test(cpu): the X230t factor measured`.

Then: final review of the whole branch in its own session; merge only on the owner's go.

## Calls made in planning (owner may correct)

- Gesture 8 reduced to Super+X and the TUI, the surface being gone.
- `KNOWN_SPIKES` (a burst over the line recorded and held, not hidden) so the suite is green and useful before the hunt ends.
- The outside tools and `perf` enter the dev shell, test-only; no `flake.lock` change.
- Provisional `X230T_FACTOR = 4`.
- The TUI's probe is a small copy in `crates/alpheus/tests/support/`, not a shared test crate.
