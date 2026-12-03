# alpheus-lock against hyprlock, measured back to back (2026-12-03)

The acceptance of [the second attempt's design](../specs/2026-12-03-lock-screen-design.md#acceptance-better-than-hyprlock):
the lock is kept only if it measures better than hyprlock. It does, on every criterion.

## Harness

- **Machine.** The X230t (ThinkPad, i5-3320M, 4 threads, NixOS), 2026-12-03 23:02 to 23:13, one
  sitting, `nice -n 19`, under `flock -o /tmp/alpheus-memory.lock`. Load was at most 0.67 before each
  round.
- **Method.** Three rounds, alternating lock then hyprlock, both in the same isolated headless sway
  of `crates/alpheus-lock/tests/common` (cleared environment, temporary `XDG_RUNTIME_DIR`, own process
  group). One output of 1280x720 unless a row says otherwise. Medians of the three.
- **Commits.** alpheus-lock at `d2308d8d` (`feat/lock-v2`), release build. hyprlock: the test
  `outside::hyprlock_lock_and_unlock` of `crates/alpheus-daemon/tests/cpu/outside.rs` at `a27d60d2`
  (`feat/cpu-spikes`), hyprlock from the system, run with the owner's own configuration file.
- **Lock's tests.** `crates/alpheus-lock/tests/acceptance.rs` (`lock_cpu_and_time`) and
  `tests/memory.rs` (`pss_locked_3_outputs_within_10_mb`, `an_output_costs_its_content_only`,
  `twenty_wrong_attempts_do_not_grow`, `idle_between_minutes_it_never_wakes`,
  `wakeups_over_two_minutes`), `--test-threads=1`.

## Figures

| Measure | alpheus-lock r1 / r2 / r3 | median | hyprlock r1 / r2 / r3 | median |
|---|---|---|---|---|
| CPU to lock (ms) | 13.7 / 13.7 / 15.0 | **13.7** | 204.5 / 458.5 / 203.6 | 204.5 |
| Time to lock (ms) | 808 / 807 / 820 | **808** | 2213 / 3456 / 2211 | 2213 |
| CPU locked, per 2 s (ms) | 2.4 / 2.5 / 3.0 | **2.5** | 1928.4 / 1762.2 / 2081.2 | 1928.4 |
| PSS locked, 1 output (KB) | 5375 / 5327 / 5327 | **5327** | 112631 / 110703 / 112831 | 112631 |
| PSS locked, 3 outputs (KB) | 5911 / 5847 / 5847 | **5847** | not measured | |
| PSS per extra output (KB) | 268 / 260 / 234 | **260** | not measured | |
| PSS 3 outputs, with the authentication children (KB) | 5831 / 5911 / 5843 | **5843** | not measured | |
| 20 wrong attempts, anonymous growth (KB) | +52 / +4 / +0 | **+4** | not measured | |
| Idle 40 s between minute ticks: wake-ups, CPU | 0, 0 ns / 0, 0 ns / 0, 0 ns | **0, 0** | not measured | |
| Wake-ups over 120 s | 4 | **4** | not measured | |
| CPU of the unlock (ms) | 29.5 / 41.9 / 33.7 | **33.7** | 740.2 / 742.1 / 715.5 | 740.2 |
| Time of the unlock (ms) | not comparable (see below) | | 843 / 899 / 833 | 843 |

hyprlock's burst while locking (CPU sampled during the lock): 94.2 / 71.1 / 85.3 ms. The lock has no
sampler there, so it has no burst figure. The test of hyprlock prints no wake-ups, no 3-output
figure and no attempt growth: those cells are "not measured", not zero.

An earlier local run on the P16 (one run, not part of the medians): PSS on 3 outputs 5578 KB, lock
CPU 8.1 ms, time to lock 305 ms.

## Verdicts

1. **PSS locked on 3 outputs at most 10 MB, and at most 1 MB per extra output: pass.** 5843 KB with
   the authentication children counted (bound 10240 KB); 260 KB per extra output at scale 1
   (bound 1024 KB), which does not depend on the output's size.
2. **Zero wake-ups locked and idle: pass.** 0 wake-ups and 0 ns of CPU in 40 s between two minute
   ticks, in all three rounds; over 120 s the 4 wake-ups are the minute ticks and the lock's own
   (bound 5). Against 1928 ms of CPU per 2 s for hyprlock.
3. **CPU to lock and time to lock below hyprlock's: pass.** 13.7 ms against 204.5 ms (15 times
   less) and 808 ms against 2213 ms (2.7 times less).
4. **20 wrong attempts do not grow memory: pass.** +52 / +4 / +0 KB of anonymous memory after the
   warm-up (bound 256 KB).

## Caveats

- **No GPU in the harness.** The headless sway renders in software, so hyprlock draws in software
  too: its locked CPU and its PSS are higher here than they would be on a session with a GPU. The
  comparison holds for the same harness, not for a real session; Step 3 below is that check.
- **"Locked CPU per 2 s" is a settling window.** The lock's 2.5 ms is read in the 2 s right after
  it locks, which still holds the first paint's tail. Acceptance 2 (idle) is judged by the 40 s
  idle test, 0 wake-ups and 0 ns.
- **The unlock's clock differs.** The lock's CPU is read over the unlock but its wall time starts
  after the typing, so its "0 ms" is not comparable with hyprlock's 843 ms; only the CPU figures
  (33.7 against 740.2 ms) are compared. The spread, 29.5 to 41.9 ms, is noise at that size.
- **hyprlock's round 2 is slow** (458.5 ms to lock, 3456 ms), which is why medians are used.
- **One sitting, one machine.** Three rounds each; the spread of the lock's figures is small, so no
  more rounds were run.

## Step 3: the X230t on a real session (the owner's, by hand)

Not done by the agent: it needs the owner's session. On the X230t, in a nested sway or in Mango,
never over the working session without another way in (a second TTY):

- [ ] Build `alpheus-lock` from `feat/lock-v2` (`nix build .#alpheus-lock`) and note the commit.
- [ ] Start a nested compositor (`sway` in a window) with one output; run `alpheus-lock &` in it,
      once the session shows locked, read `ps -o pid,pss,rss,cmd -C alpheus-lock` (its `PSS` is in
      KB, the authentication children are the other `alpheus-lock` lines: sum them): ________ KB.
- [ ] Idle for 60 s: `pidstat -w -p <pid> 1 60` (a few voluntary context switches in all, one per
      minute tick): ________ switches in 60 s.
- [ ] Type the password: the session unlocks and `alpheus-lock` exits 0.
- [ ] Repeat with `hyprlock` in the same nested compositor: PSS ________ KB, switches in 60 s
      ________ (`pidstat -w -p <pid> 1 60`), CPU while idle (`pidstat -u -p <pid> 1 60`) ________ %.
- [ ] Time from the start to the lock screen being visible, both: lock ________ ms, hyprlock
      ________ ms (a screen recording, or `date +%s%N` before the start and a screenshot after).
- [ ] The result recorded here, then the wiring of
      [the feature page](../../features/lock.md#wiring-for-the-owner).
