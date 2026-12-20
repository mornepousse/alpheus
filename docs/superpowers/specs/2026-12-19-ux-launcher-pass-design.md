# UX pass 2: the launcher says what it can do

Short design, from R2 and R3 of `docs/superpowers/notes/2026-12-19-ux-remedies.md` (approved by the
owner on 2026-12-19). Parent design: `2026-12-19-ux-passes-design.md`.

## Intent

The launcher is the surface with the most gaps for a newcomer: its prefixes (`?`, `:`, `/`, `~`,
`$`, `"`, `>`) and the calculator are found only by someone who read the docs, and `Ctrl+Enter`
does something different on each row without saying so.

## What changes

1. **The empty field lists the prefixes.** In All mode, with an empty query, the field's placeholder
   reads, dim:

   ```
   ? web · : symbols · / tools · ~ files · $ shell · " clipboard · > commands · 2+2 maths
   ```

   Each item is shown only when it works: `? web` with the search on (`search_enabled`), `/` and `~`
   with their `[prefixes]` set (`~` also needs `recent_files > 0`), `"` with the clipboard history
   available. The configurable prefixes show their configured text. When the field is too narrow
   the placeholder is cut after the last whole item that fits, never mid-item. Other modes keep
   their placeholders.
2. **The footer names `Ctrl+⏎` where it acts differently from Enter:** a command row in the Commands
   mode (`Ctrl+⏎ Detached`), a `$` shell row (`Ctrl+⏎ In terminal`), the calculator
   (`Ctrl+⏎ Copy all`, which copies `expression = answer`), and the same in the lone calculator.
   Every footer still fits the narrowest box (58 cells inside the ring).

## Approaches

- **Placeholder text** (chosen): the field is already drawn, nothing resident, and it vanishes at
  the first key, so a daily user is not nagged.
- **Rows on the empty query, one per prefix**: more visible, but they push the apps and the frecency
  order down, which is the empty query's job.
- **A help prefix listing the prefixes**: `?` is taken by the web search, and a help that must
  itself be found repeats KDE's bug 433636.

## Not in this pass

- `Ctrl+R` (recent searches) stays out of the footer: it is off by default, and whoever turns it on
  has read its page; adding it overflows the narrowest footer.
- `Delete` already shows where it acts (clipboard and recall); the grid's verdict was wrong there.
- `"` alone while the clipboard is off saying so is R5's, in its own pass.
- The notepad, calendar and notifications footers are R3's other halves, in their surfaces' passes.

## Constraints

- No new state, thread or timer; the placeholder is built when the sheet is built.
- English UI strings; no private data (the placeholder holds only prefixes).
- `docs/features/launcher.md` and `CHANGELOG.md` (Unreleased) say what changed.
