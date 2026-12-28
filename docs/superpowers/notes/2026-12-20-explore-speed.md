# Explore, axis 1: felt speed on a weak machine

Step 1 of the exploration (`docs/superpowers/specs/2026-12-20-explore-existing-design.md`), axis 1:
the time from a key or command to the surface on screen, and the daemon's start to its first frame.

**Machine.** pc-simu (AMD Ryzen 9 5900X, 12 cores, 31 GB), measured under `flock -o
/tmp/alpheus-memory.lock` at `nice -n 19`, nothing else holding the lock. **The X230t (i5-3320M, the
reference potato) was unreachable: its figures are pending.** The CPU suite's own pairs give the
ratio to expect for daemon-side work: Super+X open 16.8 ms CPU on pc-simu against 34.6 ms on the
X230t, the quick panel 2 ms against 9.5 ms, a held volume key 4.4 ms against 16.1 ms
(`tests/cpu/tools.rs`, `quick.rs`, `sound.rs`): x2 to x4.5. Below, "x4" means "the pc-simu figure
times four", the cautious case.

**Commit.** `906412cc` (origin/main v0.4.11 + the spec), release build (`cargo test --release`).

**Method.** A throwaway `#[ignore]`d test file `crates/alpheus-daemon/tests/explore_speed.rs`, not
committed (a copy stays in the session's scratch), on the isolated harness (`tests/common`: a
disposable headless sway, cleared environment, temporary runtime dir, fake `pw-dump`, private
`dbus-daemon`). Five runs per scenario, each run a fresh sway and daemon, so "first" is the first of
a daemon's life and "second" is the next one in the same daemon after a close. Two end points per
gesture:

- **log**: the daemon's own line, polled every millisecond from the test (`poll_since`). For the
  launcher and the Tools menu it is the daemon's figure in the `launcher shown on … in N µs` line,
  logged right after the `commit` of the first buffer and counted from the socket's accept. For the
  quick panel (`quick shown`), the resources popup (`resources popup shown`), the OSD (`osd surface
  on`) and the bar (`bar placed on`) the line comes *before* the configure and the first buffer, so
  it is a lower bound only.
- **screen**: a committed frame seen by the headless sway. A thread runs `grim -g <region>` in a
  loop and compares each shot with a shot taken before the trigger; the figure is the end of the
  first shot that differs (upper bound). A grim shot waits for the output's next frame, so one shot
  takes 16 ms (measured, 60 Hz headless output): **every screen figure has one frame (~16.7 ms) of
  granularity**, and ~16–18 ms means "on screen at the first frame after the trigger".

Setups. Launcher and Tools: `drive::tools_mem_start` (every built-in shown, 40 user tool entries in
6 categories, 16 states, `Backend::Sway`), a virtual keyboard on the seat (so the first open pays the
keyboard bind and Compose parse a real seat pays), opened with `Request::Tools` / `Request::Toggle`
(what `alpheus-launch --tools` / `--toggle` send), closed with `Request::Close`. The harness has no
`.desktop` file: the launcher's first frame never waits on the scan (it runs on a thread after it),
so app count does not change this figure. Quick: same setup, `Request::Quick(Top)`. OSD: `OSD_BAR`,
one `pw-dump` volume delta on the fifo after the start-up grace. Resources: `modules =
["resources"]`, a click on the module. Control center: the daemon's managed window, the real `foot`
running the real release `alpheus` TUI under the daemon's cleared environment (no session tool on
PATH, no bus: the TUI's readers fail fast). The headless output is 1280x720.

Perception thresholds: under ~100 ms reads instant, 100–300 ms noticeable, over 300 ms slow.

## The grid

| Scenario | log median / max | screen median / max | Verdict | Evidence | Remedy idea |
|---|---|---|---|---|---|
| Daemon start → first bar frame | 5.7 / 6.6 ms (`bar placed on`, before the buffer) | 16.0 / 16.2 ms | ok (x4 ≈ 65 ms) | screen diff in the top strip at the first shot in all 5 runs; `theme:` line by 16 ms | — . Caveat: the harness bar has no tray, no real D-Bus and a warm page cache; a cold boot reads fonts from disk, which this does not see |
| Tools menu (Super+X), first open | 10.0 / 10.9 ms | 17.8 / 18.8 ms | ok (x4 ≈ 40 ms daemon side, under two frames) | `launcher shown on … in N µs`; screen at the first frame | — (the first-open burst is already a known, accepted spike: `cpu.rs` `KNOWN_SPIKES`) |
| Tools menu, second open | 5.9 / 6.0 ms | 17.7 / 18.2 ms | ok | same | — |
| Launcher (Mod+Space), first open | 5.6 / 5.7 ms | 17.5 / 18.0 ms | ok | same | — |
| Launcher, second open | 2.2 / 2.3 ms | 17.7 / 18.2 ms | ok | same | — |
| Quick panel (`--quick`), first open | 6.3 / 6.8 ms (`quick shown`, before the buffer) | 17.6 / 18.0 ms | ok | screen at the first frame | — |
| Quick panel, second open | 6.1 / 6.3 ms | 17.6 / 17.7 ms | ok | same | — |
| OSD on a volume change, first | 1.1 / 1.2 ms (`osd surface on`, the empty initial commit) | 16.6 / 16.8 ms | ok | delta written to the fake `pw-dump` → pill on screen at the first frame | — |
| OSD, second (after the pill's timeout) | 1.1 / 1.1 ms | 16.5 / 16.6 ms | ok | same | — |
| Resources popup, first open (click) | 2.6 / 2.8 ms (`resources popup shown`, before the buffer) | 16.1 / 16.7 ms | ok | screen at the first frame | — . See the harness note below: a first run read 304 ms, the harness's fault |
| Resources popup, second open | 2.6 / 3.0 ms | 16.1 / 16.1 ms | ok | same | — |
| Control center (Super+A), window mapped | 16.1 / 25.1 ms (sway tree shows `app_id alpheus`) | — | ok | `swaymsg get_tree` polled from the press | — |
| Control center, first content on screen | — | 39.2 / 50.1 ms | ok (x4 ≈ 160–200 ms: noticeable) | screen diff in the window's region | — |
| Control center, screen settled | — | 135.7 / 146.0 ms | **weak** (noticeable already on pc-simu; x4 ≈ 400–550 ms: slow on the X230t) | last change of the region within 2 s of the press; a steady ~96 ms between the first content and the settled screen in every run | `static`: the TUI's loop waits a full `TURN` (100 ms, `crates/alpheus-center/src/app/run.rs:297`, `event::poll(TURN)` in `run/terminal.rs:70`) before the turn that draws what the readers sent after the first frame. Waking the loop when a reader's mail arrives (or a short first wait, e.g. one shorter `poll` for the first turns) would bring the settled screen down to ~40 ms with no resident cost: the TUI is not resident and the loop keeps one timer. To confirm first: what the first frame lacks (placeholders?) and whether real readers (wpctl, nmcli) arrive later than these failing ones |

## Notes

- **Every daemon surface is on screen at the first frame after the trigger on pc-simu.** The daemon
  side is 1–11 ms; even at x4.5 the worst (the Tools menu's first open, 10 ms → ~45 ms) stays
  well under 100 ms. The screen figures are flat at one frame because the end point cannot see
  finer; the real margin is in the log column.
- **Harness surprise, not an alpheus defect:** the first `Sway::click` of a test creates the virtual
  pointer and sleeps 300 ms (`tests/common/sway.rs`, `ensure_pointer`), so a "first popup open by
  click" timed from the click reads ~304 ms. The figures above make the pointer with a click on the
  empty desktop first. A latency test that times a click must do the same.
- The OSD, quick, resources and bar log lines come before the first buffer: a test that wants the
  frame must look at the screen (as here), not at those lines. Only the launcher's line is at the
  commit.
- Not measured: a cold page cache (a cold boot, the first launcher open after login on a spinning
  disk), the launcher with hundreds of `.desktop` files (the scan is off the first frame's path),
  a session with tray items and real D-Bus services at start, the real compositor's frame pacing
  (Mango, Sway on hardware). The X230t run of the same file is the next step when it is reachable:
  same scenarios, binaries built on pc-simu.
