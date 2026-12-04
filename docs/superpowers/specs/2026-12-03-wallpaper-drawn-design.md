# Wallpaper drawn by the daemon: design

Date: 2026-12-03. Status: the owner's questions are settled (below); awaiting his reading. Replaces the setter half of
`2026-11-27-wallpaper-design.md` (the picker, the folder listing, `remember`, `then` and
`--wallpaper next` stay as that spec and `docs/features/wallpaper.md` describe them). Calls
marked *(writer's call)* are this page's.

## Intent

alpheus already draws the bar, its menus and notifications on layer-shell surfaces. Drawing the
wallpaper too removes one whole process (swaybg) for a few hundred KB in the daemon. The owner's
rule for this redo: it is kept only if it does better than the existing setter, measured.

## The measurement that justifies it

A throwaway prototype (branch `spike/wallpaper-draw`, commits f0d5fcc2 and ea17c6b2, never merged)
drew the wallpaper the way swaybg does, from a daemon-like client (same smithay-client-toolkit,
the `png` crate already in the daemon, `jpeg-decoder`). It was measured in the disposable sway of
`tests/cpu/outside.rs`, on a 1920 x 1080 output, with a 4K PNG and a 4K JPEG. Release, three runs,
under the memory lock, on the P16 (pc-simu was unreachable; swaybg ran back to back on the same
machine). Figures in `crates/alpheus-daemon/examples/proto_bg.results.txt` on that branch.

| | CPU to set | Resident at rest (PSS) | Peak resident while setting | 15 s at rest | Resize to 2560 x 1440 | sway's CPU on the redraw |
|---|---|---|---|---|---|---|
| swaybg 1.2.2, PNG | 137 ms | 3.5 MB | 64 MB | 0 | 189 ms | 6–8 ms |
| swaybg 1.2.2, JPEG | 64 ms | 4.0 MB | 65 MB | 0 | 118–150 ms | 6–9 ms |
| prototype, connected, nothing drawn | 1 ms | 1.1 MB | 2.6 MB | 0 | – | – |
| prototype, PNG | 107 ms | 1.2 MB | 35 MB | 0 | 145 ms | 7–11 ms |
| prototype, JPEG at half scale | 62 ms | 1.3 MB | 17 MB | 0 | 141 ms | 7–9 ms |
| prototype, JPEG, scaled pixels kept | 67 ms | 9.4 MB | 19 MB | 0 | 149 ms | 7–9 ms |
| prototype, JPEG with zune-jpeg | 90 ms | – | 35 MB | 0 | 114 ms | 7–8 ms |

Read: the daemon already pays the "connected, nothing drawn" row, so drawing adds 0.1 to 0.25 MB at
rest and removes swaybg's 3.5 to 4 MB. The peak while setting halves (PNG) or quarters (JPEG). CPU
to set is lower or equal; at rest it is zero either way; the compositor's side is the same. Keeping
the scaled pixels costs 8 MB for nothing: like swaybg, the image is decoded again only when an
output's buffer size changes.

swaybg's own strategy, read in its source (1.2.2 `main.c`): decode once for all outputs that need
it, draw one buffer per output size, destroy the decoded image and the buffer after the commit;
`wp_single_pixel_buffer_v1` plus a viewport for a solid colour.

## Goals

- The daemon draws the chosen image on a background layer surface of every output, covering it
  (scaled to fill, centred, the overflow cropped: swaybg's `fill`).
- A solid colour when no image is chosen yet, or when the chosen one cannot be read or decoded.
- The picker, `remember`, `then` and `--wallpaper next` work as today, on the drawn wallpaper.
- Off (no `[wallpaper]`): nothing exists, as today.

## Non-goals (later, each measured on its own)

- Other modes (fit, centre, tile), a different image per output, a fade on change.
- Fractional scale: the buffer follows the output's integer scale, as the bar does today.
- Thumbnails in the picker.

## Anti-goals

- Never keep the decoded image or the scaled pixels after the commit (8 MB at rest for nothing).
- Never decode on the event loop's thread: the bar must not freeze for 60 to 150 ms.
- Never a resident thread, timer or wake-up for the wallpaper.
- A bad image never takes the daemon down: refused, logged with a fixed word, the colour stays.

## Constraints

- **Lightness.** Budget against the measurement above: at most +0.5 MB anonymous at rest with a
  wallpaper shown, 0 wake-ups at rest, the peak of anonymous memory while setting at most the
  decoded image plus one frame plus 4 MB. The shm buffer the compositor displays (one frame at a
  time, the largest at the peak, each pool freed right after its commit; shared by the outputs of
  that size: every client needs it, swaybg too) is counted separately. The daemon's startup budget (15 MB) still holds with a wallpaper.
- **Memory return.** The daemon pins glibc's mmap threshold at 128 KiB (`startup.rs`,
  `limit_malloc_arenas`), so every decoded image and buffer is its own mapping, unmapped when freed;
  the prototype's `malloc_trim` is not needed. A memory test proves the return (below).
- **Session safety.** Tests draw only in the disposable sway; nothing calls swaybg. The setter
  mechanism and its exceptions in the guardrails go away with it.
- **Privacy.** A file name, the folder or an image's size never reach a log; logs are fixed words.
- **Compositors.** `zwlr_layer_shell_v1` with the `background` layer: Mango and Sway have it, as
  for the bar.

## Approaches considered

1. **In the daemon, decoding on a short-lived thread (picked).** A background surface per output
   next to the bar's; each set or size change starts one thread (like `alpheus-capture`) that
   decodes, scales to every buffer size needed, hands the buffers' pixels back to the loop, and ends.
   This is where the measured saving is.
2. **A small `alpheus-bg` binary, the daemon's child.** Isolates a decoder crash and keeps decoders
   out of the daemon, but pays a process again (about 1.1 MB: the prototype's "nothing drawn" row),
   which cuts the gain from about 3.5 MB to about 2.4 MB, and keeps the child mechanism this redo
   removes.
3. **Decoding on the Tools reader thread.** Rejected: it lives only while the menu is open, and the
   start-up re-apply and `--wallpaper next` do not open it.

The owner also chose to **replace** the setter rather than keep it as an option (choice B): one
path, less code; whoever wants swww's transitions runs it outside alpheus.

## The design

### What the user sees

Unchanged in the Tools menu and the verb. At start, with a remembered image, the wallpaper appears
once decoded (the colour first, at once). On a hot-plugged output, the colour at once, then the
image. A file that cannot be read or decoded leaves the previous wallpaper (or the colour) and logs
one fixed word; the remembered name is not replaced by it, and `then` does not run.

### Configuration (`launcher.toml`, `[wallpaper]`)

| Key | Default | Meaning |
|---|---|---|
| `dir` | `""` (feature absent) | the folder, as today |
| `color` | `"#000000"` *(writer's call)* | the solid colour under or instead of the image, `#rrggbb` |
| `then` | `[]` | as today |
| `remember` | `true` | as today |

`launcher.toml` is read as today: at start for the re-apply, and again by each picker open and each
`--wallpaper next`. *(writer's call)* The surfaces exist from start when `dir` is set (the colour
at once); when `dir` is added after start, they are created by the first apply. `dir` removed
after start leaves the surfaces as they are until the daemon restarts (as the setter kept running
before). `color` is read with the rest at each apply and repainted then; it is not watched.

`set` and `restart` are removed. *(writer's call)* For one release they are still accepted, ignored,
with one warning naming the key (never its value), so a config written for 0.4.x still loads; then
`deny_unknown_fields` refuses them. `enabled()` becomes `dir` set.

Listed extensions: `png jpg jpeg` (owner's decision).

### How it is built

- **`wallpaper/decode.rs`** (pure, tested on generated fixtures): `decode(path, sizes, deliver)`
  reads the file once, decodes it (PNG through `png`, JPEG through
  `jpeg-decoder` at the smallest IDCT scale still covering the largest requested size), and hands
  over one XRGB8888 frame per requested buffer size, scaled with cover-and-crop, bilinear, **one
  at a time** *(writer's call)*: the loop commits and frees a frame before the thread scales the
  next, so the peak of anonymous memory is the decoded image plus one frame in flight, whatever the
  number of outputs; the frame's pixels are freed as soon as they are copied into the shm pool.
  The decoded image is dropped once the last frame is out. Limits before any allocation: header dimensions at most
  16384 x 16384 and the decoded image at most 64 MB *(writer's call)*; a larger, truncated or
  malformed file is `Refused` with a fixed reason word. `png`'s `Limits` and `jpeg-decoder`'s
  `set_max_decoding_buffer_size` enforce it inside the decoders too.
  **What a JPEG really holds** *(owner's decision, 2026-12-03)*: `jpeg-decoder` keeps the planes of
  every component at the IDCT scale, then the output, so a baseline JPEG peaks at about twice its
  decoded size; a *progressive* one also allocates full-resolution `i16` coefficient planes
  (2 bytes per coefficient, every component) whatever the scale, up to 1.5 GB for a
  16384 x 16384 file. A progressive JPEG is therefore held to a 32 MB coefficient budget
  (`MAX_COEFFICIENTS`), computed from its header before decoding, and refused `TooLarge` above it
  (about 3 000 x 1 800 pixels in three components, more than a 1080p wallpaper needs; a larger
  progressive file keeps the previous wallpaper or the colour). The sampling factors are not
  exposed, so every component is counted at full size, the conservative bound. The peak of a
  JPEG set is thus the figure of the table above for the baseline case, and up to 32 MB more for
  a progressive one, on the short-lived thread only.
  **Detached decoder threads** *(owner's decision: accept and measure)*: `jpeg-decoder` starts one
  worker thread per component for an image above 128 x 128, with no public switch to turn it off;
  they are detached and end with the decode. They live as long as the decode (tens of
  milliseconds) and none should rest after it, so the memory suite's thread count at rest (no
  resident wallpaper thread) must still hold. Their cost, a few threads and their stacks during a
  set, and any malloc arena they leave behind, is measured in the plan's memory and CPU tasks.
- **`wallpaper/surface.rs`**: per output, a `Layer::Background` surface (namespace
  `alpheus-wallpaper`, anchored on all edges, exclusive zone -1, no keyboard, empty input region).
  Created with the output when the feature is on, removed with it. Its first content is the colour,
  as a `wp_single_pixel_buffer_v1` with a `wp_viewport` destination when the compositor offers both
  (the daemon already binds `wp_viewporter`), else a 1 x 1 shm buffer scaled by the viewport, else a
  full-size shm buffer of the colour. Each output remembers the buffer size it shows (logical size
  times integer scale) and the name drawn.
- **`wallpaper/app.rs`**: `wallpaper_apply(name)` replaces the setter's start: it lists the buffer
  sizes the outputs need, starts one `alpheus-wallpaper` thread with the path and the sizes, and
  marks a generation number. The thread sends one `Mail::Wallpaper { generation, frame }` per size, then a
  last one with the outcome, on the existing `Mail` channel, and ends. On the loop: a stale generation is dropped (a newer set or a
  size change came meanwhile); on success, each frame is copied once into a fresh shm pool
  (one per distinct size, each freed before the next is made), attached to every output of that size, committed, and the pool freed at
  once (swaybg's order); then `remember`
  writes the name and `then` runs, as today's success path does. On failure: fixed word, nothing
  else changes. A size change or a new output with an image shown starts the same thread for the
  missing sizes only, without `then` and without writing the name. At most one decode thread at a
  time; a request arriving meanwhile replaces the pending one (only the latest runs next).
  `--wallpaper next` answers `Done` once the decode is started, as today it answers once the setter
  started *(writer's call)*: a refused file is a log line, not an error to the caller (a deferred
  reply on the socket does not exist and is not worth building for a timer's verb).
- **A remembered name no longer listed** (a WebP, BMP or GIF if the formats shrink): `start_choice`
  already skips a name that is not a listed image; the colour shows and one fixed-word line is
  logged at start *(writer's call)*. The name is not erased: listing the format again brings it back.
- **`wallpaper/setter.rs`** and its pidfd source are deleted; so are the `spawn_watched` exception
  for `wallpaper/setter.rs` and the guardrail `the_wallpaper_ends_only_the_setter_it_started`
  (nothing to end any more), replaced by a guardrail that `wallpaper/` spawns no process other than
  `then` through `run::launch`.
- **Upgrading** *(writer's call)*: a session that still starts swaybg itself gets two background
  layers; Wayland does not let a client see another one's surfaces, so the daemon cannot detect
  it. The `set` warning says to remove the setter line, the feature page and `CHANGELOG.md` too,
  and the owner gets a written note for his own configuration.
- **Docs**: `docs/features/wallpaper.md` (no setter; the measurement table), `docs/configuration.md`,
  `docs/decisions.md` (a new entry superseding "the wallpaper setter is alpheus's child" and
  decision 5's "no image decoder", citing this spec), `docs/SCOPE.md`'s wallpaper line, the README's
  comparison table (alpheus now counts the wallpaper on its side), `CHANGELOG.md`.

### Dependencies

`jpeg-decoder` *(writer's call over `zune-jpeg`)*: it decodes at 1/2, 1/4, 1/8 scale, so on a 1080p
or smaller panel a 4K JPEG costs 62 ms and a 17 MB peak against zune's 90 ms and 35 MB; zune is
faster only on a full decode (1440p and above: 114 against 141 ms). The peak matters more on the
machines alpheus targets (the X230t is 1366 x 768). Pure Rust, no default features; its binary
cost is measured in the plan (`size_ceiling.rs`). `png` is already a dependency.

## Cost estimate

- Off: 0 bytes, nothing read, no surface (pinned by `small_features_cost_nothing_at_start`).
- On, at rest, one output: one layer surface and its proxies, about 0.1 to 0.25 MB; 0 wake-ups.
- Setting a 4K image on a 1080p output: about 60 ms (JPEG) to 110 ms (PNG) on one short-lived
  thread, a peak of about 17 MB (JPEG) to 35 MB (PNG), back to the rest figure after.
  Those are the prototype's baseline figures; a progressive JPEG adds its coefficient planes
  (at most 32 MB, see "What a JPEG really holds"), and `jpeg-decoder` runs a few extra short-lived
  worker threads during the decode.

## Tests (by task in the plan)

Decode: PNG and JPEG fixtures generated in the test (never a committed photo); the IDCT scale
chosen covers the largest size; cover-and-crop on wide, tall and exact sizes; refusals (too large in
the header, truncated, not an image, a PNG bomb) without allocating the image. App: a stale
generation is dropped; failure keeps the remembered name and runs no `then`; a size change redraws
without `then` and without writing; one thread at a time, the latest request wins. Config: `set` and
`restart` warn once and are ignored; `color` parsed. Guardrails: fixed-word logs; no spawn but
`then`. Headless: the image is on screen on one and two outputs, a hot-plugged output gets it, a
resolution change redraws it, a bad file leaves the old wallpaper. Memory: anonymous at rest with a
wallpaper within +0.5 MB of the same session without; 20 sets in a row, no growth; the peak while
setting below the decoded image plus one frame plus 4 MB of anonymous memory (the shm buffer apart), on one output and on two of different
sizes. CPU (`tests/cpu/`): setting a 4K JPEG
and PNG, burst on the decode thread only, the bar's thread under `SPIKE`. Back to back against
swaybg in `outside.rs`: kept as the proof that this is better.

## The keep-or-drop rule

The branch is merged only if, measured back to back on pc-simu (and once on the X230t): PSS of the
daemon with the wallpaper plus nothing else is lower than the daemon without it plus swaybg, by at
least 2 MB; the CPU to set a 4K JPEG and PNG on a 1080p output is not higher than swaybg's; the
bar's thread never bursts over `SPIKE` while the wallpaper is set. Otherwise it is not merged and
the setter stays.

## Owner's decisions (2026-12-03)

- **Replace, not keep, the setter** (choice B).
- **First version**: one image covering every output, a solid colour as fallback; other modes,
  per-output images and a fade later.
- **In the daemon** (approach 1).
- **Formats: PNG and JPEG only.** `EXTENSIONS` becomes `png jpg jpeg`; WebP, BMP and GIF files are
  no longer listed (WebP later, as its own measured dependency, if wanted).
- **The setter's guardrail**: `the_wallpaper_ends_only_the_setter_it_started` and the
  `spawn_watched` exception for `wallpaper/setter.rs` are deleted in the commit that deletes the
  setter, and replaced in that same commit by the stricter guardrail: `wallpaper/` spawns nothing
  but `then` through `run::launch`, and holds no `kill(`, `pkill`, `killall`, `pgrep`, `pidof` or
  `/proc/`.

## Left to the builder

The exact thread and `Mail` variant names; whether the frames travel as one `Vec<u8>` per size or
are written by the thread straight into memfds; the bilinear kernel's details; the order of the
colour and image commits on a new output, as long as no output shows garbage.
