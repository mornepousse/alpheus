# Architecture Pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. In this repository, batches: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (AGENTS.md, "Token economy"). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish what the folder-per-feature move started: features that call each other through their front doors, an `App` that only hands out, one copy of each security-sensitive piece, and programs (the lock) that do not compile the bar to draw a clock.

**Architecture:** Measure first, then ratchets that see the feature graph, then lots ordered by value over risk. Every lot leaves a figure lower than it found it, and the figure is a test. Nothing the user sees changes; the places where a change would be visible are questions for the owner (end of this page).

**Tech Stack:** Rust; source-reading tests in the manner of `crates/alpheus-daemon/tests/ratchets.rs`. One new workspace crate (Lot 2, question Q1). No new external dependency, thread, timer or poll.

**Inputs:** `docs/ARCHITECTURE.md` (layout, "Who may call whom", "`App` only hands out", the table of moves), `docs/STYLE.md`, `docs/superpowers/plans/2026-12-11-clean-architecture.md` (its "Lot 4 notes"), `docs/superpowers/notes/2026-12-20-critical-review.md` ("Block 4: architecture").

**Branch:** `refactor/architecture-pass`, worktree `.worktrees/architecture-pass`; lots marked parallel get their own worktree `.worktrees/arch-<lot>` and branch, merged into `refactor/architecture-pass` by the orchestrating session.

**Path shorthand:** `src/` is `crates/alpheus-daemon/src/`, `tests/` is `crates/alpheus-daemon/tests/`.

## The diagnosis, measured

Measured on `main` 18f4929b, 2026-12-21. Each figure is the command's output; a ratchet written in Lot 3 recounts with a real parser, and its count decides where it differs.

| What | Command | Figure |
|---|---|---|
| Methods of `impl App` | `const APP_METHODS` in `tests/ratchets.rs`, and the awk count of `fn` at four spaces inside `impl App {` blocks over `src/` | **530** (both agree) |
| Where they are | same count, by folder | captures 71, launcher 67 (tools 23, host 17, surface 20), core files 61 (`popup.rs` 15, `wayland.rs` 10), notify 44, quick 38, timer 32, notes 32, wallpaper 25, shield 23, clipboard 22, osd 21, the rest under 15 |
| Methods that read at most three fields of `App` and call no other `App` method (movable at once) | a Python pass over the same blocks, fields from `pub struct App` | **133** of 530 (391 call another `App` method, 6 read more than three fields) |
| Calls from one feature's `impl App` to another's `App` method | same pass | **287**; the popup alone takes 82 (`popup_close` 26, `popup_paint` 18, `popup_body` 17, `popup_body_mut` 12, `popup_open` 9) |
| Non-feature fields of `App` | `const APP_FIELDS` | **53** |
| `DeadlineTimer` fields on `App` | `awk` over `pub struct App` in `src/wayland.rs`, `grep -c DeadlineTimer` | **5**: `tray_timer`, `hover_timer`, `media_timer`, `power_timer`, `privacy_timer` (the link's own timer sits in `LinkState`) |
| `dnd` mirrored | `grep -n "pub(crate) dnd" src/wayland.rs` | `dnd: bool` mirrors `dnd_timed.model.on`; written in two places (`notify/app.rs:208`, `:269`), read in 9 |
| The lock on the daemon | `crates/alpheus-lock/Cargo.toml` | `alpheus-daemon = { path = "../alpheus-daemon" }`; 11 lock files name `alpheus_daemon`, for 10 modules: `text`, `clock`, `deadline`, `keys`, `retired`, `grid`, `list`, `painter::GridPaint`, `state_file::dir_is_ours`, `config::BarConfig` (read only for `[font]`) |
| What that costs | `flake.nix`, the `alpheus-lock` package | its build needs `pkgs.dbus` and the daemon's fonts env only because it compiles the daemon; the installed binary links no libdbus (`ldd`: libpam, libxkbcommon) |
| Copies of `Secret` | `grep -rn "struct Secret" crates/*/src` | **3**, not 2: `alpheus-card/src/secret.rs` (510 B, `Box<Secret>`), `alpheus-lock/src/secret.rs` (1 KiB, on a page of its own), `src/features/quick/secret.rs` (256 B, the Wi-Fi password, not `mlock`ed, `Clone`) |
| Copies of `harden` | `grep -rn "fn harden" crates/*/src` | **2**: card (`harden()`, logs one word) and lock (`harden(&Hardening) -> Vec<String>`, `apply` returning errnos) |
| Deep paths into another feature's submodule | `grep -oE 'crate::features::[a-z_]+::[a-z_]+'` over production files, kept when the second name is a file or folder of that feature and the caller is outside it | **85** from feature to feature, **172** counting the core's files (a lower bound: brace-grouped `use` trees are missed) |
| Who is reached that way | same, by target | launcher 39 (`host` 13, `surface` 8, `scan` 4, `run` 4, `config` 3, `socket`/`socket_glue` 4), notify 12 (`dnd` 7), quick 9, clipboard 6, captures 5 |
| `pub mod` in a feature's `mod.rs` | `cat src/features/*/mod.rs \| grep -cE '^pub(\(crate\))? mod '` | **91**; launcher 23 of 23 submodules public, captures 11 of 12. The rule "a feature's submodules are private" holds in 8 features of 27 |
| Features that depend on each other both ways | the directed edges `features/X -> crate::features::Y` (76 of them), pairs present both ways | **19** pairs; launcher is in 9 (captures, clipboard, power, quick, settings, shield, timer, voice, wallpaper), quick in 7 |
| Session bus | `src/link.rs`, `src/session_bus/router.rs` | two owners of a connection (`Tray` and `SessionLink`), each holding the same four clients (`appearance`, `media`, `notifications`, `failed`); four sites `match host(wanted, self.buses())` with an `OnTray` and an `OnLink` arm (`appearance.rs:211`, `link.rs:403`, `features/failed/app.rs:280`, `features/notify/app.rs:120`). No reconnection, by decision ("A closed session bus is never reconnected", `docs/decisions.md`) |
| Bluetooth | `grep -rln '"bluetoothctl"'`, `ls src/sources/dbus/bt*` | the center: `alpheus-common/src/backends/bluetooth.rs` (271 lines, `bluetoothctl`); the daemon: `sources/dbus/bluez.rs`, `bt.rs`, `bt_act.rs`, `features/quick/bt_app.rs` (1 893 lines, BlueZ over D-Bus). Two transports by decision ("The control center asks the daemon only for what lives in the daemon", 2026-12-16) |
| `nmcli` connect | `grep -rn '"wifi", "connect"' crates/*/src` | **one** argv builder (`alpheus_common::quick_argv::wifi_enter_argv`), used by both sides. What is doubled is the decision "what Enter does on a network": `WifiNetwork::enter` (`alpheus-common/src/backends/network/wifi.rs:81`) and the panel's `kind`/`enter` (`src/features/wifi/mod.rs:620`) |
| Long functions, big files | `tests/ratchets/long_functions.rs`, `wc -l` | 41 functions over 60 lines (`wayland.rs::new` 95); 15 production files between 769 and 800 lines, pressed against the 800 ceiling |
| The previous plan's leftovers | `grep` | still there: `Alert` and `BatteryApp::alert` are `pub(crate)` (`features/battery/alert.rs:15`, `app.rs:49`) where only the folder uses them; `features/battery/charge/tests.rs` has no `//!` line |

What the diagnosis missed, in order of weight:

1. **The privacy rule of a feature is not enforced.** 91 public submodules; nothing counts them. The 172 deep paths and the 19 two-way pairs follow from it. This is the root of "launcher and notify act as libraries": nothing stops it.
2. **The popup is the hub of `App`.** 82 of the 287 cross-feature calls go to five `popup_*` methods. A feature cannot leave `App` while its popup is drawn through `App`.
3. **The card's `Secret` can unlock another buffer.** It is `mlock`ed in a 518-byte box that shares its page; `munlock` on drop unlocks the whole page. The card's field holds two (`first` and the confirmation, `alpheus-card/src/field.rs:132`), so dropping one can unlock the other. The lock's copy fixed exactly this (`Page`, `align(4096)`). A security fix, not a move: question Q4.

## Order, and why

1. **The lock and the card (Lots 1, 2).** Small, measurable (a dependency line, a build input, a binary), outside the daemon, no conflict with `fix/quick-lock`'s Rust files, and it removes security code written three times. It can start today.
2. **The ratchets that see the graph (Lot 3).** Three counters (public submodules, deep paths, two-way pairs) and one table (`impl App` methods per file). They cost little, touch only `tests/`, and turn every later lot into a figure that goes down. They run beside Lots 1 and 2.
3. **The shared libraries out of `launcher` and `notify` (Lot 4).** Moved before `impl App` shrinks, against the brief's order, because: it is moves only (lowest risk); it cuts most of the two-way pairs at once (launcher is in 9 of 19); and the methods shrunk in Lots 6 to 8 then land on code at its final path, instead of moving twice. It needs `fix/quick-lock` merged (it moves `launcher/run.rs`, which that branch changes).
4. **`App`'s own fields (Lot 5):** `dnd` becomes one feature with one object; the five timers go to the objects they serve. Fields are cheaper than methods and several method moves need the object to exist first.
5. **`impl App`, feature by feature (Lots 6, 7, 8).** First the 133 methods that need no other `App` method; then the popup as an object, which unlocks the rest. Three lots on disjoint folders, in parallel.
6. **The doubled rules (Lot 9).** The transports stay (decision of 2026-12-16; question Q2); the rules each side repeats move to `alpheus-common`, with one parity test.
7. **The session bus, one owner (Lot 10).** Last: it is the riskiest (the tray, the notification server and the media all ride it) and benefits from every earlier lot. Reconnection is not in it unless the owner says so (question Q3).
8. **The cost and the guides (Lot 11).**

The owner can stop after any lot: each leaves the tree green and its figures lower. The value is front-loaded: after Lot 5 the lock is free, the graph is watched, the libraries have a neutral home and `App`'s fields are its own.

## Global Constraints

- No change of behaviour, `bar.toml` key, log line, text, drawing or `.snap` file. No new external dependency, thread, timer, poll or wake-up. Lot 2's new crate is workspace code moved, not a dependency.
- **A move is its own commit**: only `git mv` (or cut and paste), paths, imports, visibility, and the guardrail, doc and comment paths that follow. A change of code is another commit, before or after. A test keeps its name; an assertion is never edited in a move.
- **Ratchets only go down.** A figure is lowered in the commit that lowers the count; never raised. A guardrail is never loosened: a moved file is named in every list that named it (`DBUS_FILES`, `NO_THREAD_NOR_COMMAND`, the no-panic lists, `long_functions.rs`, `size_ceiling.rs`), and a scan by prefix that a file leaves names it instead. A guard never skips a file it cannot find.
- After each move, `grep -rn '<old path>' crates docs *.md` (leaving out `docs/superpowers/` and `docs/history/`) finds nothing.
- A moved file takes the short header of `docs/STYLE.md` in the commit after its move.
- **Tests first.** A new pure function or type has its tests written and seen failing (compile error counts) before it exists. Every new or moved guard is seen failing under the mutation its task names, then restored.
- `App`'s rules (ARCHITECTURE.md, "`App` only hands out"): a method moved onto an object is handed at most two other objects, by `&` or `&mut` in its signature; what needs the link, the tray or the bubbles stays on `App`, in the feature's `app.rs`.
- **Readability (Lot 0's guards, STYLE.md rules 1 to 5 and 8).** Every lot, for each file it touches: no new entry in any list of `ratchets/` (`inline_tests`, `nesting`, `file_order`, `type_files`, `folder_width`, `names`, `visibility`, `long_functions`); it lowers the entries it can in those files, and its tasks include the moves that do so: the oversized inline tests to `x/tests.rs` or `x/<subject>_tests.rs` of a folder module, or `x_tests.rs` beside a file module (never a folder `x/` beside `x.rs`, STYLE rule 8), each deep or long function cut into named steps, constants to the top, each important type to its own file. A move is its own commit; a cut is another. A moved file carries its entries under the new path at the same figure, and a move never widens its target folder past 12 files. A figure is lowered in the commit that lowers the count. Final targets: long functions 41 to 0, nesting offenders 52 to 0, inline tests over 80 lines 85 files to 0, order breaks 117 files to 0, crowded files 141 to 0, wide folders 9 to 0, test files beside a file module's folder 236 files (260 test files) to 0 (Lot 1b), `#[path]` on a module 2 to 0, `#[test]` out of place 6 files to 0, empty names 5 to 0, bare `pub` feature items 1 300 to 0, non-private fields 2 329 to 0 (wire types excepted with a reason). The lots carry what lies in their files; Lot 12 takes the residue, one folder per commit group.
- Each task ends with `nix develop -c cargo fmt --all --check`, `nix develop -c cargo clippy --workspace --all-targets -- -D warnings` and `nix develop -c cargo test -q --workspace`, green, then its commits. A lot that touches a surface or the loop also runs `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored`; one that touches the session bus runs the `*_private_bus` suites. Afterwards `pgrep` finds nothing of the run.
- **Measure each part** with `docs/measurements.md`, "Method": release builds, back to back against the lot's base, each in its own target directory, three runs, deltas on anonymous memory. The measurement tasks are given to an agent of their own, on the build machine, under `flock -o /tmp/alpheus-memory.lock`, after checking read-only for leftovers and who holds the lock.
- Commits end with the session's attribution trailers (AGENTS.md, "Commits"). After each round, check that every commit of the round carries them.
- `fix/quick-lock` (not merged into `main` on 2026-12-21) changes `src/features/quick/app.rs`, `src/features/power/app.rs`, `src/features/launcher/run.rs`, `src/config.rs`, `alpheus-common/src/backends/power.rs` and adds `alpheus-common/src/scope.rs`. **No lot from 4 on starts before it is merged**; Lots 1 to 3 do not touch those files (Lot 1 adds a `mod` line to `alpheus-common/src/lib.rs`: a one-line rebase).

## Review Focus

1. **A `Secret` that can be copied, printed or unlocked by another's drop** (Lot 1). The lock's guardrails (`the_secret_types_cannot_be_printed`) must scan the new file, not an empty path.
2. **A guard that loses its file** when a module leaves the daemon (Lot 2) or `launcher/` (Lot 4): `DBUS_FILES`, the no-panic lists and the long-function list name the new path.
3. **A method moved onto an object that now takes `&mut App` in disguise** (a closure over `App`, a `&mut Vec<Surface>` plus three others): the signature must show at most two other objects (Lots 6 to 8).
4. **The session bus with the tray on, off, and failed** (Lot 10): the same clients on the same connection as before, the same log lines, no second connection, no reconnection.
5. **A lot that adds to a readability list** (Lot 0's guards) instead of fixing what it touches: no new entry, and the entries of the files it touched lowered as the Global Constraints say.
6. **A ratchet that counts with a regex a reformat can fool** (Lot 3): each helper has unit tests that cover a brace-grouped `use`, a path in a comment, a `#[cfg(test)]` module.
7. **A performance task without its back-to-back figure** (Lot P): each task is measured against its base in the `cpu` suite (and `memory` where state becomes resident); a gain not measured is not claimed, and a burst past the SPIKE budget is not hidden by raising it.

## File Structure

```
crates/alpheus-common/src/
  secret.rs            one Secret<const N>, page-aligned, from the lock's design (Lot 1)
  harden.rs            one apply(Hardening) -> errnos (Lot 1)
  text.rs              gains `clean` (the daemon's text::clean)
  local_time.rs        gains the daemon's clock (LocalTime, format)
  config/font.rs       gains `font_config(dir)` (the card's reader of bar.toml's [font])
  paths.rs             gains `dir_is_ours`
crates/alpheus-surface/   (Lot 2, Q1) what a layer-shell surface of alpheus draws and reads
  src/grid.rs          the cell grid, generic over its zones' target
  src/boxed.rs         Boxed and `padded` (from the daemon's list.rs)
  src/paint.rs         GridPaint: paint, boxed_frame, paint_boxed, and painter/shapes.rs
  src/keys.rs, src/deadline.rs, src/retired.rs
crates/alpheus-daemon/src/
  shell/mod.rs         (Lot 4) the target layout's shell/: what every feature shares
  shell/guard.rs       guarded (from launcher/host.rs)
  shell/overlay.rs     an overlay surface's sizing and redraw plan (from launcher/surface.rs)
  shell/socket/        the daemon's socket and its glue (from launcher/socket.rs, socket_glue.rs)
  shell/run.rs         activation to argv in a scope (from launcher/run.rs)
  features/tools/      the Tools menu (from launcher/tools/)
  features/processes/  the process list (from launcher/processes*.rs)
  features/dnd/        do-not-disturb (Lot 5; from notify/dnd.rs and DndTimed)
  shell/popup/         (Lot 8) the popup host as an object (from popup.rs and popup/)
  session_bus/conn.rs  (Lot 10) the one session connection and its clients
crates/alpheus-daemon/tests/
  ratchets.rs          gains the graph ratchets and the per-file table (Lot 3)
  ratchets/app_methods.rs, ratchets/feature_pairs.rs
```

---

- [x] **Lot 0 (merged as 5bbb598e): readability guardrails** (Tasks 0a to 0j). Worktree `.worktrees/archi-lot0`, branch `refactor/arch-lot0`. First: every later lot is held to these guards.

The owner's rule (settled): code must be readable and cheap to read, for a person and for a model: tests in a file of their own, functions short, blocks not deeply nested, one important type per file, constants on top, folders not flat, visibility narrow. Each guard is a plain file-reading test under `crates/alpheus-daemon/tests/ratchets/` (no dependency), over **every crate's** `src`; each lists today's offenders with their figure; an entry only goes down and leaves when fixed; a new offender fails with its advice. STYLE.md has the rule and its reason; ARCHITECTURE.md "What is checked" names the guards. Nothing is moved in this lot.

| Guard (file in `ratchets/`) | Rule | Measured 2026-12-21 | Final target | Carried by |
|---|---|---|---|---|
| Functions over 60 lines (`long_functions.rs`, existing; walk now proven to cover every crate) | STYLE 2 | 41 | 0 (an exception is a `TABLES` row with its reason) | the lot that touches the function; the rest by Lot 12 |
| Nesting over 4 blocks (`nesting.rs`) | STYLE 2 | 52 functions (42 at depth 5, 9 at 6, 1 at 8) | 0 | same |
| Inline test modules over 80 lines (`inline_tests.rs`) | STYLE 8 | 85 files, 21 over 300 lines (fakes gated by `cfg(any(test, ..))` count as tests) | 0 | same: the tests of a file a lot touches move to the shape STYLE rule 8 gives (`x/tests.rs`, `x/<subject>_tests.rs`, `x_tests.rs`) in their own commit |
| Tests beside a folder of the file's name (`test_layout.rs`) | STYLE 8 | 236 files with a sibling folder of tests (260 test files), 1 `#[path]` to a test file (`popup/verb.rs`) | 0 | Lot 1b (`mod.rs` everywhere; the lint then forbids the shape); no other lot adds one |
| `#[path]` on a module (`module_paths.rs`) | STYLE 8 | 2 (`popup/verb.rs`, `sources/dbus/mod.rs`) | 0 | the lot that touches each; Lot 12 |
| `#[test]` out of its places (`test_places.rs`) | STYLE 8 | 6 files | 0 | same |
| Order: constants first, inline tests last (`file_order.rs`) | STYLE 1 | 117 files, 309 breaks | 0 | same, folded into the commit that opens the file for its header (STYLE 6) |
| One important type per file (`type_files.rs`) | STYLE 3 | 141 files, 252 types beyond the first | 0 | the lots that split a file; Lot 12 for the rest |
| At most 12 source files per folder (`folder_width.rs`) | STYLE 5 | 9 folders (26 in `alpheus-center/src/app`, 22 in `launcher`) | 0 | Lot 4 (`launcher` into `shell/` and features), Lots 6 to 8 for `features/quick`, `notes`; Lot 12 for the rest |
| Names: no `helper`, `utils`, `misc`, `do_` in a function, file, folder, struct, enum or trait (`names.rs`) | STYLE 3 | 1 listed (`do_action`); 8 polkit names are exceptions with their reason (`polkit-agent-helper-1`) | 0 listed | Lot 12 |
| Non-private fields: `pub`, `pub(crate)`, `pub(super)` (`visibility.rs`) | STYLE 4 | 2 329 in 262 files, plus 52 in the pw-dump wire shapes, an exception with its reason | the fields something outside the type reads become methods; 0 listed, wire types stay exceptions with a reason | Lots 6 to 8 (their features), Lot 12 |
| Bare `pub` items in a feature's files other than `mod.rs` (`visibility.rs`) | STYLE 4 | 1 300 in 132 files | 0 | Lots 4 to 8 (each feature it touches), Lot 12 |
| Free functions over `App`: a `fn` outside any `impl` taking `&App` or `&mut App` (`app_free_fns.rs`, `APP_FREE_FNS_BY_FILE`, per file; added after Lot 8's review showed `APP_METHODS` could fall by turning methods into such functions) | ARCHITECTURE "When code is tidied" | 144 in 44 files (2026-12-21, `refactor/arch-lot8b`) | `APP_METHODS` + `APP_FREE_FNS` is the honest measure of what lives on `App`: both lowered by moving code onto the feature's object, never by respelling it | Lots 8 to 10 for their features; Lot 12 for the rest |

- [x] **Task 0a: one function scanner** (`ratchets/functions.rs`; the length ratchet reads it). **0b: `listed.rs`**, the comparison every list ratchet makes (over, stale, slack), with its tests. **0c: inline tests** (`inline_tests.rs`). **0d: nesting** (`nesting.rs`; counting in STYLE 2). **0e: file order**. **0f: folder width** (the daemon's root stays under `ROOT_FILES`). **0g: names**. **0h: visibility** (fields and feature items). **0i: one type per file**. **0j: the walks** of `size_ceiling.rs` and `production_files` name every crate, and STYLE.md and ARCHITECTURE.md say what is checked.
- Each guard was seen failing under a mutation (a figure lowered, a ceiling moved, the counting broken) and restored; the unit tests of each pin its counting (a brace in a string or comment, a `#[cfg(test)]` item, a trait impl, `pub(crate)`).
- `size_ceiling.rs` (800 production, 1 500 test) already walks `crates/*`; it only gained a walk test over all the crates.
- Left to review (no reliable count): that the one type's file is named after it; data in `types.rs` and its methods elsewhere; a name that says nothing without a banned word.

- [ ] **Lot 1: one `Secret`, one `harden`, the lock's small leaves** (Tasks 1 to 3). Worktree `.worktrees/arch-lock`. Parallel with Lot 3.

### Task 1: One `Secret`

**Files:**
- Create: `crates/alpheus-common/src/secret.rs`, `crates/alpheus-common/src/secret/tests.rs`
- Modify: `crates/alpheus-common/src/lib.rs`, `crates/alpheus-card/src/secret.rs` (becomes a re-export and `CAPACITY`), `crates/alpheus-card/src/field.rs`, `crates/alpheus-lock/src/secret.rs` (same), `crates/alpheus-lock/src/field.rs`, `src/features/quick/secret.rs` (goes), `src/features/quick/mod.rs`, `src/features/wifi/mod.rs`, `crates/alpheus-lock/tests/guardrails.rs`, the card's and the daemon's guardrails that name `secret.rs`, `docs/decisions.md` (the two `Secret` entries point to the one file)

**Interfaces:**
- Produces, from the lock's design (the strictest of the three):

```rust
/// N bytes on a page of their own (N <= 4096, checked at compile time), mlocked best effort.
pub struct Secret<const N: usize> { buf: Box<Page<N>>, len: usize, locked: bool }
impl<const N: usize> Secret<N> {
    pub fn new() -> Self;
    pub fn is_locked(&self) -> bool;          // the caller logs a refusal once, with its own word
    pub fn bytes(&self) -> &[u8];
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn chars(&self) -> usize;
    pub fn push(&mut self, c: char) -> bool;  // whole or not at all
    pub fn pop(&mut self) -> bool;
    pub fn wipe(&mut self);
    pub fn read_from(&mut self, r: &mut impl std::io::Read, len: usize) -> std::io::Result<()>;
}
impl<const N: usize> Drop for Secret<N>;     // wipe, then munlock its own page
pub fn wipe_bytes(bytes: &mut [u8]);
```

- No `Clone`, no `Debug`, no `PartialEq` on `Secret`. The Wi-Fi panel's `Field` (which derives them for its tests) gets a hand-written `Debug` (a fixed word) and `PartialEq` on its other fields; its `Clone` copies through `push` under `#[cfg(test)]`, or the tests stop cloning the panel. The implementer picks the smaller; say which.
- The card keeps `CAPACITY = 510` (the polkit helper's `fgets`; a polkit-prompt test asserts it) as `pub type Secret = alpheus_common::secret::Secret<510>`; the lock `Secret<1024>`; the Wi-Fi field `Secret<256>`. `Box<Secret>` in the card becomes `Secret` (the box is inside).

- [ ] **Step 1: Write the tests** in `secret/tests.rs`: the lock's tests of `secret.rs` and the card's, unchanged in name, made generic; plus

```rust
#[test]
fn two_secrets_never_share_a_page() {
    let (a, b) = (Secret::<510>::new(), Secret::<510>::new());
    let page = |s: &Secret<510>| s.bytes().as_ptr() as usize / 4096;
    assert_ne!(page(&a), page(&b), "dropping one would munlock the other");
}
```

  Run `nix develop -c cargo test -q -p alpheus-common secret` — fails to compile.
- [ ] **Step 2: Write `secret.rs`** from the lock's file (its `Page`, its `read_from`, its volatile wipe, its `// SAFETY:` lines). Run — PASS. Mutation: `#[repr(C, align(4096))]` removed — the new test fails. **Commit** `feat(common): one password buffer, on a page of its own`
- [ ] **Step 3: The lock uses it.** `alpheus-lock/src/secret.rs` keeps only `CAPACITY`, the once-only log of an unlocked buffer and the re-export; its guardrails scan `alpheus-common/src/secret.rs` for `Debug` and `Clone` as well as its own file. Mutation: `#[derive(Clone)]` on the common `Secret` — `the_secret_types_cannot_be_printed` fails. **Commit** `refactor(lock): its password buffer is the common one`
- [ ] **Step 4: The card uses it** (`field.rs`'s `first` and confirmation are two `Secret`s on two pages). Run the card's, the pinentry's and the polkit prompt's tests. **Commit** `fix(card): a dropped password buffer no longer unlocks another's page` (Q4: if the owner wants the fix first, this step goes ahead of the plan on its own branch, and Step 2's commit with it)
- [ ] **Step 5: The Wi-Fi field uses it;** `src/features/quick/secret.rs` goes, `wifi` stops reaching into `quick::secret` (one deep path less). Run `guardrails_quick`. **Commit** `refactor(wifi): the password field uses the common buffer`

### Task 2: One `harden`

**Files:**
- Create: `crates/alpheus-common/src/harden.rs` (with its tests, moved from `alpheus-card/src/harden/tests.rs` and the lock's)
- Modify: `crates/alpheus-card/src/harden.rs`, `crates/alpheus-lock/src/harden.rs`, `crates/alpheus-lock/tests/guardrails.rs` (`harden.rs` in its allowed list stays allowed, and the common file joins it)

**Interfaces:**
- Produces `pub enum Hardening { Full, KeepDumpable }` and `pub fn apply(h: Hardening) -> (Option<i32>, Option<i32>)` (the lock's: no allocation, safe in a forked child). The card's `harden()` is `apply(Full)` and logs its one word on any failure; the lock's `harden(&Hardening) -> Vec<String>` keeps its lines. Log lines unchanged.

- [ ] **Step 1:** Move the lock's `apply` and its forked-child test to common (a move). **Commit** `refactor(common): the process hardening moves down from the lock`
- [ ] **Step 2:** The card's `harden()` calls `apply`. The card's `harden_makes_the_process_undumpable_without_core` still passes; mutation: `apply` skips `PR_SET_DUMPABLE` — both crates' tests fail. **Commit** `refactor(card): its hardening is the common one`

### Task 3: The lock's small leaves move down

**Files:**
- Modify: `crates/alpheus-common/src/text.rs` (+ `clean`), `crates/alpheus-common/src/local_time.rs` (+ the daemon's `clock.rs` content, or `clock.rs` moves beside it: the implementer chooses after reading both), `crates/alpheus-common/src/paths.rs` (+ `dir_is_ours`), `crates/alpheus-common/src/config/font.rs` (+ `font_config`, from `alpheus-card/src/style.rs`); `src/text.rs`, `src/clock.rs`, `src/state_file.rs` (re-export or callers repointed), `crates/alpheus-card/src/style.rs`, `crates/alpheus-lock/src/{lib.rs,wire.rs,pam.rs,date.rs,session.rs,instance.rs}`

- [ ] **Step 1:** Each item moves in its own commit, with its tests: `refactor(common): text::clean moves down from the daemon`, `refactor(common): the local clock moves down from the daemon`, `refactor(common): dir_is_ours moves down from the daemon`. The daemon keeps its call sites through a `pub use` where more than five files name the item; otherwise they are repointed.
- [ ] **Step 2:** The lock reads `[font]` through `alpheus_common::config::font::font_config`, as the card does, instead of loading the whole `BarConfig`. Test first, in the lock: a `bar.toml` with an unknown `[bar]` key and a `[font]` table yields that font and no warning about `[bar]`. Today the lock logs `BarConfig::load`'s warning: if that warning ever named a non-font key, the line disappears. **This is a change of a log line**: check `grep -rn "BarConfig::load" crates/alpheus-lock` and the lock's acceptance tests; if a test pins the warning, stop and ask the owner. **Commit** `refactor(lock): it reads bar.toml's font as the card does`

After Lot 1, `grep -rhoE 'alpheus_daemon::[a-z_]+' crates/alpheus-lock/src | sort -u` lists only `keys`, `deadline`, `retired`, `grid`, `list`, `painter`.

---

- [x] **Lot 1b: `mod.rs` everywhere and the lint** (after Lot 1, before Lot 2). Moves only, one commit per crate: each `x.rs` beside a folder `x/` (172 pairs) becomes `x/mod.rs`, the ratchet keys of `ratchets/*_lists.rs`, `long_functions.rs` and `size_ceiling.rs` follow the moves at the same figures, then `clippy::self_named_module_files = "deny"` in `[workspace.lints.clippy]`. Nothing else changes and nothing is measured but the ratchets (the lists `test_layout.rs` and `module_paths.rs` go to 0). Done: 251 pairs (not 172) moved; `test_layout` list 0; `module_paths` 1 left (`sources/dbus/mod.rs` shares `tests/support/busctl_wire.rs` with the integration tests); `ROOT_FILES` 36 to 24; `wayland/` is 13 files with its `mod.rs` (listed in `folder_width`); the 6 `#[test]` out of place stay (renames, not moves); the five integration-test roots with a sibling folder (`cpu.rs`, `memory.rs`, `headless_session.rs`, `ratchets.rs`, `durability.rs`) stay `x.rs`: Cargo would accept `tests/<name>/main.rs`, but they stay because clippy does not flag crate roots.

- [ ] **Lot 2: the lock off the daemon crate** (Tasks 4 to 6). Same worktree, after Lot 1. Question Q1 decides the crate's existence; if the owner says no, Lot 2 is skipped.
  - Notes: the grid's move carried the generics (`Grid<T>`, `Zone<T>`, `Boxed<T>`; the daemon aliases them to its `Target`), a mechanical change that is part of the move; Lot 4 keeps "code change first, then the move". `painter/shape_tests.rs` stays in the daemon: it needs the daemon's font fixtures, so `CARD_RADIUS` and `OFF_TRACK_ALPHA` are `pub` in the surface for it. Whole-frame checksums (a flat bar, an island bar, a boxed panel, the lock) were recorded at 4bdcab79 and hold at the tip: later lots assert them instead of arguing "same pixels".

### Task 4: The surface crate and its leaves

**Files:**
- Create: `crates/alpheus-surface/Cargo.toml` (deps: `alpheus-common`, `alpheus-paint`, `smithay-client-toolkit`, `unicode-width`, `libc` as needed: each already in the workspace), `src/lib.rs` (the `//!` header: what it holds, what it never does: no D-Bus, no thread, no command, no `bar.toml`)
- Move: `src/keys.rs`, `src/deadline.rs`, `src/retired.rs` to `crates/alpheus-surface/src/`
- Modify: root `Cargo.toml` (member, workspace dep), `crates/alpheus-daemon/Cargo.toml`, `src/lib.rs` (`pub use alpheus_surface::{keys, deadline, retired}` so the daemon's 40-odd call sites stay), `tests/ratchets.rs` (`ROOT_FILES` falls by 3), the guardrails that name those files (the guardrail that counts every `DeadlineTimer::new` follows the file), `flake.nix` (the daemon's and the lock's `tests` lists gain `alpheus-surface`), `AGENTS.md` and `docs/ARCHITECTURE.md` ("Crates")

- [ ] **Step 1:** The crate, empty but for its header and a guardrail test in the manner of alpheus-paint's (`the_surface_crate_carries_no_dbus_thread_or_command`). Mutation: `std::thread::spawn` in `lib.rs` — red. **Commit** `build: alpheus-surface, the pieces a surface of alpheus shares`
- [ ] **Step 2:** The three files move (one commit), the daemon re-exports. **Commit** `refactor(surface): keys, deadline timer and retired objects move out of the daemon`
- [ ] **Step 3:** `ROOT_FILES` lowered; the lock imports them from `alpheus_surface`. **Commit** `refactor(lock): keys and timers from alpheus-surface`

### Task 5: The grid and its painting

**Files:**
- Move: `src/grid.rs` (but `Target`), `src/list.rs`'s `Boxed` and `padded`, `GridPaint`'s `paint`, `boxed_frame`, `paint_boxed` with `Pieces` and `src/painter/shapes.rs`, to `crates/alpheus-surface/src/`
- Modify: `src/painter.rs` (keeps `paint_bar` as a trait of its own, `BarPaint`, which needs `background` and `placement`), `src/lib.rs`, the lock's `screen.rs`, `tests/ratchets/long_functions.rs` (`paint_boxed`, `paint_shapes` paths), `tests/size_ceiling.rs` (`painter/shape_tests.rs`, 902, moves with its file)

**Interfaces:**
- `Grid` carries zones whose target is the bar's (`Target::Module(ModuleId)`, `Target::TrayItem(ItemKey)`): the surface crate knows neither. Technical choice, the implementer's after a look: `Grid<T>` with `pub type Grid = alpheus_surface::Grid<Target>` in the daemon, or the zones split into a daemon-side `Zones` beside a target-free `Grid`. Constraint: no `.snap` changes, the painting tests byte for byte, and the stripped daemon's size within ±1 % (monomorphisation).
- `alpheus-paint`'s header says "this crate knows neither a grid nor a widget": it stays true; the grid lives one crate up.

- [ ] **Step 1:** The code change first, in the daemon: split `paint_bar` from `GridPaint` (one commit, `refactor(painter): the bar's painting is its own trait`), and make `Grid` free of `Target` by the chosen means (one commit). Run the painter's snapshot tests — unchanged.
- [ ] **Step 2:** The move (one commit): `refactor(surface): the grid and its painting move out of the daemon`.
- [ ] **Step 3:** The lock draws through `alpheus_surface`. **Commit** `refactor(lock): the grid from alpheus-surface`

### Task 6: The lock cut loose, and what it costs

**Files:**
- Modify: `crates/alpheus-lock/Cargo.toml` (the `alpheus-daemon` line goes; `alpheus-surface` comes), `crates/alpheus-lock/tests/guardrails.rs`, `flake.nix` (`alpheus-lock`: `pkgs.dbus` leaves `buildInputs`; the comment about "the bar's painter comes from alpheus-daemon's library" goes), `docs/measurements.md`, `docs/features/lock.md`

- [ ] **Step 1: Guard first:** `the_lock_depends_on_no_daemon` reads the lock's `Cargo.toml` and fails on `alpheus-daemon` or `alpheus_daemon` in it or in `src/`. Red today; then remove the line. Mutation: the line restored — red. **Commit** `build(lock): it no longer compiles the bar`
- [ ] **Step 2: Measure** (agent of its own, 45 minutes at most). Base: the commit before Task 1; tip: the end of Lot 2. `alpheus-lock`'s `tests/memory.rs` three times each; the stripped size of `alpheus-lock`, of `alpheus-demon` and of the four card programs; `nix build .#alpheus-lock` then `nix-store -q --references result` (dbus gone from the build closure); `cargo build -p alpheus-lock --release` cold time on both. A rise of anonymous memory past the base's spread stops the lot. **Commit** `docs(measurements): the lock without the daemon crate`

---

- [x] **Lot 3 (merged as df87a0a2): the ratchets that see the feature graph** (Tasks 7 to 9). Worktree `.worktrees/arch-ratchets`, from `main`; parallel with Lots 1 and 2 (it touches only `tests/ratchets*` and docs). Small: about 100k tokens.

### Task 7: `impl App` method counts, per file

**Files:**
- Create: `tests/ratchets/app_methods.rs`
- Modify: `tests/ratchets.rs`

**Interfaces:**
- `APP_METHODS_BY_FILE: &[(&str, usize)]`, sorted by path: each file holding an `impl App` block, with its count (the 50 files of today). `app_gets_no_new_method` becomes: the sum equals `APP_METHODS`; each file's count equals its row; a file not listed counts 0. Messages: higher, "put it on the feature's object (ARCHITECTURE.md, `App` only hands out)"; lower, "lower the row of <file> to N"; a moved file, "rename the row".
- Why a table: three parallel lots (6, 7, 8) each lower their own rows; one shared constant would conflict at every merge, and a lot could hide a rise in one file behind a fall in another.

- [ ] **Step 1:** Unit test for the per-file helper (`app_methods_by_file(files) -> Vec<(String, usize)>`), red, then the helper and the table from the failure's output. Mutations: a method added to `features/timer/app.rs` (red, though the total could be kept by removing one elsewhere: remove one from `features/osd/surface.rs` in the same mutation); a row lowered by one. **Commit** `test(ratchets): App's methods are counted file by file`

### Task 8: Public submodules and deep paths

**Files:**
- Modify: `tests/ratchets.rs`, `tests/support/code.rs` (a `use`-tree expander if none exists)

**Interfaces:**
- `FEATURE_PUB_MODS: usize = 91`: `pub mod` and `pub(crate) mod` items at the top level of `src/features/*/mod.rs`. `#[cfg(test)]` items and `pub(crate) mod testing` do not count.
- `DEEP_PATHS: usize`: in production code of `src/` (test files as `long_functions.rs` defines them, excluded), each path `crate::features::<f>::<m>` where `<m>` is a submodule of `<f>` (a file `features/<f>/<m>.rs` or folder) and the file is outside `features/<f>/`; `use` trees are expanded (`crate::features::launcher::{host::x, scan::Catalog}` counts 2), comments and strings are blanked. The figure is the test's own count (about 172 by grep, a lower bound).
- Both equal their constant, as `APP_FIELDS` does.

- [ ] **Step 1:** Helper tests (a brace group, a path in a comment, a `#[cfg(test)] mod`, a path into the caller's own feature), red; helpers; the two tests. Mutations: `pub mod x;` added to `features/osd/mod.rs` with an empty `x.rs`; a `use crate::features::launcher::history::X;` added to `features/notes/app.rs`. **Commit** `test(ratchets): no new public submodule nor deep path into another feature`

### Task 9: Two-way dependencies between features

**Files:**
- Create: `tests/ratchets/feature_pairs.rs`

**Interfaces:**
- `PAIRS: &[(&str, &str)]`, each pair sorted, the 19 of today (auto–quick, battery–quick, captures–launcher, captures–voice, clipboard–launcher, clipboard–voice, failed–notify, launcher–power, launcher–quick, launcher–settings, launcher–shield, launcher–timer, launcher–voice, launcher–wallpaper, notify–shield, osd–quick, power–quick, quick–shield, quick–wifi). An edge is any `crate::features::<g>` named in production code of `features/<f>/` (`f != g`). A pair not listed fails ("a feature that uses another must not be used by it: move the shared part to `shell/` or `alpheus-common`"); a listed pair gone fails stale ("remove it").

- [ ] **Step 1:** Tests, red; the list; mutations: `use crate::features::notes::NotesApp;` in `features/calendar/app.rs` together with the reverse; one pair removed from the list. **Commit** `test(ratchets): two features never come to depend on each other`
- [ ] **Step 2:** `docs/ARCHITECTURE.md` ("Who may call whom", "When code is tidied") names the three new ratchets; `docs/STYLE.md`, "What is checked". **Commit** `docs: the ratchets on the feature graph`

---

**Gate: `fix/quick-lock` merged into `main`, and `refactor/architecture-pass` rebased on it.** Lots 4 to 11 start from there.

- [x] **Lot 4: the shared libraries out of `launcher` and `notify`** (Tasks 10 to 13). Alone: it touches imports across most features. About 200k tokens.

  Done on `refactor/arch-lot4` (13 commits from 7400051d). Figures before to after: `DEEP_PATHS` 209 to 116, `FEATURE_PUB_MODS` 89 to 74, `PAIRS` 19 to 16 (launcher in 9 pairs to 6), `APP_METHODS` 530 unchanged, the folder-width list unchanged (the launcher root went from 4 files to 3: `mod.rs`, `prefix.rs`, `sources.rs`). What differs from the tasks as written:
  - `shell/overlay.rs` holds `CloseReason`, `owns_surface` and `should_log_keyboard_error`; the sizing and redraw plan (`Redraw`, `plan_*`, `pool_size`, `Scrim`...) had already moved to `alpheus_paint::overlay` in Lot 2, so its callers import it from there. `box_frame`, `layout_size` and `hit_cell` are used by the launcher's own view only and stay.
  - `shell/run.rs` takes the part of `run` that every feature shares (the scope re-exports, `RunContext`, `launch`, `failure`, `spawn`, `focus_argv`); `perform` and the argv builders stay in `launcher/run/` because they need the launcher's model, history and Tools catalog (a whole-file move would have made `shell` depend on the launcher). `has_program` was already in `alpheus-common`; the commit only removes the re-export and its detours.
  - `shell/socket/mod.rs` and `shell/socket/glue/` (a folder, so its tests keep their name and place).
  - Tools and processes: a front-door commit first (each side re-exports what the other uses, submodules private), then the move, so no figure rose. `tools/mod.rs` re-exports about 50 names. `features/processes/` is `mod.rs` plus `app/`.
  - `launcher/mod.rs`: seven submodules private (actions, calc, prefix, symbols, queries, host, surface). The others stay `pub` because the integration tests (`guardrails*.rs`, `wiki.rs`, `launcher_one_drawing.rs`) read them: config, desktop, files, history, matching, model, run, scan, sources, view.
  - Review fixes: `tools/mod.rs` re-exports are `pub(crate)` but the eight names `tests/` read (the other helpers `cfg(test)`), one `ToolsConfig::checked` instead of three functions, the toggle debounce is `shell/debounce.rs`, `alpheus_common::path_dirs` replaces quick's use of `ScanEnv` (pair launcher-quick gone), a guard (`guardrails_shell.rs`) keeps `shell/` off the launcher and out of feature submodules, `FACE_PUB` caps the 25 front doors' own bare pub items, the dead `wifi/share.rs` name left the portal log guard (no such file ever existed: the share card is the `alpheus-wifi-qr` program).
  - Not met: "launcher in at most 3 pairs". Left: captures, clipboard, settings, wallpaper (they read `LauncherConfig` and `read_config`) and tools, processes (modes of the box, two-way by nature). Each needs code, not a path: a launcher config reader moved to `shell/` (or `alpheus-common`), and the Tools and process modes handed to the launcher through a trait or a registry. Lot 12.

Before the moves, the implementer lists, for each item below, its callers outside the feature (`grep -rn`), so the commit message can say how many deep paths and pairs it removes; the ratchets give the figures.

### Task 10: `shell/`, with the guard and the overlay plan

**Files:**
- Create: `src/shell/mod.rs` (the `//!` header of the target layout's `shell/`: what every feature shares, never a feature's state)
- Move: `guarded` from `src/features/launcher/host.rs` to `src/shell/guard.rs`; from `src/features/launcher/surface.rs` the items others use (`box_frame`, `layout_size`, `hit_cell`, `plan_configure`, `plan_redraw`, `Redraw`, `pool_size`, `FALLBACK_OUTPUT_SIZE`, `should_log_keyboard_error`) to `src/shell/overlay.rs`. `CloseReason`, `history_path_for` and `reply_on_close` stay in the launcher unless a non-launcher caller needs them: then the caller goes through `launcher`'s `mod.rs`.
- Modify: callers in `features/{voice,notes,wallpaper,settings,displays,captures,osd,notify}/`, `popup/`, the guardrails that read `host.rs` or `surface.rs` for these functions, `docs/ARCHITECTURE.md` (the layout: `shell/` exists)

- [ ] **Step 1:** One commit per file moved: `refactor(shell): guarded moves out of the launcher`, `refactor(shell): an overlay's sizing and redraw plan move out of the launcher`. Ratchets: `DEEP_PATHS` and the pairs fall (voice–launcher, settings–launcher, wallpaper–launcher at least, if nothing else ties them): lower the figures in the same commit.

### Task 11: The socket and the runner

**Files:**
- Move: `src/features/launcher/socket.rs`, `socket_glue.rs` to `src/shell/socket/` (`mod.rs`, `glue.rs`); `src/features/launcher/run.rs` to `src/shell/run.rs` (after `fix/quick-lock`, whose scope spawner is already in `alpheus-common/src/scope.rs`); `scan::has_program` to `alpheus-common` (it is a `$PATH` lookup)
- Modify: `src/startup.rs`, `src/wayland.rs`, the callers (`center`, `shield`, `wallpaper`, `power`, `hooks`, `displays`), `tests/` that name `alpheus_daemon::features::launcher::run::` (6) and `::socket::` (1), the guardrails that list these files (the socket's no-panic and no-blocking guards, `NO_THREAD_NOR_COMMAND`), `tests/ratchets/long_functions.rs` (`request_now` stays in `host.rs`)

- [ ] **Step 1:** One commit per move. A test keeps its name; the integration tests' imports follow. **Commits** `refactor(shell): the daemon's socket moves out of the launcher`, `refactor(shell): the runner moves out of the launcher`, `refactor(common): has_program moves down`.

### Task 12: The Tools menu and the process list become features

**Files:**
- Move: `src/features/launcher/tools/` to `src/features/tools/`; `src/features/launcher/processes.rs`, `processes/`, `processes_app.rs` to `src/features/processes/` (`mod.rs`, `app.rs`)
- Modify: `src/wayland.rs` (the fields' type paths), `docs/ARCHITECTURE.md` (the table: "Tools menu", `features/tools/`), `docs/features/tools-menu.md`, the guardrails and ratchet rows that name the paths (`APP_METHODS_BY_FILE`: `features/launcher/tools/app.rs` 23, `processes_app.rs` 6 are renamed, not changed)

- [ ] **Step 1:** Two moves, two commits: `refactor(tools): the Tools menu is a feature of its own`, `refactor(processes): the process list is a feature of its own`. Then `launcher/mod.rs`'s submodules that no one outside uses become private (one commit, `refactor(launcher): its insides are private`): `FEATURE_PUB_MODS` falls.

### Task 13: `notify`'s shared pieces

**Files:**
- Move: `src/features/notify/dnd.rs` — to `src/features/dnd/mod.rs` (Lot 5 builds its object there); `tray::bridge`'s three uses from `notify` go through `tray`'s `mod.rs`; `media::popup`'s two through `media`'s; `notify::bubbles` used by `voice` through `notify`'s `mod.rs`.

- [ ] **Step 1:** One move commit (`refactor(dnd): do-not-disturb is a feature of its own`), one commit for the re-exports (`refactor(notify): others reach it through its front door`). `quick -> notify::dnd` (7 deep paths) becomes `quick -> dnd`.
- [ ] **Step 2:** Run the ratchets; lower `DEEP_PATHS`, `FEATURE_PUB_MODS` and the pairs list to what they say. Target for the lot: `DEEP_PATHS` down by at least 60, launcher in at most 3 pairs. If a pair remains that needs code (not a path) to break, list it in the lot's notes, not in a fix.

---

- [x] **Lot 5: `App`'s own fields** (Tasks 14 to 16). After Lot 4. About 150k tokens.

  Done on `refactor/arch-lot5` (12 commits from 268ec12e: the seven of the tasks, the measurement note, and the review round's four). Figures before to after: `APP_FIELDS` 53 to 41 (the plan asked for at most 43: the counter skips a field typed with its `crate::features::` path, so each object that replaced a bare field counted as one less), `APP_METHODS` 530 unchanged (the dnd rows moved: `notify/app.rs` 16 to 8, `features/dnd/app/mod.rs` 8), `DEEP_PATHS` 116 to 112 (114 with the tasks, 112 once the three `unix_now` wrappers went), the bare `pub` entry of `notify/app.rs` 4 to 1, `wayland/mod.rs`'s public fields 82 to 75, `guardrails.rs`'s ceiling 5475 to 5474. What differs from the tasks as written:
  - Task 14: `DndApp` lives in `features/dnd/app/mod.rs` with the `impl App` that hands a change on (`set_dnd`, `dnd_apply`, `dnd_load`, the end's timer, the capture follow) and the pure helpers of the end (`dnd_end_unix`, `dnd_wait`, `sharing_enabled`, the log line), all in the one commit the plan names; `every_dnd_change_goes_through_dnd_apply` now pins `DndApp::change` and `load` (the only setters) and their two callers. The object's `model`, `timer` and `sharing_seen` are private; `sync_end` is generic over the loop's state so a test can arm it on a bare event loop.
  - Task 15: one object per timer, each in a file named after it: `features/tray/app/mod.rs` (`TrayApp`: the connection, the timer, the frame ask and the two idle-callback flags, with `claim_deferred` and `claim_ready` so a callback is queued once), `features/media/media_app.rs`, `features/power/power_app.rs` (the timer and the verb's open time), `features/privacy/privacy_app.rs` (the bar's off-delay, not the camera's debounce), and `wayland/hover_app/mod.rs` (`HoverApp`: the model, its timer and the surface). The hover object is in a folder because `wayland/` already holds 13 files (`folder_width`), and called `hover_app` because `hover` is the model's module there. The surface's clearing on a cancel is not unit-tested: no `WlSurface` can be built outside a connection. The 12 fields that left the count: tray 5, hover 2, power 2, media 1, privacy 1, dnd 1.
  - The guardrail that counts every `DeadlineTimer` (`nothing_resident_while_the_launcher_is_closed`) lists the five new files, and `wayland/mod.rs` builds none.
  - Task 14 is one commit, as the plan names it (the object, the move of the `impl App` and the guard retarget together), not a code change followed by a move.
  - `wayland/hover_app/` is a folder because `wayland/` already holds 13 files (`folder_width` lists it and only shrinks), and `hover_app` because `hover` is the model's module there.
  - Mutation "the timer armed at construction" cannot be written: no object's `new()` has a loop handle, so nothing can arm there. What proves rest-disarm is each object's `nothing_is_armed_at_rest` test (the timer built, not armed), the object's own rule tests (`close` removes, `claim_*` queues once, `follow` says arm or remove) and `nothing_resident_while_the_launcher_is_closed`, which fails if a timer is built where it is not listed. Tests that only re-ran `DeadlineTimer`'s `sync_opt`, `fired` and `is_armed` were dropped in the review round (that type has its own).
  - Review round: one `unix_now` (`alpheus_common::local_time::unix_secs`) replaced three wrappers; the privacy popup guard refuses any call on the privacy object in `popup_close`; the feature pages and `ARCHITECTURE.md` name the new files.
  - Task 16: the measurement was run by the implementer, not an agent of its own (figures in `docs/measurements.md`, "The fields and timers moved home"): memory, `alpheus-launch` and the `cpu` suite equal base and tip, the headless suite passes (405). The `cpu` budget `tools::super_x_panel_reopen_cpu` (burst under 5 ms) fails on the base as often as on the tip on that machine at that hour; left as it is.

### Task 14: `dnd`, one object

**Files:**
- Create: `src/features/dnd/app.rs`, `src/features/dnd/app/tests.rs`
- Modify: `src/wayland.rs`, `src/features/notify/app.rs` (`set_dnd`, `dnd_apply`, `dnd_load` and `DndTimed` move or delegate), `src/features/quick/app.rs`, `src/features/quick/keys.rs`, `src/features/notify/panel_app.rs`, `src/features/timer/app.rs`, `src/features/tools/app.rs`, `src/popup/verb.rs`, `tests/ratchets.rs`

**Interfaces:**
- `pub(crate) struct DndApp { model: Dnd, timer: DeadlineTimer, sharing_seen: bool }` with `on(&self) -> bool` and the pure transitions; `App.dnd: bool` and `App.dnd_timed` give way to `pub(crate) dnd: crate::features::dnd::DndApp`. Every `self.dnd` read becomes `self.dnd.on()`. What hands a change to the notification server or the tray stays an `impl App` in `features/dnd/app.rs`.

- [x] **Step 1:** Tests first: the mirror's agreement needs no test once there is no second bool (any existing test of it keeps its name and now reads `on()`); test the object's transitions (timed end, a capture's turn-on, load). Red, then the object. Mutation: `on()` returning the model's state before a timed end — red.
- [x] **Step 2:** Run `headless_session -- --include-ignored dnd` (the do-not-disturb scenarios) — PASS. `APP_FIELDS` falls by 1 (the bool; `dnd_timed` was already a feature-typed field). **Commit** `refactor(dnd): one object holds do-not-disturb, App no longer mirrors it`

### Task 15: The five timers go home

**Files:**
- Modify: `src/wayland.rs`, `src/features/tray/` (`tray_timer`, `tray_frame_pending`, `tray_deferred_queued`, `tray_ready_queued` with `tray` into `TrayApp`), `src/features/media/app.rs` (`media_timer` into a `MediaApp`), `src/features/power/app.rs` (`power_timer`, `power_verb_opened` into a `PowerApp`), `src/features/privacy/` (`privacy_timer` into the camera's object or a `PrivacyApp`), `src/wayland/pointer.rs` and the hover (`hover`, `hover_timer`, `hover_surface` into one `Hover` object of the core), the guardrail that counts every `DeadlineTimer` (each still counted, at its new place), `tests/ratchets.rs`

- [x] **Step 1:** One commit per object, each with a unit test of what the object now owns (its timer armed only while something is pending, disarmed at rest). Mutation per object: the timer armed at construction — the object's test and `nothing_resident_while_the_launcher_is_closed` (or the feature's wake-up test) fail. **Commits** `refactor(tray): its connection state is one object`, `refactor(media): ...`, `refactor(power): ...`, `refactor(privacy): ...`, `refactor(hover): ...`.
- [x] **Step 2:** `APP_FIELDS` from 53 to at most 43. Run the headless suite, and `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1` (a timer that moved must not wake more).

### Task 16: The previous plan's leftovers, and the cost so far

- [x] **Step 1:** `Alert` and `BatteryApp::alert` become `pub(super)`; `features/battery/charge/tests.rs` gains its `//!` line. **Commit** `refactor(battery): what only the folder uses is pub(super)`
- [x] **Step 2: Measure** (agent of its own): the daemon's `startup_pss_per_source`, `startup_tray::pss_under_budget_and_stable`, `quick::quick_pss_idle_open_and_closed` (full paths from `-- --list`), `launch_memory`, base = the gate's commit, three pairings alternated. **Commit** `docs(measurements): the libraries and fields moved cost nothing` (or what was found)

---

- [ ] **Lot P: performance, measured** (Tasks P1 to P7). About 100k tokens. P1 to P6 after Lot 4 and before Lot 8, so the launcher's host code is touched once; P7 after Lot 2. Each task is measured back to back against its base commit built in its own target directory (`docs/measurements.md`), in the `cpu` suite, and in the `memory` suite where state becomes resident. Each one's commit message states the gain measured, not the expected one.

| Task | Change | Expected gain | Proof |
|---|---|---|---|
| P1 | xkb keymap on the first open: keep or reuse the keyboard or its compiled keymap (`App::keyboard_acquire`) | about 3 ms of the 5 to 7 ms first-open burst | `tools::super_x_panel_open_cpu` and `launcher::launcher_dmenu_2000_lines_cpu` bursts; idle PSS checked in the memory suite; then correct the `KNOWN_SPIKES` comment, which blames cold glyph caches |
| P2 | Launcher config and theme parsed once, invalidated by the existing watch or mtime (`LauncherConfig::from_text`, `check_prefixes`, `theme::settings::read_capped`) | about 1.2 ms per Super+X open | `super_x_panel_open` and `super_x_panel_reopen` totals |
| P3 | Tools rows: no re-rank on an unchanged query | about 1.2 ms on reopen | `tools::super_x_panel_reopen_cpu` |
| P4 | Spawns without fork (`posix_spawn` or `vfork` style, if the process-group and `pre_exec` needs allow) and no probe re-spawn on reopen when the last answer is fresh | about 2.4 ms user plus kernel | reopen total; no wake-up regression at rest |
| P5 | Emoji symbols indexed once, not parsed per keystroke (`symbol_hits`) | about 2.7 ms of 16.7 | `launcher::launcher_emoji_typing_cpu`; memory suite for the resident index |
| P6 | Wallpaper `cover` off the loop thread, or decode to the output's size | loop-thread burst 5.4 to 6.1 ms, over the 5 ms SPIKE; `tools::wallpaper_set_4k_png` and `_jpeg` fail on pc-simu today | those two bursts back under the spike |
| P7 | (after Lot 2) glyph and blend in `alpheus-paint`, the common denominator of every panel | measured first, then decided | notification, Super+X and quick-panel totals; its own task, its own commit |

P1 and P4 are closed without code (2026-12-21):

- **P1 closed, no code.** SCTK 0.21 compiles the xkb keymap and the Compose table inside its own event handler, with no hook to inject a compiled keymap; the 2026-12-03 decision (no keyboard bound at start, none kept after notes, capture or popup closes) stands. Only the `KNOWN_SPIKES` comment was corrected (24436b45).
- **P4 closed, no code.** The Tools probes go through `capture`, whose `pre_exec` sets `PR_SET_PDEATHSIG` and so must fork: converting the other spawns gains 0 ms on the measured gesture. The owner chose exact states over about 2.4 ms: the Tools states are always re-read on open, no freshness cache (docs/decisions.md).

Lot P, launcher side (measured on pc-simu-vpn, "Launcher: config parsed once, rows and symbols" in `docs/measurements.md`):

- [x] **P2** measured, not kept: open -0.4 ms, reopen -0.5 ms, near the run spread, not worth a resident cache and a stamp rule. No theme file is read at an open; the profile's `read_capped` is the states reader's `/proc` walk, on its own thread.
- [x] **P3** measured, not kept: reopen -0.1 ms, under the 0.3 ms line (the profile's ranking is not the 16 state deliveries').
- [x] **P5** measured, not kept: emoji typing +0.2 ms; the floor is the substring scan (0.29 ms), not the parse.
- [x] **P8** measured, no code: in a panel's paint the glyphs are 80 to 90 %, the base fill 5 to 7 %, the frame and corners 1.5 to 4 %, the shapes 0 to 10 % (no fill is translucent); removing all but the glyphs would save 0.2 to 3 % of a gesture, under the 10 % line ("Painting: fills, corners, frame and glyphs of a panel" in `docs/measurements.md`).

---

- [ ] **Lots 6, 7, 8: `impl App`, feature by feature.** Three worktrees from the end of Lot 5, in parallel; each touches its own feature folders and its own rows of `APP_METHODS_BY_FILE`. About 200k tokens each.

The method, the same in each lot:

1. List the lot's methods with what each reads: the `self.<field>` it names and the `self.<method>()` it calls (the pass that produced the 133 above; the implementer re-runs it and pastes the list in the lot's notes).
2. A method that reads the feature's object and at most two other objects, and calls no other `App` method, becomes a method of the object, its signature showing what it reads and changes. Its `App` caller passes the objects.
3. A method that calls only methods moved in 2 follows them.
4. What remains (needs the link, the tray, the bubbles, the popup, or more than two objects) stays on `App`, in the feature's `app.rs`. Lot 8 then takes the popup.
5. Each feature is one commit (`refactor(<feature>): its behaviour moves onto its object`), with its tests: a method whose body was tested through `App` gets a test on the object (the old test stays, with its name). Mutation per commit: one moved method's main branch inverted — red.
6. Lower the rows. The lot's target is in its heading; a feature that cannot reach it says why in the notes.

- [x] **Lot 6: timer, notes, osd, clipboard, displays** (Tasks 17 to 19). Today 32 + 32 + 21 + 22 + 9 = 116 methods, 38 movable at once. Target: at most 80.
  - Task 17: `timer` (`timer_save`, `warned_elapsed`, the shutdown's pure steps onto `TimerApp`).
  - Task 18: `notes` and `osd` (`OsdSurface` already holds the timer; its 8 movable methods go on it).
  - Task 19: `clipboard` and `displays`.

  Done on `refactor/arch-lot6` (5 commits from e676b125, one per feature). Rows of `APP_METHODS_BY_FILE` before to after: timer 32 to 23, notes 32 (app 10, paste 4, surface 18) to 20 (7, 3, 10), osd 21 to 6, clipboard 22 to 15, displays 9 to 8: 116 to 72 (target 80); `APP_METHODS` 530 to 486 on this branch (lots 7 and 9 lower the same constant: the merge sums the falls). Other figures: `DEEP_PATHS` 112 unchanged (the clipboard's two new callers go through `clipboard/mod.rs`'s re-export), `guardrails.rs` 5474 unchanged (the retargets were paid for by two comments reflowed), no new list entry.
  - What moved: timer, `TimerApp::{save, warned_elapsed, with_popup, sync, shutdown_sync, shutdown_watch, shutdown_unwatch}` in a new `app/state.rs` (a sibling of `mod.rs`, which sat at 799 of 800 lines), the two deadline callbacks as free functions. Osd, `OsdSurface::{update, resize, draw, drop_surface, owns, configured, layer_closed, output_gone, rescale, repaint, sync_timer}`, `osd_enabled`, `osd_shows`, `pill_size` and `osd_expire` as free functions. Notes, `NotesApp::{save, sync_timer, paste_finished}` and, in `surface.rs`, `{draw, resize, after_dispatch, repaint, configured, rescale, owns_box, owns_surface}`. Clipboard, `ClipboardApp::{copy, edit, source_send, source_cancelled}`, `start_line` and `clear_verb` (re-exported from the feature's front door), `clipboard_deadline` free. Displays, the tick callback free.
  - Handed in, never held: the loop handle, the fonts, the roles and the bar's row height go in by argument (`&mut Fonts, &Roles, u32`), so no moved method reads more than two other objects. The callers pass them (`app.notes.draw(&mut app.fonts, &app.roles, app.bar.config.height)`).
  - What stays on `App`, and why: timer: `timer_do`, `verb`, `toggle`, `check_clock`, `end`, `chip`, `load` and the shutdown's steps (they reach the popup, the notification server, the bar or the executor), `timer_shown`, `timer_flush` (read the popup through `popup_body`); osd: `sound`, `passive`, `show`, `verb`, `sync`, `create` (the bubbles' target, the layer shell, the shm, the compositor); notes: `verb`, `toggle`, `guarded`, `fail`, `close`, `outcome` (the keyboard release and the paste), `open`, `key`, `pointer`, the scrims and the data device (layers, seat, outputs, viewporter), `notes_is_open` (asked by the capture overlays, a lot 7 folder, and the launcher); clipboard: `guarded`, `selection`, `read_*`, `stop_read`, `timer_sync`, the seat and device methods (the voice, the loop and the seat), `clipboard_availability` (a guardrail reads its name at the Tools call site); displays: `event`, `sync`, `verb`, `applied`, `done`, `shutdown`, `gone` (the hooks, the loop, the socket's connection, and a guardrail reads `displays_shutdown`). Where the object is an `Option` on `App` (clipboard, displays) a move costs the caller an `if let`, so only the ones with one or two callers moved.
  - Tests: timer and osd gain tests on the object (`warned_elapsed`, `with_popup`, a power off nobody can hear, a closed layer hides the pill, `osd_shows`); notes gains one (no pad: nothing saved, armed or kept). An `OpenNotes` or `ClipboardApp` cannot be built outside a connection, so the notes' surface methods and the clipboard's four are covered by the headless suite and the guardrails only, and `clipboard/app.rs`'s inline tests (184 lines, listed) take no new test.
  - Mutations, review round: timer and osd tests bite (see above); displays: `displays_tick` without `fired()` is caught by the new `the_displays_tick_marks_the_timer_fired_first` (`tests/guardrails_displays.rs`, a file of its own because `guardrails.rs` sits at its ceiling). Headless-only, no unit test can build the object: notes' `save` without `open.dirty_since = None` and clipboard's `source_cancelled` with `o.is(id)` replaced by `true` (an `OpenNotes` and a `ClipboardApp` need a connection).
  - Guardrails retargeted, never loosened: the reviewed `Generic::new` entry now names `state.rs`; `state.rs` is in `NO_THREAD_NOR_COMMAND` and the timer's no-panic list; three `contains` strings follow the renamed calls (`self.timer.save()`, `self.timer.warned_elapsed()`, `app.timer.shutdown_watch(`), the notes guards look for `notes.sync_timer(`, the OSD's drop-reason guard looks for `.drop_surface(`.

- [x] **Lot 7: captures, wallpaper, shield, privacy, media, power** (Tasks 20 to 22). Today 71 + 25 + 23 + 10 + 12 + 12 = 153, 31 movable. Target: at most 120. `power` and `quick` were changed by `fix/quick-lock`: read its diff first.
  - Task 20: `captures` (`select_app.rs` and `pick_app.rs`: 38 methods, most a surface's own; the surface becomes the object they live on).
  - Task 21: `wallpaper` and `shield`.
  - Task 22: `privacy`, `media`, `power`.
  - **Lot 7 note (2026-12-21, `refactor/arch-lot7`).** Rows 153 to 125 (`APP_METHODS` 530 to 502 on its own, 458 once rebased onto lot 6; the target of 120 is not reached: the plan's 31 movable was a count of methods that name no other `self.method()`, and most of them still reach the popup, the bar, a notice or the mail).
    - captures 71 to 53: `select_app` 20 to 9 and `pick_app` 18 to 13 (`SelectSurface` and `PickSurface` hold the open surface; the selector's whole drawing is `OpenSelect`, handed fonts, roles and bar height; the handlers say `select_close(..)` and `covers` themselves; `focused_output` is a function of the compositor feed and the outputs), `app.rs` 32 to 30 (`CaptureApp::stop`, `tools_named`). Stays: the flow (`capture_*`, they open the surfaces, the popup, the notices), `pick_paint` and `pick_draw` (pinned by the guardrails; `pick_draw` closes on a failed buffer), `select_open`/`pick_open`/`*_close` (keyboard, launcher, notes, popup). The `capture_watch`, `capture_unwatch` and `capture_timer_sync` bodies are pinned by name in `guardrails.rs`/`guardrails_captures.rs`, so they stay. The capture guardrails that read the selector, picker and pure files moved to `guardrails_captures.rs` (`guardrails.rs`'s ceiling 5474 to 5332).
    - wallpaper 25 to 18: `Wallpaper` takes `finish`, `succeeded`, `frame`, `configured`, `scale_changed`, `paint_color`, `views`; the hooks stay on App (pinned as guarded, they start the decode thread and need `mail`, `shm` and the executor together).
    - shield 23 to 21 (`forget_listing`, `flag_is_watched` said at its uses), privacy camera 3 to 2 (`Camera::readable`). Stays on App: everything that publishes to the bar, notifies, or opens the quick panel, and `shield_timer_sync`, whose five callers hold an `Option<ShieldApp>`.
    - media 12 and power 12 unchanged: every media method reaches the popup, the tray or `mpris_do`; power's two candidates (`power_closed`, `power_spawn`) are pinned by name in `guardrails.rs` and `guardrails_power.rs`, and `power_closed` is already a one-line forward to `PowerApp`. Lot 8's popup object unlocks them.
    - The mutation per commit: an inverted `is_open`, `Wallpaper::frame`'s guard, `ShieldApp::forget_listing` and `Camera::readable`'s drain each turn a new object test red. The surfaces' drawing, configure and scale (not constructible without a compositor) are covered by the headless suite on pc-simu.
- [ ] **Lot 8: the popup as an object, then launcher, notify, quick** (Tasks 23 to 25). Today popup 15 + 7 (`popup/keyboard.rs`) + 1, launcher 44 (after Lot 4's moves), notify 44, quick 38. Target: `APP_METHODS` at most 400 after the three lots. **Done (2026-12-21): `APP_METHODS` 447 to 404, `APP_FREE_FNS` 143 (the ratchet's first figure was 144, before Task 25); the 400 target is missed by 4, taken up by Lot 12 with the free functions.**
  - [x] Task 23: **The popup host.** `src/popup.rs` and `src/popup/` move to `src/shell/popup/` (a move commit), then `OpenPopup` and `Keyboard` become one `Popups` object in one field, with `open`, `close`, `body`, `body_mut`, `paint`, `room` as its methods, handed the surfaces, fonts and theme they need (at most two other objects; `paint` may need a small `PaintCtx` borrowing the three: a type, not a new field). The 82 cross-feature calls become calls on `self.popup`. If `paint` cannot fit the two-object rule without a context type the reviewer would reject, stop and write the design in the lot's notes for the owner instead of forcing it.
    - **Lot 8, Task 23 note (2026-12-21, `refactor/arch-lot8a`).** Four code commits over c4a5a9cb (then this note, and a fix round of two commits): `refactor(popup): the host reaches each feature's rows by its front door` (code first: the eight `OPS` rows, `notify::Panel` and `timer::TimerPopup` re-exported from the features' `mod.rs`, so `shell/` may hold the popup; `DEEP_PATHS` 112 to 102), the pure move to `shell/popup/`, `Popups`, and the keyboard's own methods.
      - `Popups` (`shell/popup/popups/mod.rs`, private fields) is the one `App::popup` field: the open popup, the `Keyboard`, `xdg_wm_base`, `exclusive_during_grab`, the popup's press time and the module popup the compositor just closed. It replaces six `App` fields (`APP_FIELDS` 41 to 36). Methods: `body`, `body_mut`, `grabbing`, `owns`, `parent`, `hangs_from`, `wheel_mut`, `release_bar` (the bar goes back to no keyboard, found by the parent's surface identity), `popup_room` (a free function: rows below a bar; `rows_below` is pure and tested), and in `popups/paint.rs` `paint`, `repaint`, `rescale`, `configured`, `cell_at`, handed a `PaintCtx` (fonts, roles, bar height and band offset: a borrow built by `PaintCtx::split(&mut App)` at the call, a type and no field). `Keyboard` gets `release`, `release_after_key`, `lost`, `retire`, `keep` (they read only the keyboard and the one bool `wanted` the caller decides).
      - Decision: `open` and `close` stay on `App` (`popup_open`, `popup_close`). `popup_close` ends the menu's D-Bus session, the press race's memory, the module row's `flush` and `closed` hooks (`fn(&mut App)`), the tooltip owner and the keyboard release; `popup_open` closes the launcher and the pad first. That is more than two other objects and calls other `App` methods (method, step 4), so forcing them onto `Popups` would take a context borrowing most of `App`. The part of `popup_close` that reads only the host moved (`release_bar`, which brought `popup_close` under 60 lines: its list entry is removed). `paint` fits the two-object rule with `PaintCtx`, so no design is left for the owner here.
      - `popup_paint` stays as a three-line `App` method (22 callers); `popup_body`/`popup_body_mut` (36 callers) became `self.popup.body()`/`body_mut()`; `popup_room`, `popup_repaint`, `popup_scale`, `popup_pointer_event`, `popup_close_if_parent`, `keyboard_lost`, `keyboard_retire` are gone from `App`. `APP_METHODS` 458 to 447 (`shell/popup/mod.rs` 15 to 7, `keyboard.rs` 7 to 5, `wayland/mod.rs` 10 to 9). `PAIRS` unchanged (the popup's calls were method calls, not feature paths); one long-function entry removed and one lowered (`App::new` 95 to 82), `wayland/mod.rs` public fields 75 to 70, `guardrails.rs` ceiling 5332 to 5330. No new list entry.
      - Fix round (review): `Keyboard`'s fields are private; outside the popup module the keyboard is read through `mods`, `repeat`, `time`, `is_bound` and changed only through `Popups::lose_keyboard`, `forget_focus`, `drain_retired`, `reset_compose`; `keyboard_mut` is `pub(super)` and `recently_closed_mut`/the bare record are replaced by `Popups::only_closes`. `PUB_FIELDS` for `shell/popup/mod.rs` 27 to 18; stale names in comments fixed.
      - Tests: `Popups` and `rows_below` (the host at rest, the rows under a bar), `Keyboard` (five: wanted keeps, unwanted forgets, lost forgets, a deferred release runs only when asked, keep cancels it), `guardrails_popup.rs` (the bar is found by identity and only reset when `popup_open` set it). Mutations, each red: `saturating_sub(1)` dropped in `rows_below`, `grabbing` inverted, `release_bar`'s `||` turned `&&`, `Release::Keep => return` removed, `release_after_key` inverted. `PaintCtx` and the paint family need a compositor: the headless suite and the whole-frame tests cover them. Guards retargeted, never loosened: the keyboard retire and drain, the repeat flag, `popup_close`'s hold on the identity lookup, the quick panel's flush-before-take, the seat's `lost` calls.
      - From Lot 7, the capture close reasons (`wayland/outputs.rs`, `wayland/layer.rs`, `keyboard.rs`) did not fall out of the popup object: they sit between the captures' two surface objects and `select_close`/`pick_close` (App methods that reach the keyboard, the launcher and the notices). Left for Task 24 or 25, when the overlays' closes are looked at together.
  - [x] Task 24: `launcher` (host and surface; `launcher_guarded` now wraps `shell::guard`).
    - **Lot 8, Task 24 note (2026-12-21, `refactor/arch-lot8b`).** Three code commits over 3091e477 (then this note). `APP_METHODS` 447 to 437 to 431; `APP_METHODS_BY_FILE` launcher rows: `surface/mod.rs` 20 to 10, `host/mod.rs` 17 to 11, `surface/draw.rs` 1 (`launcher_draw` became `launcher_redraw`, the old forward is gone). Other figures: `PUB_FIELDS` untouched, bare-`pub` list `launcher/host/mod.rs` 13 to 9 and `surface/mod.rs` 6 to 5, the nesting entry of `launcher_pointer` removed, no new list entry, `DEEP_PATHS` and `PAIRS` unchanged. `launcher_guarded` already wrapped `shell::guard::guarded` (Lot 5): nothing to change.
      - Captures (the Lot 7 leftover, first commit): the layer, keyboard and output handlers no longer spell `SelectClose::..`, `PickClose::..`, `owns` or `covers`. They name what was lost (`Lost::{LayerClosed, FocusLeft, OutputGone}`) and where (`At::{Surface, Output}`) in the new private `captures/lost.rs`; `SelectSurface::closes_on` and `PickSurface::closes_on` answer with their reason, or `None` when the event is not theirs (`covers` is private again). Tests: `Lost::select`/`pick` (a closed layer or a gone output is the compositor's, a left focus the user's); mutation `FocusLeft` mapped to `OutputGone` is red. The ownership test itself needs a `WlSurface`, so the headless suite covers it.
      - Surface (second commit): `OpenLauncher::{owns_box, owns_surface, rescale, configured, layer_closed, output_gone, redraw_due, forget_frame, client_hung_up}` and the private `resize` and `press` (the click's hit test), plus `draw`, which holds the whole frame (it was `launcher_draw`'s body). Fonts and the bar's row height go in by argument; the objects answer with a bool ("a frame is due", "close the launcher") and the handlers (`wayland/layer.rs`, `outputs.rs`, `startup`, `watch`) do the redraw or the close, so no moved method reads another object. `launcher_redraw` keeps the preview sync (it needs the mail sender) before `open.draw(..)`; `the_draw_syncs_the_preview_before_it_renders` and `the_draw_is_skipped_only_when_the_rows_and_the_thumbnail_are_unchanged` now read `launcher_redraw` and `OpenLauncher::draw`.
      - Host (third commit): the catalog, the source entries and the windows are adopted by pure functions over the model (`adopt_catalog`, `adopt_entries`, `adopt_windows`, beside `adopt_files`); only the `adopt_*` cores became pure. `launcher_catalog`, `launcher_entries` (scan mail), `launcher_windows_changed`, `client_check` and `watch_client` are free functions over `&mut App`, so the host's fall from 17 to 11 is partly cosmetic: the review caught it and the new `APP_FREE_FNS` ratchet (144 free functions over `App` in 44 files today) counts them; `APP_METHODS` plus `APP_FREE_FNS` is the honest figure, and Lot 12 lowers both. `toplevels` takes the compositor feed, not `App`. Fix round: `launcher_configured` left `wayland/layer.rs` for `surface/draw.rs`.
      - Lot 12 residue from this task: `SelectClose::Replaced`/`Cancelled` and `PickClose::Replaced`/`Cancelled` are still spelled in `launcher/surface/open.rs:44-45`, `notes/surface.rs:408-409` and `startup/stop.rs:34,36`; they belong behind the captures' own surface API like the handlers' reasons. Tests: three new (`a_catalog_is_adopted_by_the_open_it_is_for_and_a_stale_one_is_dropped`, `the_source_entries_are_adopted_under_the_catalogs_rule`, `the_windows_reach_the_model_only_when_they_changed`); mutations, each red: `takes_scan_deliveries` inverted in `adopt_catalog`, the entries' "has some" flag forced to `false`, `windows_changed` inverted in `adopt_windows`.
      - Stays on `App`, and why: `launcher_open`, `launcher_scrims`, `make_scrim`, `launcher_output_added` (layer shell, shm, outputs, viewporter, the popup and the pad), `launcher_close` (clipboard, the Tools and kill-list timers and reads, the keyboard), `launcher_outcome` and its inner (the Tools, kill-list and clipboard objects, `outcome::*`), `launcher_key` and `launcher_pointer` (the keyboard, the seat, the wheel and the outcome), `launcher_redraw` (the preview sync needs `mail`), `launcher_is_open` (20 callers across features, a guardrail reads it), `launcher_guarded` and `launcher_fail` (the clipboard, the keyboard and the timers), `launcher_toggle`, `launcher_request` and `request_now`, `launcher_open_{calc,windows,clipboard,apps}` and `launcher_open_picker` (the config, the clipboard, the Tools catalog, the mail, the executor and `launcher_open`), `launcher_keyboard_acquire`.
      - Measured on pc-simu-vpn (release, built in separate target dirs, base 3091e477 against the tip, three alternations, `--test-threads=1`): the headless suite 405 passed; the cpu suite's three launcher gestures pass on both sides; `launcher_dmenu_2000_lines_cpu` open total 3.4, 3.4, 3.4 ms (base) against 3.3, 3.5, 3.3 ms (tip), typing total 6.2, 6.4, 7.1 against 6.3, 6.6, 6.2: no difference beyond the spread.
      - Not testable in a unit: an `OpenLauncher` holds a `LayerSurface` and a `SlotPool`, so the surface methods (`owns_*`, `rescale`, `configured`, `layer_closed`, `output_gone`, `redraw_due`, `press`, `draw`) are covered by the headless suite and the guardrails, as in Lots 6 and 7.
  - [x] Task 25: `notify` and `quick` (`bt_app.rs`'s 11 methods onto the Bluetooth part of `QuickApp`, before Lot 9 touches its rules).
    - **Lot 8, Task 25 note (2026-12-21, `refactor/arch-lot8c`, rebased onto Task 24 and Task 25's `APP_FREE_FNS`).** Five code and test commits, a fix round, then this note. `APP_METHODS` 447 to 420 on its own base; rebased on Task 24 (431) the falls sum to 404 (4, 9, 13 and 1 per commit, recounted at each step, no overlap). `APP_FREE_FNS` 144 to 143 (the fix round). Rows: `quick/bt_app.rs` 11 to 7, `quick/app/mod.rs` 26 to 17, `notify/bubbles_surface.rs` 21 to 8, `notify/panel_app.rs` 7 to 6; `quick/more.rs` 1 and `notify/app.rs` 8 unchanged: quick 38 to 25, notify 36 to 22. `guardrails.rs` ceiling 5330 to 5275 (the Bluetooth connection's guard moved out, commit `test(guardrails)`; the three lists then took `bubble_ctx.rs`), `DEEP_PATHS` unchanged (`toggle_state`, `focused_output`, `BubbleCtx` are re-exported from their features' `mod.rs`).
      - Quick, Bluetooth (the owner's rules do not change: unblock then power, already connected is success; they live in `alpheus-common` and no line of them is touched). `QuickApp::{bt_open, bt_close, bt_forget}` (`bt_unwatch` is the one place the fd's source leaves the loop, written twice before), handed the popup host (a refusal is counted on the open panel) and the loop handle; `bt_refused` and `bt_note_lost` are plain functions of the host (`refused`, `lost`); `Popups` gains `quick()` and `quick_mut()` (and `panel()`).
      - Quick, the panel: `QuickApp::{timer_sync, wifi_sync, vpn_sync, resume}` (host and loop handle handed in; `resume` takes a followed attempt only when a panel is there to take it, as before), `backlight_at_open`, `kbd_at_open` and `toggle_state` are functions of the configuration they read, `quick_shown` is `popup.quick().is_some()`, `quick_toggle_at` is the row's closure.
      - Notify: `BubbleSurface::{owns, under, drop_surface, update, resize, draw, configured, layer_closed, output_gone, scale_changed}` over a `BubbleCtx` (`notify/bubble_ctx.rs`: fonts, roles, row height, compositor, a borrow made by `BubbleCtx::split(&mut App)` at the call, a type and no field; its `layout`, `input_region` and `paint` are the reads the surface needed). `focused_output(&bar.compositor, &outputs)` replaces `App::bubbles_target` (the OSD, the voice card and the quick panel's anchor call it), `stack_of` replaces `bubble_stack`, `panel_shown` is `Popups::panel()`.
      - Stays on `App`, and why: quick: `bt_run`, `bt_answer`, `bt_result`, `bt_readable`, `bt_drop`, `bt_let_go` (they take a `QuickAction`: `quick_action`, `quick_with`, which read the popup, the bar, the do-not-disturb state and the auto feature, and the readable loop calls them between events), `quick_bt_sync` (the bar and the popup, then `bt_drop`), `quick_toggle`, `quick_closed`, `quick_flush` (the popup's `OPS` hooks are `fn(&mut App)`), `quick_refresh`, `quick_action`, `quick_with`, `quick_tick`, `quick_take` and its three helpers (they reach the popup, the bar, the shield and the mail), `quick_follow`, `quick_spawn`, `quick_send_secret`, `quick_enabled` (a guardrail pins its name at `shield_available`), `verb_bar`, `quick_anchor` (the surfaces and the focused output; three other features call them); notify: `notify_act`, `notify_activate`, `notify_dismiss`, `bubbles_sync`, `bubbles_create` (the layer shell, the shm, the outputs, the compositor and the surface), `bubbles_pointer` (the seat's cursor and the clicks), `bubble_timer_sync`, `bubble_expire` (the tray and the link), all of `notify/app.rs` (the tray, the link, the bar, do-not-disturb, the shield, the battery, the failed notice and the config errors: it is the server's wiring) and `panel_app.rs` but `panel_shown` (the popup, the tray, the link, the media card and the executor).
      - No free function over `App` was made by the moves (the one `bt_app.rs` had, `panel(app)`, is deleted in the fix round: its three callers read `self.popup.quick()`): every moved function takes the object, the popup host, the loop handle, a configuration part or nothing of `App` (count 0; `BubbleCtx::split(&mut App)` is the borrow's constructor, as `PaintCtx::split` is: both sit in an `impl`, which the ratchet does not count, and the doc comment says it is the one place that splits the borrow). Measured on pc-simu-vpn, base against tip, three alternating runs each (release): twenty notifications 7.2 to 7.7 ms against 7.2 to 7.5, quick panel open 1.6 to 2.3 against 2.0 to 2.1, Wi-Fi detail 3.7 to 3.8 against 3.5 to 3.8: equal within noise; the headless suite 405 passed.
      - Tests: `Popups` at rest has no quick panel and no notification panel; `QuickApp` with no connection has nothing to let go (`bt_forget`, `bt_close`); the taps follow the panel and a followed attempt when there is none (`wifi_sync`, `vpn_sync`); `resume` with no panel keeps the followed attempt; the bubbles' stack is what a held server shows and nothing else (`stack_of`). Mutations, each red: `bt_forget` returning the opposite; `resume` taking the follow before looking for a panel (the first draft of the move did, and the new test caught it); `wifi_sync` ignoring the followed attempt; `stack_of` without its `held` filter; `bt_forget` closing the connection (`guardrails_quick_bt.rs`). The surface's drawing, configure, scale and close, `focused_output` and `BubbleCtx` need a compositor: the headless suite on pc-simu and the whole-frame tests cover them.
      - Guards retargeted, never loosened: the Bluetooth guard (`the_bluetooth_connection_goes_with_the_panel`, now in `guardrails_quick_bt.rs`, with a new one: the source leaves the loop in `bt_unwatch`, `bt_forget` never closes), the taps' and the timer's call sites (`self.quick.wifi_sync(&self.popup)`, `self.quick.timer_sync(`), `resume` and its action taken by the caller, the OSD's `output_name` guard reads `focused_output(`; `bubble_ctx.rs` is in the three notify lists (logs, no panic, no thread).
  - From Lot 7: the capture close reasons spelled in shared code went back behind `SelectSurface::closes_on` and `PickSurface::closes_on` (Task 24's first commit).

---

- [x] **Lot 9: the doubled rules** (Tasks 26 to 28). Parallel with Lots 6 and 7 (it touches `features/wifi/`, `alpheus-common/src/backends/`, `alpheus-center/src/app/network/`, `sources/dbus/bt*.rs`), not with Lot 8 (`quick`). About 150k tokens. The transports do not change (Q2).

### Task 26: An inventory, as a test

**Files:**
- Create: `crates/alpheus-common/src/backends/parity.rs` (tests only, `#[cfg(test)]`), or a section of the existing backend tests

- [x] **Step 1:** For Wi-Fi and Bluetooth, list each rule the two sides apply, with where each side implements it: Wi-Fi's "what Enter does" (connected, then saved, then a refused SSID, then by security); Bluetooth's decisions in `docs/decisions.md` (a paired device is trusted; a connect already done counts as done; a removal is confirmed by a read; Space on a blocked radio unblocks then powers on; the order of the paired list). The list goes in the lot's notes. A rule implemented on one side only is not a duplicate: note it, do not add it to the other side (that would change behaviour; it goes to the owner).

### Task 27: Wi-Fi's Enter, decided once

**Files:**
- Modify: `crates/alpheus-common/src/backends/network/wifi.rs` (the decision becomes a pure function over a neutral view: active, saved profile, SSID bytes, security), `src/features/wifi/mod.rs` (`kind` calls it), `crates/alpheus-center/src/app/network/wifi.rs`

- [x] **Step 1:** Tests first, in common: the table of cases each side tests today, merged, run against the new function. Red, function, green; then the daemon's `kind` maps its D-Bus `Network` onto the view and calls it (one commit), the center's `WifiNetwork::enter` likewise (one commit). Mutation: saved before connected — the daemon's `guardrails_quick` and the center's tests both fail. **Commits** `refactor(common): what Enter does on a network is decided once`, `refactor(wifi): the panel uses the shared decision`, `refactor(center): the Network tab uses the shared decision`.

### Task 28: Bluetooth's shared rules

- [x] **Step 1:** For each rule Task 26 found on both sides, the same: one pure function in `alpheus-common/src/backends/bluetooth.rs` (or a `bluetooth/rules.rs` beside it), tests first, then each side calls it, one commit per side. The D-Bus calls (`bt_act.rs`) and the `bluetoothctl` lines stay where they are. Run the `*_private_bus` suites (BlueZ fakes). **Commits** `refactor(common): <rule> is decided once`, one per rule.
- [x] **Step 2:** The center's memory test and `launch_memory` (common changed): figures in the lot's notes.

**Lot 9 notes (inventory, Task 26).** Rules each side applies, and where:

| Rule | Center (`nmcli`/`bluetoothctl`) | Daemon (D-Bus) | Status |
|---|---|---|---|
| Wi-Fi Enter: connected, then saved, then a refused name, then security | `WifiNetwork::enter` (`backends/network/wifi.rs`) | `kind` (`features/wifi/mod.rs`) | both: now `network::enter_kind` |
| An SSID nmcli would misread is refused | `quick_argv::refused` | the same function | already shared |
| A name holding U+FFFD is refused | `WifiNetwork::enter` only (the executor's lossy conversion) | none (D-Bus bytes are exact) | one side: the view's `lossy` flag, set by the center only |
| What disconnect uses | the saved profile's uuid | the device's active connection uuid | one data source each, not a rule |
| Paired devices: connected first, then name in any case | `app/bluetooth::devices` and the read's sort | `quick/bt::devices` (path as tie-break) | both: now `bluetooth::paired_key` |
| Nothing listed while the adapter is off | `devices` | `devices` | the same boolean gate, nothing to share |
| List cap | `MAX_PAIRED` 32, paired only | `ROWS_MAX` 32, paired plus nearby | different rules, not merged |
| A paired device is trusted | none (pairing is `bluetui`'s) | `Step::Trust` | daemon only |
| A connect already done counts as done | none: a `bluetoothctl connect` failure is the tab's failure | `ALREADY_CONNECTED` | daemon only |
| A removal is confirmed by a read | none (the tab re-reads after each op) | `sources/dbus/bt.rs` | daemon only |
| Space on a blocked radio: unblock, then power on | none: `set_power` only (rfkill is the Airplane row) | `power_after_unblock` | daemon only |

Owner's answers (2026-12-21): the center follows the panel for (a), (b), (c). Done: (a) `power_plan`, (b) `connect_already_done`, both in `bluetooth/rules.rs`, called by the panel and the center. (c) is open: the center pairs nothing (`bluetui` does, and is believed to trust a device it pairs), so there is no step to add `bluetoothctl trust` to; the shared `connect_after_pairing` is used by the panel only. Original questions: (a) should the center's Bluetooth Space unblock a rfkill-held radio before powering on, as the panel does? (b) should the center treat a "connect already done" `bluetoothctl` failure as success, as the panel does? (c) trust after pairing stays `bluetui`'s own? The U+FFFD refusal exists on the center only: harmless on the panel (D-Bus bytes are exact), left as is. Transports unchanged (Q2).

**Lot 9 notes (done).** `enter_kind` over `EnterView` (`backends/network/wifi_enter.rs`), the center (`WifiNetwork::enter`) and the daemon (`kind`) each calling it. `backends/bluetooth.rs` became `bluetooth/mod.rs` (a move; `backends` is 17 files, `WIDE` lowered) and `bluetooth/rules.rs` holds `paired_key`, used by the center's read and tab and by the panel's `devices` (the only change in `features/quick`: one call). Mutations: saved before connected fails the `wifi_enter` tests, the center's `each_kind_of_network_has_the_panels_enter` and the daemon's `enter_runs_the_command_of_each_kind_of_network`; `connected` not negated in `paired_key` fails the center's `connected_devices_come_first_then_by_name`, its snapshot and 5 panel tests; no `to_lowercase` fails the rules tests.

**Lot 9 figures (pc-simu-vpn, release, base e676b125 against tip).** Center memory: start 3 861 to 3 857 KB, every tab visited 4 093 to 4 085 KB, after 20 cycles 4 221 to 4 221 KB (anonymous 720/888/1 016 to 720/884/1 020 KB, peak RSS 5 740 KB both). `launch_memory`: `--toggle` 766 KB (peak 2 276), `--dmenu` 869 KB (2 324), `--read stop` and `--dictate cancel` 766 KB, identical. `*_private_bus` suites: all pass (49 tests of the last binary; none failed).

---

- [ ] **Lot 10: the session bus, one owner** (Tasks 29 to 31). Last, alone. About 250k tokens; if the implementer passes 200k before Task 31, it stops and hands over.

Today the tray (`session_bus/router.rs`, `Tray`) and the bar's link (`src/link.rs`, `SessionLink`) each own a connection and each carry the same four optional clients; four call sites choose between them through `link::host`. Behaviour to keep, exactly: with the tray module on, everything rides the tray's connection and a failed or closed tray bus means no bus for anyone; with it off, one link opened by the first client that needs it; never a second connection; never a reconnection; the same log lines.

### Task 29: Pin the behaviour

- [ ] **Step 1:** Before any change, the `*_private_bus` suites and the headless suite pass and their list is written in the lot's notes. Add what is missing, in `tests/tray_private_bus.rs` or a sibling: with the tray on, media and notifications on the tray's unique name; with the tray off, the same on one link; the tray's bus closed, then a client asked for: no new connection (count the private daemon's connections). Each test seen failing under a mutation of `link::host` (`OnTray` and `OnLink` swapped).

### Task 30: One connection, the tray a client of it

**Files:**
- Create: `src/session_bus/conn.rs` (`SessionConn`: the `SessionBus`, the four clients, the routing of their messages, its `DeadlineTimer`)
- Modify: `src/session_bus/router.rs` (`Tray` keeps `watcher`, `host`, `menu`, its own calls; it is handed `&mut SessionConn`), `src/link.rs` (goes, or shrinks to the opening rule), `src/appearance.rs`, `src/features/failed/app.rs`, `src/features/notify/app.rs`, `src/features/media/app.rs`, `src/wayland.rs` (`link` and the tray's connection state become one field), the guardrails that name `link.rs` or count `method_call`, `docs/decisions.md` ("A closed session bus is never reconnected": its sources follow)

- [ ] **Step 1:** Code change in small commits, each green: the clients' routing moves into `SessionConn` and the link uses it; then the tray uses it; then `Host` shrinks to `Wanted`/`Open`/`Gone` and the four `match` sites become one call each (`self.session.start_media(&cfg)` and the like). Every commit runs the private-bus suites. Ratchets: `APP_FIELDS` falls (the link's state and the tray's join), `link.rs` leaves the root (`ROOT_FILES` falls).
- [ ] **Step 2:** Run the headless suite and the `cpu` suite (no new wake-up at rest; the settle rounds unchanged).

### Task 31: The cost of Lots 6 to 10

- [ ] **Step 1: Measure** (agent of its own), as Task 16, adding `startup_tray::*` and the tray's private-bus memory figures. **Commit** `docs(measurements): the session bus with one owner`

---

- [ ] **Lot 11: the guides** (Task 32). One short lot, after the last merge into `refactor/architecture-pass`.

### Task 32: The guides follow

**Files:**
- Modify: `docs/ARCHITECTURE.md` (the layout with `shell/`, the table of moves, the ratchets), `docs/STYLE.md`, `docs/tour.md` (read against the code end to end), `docs/adding-a-module.md`, `AGENTS.md` and `CONTRIBUTING.md` ("The code": `alpheus-surface`; the ratchets an agent must know), `CHANGELOG.md` (nothing user-visible: one line under "Internal")

- [ ] **Step 1:** Write the lessons into the rules: where a piece several features share goes (`shell/` in the daemon, `alpheus-common` when another program needs it, `alpheus-surface` when it draws); that a feature's submodules are private and the ratchet says so; how the popup is reached.
- [ ] **Step 2:** Run the three checks and `nice -n 19 nix flake check`. **Commit** `docs: the layout, as the architecture pass left it`

Then the whole-branch review, in its own session; the owner merges. After the merge, the owner's `.claude/agents/` learn the new ratchets.

## Owner's decisions (2026-12-21)

- **Scope: Lots 0 to 12 to the end**, not a stop after Lot 5: he wants the whole structure done.
- **Order of Lots 6 to 10 kept; one performance lot added (Lot P).** The CPU profiling of `main` 18f4929b on pc-simu (`docs/measurements.md`, "Where the CPU goes") gives no reason to reorder: the daemon costs nothing at rest (0 wake-ups in 10 s), every gesture is 0.2 to 17 ms except the wallpaper decodes (45 to 71 ms, on their own thread), and almost no hot code is `impl App` bookkeeping. The cost is in painting (`Fonts::glyph`, `shaped_at`, blend, `paint_boxed`: 25 to 45 % of any panel), process spawning, SCTK's xkb keymap compile on the first keyboard grab, launcher and tools ranking, and config and theme re-reads. Lot P takes those, measured.
- **Q1 yes, `alpheus-surface`**: the lock should not compile the bar to draw a clock.
- **Q2 keep both transports** (tools in the center, D-Bus in the daemon) and share the rules (Lot 9): the center must work without the daemon.
- **Q3 no session-bus reconnection in this pass**: it is a behaviour change, not a move.
- **Q4 the card's `Secret` fix first**: done, merged and pushed in `main` (11e0ac8c); it was a security fix, not a move.
- **Readability rules (Lot 0's guards)**: data apart from logic, constants on top, tests at the foot only if few, functions at most 60 lines with rare named exceptions, good names, small files in subfolders, tight visibility; why: code that is cheap to read is cheap to maintain and to feed a model.
- **Test placement (his Burin project)**: a foot-of-file `mod tests` of at most 80 lines; a folder's `tests.rs`; `<subject>_tests.rs`; a `tests/` folder inside a module folder; never `x.rs` plus `x/` holding its tests. Why: a folder named like a file suggests code.
- **`mod.rs` everywhere, `clippy::self_named_module_files = "deny"` (Lot 1b)**: why: rustc's and zed's practice, one style, and `tests.rs` beside a `mod.rs` is unambiguous.
- **`#[path]` forbidden on modules**: a module is the file its name says.
- **The daemon's integration tests to be grouped into few binaries, measured** (a later lot): fewer link steps; the gain is to measure, not assume.

## Lots, agents and parallel work

| Lot | Tasks | Starts | Parallel with | Tokens (implementer) |
|---|---|---|---|---|
| 0 Readability guardrails (done) | 0a–0j | first | none | ~200k |
| 1 Secret, harden, leaves | 1–3 | after 0 | 3 | ~200k |
| 1b `mod.rs` everywhere, the lint | moves | after 1 | none | ~100k |
| 2 The lock off the daemon | 4–6 | after 1 (Q1) | 3 | ~200k |
| 3 Graph ratchets | 7–9 | after 0 | 1, 2 | ~100k |
| 4 Shared libraries out | 10–13 | gate (quick-lock merged), after 3 | none | ~200k |
| 5 App's fields | 14–16 | after 4 | none | ~150k |
| P Performance, measured (P7 after 2) | P1–P7 | after 4, before 8 | 5, 6, 7, 9 | ~100k |
| 6 impl App: timer, notes, osd, clipboard, displays | 17–19 | after 5 | 7, 9 | ~200k |
| 7 impl App: captures, wallpaper, shield, privacy, media, power | 20–22 | after 5 | 6, 9 | ~200k |
| 8 The popup, launcher, notify, quick | 23–25 | after 5 | 6, 7 | ~250k |
| 9 The doubled rules | 26–28 | after 5 | 6, 7 | ~150k |
| 10 The session bus | 29–31 | after 6–9 | none | ~250k |
| 11 The guides | 32 | last | none | ~60k |
| 12 The residue of Lot 0's lists | to write once Lots 1 to 10 have lowered what they touch | after 10 | by folder | to measure then (today about 800 per-file entries and 4 300 offences: 2 329 fields, 1 300 bare `pub` items, 309 order breaks, 252 extra types, 85 inline test files, 52 deep functions) |

One `alpheus-reviewer` per lot, then one whole-branch review. Measurement tasks (6, 16, 31) go to a separate agent each. Rough total: 2.0M implementer tokens, 0.6M review, 0.2M measurement. The owner may stop after Lot 5 (about 0.9M) with the lock free, the graph watched and `App`'s fields its own.

Parallel lots merge into `refactor/architecture-pass` one at a time; the second rebases, and the only expected conflicts are adjacent rows of `APP_METHODS_BY_FILE` and the three ratchet constants (take the lower of each and rerun the ratchets).

## Questions for the owner

- **Q1. A fourteenth crate, `alpheus-surface`?** The lock needs the grid, its painting, the keys and the deadline timer; today it compiles the whole daemon (and its build needs libdbus) for them. *Recommendation: yes.* `alpheus-paint` cannot take them without breaking its own rules (no grid, no timer); the other way, the lock redrawn with `alpheus-card`'s pieces, would change how the lock looks. If no: Lot 2 is skipped and the lock keeps the daemon dependency; Lots 1 and 3 still stand.
- **Q2. Bluetooth and Wi-Fi keep two transports?** The center reads tools (`bluetoothctl`, `nmcli`), the daemon reads D-Bus, by the decision of 2026-12-16. Routing the center through the daemon's socket would remove one backend but make the center's Bluetooth and Wi-Fi rows depend on the daemon running. *Recommendation: keep both transports; share the rules (Lot 9).*
- **Q3. Reconnect the session bus?** It is never reconnected, by decision (2026-10-05): a retry loop would wake the bar at rest. A middle way exists with no timer: try once more at the next gesture that needs the bus (opening the tray's menu, a media key, the bell). *Recommendation: not in this pass.* Lot 10 makes it a small change later, in one place; decide once a closed session bus has been seen in real use.
- **Q4. The card's `Secret` fix first?** The card's password buffer can be unlocked from RAM when the other buffer on its page is dropped (pinentry's new passphrase and its confirmation). *Recommendation: yes, first,* on its own branch `fix/card-secret-page` (Task 1, Steps 1, 2 and 4), released as a patch; the rest of Lot 1 follows on the plan's branch.
