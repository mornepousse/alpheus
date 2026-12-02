# CPU spikes: audit notes

Date: 2026-12-01. Plan: `docs/superpowers/plans/2026-12-01-cpu-spikes.md`. Spec:
`docs/superpowers/specs/2026-12-01-cpu-spikes-design.md`.

Notes on the pieces alpheus does not own, measured by the CPU suite (`tests/cpu/`). They are advice
for the owner: nothing here edits a configuration. Every figure is pc-simu, release, one run per
variant unless said.

## hyprlock

Measured with `cpu::outside::hyprlock_lock_and_unlock`: hyprlock 0.9.6 started on a disposable
headless sway (one 1280 x 720 output) with a copy of the owner's configuration, locking, then
unlocked by SIGUSR1. **The renderer there is Mesa's software one** (no GPU, EGL warns that it finds
no driver): CPU time is therefore an upper bound of what a GPU machine spends on the CPU, and the
relative figures between variants are the useful part. On the X230t the cost is its own GPU and
CPU; it has not been measured there (to do by hand, in a nested sway, by the owner).

| Variant of the configuration | CPU to lock | CPU of the locked screen per 2 s | PSS locked | CPU of the unlock |
|------------------------------|-------------|----------------------------------|------------|-------------------|
| as it is (screenshot background, 3 blur passes) | 404 and 411 ms (bursts 136 and 191 ms) | 1,250 ms | 199 MB | 465 and 477 ms (burst 16 to 22 ms) |
| 1 blur pass | 395 ms | 1,238 ms | 199 MB | 472 ms |
| 0 blur passes | 424 ms | 1,242 ms | 199 MB | 466 ms |
| no password field | 396 ms | 1,179 ms | 197 MB | 454 ms |
| `fade_on_empty = false` | 397 ms | 1,257 ms | 199 MB | 467 ms |
| a 4K image instead of the screenshot (3 blur passes) | 2,334 ms (burst 1,795 ms) | 1,285 ms | 236 MB | 849 ms |
| a 4K image, 0 blur passes | 2,337 ms (burst 1,795 ms) | 992 ms | 235 MB | 849 ms |
| `animations { enabled = false }` added (two runs) | 402 ms | 1,252 and 1,258 ms | 199 MB | 39 ms |

What it says:

- **Locked, hyprlock draws every frame**: about 60 frames a second, 1.25 s of CPU every two
  seconds (62 % of one core in software GL), whatever the configuration. No variant moves
  that figure by more than about a fifth (the largest drop: a 4K image with no blur, 992 ms). Its resident
  memory is 200 MB, most of it Mesa and the textures. A screen locked for hours is the cost to
  look at; the settings below cannot remove it.
- **Blur passes**: no effect with the screenshot background (0, 1 and 3 passes read the same, within
  noise), about a quarter of the locked cost with a 4K image (992 against 1,285 ms). Keep the
  passes as they are, or lower them only if you change the background to an image.
- **Screenshot**: the cheapest background by far. Replacing it by a 4K image costs one
  1.8 s burst on the lock (the image is decoded in one go, on hyprlock's only rendering thread: the
  lock appears late) and 37 MB more resident. If you want a picture, take one at the panel's size.
- **Fade**: `fade_on_empty` (the password field's fade) is invisible in these figures. The lock and
  unlock animations are not: turning hyprlock's `animations` off cuts the unlock's CPU from about
  470 to 39 ms and changes nothing else. The wait itself (about 2.4 s to lock, 2.5 to 3 s to be
  gone after the signal) stays the same with or without the animations, so it is something else
  (software GL start and stop); it is not measured on a GPU.
- The configuration sets `grace` in `general`: hyprlock 0.9.6 reports that option as unknown
  (`general:grace`), it may belong to a newer release or to another section. Check against the
  version that ships on the machines.
