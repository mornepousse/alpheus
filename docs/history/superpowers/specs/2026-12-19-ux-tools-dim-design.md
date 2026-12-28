# UX pass R5: a Tools row that cannot run says why

Status: approved by the owner on 2026-12-19 (the remedy R5 of
`docs/superpowers/notes/2026-12-19-ux-remedies.md`, and this design).

## Intent

Today a Tools row whose program or setting is missing is hidden ("each shown only when it can work",
`docs/features/tools-menu.md`). A user who looks for "OCR" finds nothing and cannot tell whether
alpheus lacks it or their machine does. The row stays, dim, and says what it needs.

Goals: the seven rows below show dim with their reason; Enter on one goes where it is turned on when
there is such a place, and says the reason otherwise. Non-goals: the modules that are off (quick,
timer, notifications: the "what is off" page, R6), rows that depend on a state, the compositor or
the user's own hooks. Anti-goal: anything resident, or a probe the open does not already run.

## The rows

| Row | Dim when | Reason drawn | Enter |
|---|---|---|---|
| Annotate, Text from area (OCR), Record screen, Record area | `[captures]` key empty | `off · [captures] <key>` | says the reason |
| same | the key's program is not on the `$PATH` | `needs <program>` (its file name) | says the reason |
| Read selection | `[voice] tts` unset | `set up in Voice` | opens the Voice tab |
| Dictate | `[voice] stt` unset | `set up in Voice` | opens the Voice tab |
| Wallpaper | `[wallpaper]` folder unset | `set a folder · Settings` | opens the Settings tab |
| Clipboard | `[clipboard] enabled` false | `off · Settings` | opens the Settings tab |
| Clipboard | on, no data-control protocol | `no clipboard protocol` | says the reason |

The capture rows are dim only where the Captures category shows at all (the compositor offers
screencopy); the two Record rows still hide while a recording runs, and Stop still shows only then.

## What a dim row is

- Its glyph, its name and its place stay; its name is drawn muted, and its reason replaces its
  description (the panel's second line, the detail card's text, the plain list's dim trail).
- It has no letter (a key that does nothing is a trap), no switch, no choices, no prompt, no
  question; Recent skips it. `[tools] hide` still hides it.
- The search finds it, in the Tools menu and in Mod+Space alike, so typing "ocr" explains itself.
- Enter (or a click) on one that has a place runs that control center tab's own row (`[actions]
  open_tab` or the managed window), and is recorded as that row. On one without, the box stays open
  and the reason shows on the help line, and nothing is recorded.
- The Control center category gains the row it lacked, `Settings` ("Open the control center's
  Settings tab", id `tab.settings`): the place two dim rows lead to must be a row of its own too
  (builder's call, said to the owner).

## The clipboard prefix

In Mod+Space, `"` alone while the history is not available makes the empty list say
`the clipboard history is off · Settings` (or `no clipboard protocol`), instead of `no match`.

## Docs

`tools-menu.md` replaces "each shown only when it can work" with the new rule; `decisions.md` records
the reversal; `captures.md`, `voice.md`, `wallpaper.md` and `clipboard` text that says a row hides is
updated; the CHANGELOG's Unreleased gains one entry.

## Cost

Static: the availability the open already computes is kept as a reason instead of a yes/no; nothing
new runs, nothing stays between opens.

## Left to the builder

The types, where the reason is computed, how Enter reaches the tab. The owner-approved words above
are fixed.
