# The quick notepad

One pad of plain text, with up to nine tabs, opened by a key bind of your own. This page says what it does, how to use it,
how to configure it, how it is built, which rules the tests enforce on it, and what it costs. It
describes the code as it is today.

## What it does

`alpheus-launch --notes` toggles one pad, drawn as the launcher's box (60 columns and 14 text rows,
down to 24 by 3 on a small output) on the focused output. It holds up to nine notes, one per tab, in
`$XDG_STATE_HOME/alpheus/`: `notes.txt` (tab 1), `notes-2.txt` to `notes-9.txt`; each at most 64 KiB,
owner only, written atomically.

- The pad opens on the tab it was closed on (`notes-tab`, below). The file of a tab is read when the
  pad opens or the tab is switched to, and written after a pause of two seconds in the typing, at
  every close, and when the daemon stops.
- Nothing of the pad is resident while it is closed: no surface, no keyboard, no timer, no text. The
  one exception is the text of a save that failed, kept for the next open (see the paragraph on a
  save that fails, below).
- The title row says `Notes` (one tab) or the tab row (two tabs and more), then `saved` or `not saved`;
  the help row reads `esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick` with one tab,
  `esc close · ctrl+t new · ctrl+w close tab · alt+1-9 tab` from two tabs, or the last message
  (`esc close · ctrl+c copy` on a read-only tab).

**A file the pad cannot safely take over opens read only** and is never overwritten: moves, the
selection and copy work, edits and paste are refused, and the reason is on the help row.

| The file | What the pad shows |
| --- | --- |
| over 64 KiB, or not UTF-8 | its first 64 KiB, the invalid bytes as `�` |
| holding tabs, carriage returns or control characters (edited elsewhere) | the text, cleaned |
| not ours (a symlink, another owner, a directory open to others), or unreadable | nothing |

**A save that fails** at close keeps the text in memory for the next open, which then shows
`not saved`, as long as the file is still as the pad last read or saved it (device, inode,
modification time and size). If the file changed meanwhile — written elsewhere, replaced, removed,
now refused — the file wins: it opens as usual, the kept text is dropped unwritten, and the help
row says `earlier unsaved text not written: the file changed` (the log says
`notes: not saved (<kind>)`). That text, up to 64 KiB, is the one thing of the pad resident while
it is closed, and only after such a failure; a save that fails while the bar stops loses it.

## Using it

**Opening and closing.** Bind the verb yourself, for example Mango
`bind=SUPER,n,spawn,alpheus-launch --notes` or Sway `bindsym $mod+n exec alpheus-launch --notes`. The
pad closes on Esc, on the verb again, on a click outside, and when the keyboard focus leaves; every
close saves. A `--notes` less than 250 ms after the one that opened the pad is ignored
(`notes: toggle debounced`), because some compositors fire a key bind twice. The pad and the launcher
share the box: opening one closes the other, and a waiting `--dmenu` is cancelled.

**Quick capture without opening.** `alpheus-launch --notes-append "buy milk"` (or
`alpheus-launch --notes-append -` to read UTF-8 from standard input, up to 4 KiB; optional
`--tag TAG` appends `#TAG`) appends cleaned
text on a new line of the active tab without opening the pad — or updates the live pad in place,
saves immediately and redraws when the pad is already open. In the launcher's clipboard history
(`"` or `--clipboard`), `Ctrl+K` → *Send to Notes* (`Ctrl+Enter` still pins) appends the chosen entry through
the same path without ever logging its text. It obeys every pad invariant: the 64 KiB
cap is enforced (never truncated), read-only tabs and an unsaved recovery buffer are refused rather
than overwritten, writes go through the atomic private writer (`0600` in `0700`, `O_NOFOLLOW`), and
nothing of the appended text is ever logged.

**Tabs.** From two tabs on, the title row reads `1 courses  2 todo  3 new`: the tab's number, then the
start of its first non-blank line (a leading mark or box, `# `, `// `, `[ ] `, is skipped; cut to 12
cells with `…`; `new` when empty), the current tab in bold accent, the others muted, a tab whose file
the pad cannot take over named `read only` in the warning colour. With a single tab the row says
`Notes` as before. When the names do not fit the 46 cells before the status word (60-column box), the
row narrows in four steps: every name at 12 cells; the others cut to the same width (down to 3 cells)
with their number; the others reduced to their number; at last the current tab alone, as `3/7 cours…`
(position, count, name cut to what is left: 10 cells in that example), and then the row cannot be
clicked. On the 24-column box the row narrows the same way.

A new tab (Ctrl+T) takes the lowest free number above the last tab, else the lowest free number
below it; it exists only in memory until its first save, and an empty tab other than tab 1 leaves no
file and is gone when the pad closes. At nine tabs the help row says `nine tabs at most`.

Switching (Ctrl+Tab and friends, Alt+digit, a click on a tab) saves the current tab first, and
refuses with `not saved: the tab stays open` when that fails; the target is then read from its file as
it is on disk. Ctrl+Tab wraps from the last tab to the first. A paste still pending is dropped. Alt+N
beyond the number of tabs does nothing.

**Closing a tab (Ctrl+W).** An empty tab closes at once. A tab with text asks
`close this tab? ctrl+w again · any other key keeps it`, on the help row, which on the 24-column box
shows the question cut at the width of the box; a second Ctrl+W closes, Esc cancels the question
without closing the pad, a switch, a click or the pad closing cancel it, and any other key cancels it
and then does its own job; so does a key the pad does not map (F5, Ctrl+Z, Alt+a), which answers no. A
modifier alone does not. The tab is saved if it was edited, then set aside, not deleted: its file is
renamed to `notes-closed.txt`, one slot holding the last closed tab (see `docs/decisions.md`).
Ctrl+Shift+T brings that tab back as a new tab when fewer than nine are open. If the slot is a link or
a directory, or not ours, nothing moves and the help row says `the closed tab could not be kept`.
A read-only tab cannot be closed (`a read-only tab cannot be closed`). An empty tab never replaces the
slot: its 0-byte file, if any, is removed (as an empty pad's save removes it), and a file that gained
text behind the pad is set aside like any other; a tab with text whose file vanished behind the pad is
written to the slot from the pad's text, so the text is never lost. The only tab, with text, is asked
and set aside, and stays as an empty tab; empty and alone, closing does nothing.

After a close the tabs after it move one number down (`notes-4.txt` becomes `notes-3.txt`), in
ascending order and never replacing a file. A read-only tab is never renamed: it keeps its number and a
hole may appear, which the list skips (positions count tabs, not file numbers). Closing tab 1 next to
a read-only tab 2 leaves an empty tab 1, whose file is free. A rename that fails stops the renumbering
(`notes: tabs not renumbered (<kind>)`) and loses nothing. A crash in the middle of the renumbering
can show one note twice (the file kept under two names is the same text), never lose one.

**The state file `notes-tab`** holds the number of the tab the pad was closed on (one digit and a
newline): read when the pad opens, written at the close only when it changed. Absent, refused, or a
number that is not a tab now, it opens tab 1. A text kept after a failed save opens its own tab
whatever the file says.

**The keys.**

| Keys | What they do |
| --- | --- |
| characters, Enter, Tab | type; Tab indents selected lines (or a list line when the caret is on its prefix) by four spaces, else inserts four spaces |
| Shift+Tab | unindent the current or selected lines by up to four spaces |
| Alt+↑, Alt+↓ | move the current line (or all selected lines) up or down |
| Ctrl+Shift+K | delete the current line |
| Ctrl+Z, Ctrl+Shift+Z / Ctrl+Y | undo or redo (up to 64 steps / 512 KiB in memory while open, coalesced by typed word, dropped on close) |
| Backspace, Delete, Ctrl+Backspace, Ctrl+Delete | erase a character, or a word |
| arrows, Ctrl+arrows, Home, End, Ctrl+Home, Ctrl+End, Page Up, Page Down | move the caret, by character, word, line or page |
| Shift with a move, Ctrl+A | select |
| Ctrl+C, Ctrl+X | copy or cut the selection, through `copy` of `launcher.toml` |
| Ctrl+V | paste the Wayland clipboard |
| Ctrl+F | open the in-pad case-insensitive search bar in the help row (pre-filled from a single-line selection; works read-only too) |
| Enter, F3, Ctrl+G (Shift+F3, Ctrl+Shift+G) | jump to the next (or previous) search match, wrapping around; F3 and Ctrl+G also step occurrences of a selection after closing the search bar |
| Ctrl+Enter | tick or untick the line's box; on a line without one, add a box after its indentation |
| Ctrl+Shift+S | stably sort checked boxes (`[x] `) to the bottom of each checklist block (keeping indented sub-items attached) |
| Ctrl+= | evaluate the math expression on the current line (using any `name = expr` variables above it) and insert `= <result>` |
| Ctrl+. | collapse or expand the `# ` / `## ` / `### ` heading section holding the caret (view-only, file untouched) |
| Ctrl+O, Ctrl+click on `[[Title]]` | jump to the linked note by title, or create a new tab seeded with `# Title` when fewer than nine tabs exist |
| Ctrl+K | open the contextual actions palette (filterable list: pin/unpin, sidebar, search all, sort/remove checked, evaluate math, fold, open linked note, copy whole note, new/close/reopen) |
| Ctrl+\ | toggle the collapsible 2-pane notebook sidebar (28-cell list with smart filters `All`, `★`, `☑`, `#tag`, auto-collapsed below 72 columns) |
| Ctrl+Shift+F | open the sidebar and focus global search across all notes (matches titles, body text, and hierarchical `#tag` queries; `Tab` cycles smart filters, `Enter` opens the selected note) |
| Ctrl+Shift+P | pin or unpin the active note (stored in `notes-pins`, shown first in the sidebar and marked `★`) |
| Ctrl+T, Ctrl+N | a new tab |
| Ctrl+W | close the tab (asks first when it has text) |
| Ctrl+Shift+T | bring back the tab closed last |
| Ctrl+Tab, Ctrl+Shift+Tab | next tab, previous tab (they wrap) |
| Ctrl+Page Down, Ctrl+Page Up | next tab, previous tab |
| Alt+1 to Alt+9 | go to that tab |
| a click on a tab's name | go to that tab |
| Esc | close (exits search or cancels the close question first) |

Ctrl+T, Ctrl+W and Ctrl+Shift+T are read by letter, so they work with Caps Lock on and on any layout
with Latin letters. Alt+digit is read by the key's position (`KEY_1` to `KEY_9`, the row above the
letters), not by the symbol the layout gives, so it works on an AZERTY layout, where the digits need
Shift; AltGr is not Alt and types as before. A held Ctrl+Tab or Ctrl+Page key repeats; Ctrl+T, Ctrl+W,
Ctrl+Shift+T and Alt+digit never do.

**Marks and boxes.** `notes.txt` stays plain text: a mark or a box is characters in the file, and
the pad shows them as they are. A mark needs its space (`/etc/fstab` and `#tag` stay plain), may follow
leading spaces and an unticked box, and styles every wrapped row of its line. A selection and the caret
are drawn over it.

| Line starts with | Style |
| --- | --- |
| `# ` or `## ` | bold |
| `### ` | accent colour |
| `> ` or `---` / `***` | muted |
| ```` ``` ```` (fenced code block) | cyan |
| `/ ` or `// ` | green |
| `! ` | error colour |
| a ticked box, `[x] ` or `[X] ` | green (it wins over a mark after it) |
| an unticked box, `[ ] ` | plain |

Inline highlights on plain, heading and quote lines: `` `code` `` in cyan, `#tag` (including nested
`#a/b`) and `http://`/`https://` URLs in the accent colour, and `[[Note Title]]` wiki links in the
secondary accent colour. While the `privacy` module reports an active screen share, the title row
shows `● sharing` in warning colour and non-current sidebar previews are redacted. Selection, search
highlights and the caret always draw over marks and inline highlights.

When a note holds checklist boxes, the title row shows `done/total ✓` beside the status word (in
green once every box is ticked). Pressing `Enter` on `- `, `* ` or `1. ` lines continues the list
with the same indentation (incrementing numbered items) and ends it on an empty marker, just like
checkboxes. Pressing `Ctrl+.` collapses a `# ` / `## ` / `### ` section in the view (showing a
`▸ +N` badge on the right without touching the file); editing or jumping into a folded section with
`Ctrl+F` automatically unfolds it. Pressing `Ctrl+=` evaluates the math expression on the current
line through `alpheus-launcher-kit::calc` (substituting up to 32 `name = expr` definitions from
lines above) and writes or updates `= <result>` in place.

Box keys: typing `[]` and a space at the start of a line (spaces may precede it) makes an unticked
box; Ctrl+Enter ticks, unticks or adds one; Enter on a boxed line starts the next line with the same
indentation and a new box (Enter in the middle splits the line, Enter on an empty box removes the box
and ends the list); a click on a box ticks it without moving the caret. Pasted text is never converted.
A read-only pad draws the marks but refuses every one of these edits, and a box that does not fit
whole under the 64 KiB cap is refused with `the pad is full (64 KiB)`, never half a box.

A held key repeats moves and edits, never a copy, a cut, a paste, undo/redo or the close: each repeat would
start another copy program or reopen the clipboard. A click places the caret (Shift+click or dragging
extends a selection, double-click selects a word, triple-click selects the logical line) and the
wheel scrolls.

**Known limits.**

- Nine tabs at most; no manual reordering or renaming by hand (a tab is named by its first line;
  `Ctrl+Shift+P` pins notes to the top of the sidebar), no colours beyond the line and inline marks.
- Alt+digit is the key's position, so a layout that moves the digit row moves the shortcut; a user bind
  on Ctrl+Tab or Alt+digit in the compositor takes it before the pad (Ctrl+Page Up and Down then work).
- Only the last closed tab can be reopened: the slot (`notes-closed.txt`) holds one tab and each close
  replaces it.
- Undo history is kept only while the tab is open (up to 64 steps / 512 KiB) and cleared on tab switch or close.
- Copy and cut are capped at 4 KiB (one page, which a pipe holds whatever its size), and a cut whose
  copy program fails after it started loses the text, since the program is only known to have
  started.
- Paste works with every `wl_data_device` version, but a compositor offering only version 1 cannot
  release the device, so one protocol object per open stays on the server until the bar exits
  (wlroots compositors, Sway and Mango among them, offer version 3; verified headless on Sway only).
- There is no `fsync`, the rename being atomic.
- Something else writing the file of the current tab while it is shown is overwritten by the pad's next
  save; a tab in the background is read again as it is on disk when it is switched to.

## Configuration

The pad has no configuration key of its own. It uses `copy` from `launcher.toml` (default
`["wl-copy"]`) for Ctrl+C and Ctrl+X, and the launcher's box, so the theme and the font are the
bar's.

## How it is built

The pure parts are the crate `alpheus-notes` (`crates/shell/alpheus-notes/src/`: `text/`, `edit/`, `tabs/`, `draw/`,
`disk/`), which names no Wayland object, loop or
socket; the glue and the Wayland side are in `crates/shell/alpheus-daemon/src/features/notes/` (`mod.rs` declares
`app.rs`, `paste.rs` and `surface.rs` and re-exports `NotesApp`). The files, the pure parts first:

- `text/pad.rs`: the buffer. A `String` of at most `CAP` (65,536) bytes, a caret and an optional anchor,
  both byte offsets on scalar boundaries and never inside a glued mark. It slices only through
  `str::get`, so it never panics.
- `text/lines.rs`: the soft wrap. The visual rows over the text, and the maps between a byte offset and a
  (row, column) cell.
- `edit/keys.rs`: the keys the pad understands, from what xkbcommon already resolved (a keysym with the
  layout applied, and its text). The held-key repeat is the caller's business.
- `edit/notes/`: the buffer, the scroll, the goal column of vertical moves, the dirty and save-failure
  flags and the one-line message. The glue does the I/O and tells the model what happened.
- `draw/view.rs`: the pad drawn as rows of cells — title and status, the wrapped text with its caret and
  selection, the help row — in the painter's frame, as the launcher's box.
- `text/marks.rs` and `text/box_at.rs`: one logical line read for its mark (a box, ticked or not, or
  the line's style) and where its box sits. Pure: computed while drawing and editing, nothing kept.
- `tabs/`: the tab list, pure and without I/O: the nine file names as statics (no `format!` builds a
  notes path), the names of the tabs, next and previous with wrap, the new tab's number, the close's
  target and the renumbering plan, the row's fitting and its hit test by column.
- `disk/store.rs`: the files. A tab is read when the pad opens or is switched to, written after the pause in
  typing, and only through `state_file` (atomic, private, never a followed link); the listing, the
  setting aside and the renumbering are here too. Pure and silent: it never logs, because the note is
  private.
- `paste.rs`: Ctrl+V, through the data device the pad creates when it opens. The pipe is a source of
  the event loop only while a paste is pending, bounded by `CAP`, so a clipboard owner that streams
  for ever is cut at the first byte past it. The pad never owns a selection and accepts no drop.
- `disk/switch.rs`: the glue of the tabs: opening on the remembered tab, the save-then-load of a switch, a
  new or reopened tab, the close (saved, set aside, renumbered) and the state file at the pad's close.
- `app.rs`: the pad as one feature of the `App`: the toggle decided purely (`decide`), the guard that
  saves what was typed and closes the pad on an error of its own, the outcomes of its keys, the
  autosave timer and the copy command.
- `surface.rs`: the Wayland side, shaped like the launcher's. One centred `Overlay` layer surface
  with exclusive keyboard focus, one transparent scrim per output on the same layer to catch a click
  outside, the `App`'s keyboard, and buffers from a pool of its own. Everything lives in `OpenNotes`,
  the tab list and the current tab included, dropped whole on close.

**One timer**, the autosave's, armed only while the pad is open and edited. There is no thread, and
the paste pipe is on the loop only while a paste is pending.

**The path of a key.** The keyboard handler gives the key to `notes_guarded`, which runs it inside the
pad's guard; `keys.rs` turns it into a `NoteKey`, the model applies it to the buffer, and the view is
repainted. An edit arms the autosave timer; its callback writes the file through `disk/store.rs` and sets
`saved` or `not saved` on the title row.

**The path of a paste.** Ctrl+V asks the data device for the offer's text (`text/plain;charset=utf-8`,
`text/plain` or `UTF8_STRING`); the pipe is added to the loop, read in chunks up to `CAP`, and the
text is spliced at the caret.

**A panic in the pad** saves its text and closes the pad, never the bar. The log names the place,
never the text: the daemon's panic hook never prints a panic's message, and neither the pad's guard
nor the launcher's logs it (`notes error in <what>`, `launcher error in <what>`).

## Rules it keeps

These are enforced by tests, so a change that breaks one fails the build.

- `the_notes_pure_parts_have_no_panicking_path_and_log_nothing` (`tests/guardrails_notes.rs`): the pure
  files never panic, never slice a string by range (a boundary panic's message would embed the text)
  and never log, the note being private.
- Marks and boxes. `marks_need_their_space`, `a_box_then_a_mark_and_the_tick_wins` and
  `the_box_sits_after_the_indent` (`text/tests/marks.rs`, `text/tests/box_at.rs`) pin the reader,
  `line_around_finds_the_logical_line` the line it reads. `an_insert_before_a_mark_keeps_the_caret_after_the_insert`,
  `insert_keeping_shifts_what_follows`, `retype_keeps_the_caret_and_selection` and
  `whole_edits_refuse_past_the_cap` (`text/tests/pad.rs`) pin the pad's whole-or-nothing edits;
  `ctrl_enter_is_tick` (`edit/tests/keys.rs`) the key. In `edit/notes/tests.rs`: `ctrl_enter_ticks_and_unticks`,
  `ctrl_enter_adds_a_box_after_the_indent`, `ctrl_enter_keeps_the_selection`,
  `a_click_on_the_box_ticks_without_moving_the_caret`, `a_click_on_a_wrapped_row_never_ticks`,
  `a_click_tick_keeps_the_scroll`, `brackets_then_space_make_a_box`,
  `brackets_inside_a_line_stay_brackets`, `a_pasted_box_is_not_converted`,
  `enter_continues_the_list_with_its_indent`, `enter_in_the_middle_of_a_boxed_line_splits_it`,
  `enter_on_an_empty_box_ends_the_list`, `enter_before_the_box_or_with_a_selection_is_a_newline`,
  and the refusals `a_read_only_pad_refuses_the_tick`, `a_read_only_click_on_a_box_refuses`,
  `a_read_only_pad_refuses_enter_and_space`, `a_full_pad_refuses_a_new_box_whole`,
  `a_full_pad_refuses_a_continued_box_whole`, `a_full_pad_refuses_a_box_made_at_the_cap_whole`. In
  `draw/tests/view.rs`: `each_mark_styles_its_line`, `a_wrapped_marked_line_styles_every_row`,
  `selection_and_caret_are_drawn_over_a_mark`, `a_read_only_pad_still_draws_its_marks` and
  `the_help_row_names_the_tabs_and_the_tick_and_fits_its_width`. `a_notes_click_starts_the_save_clock`
  (`tests/guardrails_notes.rs`) reads the source: a click that ticks a box stamps the save clock before
  it syncs the timer.
- `the_notes_glue_has_no_panicking_path` and `the_notes_glue_never_logs_the_text`: the glue does not
  panic on its own either, and no log line of `app.rs`, `surface.rs` or `paste.rs` names the pad's
  text, its selection or its buffer.
- `notes_files_are_written_only_through_state_file`: the note reaches the disk only through
  `state_file`, and only `disk/store.rs` calls its writers.
- Tabs. `the_notes_file_names_come_from_tabs_only`: no `format!` builds a notes path outside `tabs/files.rs`;
  `the_notes_hold_at_most_nine_tabs`; `nothing_of_the_tabs_is_resident_while_closed`: `NotesApp` keeps
  `open`, `timer` and `unsaved` and nothing else, so the tab list dies with the pad;
  `a_tab_switch_saves_before_it_loads` and `an_unmapped_key_cancels_the_close_question` read the
  source (`tests/guardrails_notes.rs`). In `disk/tests/switch.rs`: `the_pad_opens_on_the_remembered_tab`,
  `a_bad_state_file_opens_tab_one`, `the_kept_tab_wins_over_the_state_file`, `a_kept_new_tab_comes_back`,
  `a_failed_save_refuses_the_switch`, `a_tab_removed_while_open_loads_empty`,
  `an_empty_new_tab_leaves_no_file`, `reopen_at_nine_tabs_is_refused`, `remember_writes_only_a_change`,
  `a_refused_slot_stops_the_close`, `renumber_skips_a_tab_without_a_file`,
  `a_refused_file_keeps_its_number` (which also pins the empty tab 1). In `edit/tests/keys.rs`:
  `ctrl_t_w_by_latin_keysym` (Caps Lock included), `ctrl_tab_and_its_reverse`, `alt_digit_by_position`,
  `altgr_still_types`. In `draw/tests/row.rs`: `fit_step_one_at_46` to `fit_step_four_at_20` and
  `the_current_tab_is_always_named`. In `edit/notes/tests.rs`: `ctrl_w_asks_then_closes`,
  `an_empty_tab_closes_without_asking`.
- `the_notes_spawn_only_the_copy_command`: the pad runs one command, the copy program, with the text
  on its standard input; nothing else under `features/notes/` is started.
- `the_notes_timer_and_pipe_live_only_while_open` and `the_paste_pipe_lives_only_while_the_pad_is_open`:
  `notes_close` takes the pad out before it syncs the timer and releases the keyboard, and the paste
  pipe is a source of the loop only inside `paste.rs`.
- `shutting_down_closes_and_saves_the_pad`: a daemon stopping saves an edit the autosave has not
  written yet.
- `seat_and_keyboard_handlers_guard_their_launcher_calls` and
  `a_bar_press_swallows_only_a_launcher_it_closed`: the keyboard and seat handlers go through the
  guard, and a press on the bar while the pad is open closes it without acting twice.
- `the_panic_hook_is_installed_before_anything_else`: the hook that names the thread and the place,
  never the message.
- The headless tests run the real daemon on an isolated compositor:
  `notes_tabs_new_switch_and_reopen_on_last`, `notes_tabs_close_asks_and_sets_aside`,
  `notes_tabs_close_renumbers_files`, `notes_tabs_refused_file_stays_and_is_not_renamed`,
  `notes_tabs_failed_save_refuses_the_switch`, `notes_type_close_and_find_the_file`, `notes_autosaves_while_open`,
  `notes_toggle_is_debounced_and_a_click_outside_closes`, `notes_replaces_the_launcher_and_back`,
  `notes_a_failed_close_save_is_kept_for_the_next_open`,
  `notes_a_kept_text_never_overwrites_a_newer_file`,
  `notes_a_kept_text_never_overwrites_a_newer_refused_file`,
  `notes_a_kept_text_after_an_own_save_is_still_kept`,
  `notes_sigterm_saves_an_edit_younger_than_the_autosave`, `notes_paste_from_the_selection`,
  `notes_paste_ignores_a_selection_without_text` and `a_refused_notes_file_opens_read_only`.

## What it costs

Measured in release, back to back with the version before it, 3 runs each (the
[memory tables](../measurements.md) have the figures and the method).

- **Linked in:** −361…−44 KB at start, which is the harness's spread: one base run read about
  0.6–0.8 MB high on every row, so every case of that pairing came out negative and the linked-in
  code is not visible. The binary grew from 6.71 to 6.84 MiB stripped (+128 KiB). The
  `wl_data_device_manager` is bound once at start (one protocol object); the data device itself
  exists only while the pad is open.
- **Open with 2,000 characters typed:** +794…+985 KB PSS over closed
  (`notes_pss_open_and_closed`): the pool, the text and the data device exist only while it shows.
  The first open also warms code and font pages once (+0.3–1.5 MB of file-backed PSS, as any box
  does), so closed is read after one warm-up cycle.
- **Closed again:** +0…+92 KB of anonymous memory over the warmed closed figure; anonymous memory
  1.40–1.41 MB cold, 1.48–1.50 MB warmed.
- **At rest:** 0 loop wake-ups in 5 s after a close, and 0 in 5 s with the pad open and saved
  (`at_rest_no_wakeups_after_notes`); a save timer left re-arming every second makes the second
  window read 5.
- **Checkboxes and marks:** nothing resident was added: a mark is read from the text while a row is
  drawn, with no field, timer or thread. Back to back against the last commit of the move into
  `features/notes/` (behaviour unchanged since `main`), 3 runs each, release, `notes_pss_open_and_closed`:
  first open 10,085–10,211 KB against 10,273–10,305 KB, open with 2,000 characters 10,307–10,355 KB
  against 10,389–10,421 KB, closed again 9,220–9,276 KB against 9,314–9,338 KB, anonymous memory
  closed again 1,064–1,120 KB against 1,092–1,116 KB. The delta is within the harness's spread (the
  branch reads lower, mostly in file-backed PSS, which follows the binary's layout); a mark costs
  one line scan per drawn row while the pad is open.
- **Tabs:** nothing resident was added: the tab list lives in `OpenNotes` and is dropped with the pad;
  `NotesApp` keeps `open`, `timer` and `unsaved`. Against `main`, release, three runs back to back on
  pc-simu (the section "Notes tabs" of the memory tables): the one-tab open and closed figures stay in
  the base's spread (open +925…+1,162 KB over closed against +989…+1,059 KB); with nine 2,000-character
  tabs on disk, open is +949…+1,101 KB, closed again stays within +256 KB of anonymous memory, and the
  first open takes 1,971-2,153 µs against 1,427-1,508 µs with one tab (+0.5…+0.65 ms: nine files read for
  their names), the second 1,226-1,319 µs against 987-1,279 µs. The daemon's release binary grew by
  32 KiB (9,073,592 to 9,106,360 B). At rest: 0 loop wake-ups in 5 s after a close, as before; there is
  no new timer, thread, descriptor or dependency.
