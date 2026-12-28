# Notes: checkboxes and line marks — design

Date: 2026-12-11. Status: validated by the owner on 2026-12-11. Size: a small change.
Choices the owner did not state are marked **(my call)**.

## Intent

The owner likes the notepad for its speed and uses it for short-lived lists: things to do, things to
remember. It should gain checkboxes, and a few line marks written the way a developer writes
comments. Speed of typing and legibility come first; prettiness does not matter.

## Goals

- Tick boxes, made and ticked without leaving the keyboard, or with a click.
- A mark at the start of a line changes how the whole line reads.
- `notes.txt` stays plain text, and what the pad shows is what the file holds.

## Non-goals

Several notes, folders, search, sync, colouring a word, a toolbar, configuration keys. Also undo and
a command that erases the ticked lines: both were proposed, then left out to keep it simple
**(my call)**.

## Line marks

| The line starts with | It is drawn |
| --- | --- |
| `# ` | bold |
| `/ ` or `// ` | green, as a code comment |
| `! ` | red (the theme's error colour) |
| `[x] ` | green |

- The space is required, so `/etc/fstab` and `#tag` stay plain **(my call)**.
- Leading spaces are allowed, and a mark may follow a box: `[ ] ! call the garage` **(my call)**. A
  ticked box wins over the mark after it.
- The style covers every wrapped row of the line. The selection and the caret are drawn over it.
- The mark stays visible.

The owner suggested italics for `/`. The painter has no italic: it loads two faces, regular and bold,
and a font such as FiraCode ships none. The owner then refused grey: it reads badly on a black
background and on a light theme alike. He chose green, the theme's own (`Hue::Green`), which each
preset already adjusts for its background. A ticked line follows the same choice **(my call)**.

## Checkboxes

The box is the plain text `[ ] ` or `[x] `, so it needs no glyph from the user's font **(my call)**.

- **Make:** typing `[]` then a space at the start of a line gives `[ ] `. Pasted text is not converted.
- **Tick or untick:** Ctrl+Enter on the caret's line, or a click on the three cells of the box, which
  does not move the caret. Ctrl+Enter on a line without a box adds one **(my call)**.
- **Continue:** Enter after the box of a line starts the next line with `[ ] `, with the same
  indentation, whether the line was ticked or not. Enter on an empty box removes the box and ends
  the list. With a selection, or with the caret inside the box or before it, Enter is a plain newline.
- `[X]` reads as ticked. A held Ctrl+Enter toggles once. A read-only pad refuses the toggle as it
  refuses any edit, but still draws the marks. At the 64 KiB cap an edit that does not fit whole is
  refused rather than leaving half a box.
- The help row gains `ctrl+enter tick`, which fills its 56 columns exactly.

## Approaches

- **Marks by line, in the text (picked by the owner):** nothing to select, no second file. The whole
  line takes the style and the mark stays visible.
- **Colour by word, on a selection:** exact, but slower, and needs a second file that drifts when the
  note is edited elsewhere.

## Left to the builder

Where the pure line parsing lives under `notes/`, under the same guardrails as the other pure parts
(no panic, no log, no range slicing). No new dependency, timer, thread or resident memory. Tests
first, mutated; the open pad's memory measured before and after; `docs/features/notes.md` and the
changelog updated.
