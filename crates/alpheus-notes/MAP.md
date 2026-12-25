# alpheus-notes: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs              The notepad's pure half: the text, the model of one pad, the tabs and their files, the drawing
  disk/               The notes files: read and written, and the switch from one tab to the next
    fingerprint.rs    `Fingerprint`, a tab's file as the pad last saw it
    keep.rs           What a pad keeps across a close and checks at the next open
    moved.rs          `Moved`, whether a tab move changed the tab showing
    store.rs          The notes files (one per tab), read when a tab shows and written after a pause in typing
    switch.rs         The tab glue: the pad opens on the tab last open, and every tab move saves the tab it leaves first
  draw/               The pad drawn as rows of cells, and its title row's tabs
    look.rs           `Look`, how a span of the tab row is drawn
    row.rs            `Row`, what the title row shows: the tabs fitted to the room it has
    span.rs           `Span`, a piece of the tab row, and the tab a column falls on
    view.rs           The pad drawn as rows of cells: title, wrapped text with caret and selection, help row
  edit/               What a key does to a pad: the keys it understands, and the model of one pad
    keys.rs           The keys the pad understands, from what xkbcommon already resolved; the held-key repeat is the caller's
    motion.rs         `Motion`, where a key moves the caret
    notes_outcome.rs  `NotesOutcome`, what the glue does after a key
    refusal.rs        `Refusal`, why a notes file is shown read only and never written
    notes/            The pad's model: buffer, scroll, goal column, dirty and save-failure flags, the one-line message
      boxes.rs        A pad's checkboxes: the tick, the box Enter opens, the click on a box
      clipboard.rs    A pad's copy, cut and paste, as outcomes for the glue
      moves.rs        A pad's moves: the caret by a key, up and down by rows, the scroll
  tabs/               The pad's tabs: the list, the files' names, a tab's name, the moves between tabs
    files.rs          The notes files' names: nine tabs at most, nine files, the closed tab's slot and the last tab's number
    list.rs           The pad's tab list: up to nine notes, each a file beside `notes.txt`
    messages.rs       The help row's words about the tabs: fixed, never a name or a text
    name.rs           A tab's name, from the start of its text
    tab.rs            `Tab`, one tab of the row
    tab_move.rs       `TabMove`, what a tab key asks for
  text/               The pad's text: the buffer, its soft wrap, and the marks and boxes read from its lines
    box_at.rs         `BoxAt`, the checkbox of a line: where it sits and whether it is ticked
    clean.rs          A text as the pad keeps it: newlines made one, tabs made spaces, controls dropped
    fit.rs            `Fit`, whether an insertion went into the pad whole
    lines.rs          The pad's soft wrap: visual rows over the text, and the maps between a byte offset and a cell
    marks.rs          The marks of a pad's line: which one it carries and where its checkbox sits, read from the text
    pad.rs            The pad's text buffer: at most `CAP` bytes, a caret and an anchor on scalar boundaries
```
