# UX pass R5: dim Tools rows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a Tools row that cannot run shows dim with its reason, and Enter leads where it is turned on.

**Architecture:** the catalog's yes/no `shown` becomes a three-way availability; a dim entry carries a
`Blocked` reason, and the nav, the views and the history read it. Nothing new is probed.

**Tech Stack:** Rust, the daemon's launcher feature (`features/launcher/tools/`).

**Spec:** `docs/superpowers/specs/2026-12-19-ux-tools-dim-design.md`

## Global Constraints

- Words, verbatim: `off · [captures] <key>`, `needs <program>`, `set up in Voice`,
  `set a folder · Settings`, `off · Settings`, `no clipboard protocol`,
  `the clipboard history is off · Settings`; the new row `Settings`, "Open the control center's Settings tab", id `tab.settings`.
- `<program>` is the file name of the key's first word (`/nix/store/x/bin/tesseract` → `tesseract`).
- No log line carries a reason or a program name.
- Ratchets: `APP_METHODS` stays 530; files under 800 lines (tests 1500); no function over 60 lines unlisted.

## Review Focus

- A capture key whose program is an absolute path that exists: ready, not dim.
- `[tools] hide` naming a dim row: hidden, not dim.
- A dim row reached through Mod+Space's search: Enter says or opens, never runs the capture.
- A letter in `[tools] keys` for a dim row: the letter goes to no one and is not counted lost.
- Recent holding a now-dim row: skipped.

---

### Task 1: the catalog knows why

**Files:** `features/launcher/tools/catalog.rs`, `tools/app.rs`, `tools/panel.rs` (`recent_entries`),
tests in `tools/catalog/tests.rs`.

- `pub enum Blocked { Off(&'static str), Missing(String), Voice, Folder, ClipboardOff, NoProtocol }`
  with `fn reason(&self) -> Cow<'static, str>` (the words above) and `fn tab(&self) -> Option<&'static str>`
  (`tab.voice` for Voice, `tab.settings` for Folder and ClipboardOff, else None).
- `pub enum Program { Ready, Unset, Missing(String) }`; `Context.annotate/ocr/record: Program`;
  `Context.clipboard: Result<(), Blocked>` (Context drops `Copy`).
- `pub enum Availability { Shown, Dim(Blocked), Hidden }`, `pub fn availability(b, c) -> Availability`;
  `shown(b, c)` stays as `availability == Shown`.
- `Entry.blocked: Option<Blocked>`; a dim entry: description = reason, choices None, ask None,
  confirm false, has_state false, wants no letter. `recent_entries` skips blocked entries.
- BUILTINS gains `tab.settings` after `tab.voice`.
- Tests: each row of the spec's table gives its reason; hide wins; letter not claimed nor lost;
  recent skips; absolute program path ready.

### Task 2: Enter, the drawing

**Files:** `tools/nav/steps.rs`, `tools/nav/mod.rs`, `model/tools.rs`, `view/panel/tools.rs`.

- `ToolsState::enter` on a blocked entry: with a tab → `Step::Run(ToolAction::Builtin { index of that
  tab in BUILTINS, choice: None, text: None })`; without → new `Step::Say(String)`, which
  `tools_activate` (and the quick path) turns into `show_message` + `Outcome::Redraw`.
- Plain rows: `entry_row` and `build_flat` give a blocked entry `Trail::Category(reason)`.
- Panel: a blocked entry's name in `Style::MUTED`; its card's actions: `Open ⏎` with a tab, none without.
- Tests: in `tools/nav/tests.rs` (Enter → Say / Run tab.voice), the panel view test (muted name, reason).

### Task 3: the `"` prefix, the docs

**Files:** `model.rs` (a `clipboard_off: Option<&'static str>` the open sets), `view/panel/launcher.rs`
(`empty`), `host.rs`; docs `tools-menu.md`, `decisions.md`, `captures.md`, `voice.md`, `wallpaper.md`,
`clipboard.md`, `CHANGELOG.md`.

- `empty()`: query trimmed `"` in Mode::All, clipboard not claimed → the off words.
- Tests: the launcher view test for `"` alone with the history off.
