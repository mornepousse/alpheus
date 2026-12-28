# alpheus-lock, second attempt (design)

Status: draft for the owner's review, 2026-12-03. Supersedes the 2026-10-09 design
(`git show 794b9d0:docs/specs/2026-10-09-alpheus-lock-design.md`) where the two differ; where this
file is silent, the 2026-10-09 design holds.

## Intent

Replace hyprlock with `alpheus-lock`, a small separate binary that locks the session through
`ext-session-lock-v1`. The first attempt (branch `feat/lock`, now only reachable as commit 794b9d0)
was finished, reviewed and found safe, then paused on 2026-10-10 for one reason: it drew a
whole-output shm buffer per output (≈ 9 MB on one 1280×720 output, ≈ 16 MB on three, ≈ 8 MB more
per 1920×1080 output). This attempt keeps everything that was approved and redoes only the drawing.

**It is kept only if it measures better than hyprlock** (owner, 2026-12-03). If it does not, it is not
merged.

## The bar to beat (hyprlock 0.9.6)

From `docs/superpowers/audits/2026-12-01-cpu-spikes.md` § hyprlock (branch `feat/cpu-spikes`),
headless sway, one 1280×720 output, Mesa software GL, the owner's configuration:

| | hyprlock |
|---|---|
| PSS locked | ≈ 199 MB |
| CPU while locked | ≈ 1,250 ms per 2 s (redraws at ≈ 60 fps, whatever the settings) |
| CPU to lock | ≈ 400 ms |
| CPU of the unlock | ≈ 470 ms (39 ms with animations off) |
| Time to lock | ≈ 2.4 s |

## Goals

- Every output covered by a solid theme-coloured background (`bar_bg`), the clock (`HH:MM`) and
  date on every output, the password field and the Caps Lock indicator on the active one: the
  2026-10-09 design, § 2, unchanged except for how it is drawn.
- Security exactly as in the 2026-10-09 design, §§ 1 and 3: PAM in a child forked before any thread
  or Wayland connection, one `unlock_and_destroy` call right after the child's OK, a crash or a dead
  connection leaves the session locked, the password in a 1 KiB `mlock`ed buffer wiped after use and
  never logged, no fingerprint ever.
- Nothing resident while unlocked; one wake-up per minute while locked and idle.

## Acceptance: "better than hyprlock"

Measured in release, back to back with hyprlock on the same headless harness
(`docs/measurements.md`), and once by hand on the X230t (real GPU):

1. **PSS locked, 3 outputs, ≤ 10 MB**, and the per-output cost no longer depends on the output's
   size: adding an output costs the content buffer only (target ≤ 1 MB per output), not a
   whole-output buffer.
2. **CPU while locked and idle**: zero wake-ups between two minute ticks; the per-2 s CPU figure
   rounds to 0 ms against hyprlock's 1,250.
3. **CPU to lock and time to lock** both below hyprlock's on the same harness.
4. **20 wrong attempts** do not grow memory beyond the warm-up (as the first attempt's test).

Any criterion failed → the branch is not merged; the figures go into the audit file instead.

## Approaches considered

1. **Port the 794b9d0 crate onto current `main` and redo the drawing.** Chosen (owner, 2026-12-03).
   The security part (PAM child, wire, field, hardening, lock file, guardrails) was approved and
   reviewed; re-deriving it would cost a second review of the riskiest code for the same result.
2. Rewrite from a fresh spec, the old code as reference only. Rejected: same result, twice the risk
   on PAM and hardening.
3. Lock from inside the resident bar daemon. Rejected: the PAM child cannot be forked before threads
   exist there, and a flaw in the daemon would reach the password.

Backgrounds considered: a solid theme colour (chosen, owner 2026-12-03); a blurred low-resolution
screenshot (screencopy, ≈ 0.5 MB per output); a blurred wallpaper. The last two are out of scope.

## What changes from 794b9d0

### The drawing (the reason for this attempt)

- **Background**: the lock surface itself carries a 1×1 buffer of `bar_bg`, scaled to the output by
  `wp_viewporter`, the way `alpheus-paint`'s `Scrim` already scales its 1×1 buffer
  (`crates/alpheus-paint/src/overlay.rs`). `wp_single_pixel_buffer_manager_v1` is an equivalent the
  builder may use instead; Mango (wlroots 0.20) and sway offer both.
- **Content**: one `wl_subsurface` per lock surface, centred, holding a buffer just large enough for
  the clock, the date and, on the active output, the field and Caps Lock line. Only that buffer is
  repainted (once a minute, or on a key). Its size follows the output's scale.
- **First task, before any porting: prove the protocol accepts it.** `ext-session-lock-v1` requires
  the lock surface's size to match the configure; with a viewport the surface size is the viewport's
  destination, which should satisfy it. A small headless test on the isolated sway (and the owner's
  check on Mango) settles it. If the compositor refuses, stop and come back to the owner: the
  fallback is a full-size buffer, which is the first attempt's cost and fails acceptance 1.

### The port

- Crate and module names of today (`alpheus-common`, `alpheus-daemon`, `alpheus-paint`); depend on
  `alpheus-paint` for fonts and pixels rather than on the daemon crate if that is enough.
- smithay-client-toolkit 0.21 (the first attempt used 0.20).
- The headless harness of `crates/alpheus-daemon/tests/common` (or its current equivalent), with the
  `proc_dir` rule of the kill list.
- The final-review fix wave of the first attempt was recorded in a progress file that no longer
  exists; the builder reads the fix commits in `git log 794b9d0 -- crates/alpheus-lock` and the
  reviewer of this attempt runs a fresh final review instead.

### Unchanged from the 2026-10-09 design

Process and protocol (§ 1), screen content and keys (§ 2), authentication (§ 3), robustness (§ 5),
tests (§ 6) and out of scope (§ 7), except that the measurement in § 6 is now the acceptance above,
and the memory and wake-up tests of the first attempt are rewritten against the new bounds.

## Wiring (the owner's, in nixos-config; never edited from here)

As the 2026-10-09 design § 4, updated for today's sessions: Mango by default on the three machines,
sway as fallback. A note for the owner is written at the end, not a change.

## Non-goals and anti-goals

- No blur, screenshot, wallpaper, animation, avatar, media controls, greeter (out of scope).
- Anti-goal: a lock screen that is lighter but can be unlocked by anything but PAM, or that shows
  an unlocked-looking screen when the compositor refused the lock.
- Anti-goal: merging it when it does not meet the acceptance.

## Left to the builder

- 1×1 shm versus single-pixel-buffer for the background.
- The content buffer's exact size and layout, as long as text is not clipped at scale 1 to 2.
- Whether the lock links `alpheus-paint` alone or needs pieces still in `alpheus-daemon`.

## Settled after the builder check (calls made by the agent, for the owner to check)

- **No plan B if the compositor refuses the viewport.** Every other background (a full-size buffer,
  even of one colour, is touched to fill it) costs the first attempt's memory and fails acceptance 1.
  The first task is therefore a go/no-go gate: on refusal the work stops, the finding is written in
  the audit file, and nothing is merged.
- **Acceptance 1 is a hard limit, with cosmic-text kept.** The first attempt read ≈ 9.1 MB on one
  output of which ≈ 3.5 MB was the whole-output buffer, so the base is ≈ 5.6 MB; three small content
  buffers keep three outputs well under 10 MB. No other text path is needed.
- **How PSS is counted**: the locker's PSS plus its authentication children's, summed, against
  hyprlock's single-process PSS on the same harness (libraries counted the same way in both).
- **"Idle" means no key held and no message shown.** Key repeat (Backspace) and the 2 s
  "Wrong password" timer run only while typing or right after an attempt; acceptance 2 is measured
  idle. The minute tick stays the first attempt's `CLOCK_REALTIME` timerfd (commit 9e3d7502), so a
  resume or a clock jump shows the right time.
- **The first attempt's fixes are its fix commits** (`git log 794b9d0 -- crates/alpheus-lock`, every
  `fix(lock):` subject); they come over with the port. A fresh final review of this branch replaces
  the lost fix-wave record.
- **The content subsurface has an empty input region**; keyboard focus and `wl_keyboard.enter` stay
  on the lock surface, the pointer stays ignored. A headless test checks that typing still reaches
  the field.
- **Scale**: integer `set_buffer_scale` from the output's scale, as the bar's popup does
  (`crates/alpheus-daemon/src/popup.rs`); no fractional-scale protocol.
- **History**: a branch from `main`; the first commit copies the crate from 794b9d0 as it was (its
  own commit, naming the source hash), then the port and the new drawing in their own commits. A
  local ref `archive/lock-v1` on 794b9d0 keeps the old history from `git gc` (local only, not pushed).
