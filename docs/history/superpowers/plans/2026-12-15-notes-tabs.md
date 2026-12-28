# Several notes in one pad: tabs in the notepad — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository: one `alpheus-implementer` per lot, one `alpheus-reviewer` per lot (`AGENTS.md`, "Token economy"); the measurements of Lot 5 get their own small agent (memory `anticiper-mesures-pc-simu`).

**Goal:** Up to nine notes in the quick notepad, each a plain file beside `notes.txt`, reached with browser keys and clicks on a tab row, the pad reopening on the tab last open, and nothing resident while it is closed.

**Architecture:** A new pure file `features/notes/tabs.rs` holds the tab list, names, numbers, the close's renumbering plan and the row's fitting. `store.rs` reads and writes per tab file, through two new `state_file` renames. A new glue file `features/notes/switch.rs` opens the tab list with the pad, and saves-then-loads on every tab move; its disk logic is free functions over `(&mut Notes, &mut Fingerprint, &mut Tabs, &Path)` so it is tested on a temporary directory, with a thin `impl OpenNotes` wrapper. `OpenNotes` gains the list; `NotesApp` gains no field (`Kept` gains the tab's number); `App` gains no field and no method.

**Tech Stack:** Rust 2024; smithay-client-toolkit `KeyEvent` (`keysym`, `utf8`, `raw_code`); `xkeysym`; `crate::state_file` (in the daemon: `crates/alpheus-daemon/src/state_file.rs`, not in `alpheus-common`); `alpheus_common::temp_path::TempPath` in tests.

**Spec:** `docs/superpowers/specs/2026-12-15-notes-tabs-design.md` (its section "Answered by the owner (2026-12-15)" overrides the text above it).

**Branch:** `feat/notes-tabs`, from `main` **after** `refactor/launcher-features` is merged, in `.worktrees/notes-tabs`. It does not depend on the voice, network-extras or symbols branches. The launcher move changes the notes' imports: `features/notes/app.rs` and `surface.rs` reach `crate::features::launcher::{host, run, scan, surface, testing}` (no longer `crate::launcher::`), and the guardrail lists name `features/launcher/...`. Every path in this plan is the post-move one. If the branch is cut before that merge, stop: do not port the paths by hand, wait for the merge (or rebase on it) so the two moves never conflict. Whichever of the parallel branches merges after this one rebases; the only shared file is `tests/guardrails.rs` (lists and its size-ceiling entry), resolved by keeping both sides' lines.

## Global Constraints

- Files in `$XDG_STATE_HOME/alpheus/`: `notes.txt` (tab 1), `notes-2.txt` … `notes-9.txt`, `notes-closed.txt` (one slot), `notes-tab` (one ASCII digit 1–9 and a newline). `MAX_TABS = 9`. Each tab keeps today's guarantees: 64 KiB cap (`text::CAP`), owner only, atomic writes, a file not ours read only, a failed save never loses text.
- Every file name comes from `tabs.rs`'s statics; no `format!` builds a notes path.
- Listing at open: `notes.txt` always (absent = empty tab 1), then each `notes-k.txt` (k = 2..9) whose entry exists (`symlink_metadata`). A hole is skipped: positions count tabs, not file numbers.
- Names: the start of the first non-blank line, leading spaces and one leading mark or box (`# `, `// `, `/ `, `! `, `[ ] `, `[x] `, `[X] `) skipped, cut to 12 cells with `…` (`grid::truncate`); `new` when none. Other tabs: from `read_private(dir, file, 256)` (`TooLarge` gives the 256 bytes), lossy UTF-8; a refused file (`NotOurs`, `Failed`) is named `read only`, drawn `WARN`.
- Title row: with one tab, `Notes` as today (owner). From two tabs on: `1 courses  2 todo  3 new` (digit, space, name; two blanks between), current `BOLD_ACCENT`, others `MUTED`, a read-only tab's name `WARN`; the status word stays flush right. Room = from column 2 to the status word minus one blank: 46 cells in the 60-column box.
- Fitting, first that fits: (1) every name ≤ 12 cells; (2) current ≤ 12, others digit + name cut together to the same width, down to 3; (3) current named, others digit only (9 tabs = 38 cells); (4) `3/7 courses` (position/count name), no click target.
- New tab (Ctrl+T): number = lowest free above the last tab's number, else the lowest free hole (placed at its number); nine tabs → help `nine tabs at most`. In memory until its first save.
- Empty tab = no file; an empty tab other than tab 1 is gone after the pad closes (owner).
- Close (Ctrl+W): empty tab closes at once; a tab with text asks `close this tab? ctrl+w again · any other key keeps it`; a second Ctrl+W closes; Esc cancels without closing the pad; any other key cancels then acts; a switch, a click, the pad closing cancel. The file is saved if edited, then renamed to `notes-closed.txt` (replacing the slot only if it is absent or a regular file of ours; else `the closed tab could not be kept`, nothing moves). A read-only tab: `a read-only tab cannot be closed`. The only tab, with text: asked, set aside, left empty (`new`); empty and alone: nothing. After a close: the tab that took its place, else the new last.
- Renumbering, only on a close: each later tab of ours one number down, ascending, never replacing (`rename_private`); a read-only tab never renamed (keeps its number, a hole may appear); a failed rename stops, logs `notes: tabs not renumbered (<kind>)`, leaves holes.
- Ctrl+Shift+T reopens `notes-closed.txt` as a new tab (new-tab number rule) when fewer than nine tabs are open (owner).
- Switch (Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+Page Down/Up, Alt+1..9, click): saves the current tab first (`store::save`, synchronous), refuses on failure (`not saved`, help `not saved: the tab stays open`), then loads the target with `store::load` into a fresh model; the save timer is resynced (disarmed); a pending paste is dropped. Ctrl+Tab wraps last → first, Ctrl+Shift+Tab first → last. Alt+N beyond the count does nothing; Alt+9 is tab 9. A click on the current tab or a gap does nothing.
- Keys: Ctrl+T / Ctrl+W / Ctrl+Shift+T by Latin keysym; previous = `Tab` or `ISO_Left_Tab` with Ctrl+Shift; Ctrl+`Page_Down`/`KP_Page_Down` next, Ctrl+`Page_Up`/`KP_Page_Up` previous; Alt+digit by evdev position `KEY_1..KEY_9` (raw codes 2..10), `alt` set, Ctrl and Logo not held, Shift ignored; AltGr (`alt: false`) types as today; bare Tab four spaces, bare Shift+Tab nothing. Held Ctrl+Tab / Ctrl+Page repeat; Ctrl+T, Ctrl+W, Ctrl+Shift+T, Alt+digit never repeat.
- Help row: `esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick` (owner); read only unchanged `esc close · ctrl+c copy`.
- State file `notes-tab`: the **file number** of the tab last open; read at open with `read_private(dir, "notes-tab", 4)` (absent, refused, not `1`–`9`, or not a tab now → tab 1); written through `write_private` only at the pad's close and only when it differs from what was read. A kept text (failed close save) opens its own tab whatever the state file says.
- Log lines are fixed words; never a name, a text, a file's start. New ones: `notes: tabs not renumbered ({kind:?})`, `notes: closed tab not kept ({kind:?})`, `notes: closed tab not reopened ({kind:?})`, `notes: last tab not remembered ({kind:?})`; saves keep `notes: not saved ({kind:?})`, loads `notes: read only (<word>)`.
- Nothing resident while closed: the tab list lives only in `OpenNotes`; `NotesApp`'s fields stay `open`, `timer`, `unsaved`; `Kept` gains `number: u8`. No new timer, thread, descriptor kept open, polling or dependency. `APP_FIELDS` and `APP_METHODS` unchanged.
- Ratchets and ceilings only go down: no function over 60 lines (`notes_open` stays ≤ its listed 84, `view::render` ≤ its listed 90), a production file ≤ 800 lines, a test file ≤ 1 500; the `guardrails.rs` entry of `size_ceiling.rs` is lowered after Task 1.
- Tests first, each mutated once to see it fail (`CONTRIBUTING.md`); fixtures are anonymised (`courses`, `todo`, `qa`…), never real notes; headless only through the isolated harness with its temporary `XDG_STATE_HOME`.
- Every commit ends with the two trailers, as separate lines:
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
  `Claude-Session: https://claude.ai/code/session_01CeSMKfiqsLPmD3wrStEErL`
- Never on `main`, never `flake.lock`; stage by name, read `git diff --cached` before each commit.

## Review Focus

1. **A background tab's file changes or vanishes while the pad is open** (another program, a sync tool): switching to it loads what is on disk now (absent: an empty tab; too large: read only), never the stale name's text, and its next save goes to its own file (Task 8, `a_tab_removed_while_open_loads_empty`).
2. **`notes-closed.txt` is a symlink or a directory** when a tab is closed: the close stops with `the closed tab could not be kept`, the tab stays with its text and file, the slot is untouched (Task 9, `a_refused_slot_stops_the_close`).
3. **A failed close save on tab 3, while the state file says 1:** the next open goes to tab 3 with the kept text; if tab 3 had no file yet (a new tab), the tab comes back at its number (Task 8, `the_kept_tab_wins_over_the_state_file`, `a_kept_new_tab_comes_back`).
4. **Ctrl+T then Esc at once:** no file is written, no empty file left behind, and the next open falls back to tab 1 (or the remembered tab that still exists), not a phantom tab (Task 8, `an_empty_new_tab_leaves_no_file`).
5. **Closing a tab while a later tab is new and empty (no file yet):** the renumbering skips the missing file without stopping, and the in-memory tab takes its new number (Task 9, `renumber_skips_a_tab_without_a_file`).

---

## Lot overview

- [x] Lot 1 : the move: the notes guardrails leave `guardrails.rs` (Task 1)
- [x] Lot 2 : the disk: `state_file` renames, `tabs.rs`, `store.rs` per tab (Tasks 2-4)
- [x] Lot 3 : keys, model and the tab row (Tasks 5-7)
- [x] Lot 4 : the glue: open, switch, close, click, headless (Tasks 8-11)
- [x] Lot 5 : measurements (own agent) and docs (Tasks 12-13)

Lot 1 is one task; its implementer may run Lot 2 in the same session, Lot 1 committed and reviewed first.

## File map

| File | Holds |
|---|---|
| `crates/alpheus-daemon/tests/guardrails_notes.rs` | every notes-only guardrail (moved in Task 1) and the new ones |
| `crates/alpheus-daemon/tests/support/code.rs` | gains `panicking_index` and `log_calls` (shared by `guardrails.rs` and `guardrails_notes.rs`) |
| `crates/alpheus-daemon/src/state_file.rs` | `rename_private`, `rename_over_private` |
| `src/features/notes/tabs.rs` + `tabs/tests.rs` | pure: file names, `name_of`, `Tab`, `Tabs`, `TabMove`, messages, `fit`, `tab_at` |
| `src/features/notes/store.rs` | load/save per file, `list`, `first_bytes`, `set_aside`, `renumber`, `reopen`, `read_current`, `write_current` |
| `src/features/notes/keys.rs` | the tab keys, `raw_code` |
| `src/features/notes/model.rs` | `NotesOutcome::Tabs`, the close confirmation |
| `src/features/notes/view.rs` | the title row's tabs, `tab_hit` |
| `src/features/notes/switch.rs` + `switch/tests.rs` | glue: `open_tabs`, `tab_move`, `remember`, `impl OpenNotes { tab_move }` |
| `src/features/notes/{app,surface}.rs` | `Kept.number`, the wiring |
| `crates/alpheus-daemon/tests/headless_session/notes_tabs.rs` | the five headless tests |

---

## Lot 1: the move

### Task 1: The notes guardrails leave `guardrails.rs`

`guardrails.rs` sits ~19 lines under its listed 6 824 and the parallel branches eat into that room; this plan extends four notes guardrails and adds five. Move only; no assertion changes.

**Files:**
- Modify: `crates/alpheus-daemon/tests/guardrails_notes.rs` (receives the tests), `crates/alpheus-daemon/tests/guardrails.rs`, `crates/alpheus-daemon/tests/support/code.rs`, `crates/alpheus-daemon/tests/size_ceiling.rs` (`guardrails.rs`'s entry lowered to its new size)

- [ ] **Step 1:** Move to `guardrails_notes.rs`: `notes_files!`, `NOTES_PURE`, `checked_replace_range`, `the_notes_pure_parts_have_no_panicking_path_and_log_nothing`, `notes_files_are_written_only_through_state_file`, `the_notes_timer_and_pipe_live_only_while_open`, `the_notes_glue_never_logs_the_text`, `the_notes_spawn_only_the_copy_command`, `the_notes_glue_has_no_panicking_path`. Move `panicking_index` and `log_calls` to `support/code.rs` as `pub fn` (their self-tests `the_index_ban_sees_ranges_and_bare_indexes` and `log_calls_take_the_whole_statement` stay in `guardrails.rs`, importing them). Copy `all_source_files`, `source_files`, `relative_path` into `guardrails_notes.rs` (each under 10 lines). Cross-feature tests that name notes files (`NO_THREAD_NOR_COMMAND`, `THREAD_OR_COMMAND_FILES`, the scrims, shutdown, key-event arm, timer list, `the_paste_pipe_lives_only_while_the_pad_is_open`) stay.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon --test guardrails --test guardrails_notes --test size_ceiling | tail` → PASS; `--list` before and after: same total of tests.
- [ ] **Step 3:** Commit `refactor(guardrails): move the notes guardrails to guardrails_notes.rs`.

---

## Lot 2: the disk

### Task 2: Two renames in `state_file`

**Files:**
- Modify: `crates/alpheus-daemon/src/state_file.rs` (functions and their tests in its `tests` module; the `//!` header names the notepad's renames)

**Interfaces:**
- Produces:
  - `pub fn rename_private(dir: &Path, from: &str, to: &str) -> io::Result<()>`: both names `plain`, `dir_is_ours`; `from` by `symlink_metadata`: absent → `NotFound`, not a regular file of ours → `PermissionDenied`; then `std::fs::hard_link(from, to)` (fails `AlreadyExists` if `to` exists; Linux `linkat` without `AT_SYMLINK_FOLLOW`) then `remove_file(from)`. Never replaces. **(my call:** `link` + `unlink`, no `unsafe`, rather than `renameat2`: a crash between the two leaves two names for one text, never none**)**.
  - `pub fn rename_over_private(dir: &Path, from: &str, to: &str) -> io::Result<()>`: same checks on `from`; `to` absent or a regular file of ours, else `PermissionDenied` with both untouched; then `std::fs::rename`.

- [ ] **Step 1: Write the failing tests** (`state_file.rs` tests, scratch dirs 0700):
  - `a_rename_never_replaces`: `a` and `b` exist → `rename_private(d, "a", "b")` is `Err(AlreadyExists)`; both files keep their bytes.
  - `a_rename_moves_a_file_of_ours`: `a` → `b`: `b` holds `a`'s bytes, mode 0600, `a` gone.
  - `a_rename_moves_only_a_regular_file`: `a` a symlink to an outside file → `Err(PermissionDenied)`, the link and its target untouched; `a` a directory → `Err(PermissionDenied)`.
  - `a_missing_source_is_not_found`: `Err(NotFound)`.
  - `a_rename_needs_plain_names_and_our_directory`: `"../x"` → `Err(InvalidInput)`; a directory 0755 → `Err`, nothing moved.
  - `rename_over_replaces_only_a_file_of_ours`: `to` regular → replaced; `to` a symlink or a directory → `Err(PermissionDenied)`, `from` still there, `to` untouched.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon state_file | tail` → FAIL (not defined).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS. Mutate: drop the `to`-is-ours check in `rename_over_private`; replace `hard_link` by `rename` → red; restore.
- [ ] **Step 5:** Commit `feat(state-file): renames that never replace, or replace only a file of ours`.

### Task 3: `tabs.rs`, the pure tab list

**Files:**
- Create: `src/features/notes/tabs.rs` (header: `Never: panic, log, or touch the disk.`), `src/features/notes/tabs/tests.rs`
- Modify: `src/features/notes/mod.rs` (`mod tabs;`), `tests/guardrails_notes.rs` (`NOTES_PURE` gains `"tabs"`, array length 9; new test below), `tests/guardrails.rs` (`NO_THREAD_NOR_COMMAND` gains `"features/notes/tabs.rs"`)

**Interfaces:**
- Produces in `tabs.rs`:
  - `pub(super) const MAX_TABS: usize = 9;` `pub(super) const NAME_CELLS: u16 = 12;` `pub(super) const START_BYTES: u64 = 256;` `pub(super) const NEW_NAME: &str = "new";` `pub(super) const READ_ONLY_NAME: &str = "read only";`
  - `pub(super) const FIRST: &str = "notes.txt";` `const FILES: [&str; MAX_TABS] = [FIRST, "notes-2.txt", …, "notes-9.txt"];` `pub(super) const CLOSED: &str = "notes-closed.txt";` `pub(super) const CURRENT: &str = "notes-tab";`
  - `pub(super) fn file_of(number: u8) -> Option<&'static str>` (1..=9; else `None` **(my call:** never a fallback to `notes.txt`, which would write a tab into tab 1**)**)
  - Messages: `NINE_TABS = "nine tabs at most"`, `CONFIRM_CLOSE = "close this tab? ctrl+w again · any other key keeps it"`, `READ_ONLY_CLOSE = "a read-only tab cannot be closed"`, `SWITCH_NOT_SAVED = "not saved: the tab stays open"`, `NOT_KEPT = "the closed tab could not be kept"`, `NO_CLOSED = "no closed tab to reopen"`, `NOT_REOPENED = "the closed tab could not be reopened"` (the last two **my call**: the spec gives no words for Ctrl+Shift+T's failures).
  - `pub(super) fn name_of(start: &str) -> String`: Global Constraints' rule. A line that is only a mark or box (`[ ]`, `# `) counts as blank **(my call)**.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(super) enum TabMove { New, Close, Next, Prev, Jump(u8), Reopen }` (`Jump` is the 1-based position)
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub(super) struct Tab { pub(super) number: u8, pub(super) name: String, pub(super) read_only: bool }`
  - `pub(super) struct Tabs { list: Vec<Tab>, current: usize }` with:
    - `fn single() -> Tabs` (tab 1, `new`), `fn listed(numbers: &[u8], wanted: Option<u8>) -> Tabs` (1 always first, 1..=9 only, sorted, deduplicated, at most 9; current = `wanted`'s index, else 0)
    - `fn list(&self) -> &[Tab]`, `fn current(&self) -> usize`, `fn current_number(&self) -> u8`
    - `fn refresh(&mut self, index: usize, name: String, read_only: bool)`
    - `fn next(&self) -> usize`, `fn prev(&self) -> usize` (wrap), `fn jump(&self, position: u8) -> Option<usize>` (beyond the count `None`)
    - `fn select(&mut self, index: usize)` (out of range ignored)
    - `fn new_number(&self) -> Option<u8>`, `fn insert(&mut self, number: u8) -> usize` (at its sorted place, named `new`; current unchanged; returns the index)
    - `fn close_plan(&self, index: usize) -> Vec<(u8, u8)>`: walk the later tabs ascending with `target = closed number`: a read-only tab sets `target = its number + 1` and is not moved; another with `number > target` gives `(number, target)` and `target += 1`; else `target = number + 1`.
    - `fn remove(&mut self, index: usize)` (the only tab is never removed; current = `index.min(len − 1)`), `fn renumbered(&mut self, from: u8, to: u8)`

- [ ] **Step 1: Write the failing tests** (`tabs/tests.rs`):
  - `name_of_takes_the_first_non_blank_line`: `"\n  \nCourses\nlait"` → `"Courses"`; `"   todo"` → `"todo"`.
  - `name_of_skips_one_mark_or_box`: `"# Courses"`, `"// Courses"`, `"/ Courses"`, `"! Courses"`, `"[ ] Courses"`, `"[x] Courses"`, `"[X] Courses"` → `"Courses"`; `"# # x"` → `"# x"`; `"#tag"` → `"#tag"`; `"[ ]\nlait"` → `"lait"`.
  - `name_of_cuts_at_twelve_cells`: `"abcdefghijklmnop"` → `"abcdefghijk…"`; `"日本語のメモ帳です"` → `"日本語のメ…"` (11 cells, no character split); `&"a".repeat(256)` (no newline) → `"aaaaaaaaaaa…"`.
  - `name_of_is_new_on_nothing`: `""`, `"  \n \n"`, `"[ ] "` → `"new"`.
  - `nine_files_and_no_tenth`: `file_of(1) == Some("notes.txt")`, `file_of(2) == Some("notes-2.txt")`, `file_of(9) == Some("notes-9.txt")`, `file_of(0)` and `file_of(10)` → `None`.
  - `listing_counts_positions_not_numbers`: `listed(&[1, 3, 7], Some(7))`: numbers `[1, 3, 7]`, current 2; `listed(&[3], None)` → `[1, 3]`, current 0; `listed(&[1, 1, 12, 2], None)` → `[1, 2]`; never more than 9 entries.
  - `next_and_prev_wrap`, `jump_beyond_the_count_is_none` (3 tabs: `jump(3) == Some(2)`, `jump(4) == None`, `jump(9) == None`).
  - `new_number_after_the_last_then_a_hole`: `[1, 2]` → 3; `[1, 3]` → 4; `[1, 2, 9]` → 3 (hole), inserted at index 2; nine tabs → `None`.
  - `close_plan_goes_down_in_order`: `[1, 2, 3]` close index 0 → `[(2, 1), (3, 2)]`; `[1, 2, 3, 5]` close 1 → `[(3, 2), (5, 3)]`.
  - `a_read_only_tab_is_never_in_the_plan`: `[1, 2, 3ro, 4]` close 1 → `[]`; `[1, 2ro, 3]` close 0 → `[]`; `[1, 2, 3ro, 5]` close 0 → `[(2, 1), (5, 4)]`.
  - `remove_keeps_a_tab_and_picks_the_next`: remove the middle of three → current stays at that index; remove the last → the new last; remove the only tab → still one tab.
- [ ] **Step 2:** Add to `guardrails_notes.rs` `the_notes_hold_at_most_nine_tabs`: reads `tabs.rs`: holds `MAX_TABS: usize = 9` and the `FILES` array has exactly nine string literals.
- [ ] **Step 3:** `nix develop -c cargo test -q -p alpheus-daemon tabs | tail`, `--test guardrails_notes --test guardrails` → FAIL.
- [ ] **Step 4:** Implement.
- [ ] **Step 5:** Run → PASS. Mutate: let `close_plan` move a read-only tab; drop the wrap in `next` → red; restore.
- [ ] **Step 6:** Commit `feat(notes): the tab list, names and numbers, pure`.

### Task 4: `store.rs` per tab

**Files:**
- Modify: `src/features/notes/store.rs` and `store/tests.rs` (`FILE` goes; callers use `tabs::FIRST` until Lot 4), `src/features/notes/app.rs` (`Fingerprint::of`, `Kept`, `kept_after_close` and their tests), `src/features/notes/surface.rs` (call sites, passing `tabs::FIRST` and number 1), `src/features/notes/model.rs` (`Refusal::message(self, file: &str)`, `Notes::new_for`), `tests/guardrails_notes.rs`

**Interfaces:**
- Produces in `store.rs`:
  - `pub(super) fn load(state_dir: &Path, file: &str) -> Loaded`; `pub(super) fn save(state_dir: &Path, file: &str, text: &str) -> io::Result<()>` (empty removes, as today)
  - `pub(super) fn list(state_dir: &Path) -> Vec<u8>`: `1`, then each `k` in 2..=9 whose `symlink_metadata` succeeds
  - `pub(super) fn first_bytes(state_dir: &Path, file: &str) -> Option<String>`: `read_private(.., START_BYTES)`; `Bytes`/`TooLarge` → lossy, a scalar cut at the end dropped; `Absent` → `Some("")`; `NotOurs`/`Failed` → `None`
  - `pub(super) fn set_aside(state_dir: &Path, file: &str) -> io::Result<()>` (`rename_over_private(.., file, CLOSED)`)
  - `pub(super) fn renumber(state_dir: &Path, plan: &[(u8, u8)]) -> (usize, Option<io::ErrorKind>)`: steps done in order through `rename_private`; a step whose source is `NotFound` counts as done **(my call:** a tab with no file has nothing to move**)**; the first other error stops.
  - `pub(super) fn reopen(state_dir: &Path, number: u8) -> io::Result<()>` (`rename_private(.., CLOSED, file_of(number))`)
  - `pub(super) fn read_current(state_dir: &Path) -> Option<u8>` (`read_private(.., CURRENT, 4)`: `Bytes` that trim to one digit 1–9, else `None`); `pub(super) fn write_current(state_dir: &Path, number: u8) -> io::Result<()>` (`"<digit>\n"`)
- Produces in `app.rs`: `Fingerprint::of(state_dir: &Path, file: &str) -> Fingerprint`; `Kept { text, seen, number: u8 }`; `kept_after_close(model: &Notes, seen: Fingerprint, number: u8) -> Option<Kept>`; `opening_model(kept: Option<&Kept>, now: Fingerprint, file: &str, load: impl FnOnce() -> Loaded) -> Notes` (builds with `Notes::new_for(.., file)`).
- Produces in `model.rs`: `Refusal::message(self, file: &str) -> String` (`read only: <file> <word>`; **my call:** a refused tab names its own file, not `notes.txt`); `Notes::new_for(text: String, read_only: Option<Refusal>, file: &str) -> Notes`; `Notes::new(text, read_only)` = `new_for(.., tabs::FIRST)`.

- [ ] **Step 1: Write the failing tests** (`store/tests.rs`, `TempPath`, dir 0700):
  - `each_tab_loads_and_saves_its_own_file`: `save(d, "notes-3.txt", "x")` writes only that file (0600); `load(d, "notes-3.txt") == Text("x")`; `notes.txt` untouched.
  - `list_finds_tab_one_and_the_files_present`: empty dir → `[1]`; `notes-2.txt`, `notes-5.txt`, a symlink `notes-7.txt`, `notes-10.txt`, `notes-x.txt` → `[1, 2, 5, 7]`.
  - `first_bytes_reads_at_most_256`: a 64 KiB file → `Some` of 256 chars; a file `"é"` repeated past 256 bytes → no U+FFFD at the end; a symlink → `None`; absent → `Some("")`; invalid UTF-8 → `Some` lossy.
  - `set_aside_moves_to_the_slot`: `notes-2.txt` → `notes-closed.txt`, replacing an older slot; a symlinked slot → `Err`, `notes-2.txt` still there.
  - `renumber_stops_at_the_first_failure`: plan `[(2, 1), (3, 2)]` with `notes.txt` present (planted) → `(0, Some(AlreadyExists))`, nothing moved; plan with a missing `notes-2.txt` → step counted, `(2, None)`.
  - `reopen_never_replaces`: `notes-closed.txt` → `notes-4.txt`; an existing `notes-4.txt` → `Err(AlreadyExists)`, both kept; no slot → `Err(NotFound)`.
  - `the_current_tab_reads_back`: `write_current(d, 7)` → file `"7\n"`, `read_current == Some(7)`; `"0"`, `"12"`, `"x"`, empty, a symlink, absent → `None`.
  - `app.rs` tests: `the_fingerprint_follows_the_file` uses a named file; `kept_after_close` carries `number`.
  - `model/tests.rs`: `a_refused_tab_names_its_file`: `Notes::new_for(String::new(), Some(Refusal::NotOurs), "notes-3.txt").message() == Some("read only: notes-3.txt not ours")` (the word as `Refusal::word` gives it).
- [ ] **Step 2: Guardrails** (`guardrails_notes.rs`):
  - `notes_files_are_written_only_through_state_file` extended: the `never` list gains `"remove_file"`, `"hard_link"`, `"renameat"`; the `only_store` list gains `"rename_private"`, `"rename_over_private"`.
  - `the_notes_file_names_come_from_tabs_only`: in the production code without comments of every `features/notes/` file but `tabs.rs`, neither `.txt"` nor `"notes-` appears; no `format!(` in `features/notes/` contains `notes-` or `.txt`.
- [ ] **Step 3:** `nix develop -c cargo test -q -p alpheus-daemon notes | tail`, `--test guardrails_notes` → FAIL.
- [ ] **Step 4:** Implement; behaviour unchanged for the one-tab pad (every caller passes `tabs::FIRST` / number 1 until Task 8).
- [ ] **Step 5:** Run → PASS, and the headless notes suite stays green at `nice -n 19` (`--test headless_session notes -- --include-ignored`). Mutate: make `list` return `notes-10.txt`'s number; let `renumber` go on after an error → red; restore.
- [ ] **Step 6:** Commit `feat(notes): the store reads and writes per tab file`.

---

## Lot 3: keys, model and the tab row

### Task 5: The tab keys

**Files:**
- Modify: `src/features/notes/keys.rs` (and its tests), `src/power/mod.rs` (`KEY_1`, `KEY_9` become `pub(crate)`), `src/features/notes/app.rs` (`repeat_ignored`), `src/features/notes/surface.rs` (`notes_key` passes `event.raw_code`)

**Interfaces:**
- Produces: `NoteKey` gains `NewTab, CloseTab, ReopenTab, NextTab, PrevTab, Jump(u8)`; `pub(super) fn translate(sym: Keysym, utf8: Option<&str>, mods: Mods, raw_code: u32) -> Option<NoteKey>`; `fn alt_digit(raw_code: u32, mods: Mods) -> Option<u8>` (sibling of `power::position_digit`: `alt` required, `ctrl`/`logo` refuse, shift ignored, `KEY_1..=KEY_9` → 1..=9).
- Ctrl: `t` without Shift → `NewTab`; `t`/`T` with Shift → `ReopenTab`; `w`/`W` (Shift or not) → `CloseTab` **(my call:** Ctrl+Shift+W closes as Ctrl+W, the way Ctrl+Shift+C copies**)**; `Tab` without Shift → `NextTab`; `Tab` or `ISO_Left_Tab` with Shift → `PrevTab`; `Page_Down`/`KP_Page_Down` → `NextTab`, `Page_Up`/`KP_Page_Up` → `PrevTab` (Shift ignored).
- `repeat_ignored` gains `NewTab | CloseTab | ReopenTab | Jump(_)`.

- [ ] **Step 1: Write the failing tests** (`keys.rs` tests; `raw_code` 0 where position does not matter):
  - `ctrl_t_w_by_latin_keysym`: `t` + CTRL → `NewTab`; `T` + CTRL_SHIFT and `t` + CTRL_SHIFT → `ReopenTab`; `w` + CTRL and `W` + CTRL_SHIFT → `CloseTab`.
  - `ctrl_tab_and_its_reverse`: `Tab` + CTRL → `NextTab`; `ISO_Left_Tab` + CTRL_SHIFT → `PrevTab`; `Tab` + CTRL_SHIFT → `PrevTab`.
  - `ctrl_page_keys_move_between_tabs`: `Page_Down`, `KP_Page_Down` + CTRL → `NextTab`; `Page_Up`, `KP_Page_Up` + CTRL → `PrevTab`; `Page_Down` without Ctrl still `Move { PageDown }`.
  - `alt_digit_by_position`: raw 2 with keysym `ampersand`, text `"&"`, ALT → `Jump(1)`; raw 3 with `eacute` → `Jump(2)`; raw 10 → `Jump(9)`; raw 11 (`KEY_0`) → `None`; ALT + SHIFT raw 4 → `Jump(3)`; ALT + CTRL and ALT + logo raw 2 → `None`; the keypad `KP_1` (raw 79) with ALT → `None`.
  - `altgr_still_types`: `Mods { alt: false, .. }`, raw 11 with keysym `at` and text `"@"` → `Char('@')`; raw 4 with `numbersign` and `"#"` → `Char('#')`.
  - `bare_tab_is_still_four_spaces`: `Tab` NONE → `Tab`; `ISO_Left_Tab` SHIFT → `None`.
  - `app.rs`: `repeats_never_open_close_reopen_or_jump`: `repeat_ignored` true for the four, false for `NextTab`, `PrevTab`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon keys notes | tail` → FAIL (signature).
- [ ] **Step 3:** Implement; until Task 6 the model maps the new keys to `NotesOutcome::Nothing`.
- [ ] **Step 4:** Run → PASS; the power menu's tests unchanged. Mutate: accept Alt+digit with Ctrl; take `Tab`+Shift as next → red; restore.
- [ ] **Step 5:** Commit `feat(notes): the tab keys, Alt+digit by key position`.

### Task 6: The model's tab outcomes and the close question

**Files:**
- Modify: `src/features/notes/model.rs`, `model/tests.rs`, `src/features/notes/view.rs` (`HELP` only)

**Interfaces:**
- Consumes: Task 3's `TabMove` and messages, Task 5's `NoteKey`.
- Produces: `NotesOutcome::Tabs(TabMove)`; `Notes` gains a private `confirm_close: bool`; `pub(super) fn cancel_confirm(&mut self)` (clears the flag and the message). In `key`: `NewTab`, `ReopenTab`, `NextTab`, `PrevTab`, `Jump(n)` → `Tabs(..)`, also on a read-only pad (before the read-only refusal arm); `CloseTab`: read only → message `READ_ONLY_CLOSE`, `Redraw`; empty text → `Tabs(Close)`; confirming → `Tabs(Close)`; else confirm, message `CONFIRM_CLOSE`, `Redraw`. While confirming, any other key clears the flag; `Escape` then gives `Redraw` (not `Close`), the others act as usual. `click` clears the flag.
- `HELP = "esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick"`.

- [ ] **Step 1: Write the failing tests** (`model/tests.rs`):
  - `ctrl_w_asks_then_closes`: pad `"lait"`: `CloseTab` → `Redraw`, `message() == Some(CONFIRM_CLOSE)`; again → `Tabs(Close)`.
  - `an_empty_tab_closes_without_asking`: `""`: `CloseTab` → `Tabs(Close)`.
  - `esc_cancels_the_question_and_keeps_the_pad`: ask, `Escape` → `Redraw`, then `Escape` → `Close`.
  - `another_key_cancels_and_acts`: ask, `Char('x')` → text `"laitx"`, then `CloseTab` asks again (not closes).
  - `a_click_cancels_the_question`: ask, `click(0, 0)`, `CloseTab` → asks.
  - `a_read_only_tab_cannot_be_closed`: `Notes::new_for(.., Some(Refusal::NotOurs), ..)`: `CloseTab` twice → never `Tabs(Close)`, message `READ_ONLY_CLOSE`.
  - `tab_moves_pass_even_read_only`: on a read-only pad `NewTab`, `NextTab`, `Jump(3)`, `ReopenTab` → `Tabs(New)`, `Tabs(Next)`, `Tabs(Jump(3))`, `Tabs(Reopen)`.
  - `view/tests.rs`: the help row reads `esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick` (55 cells, fits 56); read only `esc close · ctrl+c copy`.
- [ ] **Step 2:** Run `nix develop -c cargo test -q -p alpheus-daemon notes | tail` → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS. Mutate: let `Escape` close while confirming; let a second `CloseTab` after a typed key close → red; restore.
- [ ] **Step 5:** Commit `feat(notes): the close question and the tab outcomes`.

### Task 7: The tab row: fitting, drawing, hit

**Files:**
- Modify: `src/features/notes/tabs.rs`, `tabs/tests.rs`, `src/features/notes/view.rs`, `view/tests.rs` (every `render` call gains a `Tabs`), `src/features/notes/surface.rs` (`notes_draw` passes `&Tabs::single()` until Task 8)

**Interfaces:**
- Produces in `tabs.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(super) enum Look { Current, Other, Warn }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub(super) struct Span { pub(super) tab: usize, pub(super) column: u16, pub(super) text: String, pub(super) look: Look }` (column from the row's start; a tab is two spans, `"1 "` then its name, so a read-only name can be `Warn` beside a `Current` digit)
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub(super) enum Row { Title, Tabs(Vec<Span>), Narrow(String) }`
  - `pub(super) fn fit(tabs: &Tabs, current_name: &str, room: u16) -> Row`: one tab → `Title`; else the four steps of Global Constraints; step 2 tries widths 11 down to 3 for the others' names; step 4 is used whenever step 3 does not fit **(my call:** the spec ties it to the 24-column box; "first that fits" makes it the fallback at any width**)**, `"{position}/{count} {name}"` cut by `grid::truncate` to `room`.
  - `pub(super) fn tab_at(spans: &[Span], column: u16) -> Option<usize>`
- Produces in `view.rs`:
  - `const STATUS_CELLS: u16 = 9;` (`not saved`, `read only`) and `pub(super) fn tab_room(b: &NotesLayout) -> u16` = `columns − 2 − TEXT_LEFT − STATUS_CELLS − 1` (46 at 60 columns, 10 at 24) **(my call:** the room is reserved for the longest status word whatever the status, so the row never reflows when `edited` becomes `saved`**)**
  - `pub(super) fn render(n: &Notes, b: &NotesLayout, tabs: &Tabs) -> Boxed`: the title row drawn by a new `fn title_row(g: &mut Grid, n: &Notes, b: &NotesLayout, tabs: &Tabs)`; `render` stays ≤ 90 lines.
  - `fn current_name(n: &Notes) -> String`: `READ_ONLY_NAME` when `n.read_only` is `NotOurs` or `Unreadable` (nothing shown), else `name_of(n.pad.text())`, computed at each paint.
  - `pub(super) fn tab_hit(n: &Notes, b: &NotesLayout, tabs: &Tabs, column: u16) -> Option<usize>`: ring coordinates as `hit` (title row = 1); `None` for `Title`, `Narrow`, gaps.

- [ ] **Step 1: Write the failing tests** (`tabs/tests.rs`, `L12 = "abcdefghijkl"`):
  - `fit_step_one_at_46`: tabs `courses`, `todo`, `new`, current 0 → spans `"1 "`@0 `courses`@2 (Current), `"2 "`@11 `todo`@13 (Other), `"3 "`@19 `new`@21.
  - `fit_step_three_at_38`: nine tabs named `L12`, current 0, room 38 → `"1 "`, `L12`, then digit-only spans `"2"`@16, `"3"`@19 … `"9"`@37; nothing past 38.
  - `fit_step_two_at_30`: three tabs `L12`, current 1 → digit spans at 0, 8, 24, names `abc…`, `abcdefghijkl`, `abc…` (others cut to 4 cells; 30 cells in all).
  - `fit_step_four_at_20`: nine tabs, current 2, room 20 → `Narrow("3/9 abcdefghijkl")`; room 10 → `Narrow("3/9 abcde…")`.
  - `the_current_tab_is_always_named`: at each of 46, 38, 30, 20 the current name appears whole (up to 12 cells).
  - `one_tab_is_the_title`: `fit(&Tabs::single(), "courses", 46) == Row::Title`.
  - `a_read_only_name_is_warn`: a non-current read-only tab's name span is `Warn`, its digit `Other`.
  - `a_click_hits_the_tab_under_it`: on the step-one row, `tab_at` columns 0, 8 → 0; 9, 10 → `None`; 11 → 1; 24 → `None`.
  - `view/tests.rs`: `the_title_row_shows_tabs_from_two_on`: one tab → `Notes` as today; two → the row text starts `1 courses  2 todo` with `saved` flush right; `tab_room` of the 60-column layout is 46 and of the 24-column one 10; `tab_hit(.., column = 2 + 11)` → `Some(1)` and the status word's columns → `None`.
- [ ] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon notes | tail` → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS, `--test ratchets` (render ≤ 90). Mutate: drop the two-blank gap; let step 2 go below 3 cells → red; restore.
- [ ] **Step 5:** Commit `feat(notes): the tab row in the title, fitted to the box`.

---

## Lot 4: the glue

### Task 8: Opening on the last tab, switching, new and reopen

**Files:**
- Create: `src/features/notes/switch.rs` (header: `Never: log a name or a text, keep a second unsaved text, or rename a file the user did not ask to move.`), `src/features/notes/switch/tests.rs`
- Modify: `src/features/notes/mod.rs` (`mod switch;`), `surface.rs` (`OpenNotes` gains `pub(super) tabs: Tabs`, `pub(super) tab_read: Option<u8>`; `fit_model` becomes `pub(super)`; `notes_open` takes `switch::open_tabs`; `notes_draw` passes `&open.tabs`), `app.rs` (`notes_outcome`'s `Tabs` arm; `notes_save` and `notes_fail` save the current tab's file; `notes_close` calls `switch::remember` and keeps the number), `tests/guardrails_notes.rs`, `tests/guardrails.rs` (`NO_THREAD_NOR_COMMAND` gains `"features/notes/switch.rs"`)

**Interfaces:**
- Consumes: Tasks 3, 4, 6.
- Produces in `switch.rs`:
  - `pub(super) struct Opened { pub(super) model: Notes, pub(super) seen: Fingerprint, pub(super) tabs: Tabs, pub(super) tab_read: Option<u8> }`
  - `pub(super) fn open_tabs(dir: &Path, kept: Option<&Kept>) -> Opened`: `list`; `tab_read = read_current`; wanted = the kept tab's number if any, else `tab_read`; a kept number not listed is inserted (`Tabs::insert`) **(my call:** a new tab whose close save failed comes back with its text**)**; `first_bytes` for every tab but the current (`refresh` with `name_of`, or `READ_ONLY_NAME` and `read_only` on `None`); the current through `opening_model(kept, Fingerprint::of(dir, file), || load(dir, file))`, its `read_only` refreshed from the model.
  - `pub(super) enum Moved { Stayed, Entered }`
  - `pub(super) fn tab_move(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, m: TabMove, dir: &Path) -> Moved`: `Next`/`Prev`/`Jump` → `switch_to`; `Jump` to the current tab → `cancel_confirm`, `Stayed`; `New` → `NINE_TABS` at nine, else `leave`, `insert(new_number)`, enter it empty (no load); `Reopen` → `NINE_TABS` at nine, else `leave`, `store::reopen(dir, new_number)` (`NotFound` → `NO_CLOSED`; other → log `notes: closed tab not reopened ({kind:?})`, `NOT_REOPENED`), then insert and enter; `Close` → Task 9.
  - `fn leave(model, seen, tabs, dir) -> bool`: `wants_save` → `store::save` on the current file; failure: log `notes: not saved ({kind:?})`, `after_save`, message `SWITCH_NOT_SAVED`, `false`; then `tabs.refresh(current, name_of(text), read_only)`.
  - `fn enter(model, seen, tabs, index, dir)`: `select`, `*seen = Fingerprint::of`, `*model = opening_model(None, *seen, file, || store::load(dir, file))`, `refresh` read only.
  - `fn switch_to(model, seen, tabs, index, dir) -> Moved`: `leave` then `enter`.
  - `pub(super) fn remember(tabs: &Tabs, tab_read: Option<u8>, dir: &Path)`: `write_current` only when `Some(current_number) != tab_read`; failure logs `notes: last tab not remembered ({kind:?})`.
  - `impl OpenNotes { pub(super) fn tab_move(&mut self, m: TabMove, dir: &Path) }`: calls `switch::tab_move`; on `Entered`: `stop_paste()`, `dirty_since = None`, `fit_model()`.
- In `app.rs`: `NotesOutcome::Tabs(m)` → `open.tab_move(m, &paths::state_dir())`, then `notes_timer_sync()`, `notes_redraw()`. `notes_close`: after `take`, `remember` and `kept_after_close(.., o.tabs.current_number())`; `notes_fail` keeps the number and does not write `notes-tab` **(my call:** an error close keeps the earlier remembered tab; the kept number covers the text**)**. `notes_open` stays ≤ 84 lines.

- [ ] **Step 1: Write the failing tests** (`switch/tests.rs`, `TempPath`, dir 0700, fixtures `courses`, `todo`):
  - `the_pad_opens_on_the_remembered_tab`: `notes.txt = "courses"`, `notes-3.txt = "# todo"`, `notes-tab = "3\n"` → current number 3, model text `"# todo"`, tab 1 named `courses`, `tab_read == Some(3)`.
  - `a_bad_state_file_opens_tab_one`: `notes-tab` absent, `"x"`, `"0"`, `"5"` with no `notes-5.txt`, a symlink → current number 1.
  - `the_kept_tab_wins_over_the_state_file` (Review Focus 3): a `Kept { number: 3, .. }` with the fingerprint of `notes-3.txt`, state `1` → current 3, the kept text shown, `dirty`.
  - `a_kept_new_tab_comes_back` (Review Focus 3): `Kept { number: 4, seen: absent }`, no `notes-4.txt` → a tab 4 in the list, current, the kept text.
  - `a_switch_saves_then_loads`: edit tab 1 (`dirty`), `tab_move(Next)` → `notes.txt` holds the edit, model is tab 2's text, `Entered`.
  - `a_failed_save_refuses_the_switch`: dir made 0500 after open, edit, `Next` → `Stayed`, current unchanged, `save_failed`, message `SWITCH_NOT_SAVED`, text intact.
  - `leaving_a_read_only_tab_writes_nothing`: tab 2 a symlink: `Jump(2)` then `Jump(1)` → the link and its target untouched.
  - `a_tab_removed_while_open_loads_empty` (Review Focus 1): open with `notes-2.txt`, remove it on disk, `Next` → empty model, not read only; type and `leave` → `notes-2.txt` recreated with the new text.
  - `new_tab_needs_no_file`: `New` → current is a new number, no file written; nine tabs → `Stayed`, message `NINE_TABS`.
  - `an_empty_new_tab_leaves_no_file` (Review Focus 4): `New`, then `remember` and a fresh `open_tabs` → no `notes-2.txt`, current number 1.
  - `reopen_brings_the_closed_tab_back`: `notes-closed.txt = "todo"` → `Reopen` → a tab with that text, the slot gone; no slot → `Stayed`, `NO_CLOSED`; nine tabs → `NINE_TABS`.
  - `remember_writes_only_a_change`: `tab_read = Some(2)`, current 2 → no write (mtime unchanged, or the file absent stays absent); current 3 → `"3\n"`.
- [ ] **Step 2: Guardrails** (`guardrails_notes.rs`):
  - The glue lists of `the_notes_glue_never_logs_the_text` and `the_notes_glue_has_no_panicking_path` gain `features/notes/switch.rs`; the first's forbidden words gain `".name"`, `"name_of("`, `"first_bytes("`, `"tabs.list"`, `"Tab {"` **(my call:** identifiers, not the spec's bare `Tab`/`tabs`, which would forbid its own log word `notes: tabs not renumbered`**)**.
  - `nothing_of_the_tabs_is_resident_while_closed`: in `app.rs`, `struct NotesApp`'s body names exactly `open`, `timer`, `unsaved`; `struct Kept`'s exactly `text`, `seen`, `number`; `Tabs` appears in no production file but `tabs.rs`, `switch.rs`, `surface.rs`, `view.rs`.
  - `a_tab_switch_saves_before_it_loads`: in `switch.rs`, `fn switch_to(`'s body calls `leave(` before `enter(`; `fn leave(` holds `store::save(`, `fn enter(` holds `store::load(`.
- [ ] **Step 3:** `nix develop -c cargo test -q -p alpheus-daemon notes | tail`, `--test guardrails_notes --test guardrails --test ratchets` → FAIL.
- [ ] **Step 4:** Implement.
- [ ] **Step 5:** Run → PASS. Mutate: load before saving in `switch_to`; write `notes-tab` on every switch; ignore the kept number → red; restore.
- [ ] **Step 6:** Commit `feat(notes): tabs open on the last one and switch after a save`.

### Task 9: Closing a tab, setting it aside, renumbering

**Files:**
- Modify: `src/features/notes/switch.rs`, `switch/tests.rs`

**Interfaces:**
- Produces: `fn close_tab(model, seen, tabs, dir) -> Moved`: one tab and empty text → `Stayed`; `leave`-style save (refusal as a switch's); text not empty → `store::set_aside(dir, file)` (failure: log `notes: closed tab not kept ({kind:?})`, message `NOT_KEPT`, `Stayed`); one tab → a fresh empty model on the same number, `refresh(.., NEW_NAME, false)`, `Entered`; else `plan = close_plan`, `remove`, `store::renumber`, `renumbered` for each step done, on an error log `notes: tabs not renumbered ({kind:?})`, then `enter` the new current.

- [ ] **Step 1: Write the failing tests** (`switch/tests.rs`):
  - `close_sets_aside_and_renumbers`: `notes.txt = "a"`, `notes-2.txt = "b"`, `notes-3.txt = "c"`, close tab 1 → `notes-closed.txt = "a"`, `notes.txt = "b"`, `notes-2.txt = "c"`, no `notes-3.txt`; the model shows `"b"` (the tab that took its place).
  - `closing_the_last_tab_selects_the_new_last`: three tabs, close index 2 → current index 1.
  - `an_edited_tab_is_saved_before_it_is_set_aside`: edit then close → the slot holds the edit.
  - `the_only_tab_is_emptied_not_removed`: one tab `"a"` → slot `"a"`, one tab left, empty, number 1; again with empty text → `Stayed`, nothing written.
  - `a_refused_file_keeps_its_number`: `notes.txt`, `notes-2.txt` symlink, `notes-3.txt = "c"`; close tab 1 → `notes-2.txt` still the same link, `notes-3.txt` still `"c"`, no `notes.txt`.
  - `a_failed_rename_leaves_holes_and_loses_nothing`: `notes.txt = "a"`, `notes-2.txt = "b"`, `notes-3.txt = "c"`, opened; then `notes-3.txt` is replaced on disk by a symlink (the tab, listed before, is not read only); close tab 2 → `Entered`, slot `"b"`, the link still at `notes-3.txt` (the rename refused, the renumbering stopped), `notes.txt = "a"`, tab numbers `[1, 3]`.
  - `a_refused_slot_stops_the_close` (Review Focus 2): `notes-closed.txt` a symlink → `Stayed`, message `NOT_KEPT`, the tab and its file kept, the link untouched.
  - `renumber_skips_a_tab_without_a_file` (Review Focus 5): tabs 1 (`"a"`), 2 (`"b"`), then `New` (3, no file), back to tab 1, close it → tab numbers `[1, 2]`, files `notes.txt = "b"`, nothing else.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** `nix develop -c cargo test -q -p alpheus-daemon notes | tail` → PASS. Mutate: delete instead of `set_aside`; rename a read-only tab → red; restore.
- [ ] **Step 5:** Commit `feat(notes): a closed tab is set aside and the later ones renumbered`.

### Task 10: A click on a tab

**Files:**
- Modify: `src/features/notes/surface.rs` (`notes_pointer`), `tests/guardrails_notes.rs`

**Interfaces:**
- Consumes: Task 7's `view::tab_hit`, Task 8's `NotesOutcome::Tabs`.
- In `notes_pointer`'s left press: a cell on row 1 → `view::tab_hit(&open.model, &open.layout, &open.tabs, column)` → `NotesOutcome::Tabs(TabMove::Jump(index + 1))`, else `NotesOutcome::Nothing`; other rows as today through `view::hit` and `open.model.click(`. `notes_pointer` stays under 60 lines.

- [ ] **Step 1:** Extend `a_notes_click_starts_the_save_clock` (`guardrails_notes.rs`): `notes_pointer`'s body calls `view::tab_hit(` before `view::hit(`, and `open.model.click(` is still there.
- [ ] **Step 2:** Run `--test guardrails_notes` → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS; `--test ratchets`. Mutate: call `tab_hit` after `hit` → red; restore.
- [ ] **Step 5:** Commit `feat(notes): a click on a tab switches to it`.

### Task 11: The tabs on the harness's sway

**Files:**
- Create: `crates/alpheus-daemon/tests/headless_session/notes_tabs.rs` (header; uses `notes_daemon`, `notes_file`, `wait_for_text` made `pub(super)` in `notes.rs`)
- Modify: `crates/alpheus-daemon/tests/headless_session.rs` (`mod notes_tabs;`), `tests/headless_session/notes.rs` (the three helpers `pub(super)`)

wtype uploads its own keymap: its raw codes are not evdev positions, so Alt+digit cannot be pressed here; it is covered by Task 5's unit tests. Keys: `-M ctrl t -m ctrl`, `-M ctrl w -m ctrl`, `-M ctrl -M shift t -m shift -m ctrl`, `-M ctrl -k Tab -m ctrl`. Every test checks that no log line holds the typed fixtures (`qa`, `qb`, …).

- [ ] **Step 1: Write the tests** (`#[ignore = "headless sway and wtype (nix develop)"]`):
  - `notes_tabs_new_switch_and_reopen_on_last`: open, type `first qa`, Ctrl+T, type `second qb`, Esc → `notes.txt = "first qa"`, `notes-2.txt = "second qb"`, `notes-tab = "2\n"`; reopen, type ` more`, Esc → `notes-2.txt = "second qb more"`; reopen, Ctrl+Tab (wraps to tab 1), type `!`, Esc → `notes.txt = "first qa!"`, `notes-tab = "1\n"`.
  - `notes_tabs_close_asks_and_sets_aside`: `notes.txt = "one qc"`, `notes-2.txt = "two qd"`, `notes-tab = "2\n"` (0600, dir 0700); open, Ctrl+W, type `z`, Ctrl+W, Ctrl+W, Esc → `notes-closed.txt = "two qdz"`, no `notes-2.txt`, `notes.txt = "one qc"`, `notes-tab = "1\n"`; reopen, Ctrl+Shift+T, Esc → `notes-2.txt = "two qdz"`, no `notes-closed.txt`.
  - `notes_tabs_close_renumbers_files`: `notes.txt = "a qe"`, `notes-2.txt = "b qf"`, `notes-3.txt = "c qg"`; open (tab 1), Ctrl+W, Ctrl+W, Esc → `notes-closed.txt = "a qe"`, `notes.txt = "b qf"`, `notes-2.txt = "c qg"`, no `notes-3.txt`.
  - `notes_tabs_refused_file_stays_and_is_not_renamed`: `notes.txt = "a qh"`, `notes-2.txt` a symlink to a file outside the state dir, `notes-3.txt = "c qi"`; open, Ctrl+W, Ctrl+W, Ctrl+Tab, Ctrl+W, Ctrl+W, Esc → no `notes.txt`, `notes-2.txt` still that link (and its target's bytes unchanged), `notes-3.txt = "c qi"`; the log holds `notes: read only (` and no fixture.
  - `notes_tabs_failed_save_refuses_the_switch`: `notes.txt = "a"`, `notes-2.txt = "b"`, dir then 0500; open, type `x`, Ctrl+Tab, type `y`, Esc → log `notes: not saved (PermissionDenied)`; dir 0700; reopen, Esc → `notes.txt = "axy"`, `notes-2.txt = "b"`.
- [ ] **Step 2:** `nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session notes -- --include-ignored | tail` → PASS (the old notes tests included); afterwards `pgrep -u "$USER" -f 'sway|alpheus-demon|wtype'` shows nothing started by this run. Mutate: skip the save in `leave` → `notes_tabs_new_switch_and_reopen_on_last` red; restore.
- [ ] **Step 3:** Commit `test(notes): the tabs on the harness's sway`.

---

## Lot 5: measurements and docs

### Task 12: Measurements (its own agent, budget stated in its brief)

Heavy runs go to pc-simu in a remote worktree, never its main checkout: push `feat/notes-tabs` to the `pc-simu` remote (or `pc-simu-vpn`), `git worktree add ~/projets/alpheus/.worktrees/notes-tabs feat/notes-tabs` and `.worktrees/notes-tabs-base main`, each built in its own target directory. Before starting, read-only: who holds `/tmp/alpheus-memory.lock`, leftover `fake-*` or `sleep` processes, stale worktrees; report them, kill nothing not started by this agent. Every memory or headless run is `nice -n 19 flock -o /tmp/alpheus-memory.lock nix develop -c ...`. A failure that repeats only counts after three `--exact` reruns. Remove both remote worktrees at the end.

**Files:**
- Modify: `crates/alpheus-daemon/tests/memory/small_features.rs` (new `notes_tabs_pss_open_and_closed`), `docs/measurements.md` (a section "Notes tabs (2026-12-xx)" and the two table rows of the quick notepad)

- [ ] **Step 1:** Write `notes_tabs_pss_open_and_closed` beside `notes_pss_open_and_closed`: before the daemon starts, `notes.txt` and `notes-2.txt` … `notes-9.txt` of 2,000 characters each (0600, dir 0700) and `notes-tab = "9\n"`; then the same cycles, reads and bounds as the one-tab test (open ≤ closed + 1.5 MB PSS, closed again ≤ + 256 KB anonymous, pools back); it prints the `notes shown on … in N µs` figure of each open from `d.log()`.
- [ ] **Step 2:** Measure, three runs each, back to back against `main`, release:
  - `notes_pss_open_and_closed` (1 tab) and `notes_tabs_pss_open_and_closed` (9 tabs): open and closed again, against `main`'s one-tab figure; expected within the harness's spread;
  - `at_rest_no_wakeups_after_notes`: unchanged (0 and 0);
  - the open time with 9 tabs against 1 tab, on the X230t (mae@192.168.1.20, its own clone, test binary built there as in "X230t factor, first measure"; or the binaries built on pc-simu): budget no visible change, under 2 ms more;
  - the daemon's release binary size against `main`.
- [ ] **Step 3:** Record the table and the method in `docs/measurements.md`; commit `test(notes): the tabs' memory and open time, measured`.

### Task 13: Docs

**Files:**
- Modify: `docs/features/notes.md` (What it does; Using it: the keys table gains Ctrl+T, Ctrl+W, Ctrl+Shift+T, Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+Page Up/Down, Alt+1..9, the click; the files and `notes-tab`; Known limits: "One pad: no several notes" goes, nine tabs, no reorder or rename by hand, Alt+digit by key position; How it is built: `tabs.rs`, `switch.rs`; Rules it keeps: the new guardrails; What it costs: Task 12's figures), `docs/decisions.md` (two entries: "A closed tab is set aside, not deleted" and "Alt+digit reads the key's position"), `docs/ARCHITECTURE.md` (the Notes row's file list gains `tabs.rs` pure and `switch.rs` glue; the invariants line gains `nothing_of_the_tabs_is_resident_while_closed`), `CHANGELOG.md` (Unreleased, *Added*, with the measured cost), `README.md` line 90 only if a limit is listed there (today it is not: leave it), `crates/alpheus-daemon/src/state_file.rs` header (the notepad's renames)

- [ ] **Step 1:** Write the pages; `nix develop -c cargo test -q -p alpheus-daemon --test wiki | tail` → PASS.
- [ ] **Step 2:** The full set: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items`, `nix flake check` → green (on pc-simu).
- [ ] **Step 3:** Commit `docs(notes): tabs in the notepad`.

---

## Progress notes

Carried over from the review of Lots 1-2, for Lot 4:

- Task 9: closing tab 1 next to a read-only tab 2 (`[1, 2ro, 3]` close 0) leaves no tab 1 in memory. Decide: re-add an empty tab 1, or accept it and test it.
- Task 8: `opening_model` must drop a `Kept` whose number differs from the tab it opens, or the "ignore the kept number" mutation must really run.
- Task 8 or 9: the file-wide `#![allow(dead_code)]` in `store.rs` and `tabs.rs` is removed in Lot 4, not narrowed.

## Notes for the owner (not tasks)

- The real trial is his: Ctrl+Tab and Alt+digit under Mango on his AZERTY layout (a user bind on either would take it before the pad; Ctrl+Page Up/Down then works), and AltGr still typing `@` and `#`.
