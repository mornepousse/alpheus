# Several notes in one pad: tabs in the notepad — design

Date: 2026-12-15. Status: draft for the owner. Source: the third round of
`docs/superpowers/notes/2026-12-06-feature-leads.md` (the owner's decisions) and the pad as built
(`docs/features/notes.md`, `crates/alpheus-daemon/src/features/notes/`). Choices the owner did not
state are marked **(my call)**.

## Intent

The pad holds one note. People keep a shopping list, a todo and a scratch paste apart, and today
they mix them in one file or open an editor. The owner wants several notes in the same pad, reached
with the keys a browser uses, and the pad reopening on the note last used, with no cost while the
pad is closed.

## Owner's decisions (2026-12-15, not reopened)

- A tab is named by the start of its first line; `new` when it is empty.
- Browser keys: Ctrl+T new tab, Ctrl+W close (a confirmation when the tab is not empty), Ctrl+Tab
  and Ctrl+Shift+Tab next and previous, Alt+1 to Alt+9 jump; a click on a tab selects it.
- Nine tabs at most.
- `notes.txt` stays tab 1; new tabs are plain files beside it (`notes-2.txt`, ...).
- The tab last open is kept in a small state file and the pad reopens on it.

## Goals

1. Up to nine notes, each a plain file in `$XDG_STATE_HOME/alpheus/`, with the guarantees the one
   note has today (64 KiB cap, owner only, atomic writes, read-only on a file it cannot take over,
   a failed save never loses text).
2. The pad opens on the tab last open.
3. Someone who never presses Ctrl+T sees no change and pays nothing.

## Non-goals

- Reordering tabs, renaming a tab by hand, pinning, colours per tab.
- Search across notes, a list of notes outside the pad, a launcher prefix for notes.
- Several pads at once, or one pad per output.
- Undo (still none), and a reopened-tabs history beyond one closed tab (see "Close").

## Anti-goals

- Any resident cost while the pad is closed: no tab list, no names, no state kept in memory.
- Reading the other notes whole at open: only a bounded start of each.
- A tab name, a note's text or a file's content in a log line.
- A new timer, thread, polling or dependency.
- A loosened guardrail.

## Prior art (looked at)

- **Sublime Text** names an untitled buffer after its first line (`set_unsaved_view_name.py`, plain
  text only; a `#` first line once broke it in Markdown) and keeps unsaved tabs across restarts by
  "hot exit" in one session file
  ([forum](https://forum.sublimetext.com/t/unsaved-tabname-bug/19428),
  [forum](https://forum.sublimetext.com/t/st3-bug-markdown-error-in-first-line-breaks-title/10874),
  [forum](https://forum.sublimetext.com/t/workspace-is-not-saved-when-exiting-sublime-text-hot-exit-quirk/59074)).
  Taken: the name from the first line, a leading mark skipped (the `#` lesson).
- **Windows 11 Notepad** has tabs, saves the session without dialogs, reopens tabs and unsaved
  edits, and asks per tab only when a tab is closed
  ([thurrott.com](https://www.thurrott.com/windows/windows-11/288011/notepad-and-snipping-tool-are-getting-new-features),
  [maketecheasier.com](https://maketecheasier.com/windows-notepad-tabs-guide)). Taken: no dialog
  on closing the pad, a question only on closing a tab.
- **gnome-text-editor** keeps unsaved drafts in its own data directory and restores the session;
  **Kate** restores a named session; **Obsidian** keeps the last active file in `workspace.json`.
  Taken: one small state file naming the last tab, nothing more (no window geometry, no caret).
- **gedit / Xfce Mousepad** jump with Alt+1..9 and switch with Ctrl+Page Up/Down (as Firefox and
  Chromium do besides Ctrl+Tab). Taken: Ctrl+Page Up/Down as the fallback when the compositor
  grabs Ctrl+Tab.
- **Firefox / Chromium**: Ctrl+W closes, Ctrl+Shift+T reopens the last closed tab, Alt+digit (Ctrl
  on some platforms) jumps, Alt+9 is "the last tab" in Chromium. Taken: one closed tab kept aside,
  so a mistaken confirmation is recoverable.
- **Google Keep, Apple Notes**: a note's title is its first line. Same rule as the owner's.
- `alpheus` itself: the power menu reads a digit by key position (`power::position_digit`, evdev
  `KEY_1..KEY_9`) so AZERTY's top row works without Shift. Reused for Alt+digit.

## Behaviour

### The tab row (my call: in the title row, the text keeps its 14 rows)

The title row today holds `Notes` on the left and the status word (`saved`, `not saved`, `edited`,
`read only`) flush right. With tabs, the left part holds the tabs and the status word stays right.
The text area loses no row **(my call:** 3 rows on a small output cannot spare one, and the title
row is mostly empty**)**.

- A tab is drawn as its position digit, a space and its name: `1 courses  2 todo  3 new`, two
  blanks between tabs. The current tab is drawn `BOLD_ACCENT` (today's title style), the others
  `MUTED`; a read-only tab's name in `WARN`.
- Room: from column 2 to the status word minus one blank (46 cells in the 60-column box with the
  longest status). Fitting, in order, stopping at the first that fits **(my call)**:
  1. every name up to 12 cells (truncated with `…`, by `grid::truncate`);
  2. the current tab's name up to 12 cells, every other tab its digit and a name cut to the same
     width, shrinking together down to 3 cells;
  3. the current tab's name, every other tab its digit only (9 tabs: 12 + 2 + 8 × 3 = 38 cells);
  4. the narrow box only (24 columns): `3/7 courses`, the position, the count and the current
     name; clicks on it do nothing, keys still work.
- One tab only: the row shows `Notes` as today **(question for the owner, recommendation below)**.

### The name of a tab (owner's rule, details my call)

The start of the note's first non-blank line, leading spaces and one leading mark or box
(`# `, `// `, `/ `, `! `, `[ ] `, `[x] `, `[X] `) skipped, cut at 12 cells; `new` when there is
none. **Why skip the mark:** `# Courses` reads `Courses`, and Sublime's `#` bug shows a bare mark
is a bad name. **Why first non-blank:** a note starting with an empty line would otherwise show
`new` over text, which misleads. The current tab's name is computed from the buffer at each paint
(one line scan, nothing stored); the other tabs' names are read once at open (below).

### Files (my calls on gaps and renumbering)

- Tab files: `notes.txt` (tab 1), `notes-2.txt` … `notes-9.txt`, all through `state_file`.
  `MAX_TABS = 9`.
- **The tab list at open** is the files that exist, by number: `notes.txt` always (absent is an
  empty tab 1, as today), then each `notes-k.txt` found (k = 2..9; one `symlink_metadata` each, as
  `read_private` does). A missing number is a hole, skipped: positions (the digits drawn, Alt+N)
  count tabs, not file numbers.
- **Names of the other tabs:** `read_private(dir, name, 256)`; `TooLarge` gives the first 256
  bytes, which is all a name needs. At most 8 × 256 bytes read, dropped after the name is made.
  A file refused (`NotOurs`, `Failed`) is a tab named `read only`, in `WARN`; a non-UTF-8 start is
  read lossily for the name only.
- **New tab (Ctrl+T):** appended after the last tab, with the lowest free number above the last
  file's number; if none is free up to 9, the lowest free hole (then it sits at its number's
  place). Nine tabs: refused, help row `nine tabs at most`. A new tab is in memory only; its file
  is written at its first save, like an empty tab 1 today.
- **An empty tab is no file** (today's `save` removes the file of an empty pad). While the pad is
  open an empty tab stays in the list, so Ctrl+T then Ctrl+Tab then back finds it; once the pad
  closes, an empty tab other than tab 1 is gone (no file, so not listed at the next open)
  **(question for the owner, recommendation: yes, it goes)**.
- **Renumbering:** only a close renumbers. After a tab's file is set aside, each later file of ours
  is renamed one number down, in ascending order (`notes-2.txt` becomes `notes.txt` when tab 1 is
  closed), with a rename that never replaces (`RENAME_NOREPLACE`). A refused file is never renamed:
  it keeps its number, a hole may appear before it, and the listing absorbs holes. A failed rename
  stops the renumbering, logs `notes: tabs not renumbered (<kind>)`, and leaves holes, never a lost
  file. No other moment renames anything **(my call:** no rename the user did not cause, so a crash
  or another program never sees files moving under it**)**.

### Close (Ctrl+W), confirmation and the closed tab (my call: set aside, not deleted)

- An empty tab closes at once, no question (it has no file).
- A tab with text: the help row says `close this tab? ctrl+w again · any other key keeps it`
  (fixed words, no name). A second Ctrl+W closes; Esc cancels without closing the pad; any other
  key cancels and then acts as usual **(my call:** a confirmation must not eat typing**)**. A
  switch, a click or the pad closing also cancels.
- **What happens to the file:** it is saved first if edited, then renamed to `notes-closed.txt` in
  the same directory, replacing the previous closed tab (one slot, 64 KiB at most, owner only).
  **Why:** a rename in one directory is atomic and cannot cross a filesystem; deletion would make
  a wrong confirmation unrecoverable; the XDG trash (`$XDG_DATA_HOME/Trash`) may be on another
  filesystem (copy then delete, a `.trashinfo` naming the path) and puts private notes where file
  managers show them. Whether Ctrl+Shift+T reopens it is a question for the owner below; without
  it, the file is still there to recover by hand.
- **A read-only tab** cannot be closed: `a read-only tab cannot be closed` (the file is not ours to
  move). The fix is outside the pad, as today.
- **The last tab:** Ctrl+W on the only tab, with text, asks the same question, sets the text aside
  as above and leaves an empty tab 1 (`new`). Empty and alone: nothing happens. The pad never has
  zero tabs **(my call:** closing the pad is Esc's job; a browser closing its window is the wrong
  model for a pad toggled by a key**)**.
- After a close the current tab is the one that took its place, else the new last tab (browser
  behaviour).

### Switching (Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+Page Down/Up, Alt+1..9, click)

- **Saves first, as a close does:** the current tab, if edited, is saved through `store::save` on
  its own file, synchronously, then the target is loaded with today's `store::load` (bounded by
  `CAP`) into a fresh model. The autosave timer is resynced (disarmed: the new tab is clean).
- **A save that fails refuses the switch:** the pad stays on the tab, `not saved`, help row
  `not saved: the tab stays open` **(my call:** keeping one unsaved text per tab would make several
  texts resident; refusing keeps today's single kept text and never loses one**)**.
- **Read-only is per tab:** decided by each load, as today; leaving a read-only tab saves nothing.
- Ctrl+Tab after the last tab wraps to the first, Ctrl+Shift+Tab before the first to the last
  (browser behaviour). Alt+N beyond the count does nothing; Alt+9 is tab 9, not "the last"
  **(my call:** the digit drawn on the tab is the key; Chromium's Alt+9 rule is a hidden
  exception**)**.
- A pending paste is dropped by a switch (it would land in the wrong note).
- A click on the current tab does nothing; on another tab, a switch; on the gaps, nothing.

### The state file (my call)

`$XDG_STATE_HOME/alpheus/notes-tab`: one ASCII digit, the **file number** of the tab last open
(`1` for `notes.txt`), and a newline; through `write_private` (atomic, private), only when it
differs from what was read at open, and only at the pad's close (one write per open at most, never
per switch). At open, `read_private(dir, "notes-tab", 4)`: absent, refused, not a digit 1–9, or
naming a file that is not a tab now → tab 1. A file number rather than a position, so a hole does
not shift it. Written once at close also covers a daemon stopping (the shutdown close).

### Keys, with xkb precision

- **Ctrl+T, Ctrl+W** by the Latin keysym (`t`/`T`, `w`/`W`), like Ctrl+A/C/X/V today: they follow
  the Latin letter whatever the layout (AZERTY's `w` is where QWERTY has `z`; the keysym is still
  `w`). A non-Latin layout (Cyrillic) does not reach them, the limit the pad and the launcher
  already have.
- **Ctrl+Tab / Ctrl+Shift+Tab:** Shift+Tab gives the keysym `ISO_Left_Tab` on xkb's common
  layouts, with Shift still set: the previous-tab rule matches `Tab` or `ISO_Left_Tab` with Shift.
  Ctrl without Shift on `Tab` is next. Bare Tab still types four spaces, bare Shift+Tab still does
  nothing.
- **Fallback: Ctrl+Page Down / Ctrl+Page Up** (and their keypad keysyms), always on, the same
  actions. **Why:** a compositor or a user bind may take Ctrl+Tab (Sway and Mango bind nothing on
  it by default, but nothing stops a user); Ctrl+Page Up/Down is the browsers' and gedit's other
  key and is free in the pad (Page Up/Down with Ctrl is unused today). The help never shows it.
- **Alt+1..Alt+9 by position:** the event's `raw_code` in evdev `KEY_1..KEY_9`, with xkb's
  effective `Alt` modifier (SCTK's `Modifiers::alt`, normally Mod1), Ctrl and Logo not held, Shift
  ignored. **Why by position:** on AZERTY the top row's level 1 is `& é " ' ( - è _ ç`, so the
  keysym of Alt+`&` is `ampersand`, not `1`; Bépo is similar. Same rule as `power::position_digit`,
  as a sibling with `alt` required instead of refused. The keypad is not a tab key.
- **AltGr is not Alt.** On `fr` (and most European layouts) right Alt is `ISO_Level3_Shift`, which
  sets Mod5 (level 3), not the `Alt` modifier: `Modifiers::alt` stays false, so AltGr+à types `@`,
  AltGr+" types `#`, AltGr+' types `{` exactly as today. A test pins it: Mods with `alt: false` and
  the text `@` on raw code `KEY_0` (11) is `Char('@')`, and with `KEY_3` and `#` is `Char('#')`.
  A keymap that maps AltGr to Alt (`lv3:ralt_alt`) gets Alt's behaviour, as in every application.
- Repeat: held Ctrl+Tab and Ctrl+Page Up/Down repeat (a move); Ctrl+T, Ctrl+W and Alt+digit never
  do (`repeat_ignored` gains them), like copy, paste and close.

### Help row (my call on the text, the change is a question)

Today: `esc close · ctrl+c copy · ctrl+v paste · ctrl+enter tick`, 56 cells, the 60-column box's
whole width. Proposed: `esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick` (55 cells),
`ctrl+c copy` being the best known of the four. Read-only help unchanged. The messages:
`nine tabs at most`, `close this tab? ctrl+w again · any other key keeps it`,
`a read-only tab cannot be closed`, `not saved: the tab stays open`, plus today's.

### Toggle and the rest

The 250 ms toggle debounce is unchanged. Every close still saves the current tab. The pad and the
launcher still share the box. A failed close save keeps the text as today; `Kept` gains the tab's
file number, and its fingerprint is that file's: the next open goes to that tab (whatever the state
file says) when the kept text is used, and the file-changed rule is unchanged.

## Construction

- `features/notes/tabs.rs` (new, pure, no I/O): `MAX_TABS`, the `Tab { number: u8, name: String,
  read_only: bool }` list, `name_of(start: &str) -> String`, `file_of(number) -> &'static str`
  (`"notes.txt"`, `"notes-2.txt"`, … as nine statics, so no `format!` path reaches `state_file`),
  next/previous with wrap, the new tab's number, the close's target, the renumbering plan (a list of
  `(from, to)`), and the row fitting (`fit(tabs, current, room) -> Vec<Span>` and its hit test by
  column). Joins the guardrail's pure-file list.
- `store.rs`: `load`, `save` and `Fingerprint::of` take the tab's file name; new `list(dir)`,
  `first_bytes(dir, name)`, `set_aside(dir, name)`, `renumber(dir, plan)`, `read_current(dir)`,
  `write_current(dir, number)`. Still silent; returns `io::ErrorKind`s for the glue to log.
- `state_file.rs`: `rename_private(dir, from, to)`: both names plain, `dir_is_ours`, `from` a
  regular file of ours by `symlink_metadata`, `renameat2(RENAME_NOREPLACE)` (or `link` + `unlink`
  where that is refused), never following a link. Setting a tab aside is the one replacing rename:
  a plain atomic `rename` onto `notes-closed.txt`, only after checking that the slot, if present,
  is a regular file of ours (a refused slot stops the close: `the closed tab could not be kept`).
- `keys.rs`: `NoteKey::{NewTab, CloseTab, NextTab, PrevTab, Jump(u8)}`; `translate` gains the
  `raw_code` argument for Alt+digit (the only reason the key path needs it).
- `model.rs`: a `confirm_close: bool` flag; any key other than Ctrl+W clears it (Esc then stops).
- `surface.rs` / `OpenNotes`: the `Vec<Tab>` (≤ 9) and the current index, both dropped with the pad.
  `NotesApp` gains no field (`Kept` gains a `u8`). New glue goes in a `features/notes/switch.rs`,
  so `app.rs` and `surface.rs` grow no function past the 60-line ratchet.
- `view.rs`: the title row draws `tabs::fit`'s spans; `view::hit` stays for text rows, a new
  `view::tab_hit(layout, column)` for row 1; `notes_pointer` calls it before `hit`.

## Tests the builder must write

Pure, each mutated once to prove it bites (`CONTRIBUTING.md`):

- Names: first non-blank line, marks and boxes skipped, 12-cell cut on a wide character, `new` on
  empty and on blanks only, a 256-byte start without a newline.
- Listing: holes skipped, positions vs numbers, `notes.txt` absent still tab 1, never more than 9.
- New tab number: after the last, a hole when 9 is used, refused at nine tabs.
- Close: target tab, renumbering plan in ascending order, a refused file never in the plan, the
  last tab left empty, an empty tab closed without question.
- Keys: Ctrl+T/W by Latin keysym (and Shift), Ctrl+Tab, Ctrl+Shift+Tab as `ISO_Left_Tab`+Shift and
  as `Tab`+Shift, Ctrl+Page Up/Down and keypad, Alt+`KEY_1..KEY_9` with an AZERTY keysym
  (`ampersand`, `eacute`), Alt+Ctrl and Alt+Logo ignored, AltGr (`alt: false`) types `@` and `#`,
  bare Tab still four spaces, repeat ignored for new/close/jump.
- Confirmation: second Ctrl+W closes, Esc cancels and keeps the pad open, another key cancels and
  acts, a switch cancels.
- Fit: the four steps at 46, 38, 30 and 20 cells, the current tab always named, a click hits the
  tab under it and nothing on the gaps.
- State file: a digit read back, garbage/absent/out of range/missing tab → tab 1, written only when
  changed.

Glue and guardrails (`tests/guardrails.rs`, `tests/guardrails_notes.rs`):

- `notes_files_are_written_only_through_state_file` extended: renames and removes also only through
  `state_file`, and only `store.rs` calls them; tab file names only from `tabs::file_of`'s statics.
- `the_notes_glue_never_logs_the_text` extended to tab names (`name`, `Tab`, `tabs`) and to
  `first_bytes`' result.
- `the_notes_hold_at_most_nine_tabs`: `MAX_TABS == 9` and `file_of` has nine entries.
- `nothing_of_the_tabs_is_resident_while_closed`: the tab list lives only in `OpenNotes`, and
  `NotesApp`'s fields are unchanged but for `Kept`'s number (read from the source, as
  `the_notes_timer_and_pipe_live_only_while_open` does).
- A switch saves before it loads (source order, as `a_notes_click_starts_the_save_clock`).

Headless (isolated sway, temporary `XDG_STATE_HOME`): `notes_tabs_new_switch_and_reopen_on_last`,
`notes_tabs_close_asks_and_sets_aside`, `notes_tabs_close_renumbers_files`,
`notes_tabs_refused_file_stays_and_is_not_renamed`, `notes_tabs_failed_save_refuses_the_switch`.

## Cost

- **Closed:** nothing new resident; `Kept` gains one byte. 0 wake-ups at rest
  (`at_rest_no_wakeups_after_notes` unchanged).
- **Open:** at most 9 names of ≤ 12 cells (under 1 KB with the `Vec`) plus the confirmation flag;
  at open up to 9 `lstat`s, 8 reads of ≤ 256 bytes and one 4-byte read, transient. Expected
  within the harness's spread of `notes_pss_open_and_closed`; measured back to back against `main`,
  release, 3 runs, with 1 and with 9 tabs (each with 2,000 characters), open and closed again, and
  the open time with 9 tabs on the X230t (budget: no visible change, under 2 ms more).
- **Per switch:** one save (if edited) and one bounded load, as an open does today.
- No new timer, thread, descriptor kept open, or dependency.

## Docs to update

`docs/features/notes.md` (what it does, keys, the files, known limits: "One pad: no several
notes" goes, rules, cost), `docs/decisions.md` ("A closed tab is set aside, not deleted"; "Alt+digit
reads the key's position"), `CHANGELOG.md` (*Added*, with the measured cost), `README.md` if it
lists the pad's limits.

## Left to the builder

- `renameat2` through `libc` on the targets built, or `link` + `unlink`; the choice is technical.
- Exact cell widths of the fitting steps if the 60-column arithmetic of the real status words gives
  more room than 46.
- Batch order: `state_file::rename_private`; `tabs.rs`; `store.rs` per tab; keys; switch and close
  glue; view and click; headless; measurements and docs.

## Settled after the builder check (my calls)

None yet: this section is filled after the builder's read of the spec, as in the other specs.

## Questions for the owner

1. **One tab: `Notes` or the tab?** With a single tab, keep today's `Notes` title (the pad looks
   unchanged for whoever never presses Ctrl+T), or show `1 courses` already (tabs are
   discoverable)? **Recommendation:** keep `Notes`; the help row's `ctrl+t tab` says tabs exist.
2. **An empty tab at close:** an empty tab other than tab 1 disappears when the pad closes (it has
   no file). Keep that, or write an empty file so a `new` tab survives? **Recommendation:** it
   disappears; an empty file per forgotten Ctrl+T is clutter.
3. **Ctrl+Shift+T reopens the closed tab** from `notes-closed.txt` (one slot), as browsers do?
   **Recommendation:** yes; it costs one key and no resident state, and it makes the confirmation's
   mistake recoverable from the pad itself.
4. **The help row:** replace `ctrl+c copy` by `ctrl+t tab` (the row has no room to add)?
   **Recommendation:** yes; Ctrl+C is the one key everybody already knows.
5. **Closing a read-only tab:** refuse (proposed), or drop it from the list without touching the
   file (it would come back at the next open)? **Recommendation:** refuse, with the message; a tab
   that comes back is more confusing.

### Answered by the owner (2026-12-15)

1. With one tab the title row keeps `Notes`; the tab row shows from two tabs on.
2. Ctrl+Shift+T reopens the tab closed last (`notes-closed.txt`) at the end of the list, when fewer than nine tabs are open.
3. The help row reads `esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick` (`ctrl+c copy` leaves it).
4. An empty tab other than tab 1 has no file and is gone when the pad closes; closing a read-only tab is refused, and the help row says why.
