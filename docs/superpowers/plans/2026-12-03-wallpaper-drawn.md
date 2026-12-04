# Wallpaper drawn by the daemon Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository, one `alpheus-implementer` takes a whole lot, then one `alpheus-reviewer` reviews it (`AGENTS.md`, "Token economy").

**Goal:** The daemon draws the chosen wallpaper (cover, centred, cropped) on a background layer surface of every output, a solid colour under or instead of it, and the external setter goes.

**Architecture:** One `Backdrop` (layer `background`) per output, created with the output when `[wallpaper] dir` is set. A set or a size change starts one short-lived `alpheus-wallpaper` thread that decodes once and hands back one XRGB8888 frame per buffer size, one at a time, on the `Mail` channel; the loop paints each frame into a fresh shm pool, commits, frees it, then lets the thread scale the next. A pure scheduler (`job.rs`) keeps one thread at a time, the latest set winning, stale generations dropped.

**Tech Stack:** Rust, smithay-client-toolkit 0.21 (layer shell, shm, `wp_viewporter` already bound), calloop `Mail` channel, `png` 0.18 (already a dependency), `jpeg-decoder` 0.3 (new, `default-features = false`), `jpeg-encoder` 0.6 (dev-dependency only, to generate JPEG fixtures).

**Spec:** `docs/superpowers/specs/2026-12-03-wallpaper-drawn-design.md` (read it whole before any task).

## Global Constraints

- At rest with a wallpaper shown: at most **+0.5 MB anonymous** over the same session without `[wallpaper]`; **0 wake-ups**; no resident thread, timer or source for the wallpaper.
- Peak while setting: at most **the decoded image + one output frame + 4 MB**, on one output and on two of different sizes. JPEG is higher (owner's decision, 2026-12-03, after the Lot 1 review): a baseline JPEG holds its component planes and the converted output at once (about twice the decoded image); a progressive JPEG also holds full-resolution coefficients, capped at **32 MB** (`MAX_COEFFICIENTS`, refused `TooLarge` beyond). Task 9 bounds each format with its own formula.
- jpeg-decoder spawns one short detached thread per component above 128 x 128 (no public switch). Accepted by the owner on condition of measurement: Task 9 and Task 12 check anonymous memory at rest after JPEG sets (malloc arenas left by those threads).
- The daemon's startup budget (**15 MB**) holds with a wallpaper.
- Never keep the decoded image or a scaled frame after its commit. Never decode on the loop's thread.
- Decoder limits before any allocation: header **≤ 16384 x 16384**, decoded image **≤ 64 MB** (`64 << 20` bytes), also given to `png`'s `Limits` and `jpeg-decoder`'s `set_max_decoding_buffer_size`.
- JPEG decoded at the smallest IDCT scale (1/8, 1/4, 1/2, 1) still covering the largest requested size.
- Listed extensions: exactly `png jpg jpeg`.
- `[wallpaper]` keys: `dir` (default `""`, feature absent), `color` (default `"#000000"`, `#rrggbb`), `then` (`[]`), `remember` (`true`). `set` and `restart` accepted and ignored for one release, one note per key naming the key, never its value.
- Layer surface: `Layer::Background`, namespace `alpheus-wallpaper`, anchored on all edges, exclusive zone `-1`, no keyboard, empty input region.
- Buffer size = configured logical size x the output's integer scale; no fractional scale.
- Logs in `wallpaper/` and `wallpaper.rs`: one string literal per `log(`, never a name, the folder, a size or a path (`the_wallpaper_logs_fixed_words_only`).
- `wallpaper/` spawns nothing but `then` through `run::launch`; no `kill(`, `pkill`, `killall`, `pgrep`, `pidof`, `/proc/`.
- `crates/alpheus-daemon/src/wayland.rs` sits at its listed ceiling (1710 lines, `tests/size_ceiling.rs`): a ceiling only goes down, so lines are moved out before hooks go in (Task 4).
- Headless and memory suites at `nice -n 19`; nothing ever calls swaybg or touches the user's session.

## Review Focus

1. **A file that is not a regular file by the time it is opened** (a FIFO or a device swapped in after the listing, a link turned dangling): the thread would block forever and every later set would queue behind it. Expected: refused at once (`fstat` of the opened file), the colour or the old wallpaper stays. Test: `a_fifo_is_refused_without_blocking` (Task 1).
2. **PNG and JPEG pixel formats beyond RGB8**: grey, grey + alpha, palette, 16-bit, RGBA, CMYK JPEG. Expected: right colours; alpha blended over `color`. Tests: `every_png_format_decodes_to_the_same_colour`, `a_cmyk_jpeg_decodes` (Task 1).
3. **An output added, removed or resized while a decode runs**: expected no panic, no garbage, every output that remains ends with the image at its current size. Tests: `missing_sizes_follows_outputs_added_and_gone` (Task 2), `a_frame_for_a_size_no_output_has_is_skipped` (Task 6), headless `hot_plugged_output_gets_the_wallpaper` (Task 8).
4. **Two outputs of the same buffer size, or a scale-2 output**: one frame per distinct *physical* size, painted on every backdrop of that size. Test: `missing_sizes_dedupes_physical_sizes` (Task 2).
5. **Extreme images**: 1 x 1, 10000 x 1, 1 x 10000. Expected: cover scaling without a division by zero, the frame never larger than the output. Test: `cover_handles_degenerate_aspects` (Task 1).

---

## Lot progress

- [x] Lot 1 : the pure core (decode, scheduler, colour key) — Tasks 1-3
- [x] Lot 2 : drawing in the daemon, the setter gone — Tasks 4-7
- [x] Lot 3 : the suites and the docs — Tasks 8-10
- [x] Lot 4 : CPU and the keep-or-drop measurement — Tasks 11-12

---

## Lot 1 : the pure core

### Task 1: `wallpaper/decode.rs`, decode and cover-crop

**Files:**
- Create: `crates/alpheus-daemon/src/wallpaper/decode.rs`, `crates/alpheus-daemon/src/wallpaper/decode/tests.rs`
- Modify: `crates/alpheus-daemon/src/wallpaper.rs` (`pub mod decode;`), `Cargo.toml` (workspace `jpeg-decoder = { version = "0.3", default-features = false }`, `jpeg-encoder = "0.6"`), `crates/alpheus-daemon/Cargo.toml` (`jpeg-decoder.workspace = true`; `[dev-dependencies] jpeg-encoder.workspace = true`), `crates/alpheus-daemon/tests/guardrails.rs` (`WALLPAPER_PURE` gains `"wallpaper/decode.rs"`)

**Interfaces:**
- Produces:
  ```rust
  pub type Size = (u32, u32);                 // physical buffer pixels
  pub const MAX_SIDE: u32 = 16384;
  pub const MAX_DECODED: usize = 64 << 20;
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum Refused { Unreadable, NotAFile, TooLarge, NotAnImage, Unsupported }
  pub enum Format { Gray, GrayAlpha, Rgb, Rgba, Cmyk }
  pub struct Image { pub size: Size, pub format: Format, pub data: Vec<u8> }
  /// The smallest source size that still covers every size of `sizes` (cover = scale to fill, crop).
  pub fn cover_request(source: Size, sizes: &[Size]) -> Size;
  /// One XRGB8888 frame (little-endian B,G,R,X; `w * h * 4` bytes), cover-and-crop, centred,
  /// bilinear, alpha blended over `under` (0x00RRGGBB).
  pub fn cover(image: &Image, size: Size, under: u32) -> Vec<u8>;
  /// Opens `path` (regular file only, checked on the opened descriptor), decodes by content
  /// (PNG or JPEG signature, not by extension), then calls `deliver` once per size of `sizes`,
  /// in order, one frame at a time; `deliver` returning false stops at once (stale). The image
  /// is dropped before returning.
  pub fn decode(path: &Path, sizes: &[Size], under: u32, deliver: &mut dyn FnMut(Size, Vec<u8>) -> bool) -> Result<(), Refused>;
  ```

- [ ] **Step 1: Write the failing tests** in `decode/tests.rs`. Fixtures are generated in each test into a `mktemp`-style dir (`png::Encoder`, `jpeg_encoder::Encoder`), never a committed photo:
  - `cover_request_covers_the_largest_size`: `cover_request((3840, 2160), &[(1366, 768)]) == (1366, 768)`-or-larger with aspect kept; `cover_request((3840, 2160), &[(1920, 1080), (2560, 1440)])` covers 2560 x 1440.
  - `jpeg_scale_is_the_smallest_covering_one`: a 3840 x 2160 JPEG for `[(1920, 1080)]` is decoded at 1920 x 1080 (half), for `[(800, 600)]` at 960 x 540 (quarter: 480 x 270 would not cover 600), for `[(2560, 1440)]` at full size (expose the chosen scale through a `pub(crate) fn jpeg_target(source: Size, sizes: &[Size]) -> (u16, u16)` the test calls).
  - `cover_crops_wide_tall_and_exact`: a 4 x 2 image whose left half is red and right half blue, covered onto 2 x 2 gives red then blue; a 2 x 4 image (top red, bottom blue) onto 2 x 2 gives red over blue; an exact size is a pixel copy.
  - `cover_handles_degenerate_aspects`: 1 x 1, 10000 x 1, 1 x 10000 onto (1920, 1080): `len() == 1920 * 1080 * 4`, no panic.
  - `every_png_format_decodes_to_the_same_colour`: grey, grey + alpha (opaque), palette, RGB 16-bit, RGBA of the same colour each give the same XRGB pixel; an RGBA pixel of alpha 0 gives `under`.
  - `a_cmyk_jpeg_decodes`: a CMYK JPEG of one colour gives that colour within 8 per channel.
  - `refusals_without_the_image`: a header-only PNG claiming 20000 x 20000 → `TooLarge`; a PNG claiming 16384 x 1100 RGBA (72 MB decoded) → `TooLarge`; a truncated PNG → `NotAnImage`; a text file named `x.png` → `NotAnImage`; a missing path → `Unreadable`; `deliver` never called in any of them.
  - `a_fifo_is_refused_without_blocking`: `mkfifo` (through `std::process::Command::new("mkfifo")` in the test only) then `decode` returns `NotAFile` within 1 s.
  - `deliver_false_stops_after_one_frame`: three sizes, `deliver` returns false on the first: called once.

- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon wallpaper::decode 2>&1 | tail` → FAIL (module missing).
- [ ] **Step 3: Implement** the signatures above. PNG through `png::Decoder::new_with_limits` (`Limits { bytes: MAX_DECODED }`) with expansion and 16→8 bit; JPEG through `jpeg_decoder::Decoder` with `read_info`, the header check, `set_max_decoding_buffer_size(MAX_DECODED)`, `scale(jpeg_target(..))`. The file is read through a `BufReader<File>`, never whole into memory. A non-regular file is refused before `open` can block: `std::fs::metadata(path)` (links followed) must be `is_file()`, then the opened `File`'s own `metadata()` is checked again (`libc::` stays out of `wallpaper/`, so no `O_NONBLOCK`; the swap in the instant between the two checks is the residual risk, written in a comment). No `unwrap`, `expect`, `panic!` or unchecked indexing (`WALLPAPER_PURE`).
- [ ] **Step 4:** the same command → PASS; mutate (`cover` off by one column, the scale picking one step smaller) and see a test fail, then restore.
- [ ] **Step 5:** measure the stripped `alpheus-demon` binary before and after the dependency (`nix build .#alpheus-demon` on the base and here, `stat -c %s`), write the two byte counts in the commit body. Commit `feat(wallpaper): decode PNG and JPEG and cover-crop to each buffer size`.

### Task 2: `wallpaper/job.rs`, the scheduler

**Files:**
- Create: `crates/alpheus-daemon/src/wallpaper/job.rs`, `crates/alpheus-daemon/src/wallpaper/job/tests.rs`
- Modify: `crates/alpheus-daemon/src/wallpaper.rs` (`pub mod job;`), `tests/guardrails.rs` (`WALLPAPER_PURE` gains `"wallpaper/job.rs"`)

**Interfaces:**
- Consumes: `decode::Size`.
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum Purpose { Set { run_then: bool, remember: bool }, Refresh }
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct Intent { pub name: Box<str>, pub purpose: Purpose }
  #[derive(Default)] pub struct Job { /* generation: u64, running, queued */ }
  impl Job {
      /// Some((generation, intent)): start a thread now. None: one runs; `intent` is queued.
      /// A Set supersedes the running one (its generation goes stale) and replaces any queued
      /// intent; a Refresh never supersedes and never replaces a queued Set.
      pub fn ask(&mut self, intent: Intent) -> Option<(u64, Intent)>;
      pub fn is_current(&self, generation: u64) -> bool;
      /// The thread of `generation` ended: the intent it carried when still current, and the
      /// queued one to start now (with its new generation).
      pub fn ended(&mut self, generation: u64) -> (Option<Intent>, Option<(u64, Intent)>);
  }
  pub struct View<'a> { pub size: Option<Size>, pub shown: Option<(Size, &'a str)> }
  /// The distinct physical sizes of configured backdrops not already showing `name` at their size.
  pub fn missing_sizes(backdrops: &[View], name: &str) -> Vec<Size>;
  /// What a finished intent leads to: (save the name, run `then`).
  pub fn after(purpose: Purpose, ok: bool) -> (bool, bool);
  ```

- [ ] **Step 1: Write the failing tests**: `a_stale_generation_is_dropped` (Set A started, Set B asked: `is_current(a) == false`, B queued, `ended(a)` returns `(None, Some(B))`); `one_thread_at_a_time_the_latest_set_wins` (A runs, B then C asked: only C starts after A); `a_refresh_never_drops_a_queued_set`; `a_refresh_does_not_supersede_a_running_set`; `missing_sizes_dedupes_physical_sizes` (two views of (1920, 1080), one of (3840, 2160) → two sizes); `missing_sizes_follows_outputs_added_and_gone` (an unconfigured view is skipped; a view showing the name at another size is missing); `after_keeps_the_name_and_then_on_failure` (`after(Set{true,true}, false) == (false, false)`, `after(Set{true,true}, true) == (true, true)`, `after(Set{false,true}, true) == (true, false)`, `after(Refresh, true) == (false, false)`).
- [ ] **Step 2:** `cargo test -q -p alpheus-daemon wallpaper::job` → FAIL.
- [ ] **Step 3: Implement.** Generations are a `u64` counter bumped at each start.
- [ ] **Step 4:** → PASS; mutate (a Refresh that replaces a queued Set) and see `a_refresh_never_drops_a_queued_set` fail.
- [ ] **Step 5:** Commit `feat(wallpaper): one decode at a time, the latest set wins`.

### Task 3: the `color` key

**Files:**
- Modify: `crates/alpheus-daemon/src/wallpaper.rs` (`WallpaperConfig.color: String`, default `"#000000"`; `pub fn parse_color(s: &str) -> Option<u32>`; `validate` refuses a bad colour), `crates/alpheus-daemon/src/wallpaper/tests.rs`

**Interfaces:**
- Produces: `WallpaperConfig::color`, `parse_color("#1e2a3b") == Some(0x1e2a3b)` (XRGB, X = 0). `validate` error text: `wallpaper.color must be "#rrggbb"`.

- [ ] **Step 1: Tests** `color_defaults_to_black`, `color_parsed` (`#1E2A3B` and `#1e2a3b` the same), `a_bad_color_is_refused_naming_the_key` (`"red"`, `"#12345"`, `"#1234567"`, `"#gg0000"`: error contains `wallpaper.color`, never the value).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS, then the `launcher::config` tests too. **Step 5:** Commit `feat(wallpaper): a solid colour under the wallpaper`.

---

## Lot 2 : drawing in the daemon, the setter gone

### Task 4: move the output handler out of `wayland.rs` (a move, its own commit)

**Files:**
- Create: `crates/alpheus-daemon/src/wayland/outputs.rs` (`impl OutputHandler for App`, moved verbatim from `wayland.rs:1121-1173`)
- Modify: `crates/alpheus-daemon/src/wayland.rs` (`mod outputs;`), `crates/alpheus-daemon/tests/size_ceiling.rs` (lower the `wayland.rs` entry to its new line count: the ratchet goes down only)

- [ ] **Step 1:** move; `cargo test -q -p alpheus-daemon --test size_ceiling --test guardrails 2>&1 | tail` → PASS (a guardrail that names `wayland.rs` for the output handler follows the move; never loosened).
- [ ] **Step 2:** Commit `refactor(daemon): move the output handler to wayland/outputs.rs`.

### Task 5: `wallpaper/surface.rs`, a backdrop per output showing the colour

**Files:**
- Create: `crates/alpheus-daemon/src/wallpaper/surface.rs`
- Modify: `crates/alpheus-daemon/src/wallpaper/app.rs` (the hooks), `crates/alpheus-daemon/src/wayland/outputs.rs` (`new_output`, `output_destroyed`), `crates/alpheus-daemon/src/wayland.rs` (`configure`, `scale_factor_changed`, `closed`: one ownership branch each, first, like `bubbles_owns`; the `App.wallpaper` field type), `tests/guardrails.rs` (`Layer::` and namespace tables if they list surfaces)

**Interfaces:**
- Produces:
  ```rust
  pub(crate) struct Backdrop { pub output: WlOutput, pub layer: LayerSurface, /* viewport: Option<WpViewport> */
      pub logical: Option<(u32, u32)>, pub scale: i32, pub shown: Option<(Size, Box<str>)> }
  impl Backdrop {
      pub fn new(compositor: &CompositorState, layers: &LayerShell, viewporter: Option<&WpViewporter>, output: &WlOutput, scale: i32, qh: &QueueHandle<App>) -> Backdrop;
      pub fn buffer_size(&self) -> Option<Size>;           // logical x scale, once configured
      pub fn paint_color(&mut self, shm: &Shm, color: u32) -> Result<(), &'static str>;
      pub fn paint_frame(&mut self, shm: &Shm, size: Size, pixels: &[u8], name: &str) -> Result<(), &'static str>;
  }
  // in wallpaper/app.rs, on App:
  pub(crate) struct Wallpaper { pub on: bool, pub color: u32, pub backdrops: Vec<Backdrop>, pub job: Job, pub last: Option<Box<str>>, /* running ack */ }
  fn wallpaper_output_added(&mut self, qh: &QueueHandle<App>, output: &WlOutput);
  fn wallpaper_output_gone(&mut self, output: &WlOutput);
  fn wallpaper_owns(&self, surface: &WlSurface) -> bool;
  fn wallpaper_configured(&mut self, surface: &WlSurface, size: (u32, u32));
  fn wallpaper_scale(&mut self, surface: &WlSurface, scale: i32);
  fn wallpaper_closed(&mut self, surface: &WlSurface);    // the backdrop dropped, one fixed word
  ```
- `paint_color`: a 1 x 1 shm buffer scaled by the viewport to the logical size (the model is `alpheus_paint::overlay::Scrim::show`); without `wp_viewporter`, a full buffer-size shm buffer of the colour with `set_buffer_scale`. *(Plan's call: no `wp_single_pixel_buffer_v1`: it needs `wayland-protocols`' `staging` feature as a new direct dependency, for a 4-byte pool the daemon already knows how to do.)* `paint_frame`: a fresh `RawPool` of exactly `w * h * 4`, the pixels copied in, attach, damage, viewport destination = logical size (or `set_buffer_scale`), commit, then pool and buffer dropped at once (swaybg's order).

- [ ] **Step 1: Tests** (unit, in `wallpaper/app/tests.rs` on the pure helpers you extract): `buffer_size_is_logical_times_scale` ((1366, 768) x 1, (1280, 720) x 2 → (2560, 1440)); `no_backdrop_when_off` (a helper `wants_backdrops(on: bool) -> bool`, trivial but pinned).
- [ ] **Step 2:** FAIL. **Step 3:** implement; `wallpaper_at_start` sets `on = config.enabled()` and `color` before the outputs arrive (it already runs once the loop exists; check the order against `new_output` and create backdrops for outputs already known if any). **Step 4:** `cargo test -q -p alpheus-daemon && cargo clippy --workspace --all-targets -- -D warnings 2>&1 | tail` → PASS.
- [ ] **Step 5:** Commit `feat(wallpaper): a background surface per output, painted with the colour`.

### Task 6: the decode thread, frames painted, the setter deleted

**Files:**
- Modify: `crates/alpheus-daemon/src/wallpaper/app.rs` (rewritten), `crates/alpheus-daemon/src/startup.rs` (`Mail::Wallpaper(WallpaperMail)` and its arm, next to `Mail::Capture`), `crates/alpheus-daemon/src/wallpaper.rs` (`pub mod setter` gone; `enabled()` = `!dir.is_empty()`; `EXTENSIONS = ["png", "jpg", "jpeg"]`), `crates/alpheus-daemon/src/wallpaper/app/tests.rs`, `crates/alpheus-daemon/src/launcher/tools/app.rs:753` (call unchanged in shape), `crates/alpheus-daemon/tests/guardrails.rs`
- Delete: `crates/alpheus-daemon/src/wallpaper/setter.rs`, `crates/alpheus-daemon/src/wallpaper/setter/tests.rs`

**Interfaces:**
- Consumes: Task 1 `decode`, Task 2 `Job`/`Intent`/`missing_sizes`/`after`, Task 5 `Backdrop`, `setter::apply_outcome`'s body (moved into `app.rs`: save the name, `run::launch` the filled `then`).
- Produces:
  ```rust
  pub enum WallpaperMail {
      Frame { generation: u64, size: Size, pixels: Vec<u8> },
      Done { generation: u64, outcome: Result<(), Refused> },
  }
  impl App {
      pub(crate) fn wallpaper_apply(&mut self, w: &WallpaperConfig, name: &str, run_then: bool); // same signature as today
      pub(crate) fn wallpaper_at_start(&mut self, w: &WallpaperConfig);
      pub(crate) fn wallpaper_verb(&mut self, request: &Request) -> Reply;
      pub(crate) fn wallpaper_mail(&mut self, mail: WallpaperMail);
      fn wallpaper_refresh(&mut self);   // after a configure or scale change: Refresh for missing sizes
  }
  ```
- One frame in flight: the thread holds the receiving end of `std::sync::mpsc::sync_channel::<()>(0)` and waits on it after each `Frame`; the loop sends `()` after painting, or drops the sender when the generation is stale, which ends the thread at its next wait. The thread is `std::thread::Builder::new().name("alpheus-wallpaper".into())`, runs `decode` inside `catch_unwind` (a decoder panic is `Done(Err(NotAnImage))`, including a jpeg-decoder worker thread's error, which reaches the decode thread as a panic), sends `Done` and ends. `Done` is sent by a drop guard, so no path out of the thread leaves `Job` running (Lot 1 review); test it with a `decode` stand-in that panics.
- Sizes are computed when a thread starts (`missing_sizes` over the backdrops then), never when the intent is queued.
- `wallpaper_apply` re-reads nothing (its caller passes the config read at open or by the verb); it sets `on`, repaints the colour if `color` changed, creates missing backdrops, then `job.ask(Set { run_then, remember })`. With no configured backdrop yet the thread does not start; the first configure's `wallpaper_refresh` starts it.
- On `Done` of a current Set: `after(..)` decides save and `then`; `last = name` on success; logs `wallpaper: applied`, or on failure one literal per reason: `wallpaper: refused, unreadable` / `not a file` / `too large` / `not an image` / `unsupported`, and the wanted name goes back to the one shown. `wallpaper: not saved`, `wallpaper: then could not start`, `wallpaper: could not start` (thread spawn failed), `wallpaper: next refused` stay. `start_choice` with a remembered name that is a file but not a listed image logs `wallpaper: remembered name not listed` once (the name stays on disk).
- `--wallpaper next` replies `Done` once the intent is asked.

- [ ] **Step 1: Tests** in `wallpaper/app/tests.rs` (pure parts; the Wayland side is Task 8's): `start_choice_skips_an_unlisted_format_and_says_so` (a remembered `a.webp` that exists → the "not listed" outcome, the state file untouched); `enabled_is_dir_set`; `a_frame_for_a_size_no_output_has_is_skipped` (the helper that picks backdrops for a frame size returns none). Update or delete the `setter`-based tests of `app/tests.rs` and `wallpaper/tests.rs` (the 6 → 3 extensions).
- [ ] **Step 2: Guardrails, in this same commit (owner's decision):** delete `the_wallpaper_ends_only_the_setter_it_started` and the `wallpaper/setter.rs` exception of the watched-children list (`guardrails.rs:7101-7125`); the timer/thread table (`guardrails.rs:1841-1843`) loses `("wallpaper/app.rs", "Generic::new", 1)` and gains `("wallpaper/app.rs", "thread::Builder", 1)` with a comment naming the short-lived `alpheus-wallpaper` thread; add `the_wallpaper_spawns_nothing_but_then`: over `wallpaper/` and `wallpaper.rs` production code without comments, none of `spawn_watched(`, `spawn_watched_free(`, `Command::new`, `std::process::`, `kill(`, `killpg`, `pkill`, `killall`, `pgrep`, `pidof`, `/proc/`, `"/proc"`, `libc::`, `nix::`; `run::launch(` exactly once, in `wallpaper/app.rs`. Mutate (add a `pgrep` string, a second `run::launch(`) and see it fail.
- [ ] **Step 3: Implement**, then `cargo test -q --workspace 2>&1 | tail` and clippy → PASS.
- [ ] **Step 4:** Commit `feat(wallpaper): the daemon draws the wallpaper, the setter goes` (body: why, the spec, the guardrail swap the owner asked for).

### Task 7: `set` and `restart` retired

**Files:**
- Modify: `crates/alpheus-daemon/src/wallpaper.rs` (`#[serde(rename = "set")] retired_set: Option<toml::Value>`, same for `restart`; `pub fn retired_keys(&self) -> Vec<&'static str>`), `crates/alpheus-daemon/src/launcher/config.rs` (`from_text` pushes one note per retired key), `crates/alpheus-daemon/src/startup.rs` (`settings` adds those notes to the start warnings, so they are logged once at start), tests

**Interfaces:**
- Note text, exact: `wallpaper.set is no longer read: alpheus draws the wallpaper; remove it, and the setter your session starts` (and the same with `wallpaper.restart`, without the setter clause: `wallpaper.restart is no longer read: remove it`).

- [ ] **Step 1: Tests** `retired_keys_warn_once_and_are_ignored` (a 0.4.x `[wallpaper]` with `set = ["swaybg", "-i", "{file}"]` and `restart = true` loads, `enabled()`, exactly two notes, neither holding `swaybg` nor `{file}`); `an_unknown_key_is_still_refused` (`[wallpaper] sett = []` → invalid).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS. **Step 5:** Commit `feat(wallpaper): accept and ignore set and restart for one release`.

---

## Lot 3 : the suites and the docs

### Task 8: headless tests, the image on screen

**Files:**
- Create: `crates/alpheus-daemon/tests/common/capture.rs` (the screencopy `Session` and `capture()` of `tests/screencopy_headless.rs`, moved: its own `refactor(test)` commit first), `crates/alpheus-daemon/tests/headless_session/wallpaper.rs`
- Modify: `crates/alpheus-daemon/tests/headless_session/tools.rs` (the setter tests and `setter_pids`/`setter_starts` go; `wallpaper_setup` writes `[wallpaper] dir` and `color` only, with generated PNG and JPEG fixtures), `crates/alpheus-daemon/tests/headless_session/launcher.rs:207-231` (no setter to count: assert no `wallpaper: applied` after the moves instead), `crates/alpheus-daemon/tests/headless_session.rs` (`mod wallpaper;`)

**Interfaces:**
- Fixtures: a 64 x 32 PNG whose left half is `#c83c1e` and right half `#1e64c8`; a 64 x 32 JPEG of one colour `#30a050`; a `bad.png` holding text. Read pixels at (25 %, 60 %) and (75 %, 60 %) of each output (below the bar), within 6 per channel for the JPEG.

- [ ] **Step 1: Tests**, each `#[ignore]` like the rest of the suite:
  - `the_colour_shows_at_start` (dir set, nothing remembered: both points are `color`);
  - `a_pick_draws_the_image_on_one_and_two_outputs` (left and right colours on each output; `then` recorder run once; the name in the state file; the log has `wallpaper: applied`, never the file name);
  - `the_remembered_image_at_start` (no `then`);
  - `hot_plugged_output_gets_the_wallpaper` and `a_resolution_change_redraws_it` (the output commands of the spike's `tests/cpu/outside.rs`, branch `spike/wallpaper-draw`, show how this harness plugs and resizes);
  - `a_bad_file_leaves_the_old_wallpaper` (pick `bad.png`: pixels unchanged, `wallpaper: refused, not an image`, the state file and `then` untouched);
  - `next_steps_through_png_and_jpeg`.
- [ ] **Step 2:** `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored wallpaper 2>&1 | tail` → PASS; then `pgrep -u "$USER" -f 'sway.*alpheus-test'` (or the harness's own check) shows nothing of yours left.
- [ ] **Step 3:** Commit `test(wallpaper): the drawn wallpaper on screen, hot-plugged, resized, refused`.

### Task 9: memory tests

**Files:**
- Create: `crates/alpheus-daemon/tests/memory/wallpaper.rs`
- Modify: `crates/alpheus-daemon/tests/memory.rs` (`mod wallpaper;`), `tests/memory/small_features.rs:26-63` (no `set`; the bound stays **+128 KB** for an idle `[wallpaper]` on an empty folder, now with backdrops: if it fails, stop and report to the owner, never raise it), `tests/memory/startup_tray.rs:310-315` (the `+ wallpaper` row with a remembered image drawn)

**Interfaces:**
- Peak: reset the daemon's peak with `clear_refs` value `5` on the daemon's own PID (started by the harness), set, read `VmHWM`; the bound is anonymous memory (`RssAnon`; the shm buffer the compositor displays, one frame at a time because each pool is dropped right after its commit, is counted separately, every client needs it) at most `anon_before + decoded + frame + 4 MB` (measured as `VmHWM` less the largest shm frame, `w * h * 4`: one pool is mapped at a time) where `decoded = w * h * channels` of the fixture and `frame = output_w * output_h * 4`; for a baseline JPEG `2 * decoded` at the IDCT scale the decoder uses (half for a 4K image on 1920 x 1080), for a progressive JPEG `2 * decoded + coefficients` (the fixture's own coefficient bytes, ≤ 32 MB).

- [ ] **Step 1: Tests**: `anonymous_at_rest_with_a_wallpaper` (a 4K PNG drawn on a 1920 x 1080 output vs. the same session without `[wallpaper]`: ≤ +512 KB anonymous); `twenty_sets_do_not_grow` (alternating PNG and JPEG, `--wallpaper next` 20 times, waiting for each `wallpaper: applied`: anonymous after ≤ after the first + 128 KB); `peak_while_setting_one_output` and `peak_while_setting_two_sizes` (1920 x 1080 and 1366 x 768); `peak_while_setting_a_progressive_jpeg` (a 4K progressive fixture); `anonymous_at_rest_after_jpeg_sets` (ten 4K JPEG sets, then the same ≤ +512 KB bound as a PNG at rest: the jpeg-decoder worker threads must not leave arenas behind; if it fails, stop and report to the owner).
- `twenty_sets_do_not_grow` takes its reference after one PNG and one JPEG (the first JPEG settles jpeg-decoder's thread arenas, bounded by `anonymous_at_rest_after_jpeg_sets`), and also bounds the growth from set 10 to set 20 at +64 KB.
- [ ] **Step 2:** `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1 wallpaper 2>&1 | tail` → PASS three times; a total-PSS failure is rerun alone with `--exact` per `AGENTS.md`.
- [ ] **Step 3:** Commit `test(memory): the drawn wallpaper at rest, after twenty sets, and its peak`.

### Task 10: the docs

**Files:**
- Modify: `docs/features/wallpaper.md` (no setter; how it draws; the measurement table of the spec; the rules its tests enforce), `docs/configuration.md` (`color`; `set`/`restart` retired), `docs/decisions.md` (a new entry superseding "The wallpaper setter is alpheus's child…" and decision 5's "no image decoder", citing the spec), `docs/SCOPE.md` (wallpaper line), `README.md` and `docs/comparison.md` (alpheus counts the wallpaper on its side), `docs/measurements.md` (the binary row of Task 1), `CHANGELOG.md` (Unreleased: drawn wallpaper; `set`/`restart` ignored, remove the setter line from the session; WebP, BMP, GIF no longer listed), `docs/cli.md` if it mentions the setter.

- [ ] **Step 1:** write; `grep -rn "swaybg\|setter\|\[\"png\", \"jpg\", \"jpeg\", \"webp\"" docs README.md CHANGELOG.md` leaves only history (old specs and plans) and the comparison.
- [ ] **Step 2:** Commit `docs(wallpaper): the wallpaper drawn by the daemon`.

---

## Lot 4 : CPU and the keep-or-drop measurement

**Precondition:** the CPU suite (`tests/cpu/`) lives on `feat/cpu-spikes`, not yet on `main`. This lot starts only once the owner has merged it and this branch is rebased on `main` (his call); until then it waits.

**State on 2026-12-04:** done. Task 12's comparison is committed (3bae8ca9, X230t and P16, measured by hand without the CPU suite). The owner's verdict: **keep** the feature, although a 4K JPEG on the X230t costs 23 ms more CPU than swaybg (110 against 87 ms); the PNG costs less and the stack is 3.1 to 3.6 MB of PSS lower. After `feat/cpu-spikes` was merged into this branch (b6f3955d): Task 11 whole (the sampler reports each thread name's burst, `wallpaper_set_4k_png` / `wallpaper_set_4k_jpeg` with budgets 131 / 80 ms, loop thread 3.0 to 3.6 ms under `SPIKE`, decode burst 58 ms (PNG) and 14 to 28 ms (JPEG) on `alpheus-wallpap`, swaybg on the same images 68 / 46 ms; the generators moved to `tests/common/images.rs`; the fake-setter helpers deleted), and from Task 12 the loop thread under `SPIKE` and `anonymous_at_rest_after_progressive_sets_against_png_sets` (+40 to +168 KB over ten PNG sets, bound 512 KB). Figures in `docs/features/wallpaper.md` and `docs/measurements.md`. Step 3 of Task 12 (the note for the owner's own configuration, the merge) stays his.

### Task 11: CPU tests

**Files:**
- Modify: `crates/alpheus-daemon/tests/cpu/tools.rs` (the setter gesture becomes the drawn one), `crates/alpheus-daemon/tests/cpu/outside.rs` (swaybg kept as the comparison)

- [x] **Step 1:** gestures `wallpaper_set_4k_png` and `wallpaper_set_4k_jpeg` on a 1920 x 1080 output: the burst on `alpheus-wallpaper` only, the loop thread under `SPIKE`; `outside.rs` keeps swaybg on the same images back to back.
- [x] **Step 2:** run per `docs/cpu` (three runs); commit `test(cpu): setting a 4K wallpaper drawn by the daemon`.

### Task 12: keep or drop

- [x] **Step 1:** on pc-simu (an agent dedicated to it, with a budget; check the lock and leftovers first, `flock -o`, follow it at 30 min), back to back against `main` in its own target directory: PSS of the daemon with the wallpaper vs. the daemon without it plus swaybg (≥ 2 MB lower to keep), CPU to set a 4K JPEG and PNG on 1080p (not above swaybg's), the loop thread never over `SPIKE`, anonymous memory at rest after JPEG sets (progressive included) against after PNG sets. Once on the X230t with binaries built on pc-simu.
- [x] **Step 2:** the figures in `docs/measurements.md` and `docs/features/wallpaper.md`; commit `docs(measurements): the drawn wallpaper against swaybg`.
- [ ] **Step 3:** the verdict to the owner with the figures, and the note for his own configuration: remove the `swaybg` (or `[wallpaper] set`) line from his session and `launcher.toml`, add `color` if wanted. Merge only on his go.
