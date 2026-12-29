# The wallpaper

alpheus draws the wallpaper itself: a background layer surface on every output, the image covering
the output (cropped, centred), a solid colour under it or instead of it. Set `[wallpaper] dir` and the
colour shows at once; pick an image by name from the Tools menu and it replaces the colour once
decoded. alpheus starts no setter: swaybg, wbg and swww are no longer needed (and no longer started).

## Using it

Set `[wallpaper] dir` to a folder. Super+X shows **Wallpaper** in Utilities (no letter of its own:
`[tools] keys = { "wallpaper.pick" = "y" }` gives it one); type `/wall` to find it. Enter lists the
folder's images by name, sorted (`png`, `jpg`, `jpeg`; at most 2,000); type to filter, Enter draws
the one selected, after the box closed. The history keeps that you used the tool, never the file's
name. `color` (`#rrggbb`, default `#000000`) is what shows before any image, under a transparent
one, and when no image can be drawn.

**At login.** With `remember` (the default), the daemon draws the last choice again when it starts:
the colour first, at once, then the image once decoded. `then` is not run then (the colours it wrote
are already there). A remembered name that is no longer a listed image (a WebP from an older
version, a deleted file) is not drawn, one line says so and the name is kept.

**Outputs.** Every output gets the wallpaper, one frame per distinct buffer size (logical size
times the integer scale; no fractional scale). A hot-plugged output shows the colour at once, then
the image; a resolution or scale change draws it again at the new size. Outputs of the same size
share one frame.

**Rotation.** `alpheus-launch --wallpaper next` draws the image after the last one drawn
(remembered, or in memory with `remember = false`; the first when none), then runs `then`. An image
it cannot read is skipped for the next one, once round the folder, and a bubble says `image
unreadable, skipped` (`image unreadable` when no other image could be drawn). Call it
from a cron line or a systemd user timer
([../cli.md](../cli.md#alpheus-launch-scripting-bridge-to-the-daemon) has both). The daemon has no
timer of its own. The verb answers once the decode has started: an image that cannot be drawn is
one log line, not an error to the caller.

**Upgrading from the setter.** `set` and `restart` are no longer accepted: a `launcher.toml` that
still holds one falls back to the defaults as a whole, with one log line naming the key (never its
value). A session that still starts a setter itself has two
background layers: remove that line, wherever it lives. For sway that is an `output * bg ...` line or
an `exec swaybg`; for Hyprland an `exec-once = swaybg ...` (or wbg, swww); for Mango a line of its
autostart; for any other session, its own autostart.

## What it does

- A bad file (unreadable, not a regular file, not an image, too large, unsupported) is refused with
  one fixed word and leaves the previous wallpaper or the colour; the remembered name is not
  replaced and `then` does not run.
- After a set that worked, the name is kept (`remember`) and `then` runs.
- The image is decoded once, on one short-lived `alpheus-wallpaper` thread, never on the event loop;
  the thread scales one frame per buffer size, the loop paints it into a fresh shm buffer, commits
  and frees it, then the thread scales the next. A newer set replaces a pending one and the one running is
  dropped when it ends. A resize does not stale a decode: a refresh is queued behind it, and a frame
  for a size no output has any more is skipped.
- Nothing is kept after the commit: no decoded image, no scaled pixels, no thread, no timer.
- A PNG much larger than the output (a big ratio) is scaled with 2-tap bilinear, which aliases on
  fine detail; a JPEG is first decoded at a 1/2, 1/4 or 1/8 scale, which averages as it goes.
- Limits, before any allocation: header at most 16384 x 16384, decoded image at most 64 MB. A
  progressive JPEG also holds full-resolution coefficients: at most 32 MB of them, counted from the
  frame header's sampling factors (a 4:2:0 file up to about 4,500 x 2,500, so a 3840 x 2160
  wallpaper passes; a 4:4:4 one only up to about 3,000 x 1,800), refused as too large above. A
  header that cannot be read is counted at full size. Grey, grey with alpha, palette, 16-bit and
  RGBA PNGs and CMYK JPEGs decode; alpha is blended over `color`. A JPEG is decoded at the smallest
  scale (1/8, 1/4, 1/2, 1) that still covers the largest output.
- `jpeg-decoder` starts a short detached thread per component of an image above 128 x 128, with no
  public switch to turn it off. They end with the decode; the memory suite checks that ten JPEG
  sets leave no more than 512 KB of anonymous memory behind.

## Configuration

`[wallpaper] dir` and `remember` are also settable from the control center (Settings › Launcher): a new folder creates or drops the backdrops at once and looks the remembered name up in it. An image still decoding at the change can land afterwards (the decode job has no cancel); the next pick replaces it. See [settings.md](settings.md).

`[wallpaper]` in `launcher.toml`, off by default: see
[../configuration.md](../configuration.md#wallpaper) (`dir`, `color`, `then`, `remember`).

## How it is built

- `features/wallpaper/mod.rs`, pure: `fill` (the element `{file}` of `then` replaced whole), `next_after`.
  It names what lives below it: the configuration and its checks (`alpheus-config/wallpaper.rs`), the folder's
  listing and the name guard (`alpheus-base/files/images.rs`: `list`, `resolve_dir`, `is_image_name`; `is_plain_name`).
- `features/wallpaper/decode/`, pure: `decode(path, sizes, under, deliver)` opens the file, refuses
  anything that is not a regular file (`fstat` of the opened file: a FIFO swapped in after the
  listing would block the thread), decodes through `png` or `jpeg-decoder` under the limits above,
  and hands `deliver` one frame per size: the size and a `fill` that scales the image cover-and-crop
  with bilinear taps (`cover_into`) straight into the buffer it is given. The decoded image is
  dropped after the last frame.
- `features/wallpaper/job/`, pure: the scheduler (`missing_sizes`: the physical sizes an output set still
  needs, deduplicated; one thread at a time, the latest request wins, stale generations dropped).
- `features/wallpaper/surface.rs`: one `Layer::Background` surface per output (namespace `alpheus-wallpaper`,
  anchored on all edges, exclusive zone -1, no keyboard, empty input region), painted with the
  colour first, then with each frame. A `Frame` (pool and buffer) is made on the decode thread, which
  draws into the pool's own pages: no pixel `Vec`, no copy, and no page fault of the pool on the loop.
- `features/wallpaper/app/mod.rs`: the glue on `App`: `wallpaper_apply`, the thread's `Mail` (a made
  `Frame`, which the loop only attaches and commits), the paint of each frame, the outputs coming and going, the outcome (`remember`, `then`). The hooks the compositor
  and the mail reach are guarded (`the_wallpaper_hooks_are_guarded`).
- The Tools menu (`features/tools/`): `BuiltinAction::Wallpaper`, ready when `[wallpaper] dir` is
  set, dim (`set a folder · Settings`, Enter opens Settings) otherwise (no syscall on the event loop, a missing folder is the reader's to find). Its choices are
  `Choices::Command`: never in the flat search, never recorded. Enter on it hands the reader a
  `Job::Folder`, listed by `images::list` on the `alpheus-tools` thread. The chosen name is
  recorded as `tool:builtin:wallpaper.pick` alone and handed to `wallpaper_apply` once the box
  closed. A folder that cannot be read logs `tools: folder read failed` and its level shows empty;
  one over 2,000 images logs `tools: folder cut, 2000 kept`.
- The name is saved through `state_file.rs` (`$XDG_STATE_HOME/alpheus/wallpaper`, owner-only,
  atomic); `then` starts in its systemd scope (`run::launch`), the only process `wallpaper/` spawns.
- Logs are fixed words: `wallpaper: applied`, `wallpaper: refused, not a file | not an image | too
  large | unreadable | unsupported`, `wallpaper: could not start`, `wallpaper: colour not painted`,
  `wallpaper: frame not painted`, `wallpaper: surface closed`, `wallpaper: remembered name not
  listed`, `wallpaper: not saved`, `wallpaper: then could not start`, `wallpaper: next refused`.
- A folder on a hung mount (an NFS or sshfs server gone) blocks the bar for as long as the kernel
  waits: `--wallpaper next` lists the folder (one `read_dir`) on the event loop. Accepted for v1;
  the Tools menu's listing runs on the reader thread and is not affected.

## The rules its tests enforce

- `the_wallpaper_spawns_nothing_but_then` (guardrail): nothing in `wallpaper/` starts a process
  other than `then` through `run::launch`, and nothing signals one, finds one by name (`pkill`,
  `killall`, `pgrep`, `pidof`) or reads `/proc/`.
- `the_wallpaper_logs_fixed_words_only` (guardrail): every `log(` takes one string literal, never a
  name, the folder, a size or a path. `the_wallpaper_hooks_are_guarded`,
  `the_wallpaper_pure_files_have_no_panicking_path_and_log_nothing`.
- Pure: `a_fifo_is_refused_without_blocking`, `every_png_format_decodes_to_the_same_colour`,
  `a_cmyk_jpeg_decodes`, `cover_handles_degenerate_aspects`, `missing_sizes_dedupes_physical_sizes`,
  `missing_sizes_follows_outputs_added_and_gone`, `a_frame_for_a_size_no_output_has_is_skipped`.
- Headless (screencopy of the disposable sway, `tests/headless_session/wallpaper.rs`): the colour at
  start, a pick drawn on two outputs of different sizes, the remembered image at start, a
  hot-plugged output, a resolution or scale change, a bad file, a FIFO swapped in, two sets in a
  row, `next` through a PNG then a JPEG, the retired keys.
- The Tools menu: `the_wallpaper_entry_is_dim_without_a_dir`,
  `the_folder_is_read_only_when_its_level_opens`, `a_folder_job_lists_names_like_a_choices_cmd`,
  `a_folder_cut_at_the_cap_says_so_in_a_fixed_note`, `a_wallpaper_name_is_never_in_the_flat_search`, `a_wallpaper_choice_is_recorded_without_its_name`.
- CPU (release, `tests/cpu/tools.rs`): `wallpaper_set_4k_png` and `wallpaper_set_4k_jpeg` (the loop
  thread and every thread but `alpheus-wallpap` under `SPIKE`, the decode burst on `alpheus-wallpap`,
  a total budget); `outside.rs` keeps swaybg on the same images as the reference.
- Memory (release, `tests/memory/wallpaper.rs`): `anonymous_at_rest_with_a_wallpaper` (a 4K PNG
  drawn on 1920 x 1080: at most +512 KB anonymous over the same session without `[wallpaper]`),
  `twenty_sets_do_not_grow`, `peak_while_setting_one_output`, `peak_while_setting_two_sizes`,
  `peak_while_setting_a_progressive_jpeg`, `anonymous_at_rest_after_jpeg_sets`,
  `anonymous_at_rest_after_progressive_sets_against_png_sets` (+168 / +60 / +40 KB over ten PNG sets,
  bound 512 KB); and
  `small_features_cost_nothing_at_start` (an idle `[wallpaper]` on an empty folder, anonymous
  memory within 128 KB of none), `at_rest_no_wakeups_with_a_wallpaper_drawn`,
  `wallpaper_replaced_50_times_no_growth`, `tools_wallpaper_2000_files`, `startup_pss_per_source`
  (its `+ wallpaper` case).

## What it costs

Release builds on the headless sway, 3 runs each; every figure is in
[../measurements.md](../measurements.md). The prototype's comparison with swaybg (the reason the
setter went) and the redo's own are in the table below; the redo's own comparison was taken on the X230t
and the P16 (the last lot of the plan).

- Off: nothing. No surface, nothing read, nothing started (`small_features_cost_nothing_at_start`).
- On, nothing remembered (`[wallpaper]` on an empty folder, one surface per output showing the
  colour): the daemon's anonymous memory within 128 KB of the same start without it (bound 128 KB).
- A 4K PNG drawn on a 1920 x 1080 output, at rest: anonymous memory +72 / +72 / +96 KB over the same
  session without `[wallpaper]` (bound 512 KB); after ten 4K JPEG sets +348 / +240 / +356 KB (bound
  512 KB: what `jpeg-decoder`'s worker threads leave behind is a few malloc arenas, settled by the
  tenth set). 0 loop and 0 whole-daemon wake-ups in 5 s, 3 threads, none of them the wallpaper's.
- Twenty sets in a row, alternating a 4K PNG and a 4K JPEG: +80 / +80 / +80 KB after the twentieth
  over the reading after one of each (bound 128 KB), flat from the tenth on. Fifty `--wallpaper
  next` on small PNGs: +48 / +44 / +32 KB, no thread left.
- CPU to set a 4K image on a 1920 x 1080 output (release, pc-simu, 3 runs, `cpu::tools::wallpaper_set_4k_png`
  and `wallpaper_set_4k_jpeg`; the daemon's threads from `--wallpaper next` to 0.5 s after
  `wallpaper: applied`):

  (Loop-thread column re-measured 2026-12-21, see `docs/measurements.md`; the others are the 2026-12-03 delivery's.)

  | Image | Total | Decode thread (`alpheus-wallpap`) | Its burst | Loop thread burst | Budget |
  |---|---|---|---|---|---|
  | 4K PNG | 65.2 ms (63.8 to 65.5) | 61.2 ms (60.0 to 61.2) | 58.6 ms (58.4 to 60.5) | 0.0 ms (loop CPU 0.7 ms) | 131 ms |
  | 4K JPEG (half scale) | 39.6 ms (38.1 to 43.4) | 28.0 ms (26.8 to 30.2) | 19.0 ms (14.5 to 27.7) | 0.0 ms (loop CPU 0.7 ms) | 80 ms |

  The decode is a burst of its own, on the short-lived thread; the loop thread only starts it and
  attaches and commits the frame it receives already made (0.7 ms of CPU, no burst: the pool is created and drawn on the decode thread, whose burst grew by the 6 ms the loop used to spend copying the frame into shm), which the gesture asserts under `SPIKE` (5 ms), as it asserts that
  no other thread has a burst over `SPIKE` and that the decode burst did land on `alpheus-wallpap`
  (the JPEG's worker threads, `worker thread f`, add 7.5 to 10 ms of CPU in bursts under 1.5 ms).
  swaybg on the same two images and output (`cpu::outside::wallpaper_swaybg_on_the_drawn_images`,
  its CPU from the spawn to two seconds later, no budget): 68.5 / 66.9 / 69.3 ms for the PNG and
  45.9 / 47.9 / 45.0 ms for the JPEG, in one burst of 43 to 68 ms; the drawn wallpaper costs about
  3 ms less for the PNG and 7 ms less for the JPEG on this machine.
- The peak while setting, on the short-lived thread only. Growth of the daemon's peak resident
  size over its size at rest, less the largest shm frame (one `w * h * 4`, which the compositor
  needs for any client; one pool is mapped at a time, each is dropped right after its commit), 3
  runs, in KB:

  | Image, outputs | Peak growth | Bound |
  |---|---|---|
  | 4K PNG, 1920 x 1080 | 31,336 to 31,496 | 36,496 (decoded + one frame + 4 MB) |
  | 4K PNG, 1920 x 1080 and 1366 x 768 | 31,360 to 32,028 | 36,496 |
  | 4K baseline JPEG, 1920 x 1080 | 13,372 to 13,796 | 24,346 (twice decoded at half scale + one frame + 4 MB) |
  | 4K baseline JPEG, two sizes | 13,476 to 13,728 | 24,346 |
  | progressive JPEG 3072 x 1728, 1920 x 1080 | 53,432 to 57,876 | 74,404 (twice decoded at full scale + its coefficients + one frame + 4 MB) |

  A baseline JPEG is decoded at half scale here (3840 x 2160 on 1920 x 1080), a progressive one at
  full scale (3072 x 1728 is under twice the output, and its coefficients are held too). The bound
  is the worst case of a decoder that holds its component planes and the converted output at
  once; a spare 16 MB held through a decode fails the baseline rows.
- The Tools menu with `[wallpaper]` set: no syscall per open. The Wallpaper level on 2,000 images:
  about +0.9 MB anonymous while the names show, back within +40 to +260 KB once closed, the reader
  thread gone.
- Binary (not stripped, `nix build`): `alpheus-demon` 9,812,096 bytes on the base (15ce0e99),
  10,127,968 after the drawing (+315,872: `jpeg-decoder`, the scaler, the surface).

### Against swaybg

| | CPU to set | Resident at rest (PSS) | Peak resident while setting | 15 s at rest | Resize |
|---|---|---|---|---|---|
| swaybg 1.2.2, PNG (prototype's spike, P16) | 137 ms | 3.5 MB | 64 MB | 0 | 189 ms |
| swaybg 1.2.2, JPEG (same) | 64 ms | 4.0 MB | 65 MB | 0 | 118 to 150 ms |
| the prototype, PNG (same) | 107 ms | 1.2 MB | 35 MB | 0 | 145 ms |
| the prototype, JPEG at half scale (same) | 62 ms | 1.3 MB | 17 MB | 0 | 141 ms |

These rows are the throwaway prototype's, in the spec's disposable sway on the P16; they are
estimates of this build, not its figures. This build's own comparison follows.

This build (branch at a8445e1d) against `main` (87a97c10) with swaybg 1.2.2, on an isolated
headless sway at 1920 x 1080, a generated 3840 x 2160 image (PNG, and a baseline JPEG at quality
85), 3 runs each, back to back, mean. PSS in KB from `smaps_rollup`; the stack is the daemon alone
with the wallpaper drawn, against the daemon without `[wallpaper]` plus swaybg. CPU to set: the
daemon's CPU from `--wallpaper next` to 0.5 s after `wallpaper: applied`, against swaybg's whole
run including its start. Built on the P16 (pc-simu was unreachable that night).

| Machine, image | Stack PSS, drawn | Stack PSS, main + swaybg | Difference | Feature's own (drawn − no `[wallpaper]`) | CPU to set, drawn | CPU, swaybg |
|---|---|---|---|---|---|---|
| X230t (i5-3320M), PNG | 10,986 | 14,122 | −3,136 | +230 PSS, +96 anonymous | 170 ms | 190 ms |
| X230t, JPEG | 11,131 | 14,380 | −3,249 | +375 PSS, +184 anonymous | 110 ms | 87 ms |
| P16, PNG | 10,477 | 13,689 | −3,212 | +310 PSS, +90 anonymous | 87 ms | 133 ms |
| P16, JPEG | 10,458 | 14,102 | −3,644 | +291 PSS, +168 anonymous | 37 ms | 37 ms |

The plan's rule (the stack at least 2 MB lower) holds on both machines for both formats. Setting
a 4K JPEG on the X230t costs about 23 ms more CPU than swaybg's whole run (swaybg decodes through
libjpeg-turbo); the PNG costs less. The JPEG's extra anonymous memory is the malloc arenas
`jpeg-decoder`'s worker threads leave behind. Peak, 15 s at rest and resize were not measured
against swaybg on this build; the peak is bounded by the memory suite above.
