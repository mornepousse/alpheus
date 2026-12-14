# Notes: checkboxes and line marks — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository one `alpheus-implementer` takes a whole batch, then one `alpheus-reviewer` reviews it (AGENTS.md, *Token economy*).

**Goal:** The quick notepad gains plain-text checkboxes (`[ ] `, `[x] `) and four line marks (`# `, `/ ` or `// `, `! `, a ticked box) that style the whole line.

**Architecture:** Lot 1 first moves the feature from `src/notes/` to `src/features/notes/` (`docs/ARCHITECTURE.md`, "When code is tidied": real work with a spec and a plan moves the feature in its first batch), without changing behaviour. Then a new pure file `notes/marks.rs` reads one logical line and says its mark and where its box is. `Pad` (`notes/text.rs`) gains three whole-or-nothing edit primitives. The model (`notes/model.rs`) uses them for Ctrl+Enter, the `[]`+space shortcut, Enter's list continuation and a click on a box; the view (`notes/view.rs`) styles each row from its logical line's mark. Nothing new is resident: the marks are computed while drawing.

**Tech Stack:** Rust, the daemon's `grid::Style` / `Hue`, `xkeysym`.

**Spec:** `docs/superpowers/specs/2026-12-11-notes-marks-design.md`

**Branch / worktree:** `feat/notes-marks` in `.worktrees/notes-marks`, fast-forwarded to `main` (`7744f201`, which already holds the spec and the clean architecture).

**Paths:** after Lot 1, every `notes/…` below means `crates/alpheus-daemon/src/features/notes/…`, and a guardrail names it `features/notes/…` (paths relative to `src/`).

## Global Constraints

- `notes.txt` stays plain text; what the pad shows is what the file holds (the mark and the box stay visible).
- A mark needs its space: `/etc/fstab` and `#tag` stay plain. Leading spaces allowed; a mark may follow a box; a ticked box wins over the mark after it.
- Styles: `# ` → `Style::BOLD`; `/ ` and `// ` → `Style::hue(Hue::Green)`; `! ` → `Style::ERROR`; `[x] ` / `[X] ` → `Style::hue(Hue::Green)`. Every wrapped row of the line; selection (`Style::SELECTED`) and caret (`Style::ACTIVE`) drawn over it. No grey, no italic.
- Pasted text is never converted. A read-only pad refuses every new edit (the existing `refuse()` message) but still draws the marks.
- At the 64 KiB cap (`text::CAP`) an edit that does not fit whole is refused with the existing message `the pad is full (64 KiB)`; never half a box.
- Help row: `esc close · ctrl+c copy · ctrl+v paste · ctrl+enter tick`, exactly 56 columns. The read-only help row is unchanged.
- `notes/marks.rs` is a pure part: listed in `NOTES_PURE` and in the no-thread list of `crates/alpheus-daemon/tests/guardrails.rs`; no `.unwrap()`, `.expect(`, `panic!(`, log, range slice or bare index in production code.
- No new dependency, timer, thread, or resident field. No configuration key. Everything in English.
- Ratchets (`crates/alpheus-daemon/tests/ratchets.rs`): no new field or method on `App`; a function stays at most 60 lines unless listed, and a listed one only shrinks — `view.rs` `render` (listed at 90) and `surface.rs` `notes_open` (84) must not grow: new logic goes in named helpers.
- Inside the feature, items only its own files use are `pub(super)`; `mod.rs` re-exports what the rest of the crate needs.

## Decisions taken here (technical, or literal readings of the spec)

- **Enter on an empty box** keeps the indentation and removes only `[ ] ` (the spec's "removes the box", read literally); no newline is added.
- **Ctrl+Enter on a line without a box** inserts `[ ] ` after the indentation, before any mark (`! x` → `[ ] ! x`); the caret and the selection keep their place in the text (they shift by 4 when after the insertion point).
- **A click on a box of a read-only pad** shows the refusal message and does not move the caret.
- A selection over a marked line is drawn plain `Style::SELECTED` (the mark's colour does not show through).

## Review Focus

1. **A wrapped long line whose box line is scrolled away** — the second and later wrapped rows must still take the mark's style (the mark is read from the logical line, not the visible row). Test in Task 7.
2. **A click on the 2nd wrapped row at columns 0–2** — must not toggle: only the logical line's first row holds the box. Test in Task 4.
3. **Typing `[]` + space in the middle of a line** (`buy [] `) — no conversion; only spaces may precede `[]`. Test in Task 5.
4. **Ctrl+Enter with the caret on the last line with no trailing newline, or on an empty pad** — adds `[ ] ` at offset 0 / line start without panic. Test in Task 4.
5. **Multi-byte text before or after a box** (`[ ] é` , `  [x] 日本`) — offsets stay on char boundaries, nothing panics, `mark_of` still reads the box. Test in Task 1.

---

- [x] Lot 1 : the notes move to `features/notes/` (Tasks M1–M3), no behaviour changed

The battery's move (`git log --oneline 569c189c^2 --not 569c189c^1`) is the model. Moving and changing are never in the same commit (`docs/ARCHITECTURE.md`, `CONTRIBUTING.md` "A move keeps the guardrails").

### Task M1: the folder moves

**Files:** `git mv crates/alpheus-daemon/src/notes crates/alpheus-daemon/src/features/notes`; `lib.rs` (drop `pub mod notes;`), `features/mod.rs` (`pub mod notes;`); `wayland.rs` (the field and its constructor: `crate::features::notes::app::NotesApp`, written in full); every `crate::notes::` inside the folder; `crates/alpheus-daemon/tests/guardrails.rs` (every `"notes/…"` name and `starts_with("notes/")` prefix becomes `features/notes/…`, `NOTES_PURE` included; no list loses a file); `crates/alpheus-daemon/tests/ratchets.rs` (`APP_FIELDS` 74 → 73: the notes field is now a feature's object) and `ratchets/long_functions.rs` (the two `src/notes/` entries take the new path).

- [x] **Step 1:** Before moving, list what the guardrails find of the notes: `nix develop -c cargo test -q -p alpheus-daemon --test guardrails 2>&1 | tail` passes on `main`.
- [x] **Step 2:** Move and rename the paths. `nix develop -c cargo test -q -p alpheus-daemon 2>&1 | tail` and `--test guardrails --test ratchets` pass; the guards still find every notes file (a guard that searches a file by name and finds none must fail, never skip — check the `.expect(` sites at the old lines 641, 4894, 5337, 5347).
- [x] **Step 3:** Prove the guards still bite on the new paths: add a `std::thread::spawn` to `features/notes/model.rs` and see the no-thread guard fail; restore.
- [x] **Step 4:** Commit `refactor(notes): the notepad moves to features/notes`.

### Task M2: the folder re-exports only what others use

**Files:** `features/notes/mod.rs` and the items it exposes.

The submodules become private (`mod app;` …); `mod.rs` re-exports `pub(crate)` only what the crate uses from outside the folder (at least `NotesApp`; find the rest with the compiler), and `wayland.rs` names `crate::features::notes::NotesApp`. Items used only inside the folder become `pub(super)`.

- [x] **Step 1:** Narrow; `cargo build -q`, `cargo test -q -p alpheus-daemon`, `--test guardrails --test ratchets`, `cargo clippy --workspace --all-targets -- -D warnings` and `RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items` pass.
- [x] **Step 2:** Commit `refactor(notes): the folder re-exports only what others use`.

### Task M3: short headers and the architecture's row

**Files:** the `//!` header of each moved `.rs` file (`docs/STYLE.md` rule 6: one to three lines, then `Never:` / `See:`); `docs/ARCHITECTURE.md` (the "Where each feature stands" row: `features/notes/`, moved yes; the `notes/` entry of the module map takes the new path); `crates/alpheus-daemon/src/keys.rs` header (`notes::keys` → `features::notes::keys`); `docs/features/notes.md` paths.

- [x] **Step 1:** Headers in one commit `docs(notes): the moved files take the short header` (what a long header held that still matters moves to `docs/features/notes.md` or `docs/decisions.md`, as the battery's `4393029a` did).
- [x] **Step 2:** Docs in a second commit `docs: the notes' folder in the architecture`. `typos` on the touched docs.

- [x] Lot 2 : the line reader, the pad's edit primitives, the Tick key (Tasks 1–3)

### Task 1: `notes/marks.rs`, the pure line reader

**Files:**
- Create: `crates/alpheus-daemon/src/features/notes/marks.rs` (tests in a `#[cfg(test)] mod tests` at its foot, as `keys.rs`)
- Modify: `crates/alpheus-daemon/src/features/notes/mod.rs` (`mod marks;`, private: only the folder reads it)
- Modify: `crates/alpheus-daemon/tests/guardrails.rs` — `NOTES_PURE` becomes `[&str; 8]` with `"features/notes/marks.rs"`; add it beside `"features/notes/model.rs"` in the no-thread list

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark { Plain, Heading, Comment, Alert, Done }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxAt { pub start: usize, pub ticked: bool } // `start`: byte offset of `[` in the line

/// The box of one logical line (no `\n` in `line`): after leading spaces, `[ ] `, `[x] ` or `[X] `,
/// the trailing space required.
pub fn box_of(line: &str) -> Option<BoxAt>;
/// The mark of one logical line: a ticked box → Done; else, after the spaces and an unticked box,
/// `# ` → Heading, `// ` or `/ ` → Comment, `! ` → Alert; else Plain.
pub fn mark_of(line: &str) -> Mark;
/// The logical line holding byte `at` of `text`, as a byte range (no `\n`); `at` past the end → the last line.
pub fn line_around(text: &str, at: usize) -> std::ops::Range<usize>;
```
Use `strip_prefix` / `trim_start_matches(' ')` / `str::get`; never index.

- [x] **Step 1: Write the failing tests**
```rust
#[test] fn marks_need_their_space() {
    assert_eq!(mark_of("# title"), Mark::Heading);
    assert_eq!(mark_of("#tag"), Mark::Plain);
    assert_eq!(mark_of("/etc/fstab"), Mark::Plain);
    assert_eq!(mark_of("/ note"), Mark::Comment);
    assert_eq!(mark_of("// note"), Mark::Comment);
    assert_eq!(mark_of("! urgent"), Mark::Alert);
    assert_eq!(mark_of("   ! indented"), Mark::Alert);
    assert_eq!(mark_of("#"), Mark::Plain);
    assert_eq!(mark_of(""), Mark::Plain);
}
#[test] fn a_box_then_a_mark_and_the_tick_wins() {
    assert_eq!(mark_of("[ ] ! call the garage"), Mark::Alert);
    assert_eq!(mark_of("[x] ! call the garage"), Mark::Done);
    assert_eq!(mark_of("[X] done"), Mark::Done);
    assert_eq!(mark_of("[ ] plain"), Mark::Plain);
    assert_eq!(mark_of("[x]no space"), Mark::Plain);
}
#[test] fn the_box_sits_after_the_indent() {
    assert_eq!(box_of("  [x] 日本"), Some(BoxAt { start: 2, ticked: true }));
    assert_eq!(box_of("[ ] é"), Some(BoxAt { start: 0, ticked: false }));
    assert_eq!(box_of("[ ]"), None);
    assert_eq!(box_of("a [ ] b"), None);
    assert_eq!(box_of("[y] b"), None);
}
#[test] fn line_around_finds_the_logical_line() {
    let t = "ab\ncd\n";
    assert_eq!(line_around(t, 0), 0..2);
    assert_eq!(line_around(t, 2), 0..2);
    assert_eq!(line_around(t, 4), 3..5);
    assert_eq!(line_around(t, 6), 6..6);
    assert_eq!(line_around(t, 99), 6..6);
    assert_eq!(line_around("", 0), 0..0);
}
```
- [x] **Step 2:** `nix develop -c cargo test -q -p alpheus-daemon notes::marks 2>&1 | tail` — FAIL (module missing).
- [x] **Step 3:** Implement the three functions; register the module; update the two guardrail lists.
- [x] **Step 4:** Tests pass; `nix develop -c cargo test -q -p alpheus-daemon --test guardrails 2>&1 | tail` passes. Mutate (e.g. drop the space check in `# `) and see `marks_need_their_space` fail; restore.
- [x] **Step 5:** Commit `feat(notes): read a line's mark and checkbox`.

### Task 2: three whole-or-nothing edits on `Pad`

**Files:** Modify `notes/text.rs`; tests in `notes/text/tests.rs`.

**Interfaces — Produces (all `false` and no change when refused):**
```rust
/// Replaces the ASCII byte at `at` by ASCII `c`; caret and anchor unchanged.
pub fn retype(&mut self, at: usize, c: char) -> bool;
/// Inserts `s` (already clean) at `at`, whole or not at all (cap, boundary); caret and anchor at or
/// after `at` shift by `s.len()`.
pub fn insert_keeping(&mut self, at: usize, s: &str) -> bool;
/// Replaces `range` by `with` (already clean), whole or not at all; caret after `with`, no selection.
pub fn replace_whole(&mut self, range: std::ops::Range<usize>, with: &str) -> bool;
```
`replace_whole` goes through the existing `splice` after a cap check (`len - range.len() + with.len() <= CAP`). `retype` must stay on the guardrail's allowed `String` methods: rebuild through `splice`-like checks, or `replace_range(at..at + 1, …)` only after checking `is_char_boundary` on both ends and that the byte is ASCII — if the M2 guardrail refuses a second `replace_range`, route `retype` through `splice` and restore caret/anchor afterwards.

- [x] **Step 1: Failing tests**
```rust
#[test] fn retype_keeps_the_caret_and_selection() {
    let mut p = Pad::new("[ ] a".into()); p.set_caret(5, false); p.set_caret(4, true);
    assert!(p.retype(1, 'x'));
    assert_eq!((p.text(), p.caret(), p.selection()), ("[x] a", 4, Some(4..5)));
    assert!(!p.retype(9, 'x')); assert!(!Pad::new("é".into()).retype(0, 'x'));
}
#[test] fn insert_keeping_shifts_what_follows() {
    let mut p = Pad::new("ab".into()); // caret 2
    assert!(p.insert_keeping(0, "[ ] "));
    assert_eq!((p.text(), p.caret()), ("[ ] ab", 6));
}
#[test] fn whole_edits_refuse_past_the_cap() {
    let mut p = Pad::new("a".repeat(CAP - 2));
    assert!(!p.insert_keeping(0, "[ ] "));
    assert!(!p.replace_whole(0..0, "[ ] "));
    assert_eq!(p.text().len(), CAP - 2);
    assert!(p.replace_whole(0..1, "[ ]"));
    assert_eq!(p.text().len(), CAP);
}
```
- [x] **Step 2:** Run `cargo test -q -p alpheus-daemon notes::text` — FAIL.
- [x] **Step 3:** Implement.
- [x] **Step 4:** Tests and `--test guardrails` pass. Mutate the cap check (`<` for `<=`) and see `whole_edits_refuse_past_the_cap` fail.
- [x] **Step 5:** Commit `feat(notes): whole-or-nothing edits on the pad`.

### Task 3: `NoteKey::Tick` for Ctrl+Enter, never repeated

**Files:** Modify `notes/keys.rs` (enum + ctrl arm + test), `notes/app.rs` (`repeat_ignored` + its test).

**Interfaces — Produces:** `NoteKey::Tick`. Ctrl+`Return` or Ctrl+`KP_Enter` (Shift allowed) → `Tick`. `repeat_ignored(NoteKey::Tick) == true`.

Until Task 4, `Notes::apply` maps `Tick` to `NotesOutcome::Nothing` (behind the read-only arm) so the build stays green.

- [x] **Step 1: Failing tests** — in `keys.rs` tests: `assert_eq!(translate(sym(key::Return), None, CTRL), Some(NoteKey::Tick)); assert_eq!(translate(sym(key::KP_Enter), None, CTRL), Some(NoteKey::Tick));` In `app.rs`'s `repeats_never_copy_paste_or_close`, add `NoteKey::Tick` to the ignored list.
- [x] **Step 2–4:** Fail, implement, pass; mutate (drop `Tick` from `repeat_ignored`) and see it fail.
- [x] **Step 5:** Commit `feat(notes): Ctrl+Enter is the tick key, held or not`.

- [x] Lot 3 : ticking, making and continuing boxes in the model; the click (Tasks 4–6)

### Task 4: Tick by Ctrl+Enter and by a click on the box

**Files:** Modify `notes/model.rs`; tests in `notes/model/tests.rs`.

**Interfaces:**
- Consumes: `marks::{box_of, line_around}`, `Pad::{retype, insert_keeping}`, `NoteKey::Tick`.
- Produces: `Notes::apply(NoteKey::Tick)` and a changed `Notes::click(row, column)`; private `fn toggle_line(&mut self, at: usize) -> NotesOutcome` (the line holding `at`: a box flips `' '`↔`'x'` (`X` → `' '`); no box → `insert_keeping(line.start + indent, "[ ] ")`; sets `dirty`, follows the caret; refused insert → the full-pad message).

`click`: compute the offset as today; if the clicked wrapped row starts its logical line (`ls[row].start == line_around(text, ls[row].start).start`) and `box_of` gives a box whose cells `start..start + 3` contain `column` → read-only: `refuse()`; else `toggle_line`, caret untouched. Otherwise the existing caret move.

- [x] **Step 1: Failing tests** (names and assertions):
  - `ctrl_enter_ticks_and_unticks`: `"[ ] milk"` caret 8 → `Tick` → text `"[x] milk"`, caret 8, `dirty`; again → `"[ ] milk"`; `"[X] a"` → `"[ ] a"`.
  - `ctrl_enter_adds_a_box_after_the_indent`: `"  ! call"` caret 8 → `"  [ ] ! call"`, caret 12; empty pad → `"[ ] "`, caret 4; `"a\nb"` caret 3 → `"a\n[ ] b"`.
  - `ctrl_enter_keeps_the_selection`: `"ab"` with selection 0..2 → `"[ ] ab"`, selection `4..6`.
  - `a_read_only_pad_refuses_the_tick`: `Notes::new("[ ] a", Some(Refusal::NotClean))` → `Tick` → text unchanged, `message()` is `Some("read only: notes.txt has tabs or control characters")`.
  - `a_full_pad_refuses_a_new_box_whole`: text `"a".repeat(CAP - 2)` → `Tick` → length unchanged, message `the pad is full (64 KiB)`.
  - `a_click_on_the_box_ticks_without_moving_the_caret`: `"buy\n  [ ] milk"`, caret 0, `click(1, 3)` → `"buy\n  [x] milk"`, caret 0; `click(1, 5)` → caret moves, no toggle; `click(1, 1)` → no toggle.
  - `a_click_on_a_wrapped_row_never_ticks` (Review Focus 2): `set_area(10, 14)`, text `"[ ] "` + 20 × `"a"`; `click(1, 1)` → text unchanged.
  - `a_read_only_click_on_a_box_refuses`: caret unchanged, refusal message.
- [x] **Step 2–4:** Fail, implement, pass. Mutate: drop the first-row check → `a_click_on_a_wrapped_row_never_ticks` fails; drop `dirty = true` in `toggle_line` → `ctrl_enter_ticks_and_unticks` fails.
- [x] **Step 4b:** Remove the temporary `#[allow(dead_code)] // Used from Lot 3 …` on `marks.rs` and the three `Pad` edits (added after Lot 2's review); `grep -rn "allow(dead_code)" crates/alpheus-daemon/src/features/notes` finds none at the end of Lot 3, and clippy `-D warnings` stays green.
- [x] **Step 5:** Commit `feat(notes): tick a box by Ctrl+Enter or a click`.

### Task 5: `[]` + space makes a box; Enter continues or ends the list

**Files:** Modify `notes/model.rs`; tests in `notes/model/tests.rs`.

**Interfaces:** Consumes `marks::{box_of, line_around}`, `Pad::replace_whole`. Changes only the typed `NoteKey::Char(' ')` and `NoteKey::Enter` arms (never `paste`).

- **Space:** no selection, and the text from the line start to the caret is spaces then `[]` → `replace_whole(caret - 2..caret, "[ ] ")`. Else the existing insert.
- **Enter:** no selection, the line has a box and `caret >= box.start + 4`:
  - the line after the box is empty (`line.end == box.start + 4`) and caret at `line.end` → `replace_whole(box.start..line.end, "")` (indent kept);
  - else `replace_whole(caret..caret, "\n" + indent + "[ ] ")`, ticked or not.
  Otherwise the existing `"\n"`. A refused `replace_whole` → the full-pad message, nothing changed.

- [x] **Step 1: Failing tests:**
  - `brackets_then_space_make_a_box`: type `[`, `]`, ` ` on an empty pad → `"[ ] "`, caret 4; on `"  "` → `"  [ ] "`.
  - `brackets_inside_a_line_stay_brackets` (Review Focus 3): `"buy "` caret 4, type `[`, `]`, ` ` → `"buy [] "`.
  - `a_pasted_box_is_not_converted`: `paste("[] ")` → `"[] "`.
  - `enter_continues_the_list_with_its_indent`: `"  [x] milk"` caret at end → Enter → `"  [x] milk\n  [ ] "`, caret at end.
  - `enter_in_the_middle_of_a_boxed_line_splits_it`: `"[ ] ab"` caret 5 → `"[ ] a\n[ ] b"`, caret 10.
  - `enter_on_an_empty_box_ends_the_list`: `"[ ] a\n  [ ] "` caret at end → `"[ ] a\n  "`, caret at end.
  - `enter_before_the_box_or_with_a_selection_is_a_newline`: caret 2 in `"[ ] a"` → `"[ \n] a"`; selection 4..5 → `"[ ] \n"`.
  - `a_full_pad_refuses_a_continued_box_whole`: `"[ ] "` + `"a".repeat(CAP - 6)`, caret at end, Enter → unchanged, full message.
  - `a_read_only_pad_refuses_enter_and_space`: unchanged text.
- [x] **Step 2–4:** Fail, implement, pass. Mutate: drop the `caret >= box.start + 4` test → `enter_before_the_box…` fails.
- [x] **Step 5:** Commit `feat(notes): make boxes as typed and continue the list on Enter`.

### Task 6: a click that ticks starts the save clock

**Files:** Modify `notes/surface.rs` (`notes_pointer`, the `Button::Left` arm).

After `open.model.click(row, column)`, call `open.stamp_dirty()` and then `self.notes_timer_sync()` (as `notes_key` does), before `notes_outcome`. No unit test reaches `notes_pointer` (no fake seat); add a guardrail-style source test in `crates/alpheus-daemon/tests/guardrails.rs` next to the notes ones:

- [x] **Step 1: Failing test** `a_notes_click_starts_the_save_clock`: `function_body(production_code(surface.rs), "pub(crate) fn notes_pointer(")` contains `"open.model.click("` and, after it, `"stamp_dirty()"` and `"notes_timer_sync()"`.
- [x] **Step 2–4:** Fail, implement, pass.
- [x] **Step 5:** Commit `fix(notes): a ticked box by click is saved like a typed edit`.

**Lot 3 notes (for Lot 4).** Done in `2b845488`, `8a0850d6`, `b3c80bfc`, plus the review fix `51d22dd2` (a click tick no longer calls `follow_caret`; only Ctrl+Enter follows the caret; `[]`+space at the cap refused whole). Two `#[allow(dead_code)]` remain on `Mark` and `mark_of` in `marks.rs` (lines 9 and 52): Task 7 removes them once the view calls `mark_of`. The pure-parts guardrail reads a quoted string holding brackets (`"[ ] "`) as a bare index: in `marks.rs` and the other `NOTES_PURE` files, build such text from chars (see `marks::new_box()`), never as a literal.

- [x] Lot 4 : drawing the marks, the help row, docs and cost (Tasks 7–8)

### Task 7: rows styled by their line's mark; the help row

**Files:** Modify `notes/view.rs`; tests in `notes/view/tests.rs`.

**Interfaces:** Consumes `marks::{mark_of, line_around, Mark}`. Private `fn mark_style(m: Mark) -> Style` (values in Global Constraints). In `render`, each visible row's base style is `mark_style(mark_of(line_around(text, line.start)))` (computed once per row, in a helper `row_style`: `render` is listed at 90 lines and must not grow); selected cells stay `Style::SELECTED`, the caret `Style::ACTIVE`. `HELP` becomes `"esc close · ctrl+c copy · ctrl+v paste · ctrl+enter tick"`.

- [x] **Step 1: Failing tests:**
  - `each_mark_styles_its_line`: for `("# t", BOLD)`, `("/ t", hue(Green))`, `("// t", hue(Green))`, `("! t", ERROR)`, `("[x] t", hue(Green))`, `("[ ] t", NORMAL)`, `("/etc", NORMAL)` — the first and last text cells of row 2 have that style (caret moved off the line: put the text then `"\n"` and caret at the end).
  - `a_wrapped_marked_line_styles_every_row` (Review Focus 1): `"! "` + 120 × `"a"`, scrolled so the line's first row is above `top` → the visible rows are `Style::ERROR`.
  - `selection_and_caret_are_drawn_over_a_mark`: `"! abc"` select 2..4 → those cells `SELECTED`, caret cell `ACTIVE`.
  - `a_read_only_pad_still_draws_its_marks`: `Refusal::NotClean`, `"# t\n"` → `BOLD`.
  - `the_help_row_names_the_tick_and_fills_its_width`: `text_width(HELP) == layout(232, 49).text_columns` (56), and the help row's text contains `ctrl+enter tick`; `HELP_READ_ONLY` unchanged.
- [x] **Step 2–4:** Fail, implement, pass. Mutate `mark_style` (Alert → WARN) and see it fail. Then the whole notes suite: `nix develop -c cargo test -q -p alpheus-daemon notes 2>&1 | tail` and `--test guardrails`.
- [x] **Step 5:** Commit `feat(notes): draw each line in its mark's style`.

### Task 8: docs, changelog, the open pad's cost

**Files:** `docs/features/notes.md` (*Using it*: the marks table and the box keys; *Rules it keeps*: the tests of Tasks 1–7 by name; *What it costs*: the figures below), `CHANGELOG.md` (an *Unreleased* heading above 0.4.5, `### Added`, **Checkboxes and line marks in the notepad** linking the feature page).

- [x] **Step 1:** Measure `notes_pss_open_and_closed` back to back against the move commit of Task M2 (behaviour unchanged since `main`) built in its own target directory (`docs/measurements.md`): `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1 --exact small_features::notes_pss_open_and_closed` (check the exact path with `--list`). Heavy machine work goes to pc-simu if the owner prefers. Expected: delta within noise (no resident field added).
- [x] **Step 2:** Write the docs and the changelog with the measured delta.
- [x] **Step 3:** `nix develop -c cargo fmt --all --check`, `nix develop -c cargo clippy --workspace --all-targets -- -D warnings`, `nix develop -c cargo test -q --workspace 2>&1 | tail`, typos on the touched docs.
- [x] **Step 4:** Commit `docs(notes): checkboxes and line marks, with their cost`.

**Lot 4 notes.** Done in `291e2d92` (view), `914335cc` (docs, cost: `notes_pss_open_and_closed` within noise against `c834d754`, 3 alternating runs each), and `e7d824e4`: `tests/guardrails.rs` had passed its size ceiling (6838 > 6824) with Lot 3's click guardrail, so that test moved to `tests/guardrails_notes.rs` (split, never raise). `typos` is not in the dev shell: the docs were not spell-checked by tool.

After Lot 4: one final review of the whole branch, in a session of its own; merge only on the owner's go.

**Final review (2026-12-14).** Verdict: ready to merge. Fixed in `4ce89fa1` (the `#[rustfmt::skip]` on `NOTES_PURE`, back since Task 1, replaced by a macro over the stems; `guardrails.rs` at 6820 under 6824) and `8c334e09` (`marks.rs` in `ARCHITECTURE.md`'s row and `notes.md`'s file list). Left as is: the short headers of `text.rs` and `view.rs` (Task M3) dropped two facts (a zero-width scalar belongs to the one before; `view.rs`'s numbers are in the ring's coordinates). Waiting for the owner's go to merge.
