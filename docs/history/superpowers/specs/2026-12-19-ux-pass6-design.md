# UX pass 6: the notepad, the notifications panel, the quick panel

Status: approved by the owner on 2026-12-19 (remedy R3 of
`docs/superpowers/notes/2026-12-19-ux-remedies.md`, and this design).

## Intent

Three surfaces leave keys or a button unsaid (the grid's rows "Notepad › tabs", "Bell and history
panel", "Quick › Log out button"). Each says it where the user looks, with nothing resident.

## Design

1. **The notepad's help row follows the tabs.** One tab: unchanged,
   `esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick`. Two tabs or more:
   `esc close · ctrl+t new · ctrl+w close tab · alt+1-9 tab` (55 cells: the help row has 56; Ctrl+Tab
   stays in the docs, Alt+digit does the same). Read only and a message are unchanged.
2. **The notifications panel gains a footer**, muted, under "Clear all":
   `⏎ run · del remove · esc close` ("run", not the first "open": the 32-column panel cut the
   longer line, and Enter runs the entry's default action).
3. **Log out stays hidden by default.** `install.md`, under the key table, gives the line that shows
   it on any compositor run under systemd-logind: `logout = ["loginctl", "terminate-session", "auto"]`
   (`auto`, not `self`: a daemon run as a systemd user unit is in no session, and `self` would find none)
   (the builder's call: one line for every compositor instead of one per compositor, the example
   `quick-settings.md` already gives).

Non-goals: the two configurable quick toggles (commands: file-only by a settled rule, `settings.md`).

## Cost

Static: two strings and one drawn row; no timer, no thread, no setting.
