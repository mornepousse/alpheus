# Key grammar

One page for what a chord means on every alpheus surface. New work follows it; a surface that
differs is a named exception below, never a silent one. The surface pages
([features/](features/README.md)) hold the details of each; this page holds the pattern.

The surfaces: the **bar's popups** (power menu, media, resources, timer, calendar, notifications
panel, quick settings panel), the **launcher** and the **Tools menu** (one box), the **notepad**,
the **cards** (polkit, keyring, pinentry, and the lock screen's field) and the **control center**.

## The grammar

| Chord | Role | Where | Exceptions |
| --- | --- | --- | --- |
| `Enter` | Act on the selected row. A question (Reboot, Power off, Forget, a code) asks first; a second `Enter` between 0.4 s and 3 s later confirms. | Every surface with a selection; a card submits its field. | The notepad types a newline (`Ctrl+Enter` ticks a box). The quick panel's Wi-Fi password field sends on `Enter`. |
| `Space` | Same as `Enter` on a row; toggles a switch. | Bar popups, the quick panel (its session row included), the control center. | The launcher and the cards type a space. |
| `←` `→` | Step a value or a choice: a slider's step, the headset's mode, the Power profile (`←` previous, `→` next), a button of the media popup, the timer's length. `→` also opens a detail where a row has one. `←` leaves a detail. | Bar popups, the quick panel, the control center. | The launcher and the notepad move the caret. |
| `↑` `↓` | Move the selection one row. It stops at the ends and never wraps. | Every list. | The notepad moves the caret. |
| `Ctrl+P` `Ctrl+N` | The same as `↑` `↓` in a list. | The popups, the launcher, the Tools menu. | **The control center's `Ctrl+P` is its command palette**, not "up". |
| `Tab` `Shift+Tab` | Next and previous: a row in the power menu, the resources popup and the timer; a mode in the launcher; a tab in the Tools menu and the control center; an identity on the polkit card. | See the exceptions. | **Per surface, deliberately**: rows (power menu, timer), modes (launcher), tabs (Tools menu, control center), identities (polkit card); the notepad types four spaces. |
| `Home` `End` | First and last row. | Lists that have them (launcher, quick panel details, notifications panel, resources). | The notepad moves the caret to the line's start and end. |
| `Esc` | Cancel the question, leave the detail, close the popup, in that order. A card **cancels** the request. | Every surface. | The lock screen's `Esc` **clears the field** (it cannot be cancelled); the notepad's `Esc` closes the pad. |
| `Ctrl+U` | Clear the whole field or query. | The launcher's box, the Wi-Fi password field, every card's field (polkit, keyring, pinentry) and the lock screen's. | The notepad does not map it. |
| `Backspace` | Erase one character, and repeats while held. | Every field. | |
| `Ctrl+W` | Erase a word in the launcher's field. | The launcher. | **The notepad's `Ctrl+W` closes the tab** (asking first when it has text). |
| `Ctrl+Backspace` | Erase a word. | The notepad. | |
| `Ctrl+Enter` | The row's other action: run detached (launcher), force kill (Tools), pin (clipboard), tick a box (notepad). | Launcher, Tools menu, notepad. | |
| `1` to `9`, `0` | Pick a row by its number: the power menu's rows, the control center's tabs (`0` is the tenth, Settings). | Power menu, control center. | The notepad's tabs are `Alt+1` to `Alt+9`; in the launcher a digit types. |
| `Shift+↑` `Shift+↓` | Move the selected entry of an ordered list one place: the Settings tab's modules, fonts, resources, disks and notification rules (the first matching rule wins). | The control center's Settings tab. | |
| `Ctrl+PageUp` `Ctrl+PageDown` | Previous and next page of the Settings tab, from anywhere in it. | The control center's Settings tab. | |
| `r` | Reset the selected row of the Settings and Appearance tabs to your file's value or the default (only when it holds a saved value). | Settings, Appearance. | Elsewhere in the control center `r` restarts a unit (Diagnostics). |
| A held key | Repeats only to move or erase, never to act: a held `Enter`, `Space` or digit acts once. | Every popup. | |
| Hover | Selects the row under the pointer and runs nothing. A left press selects and acts. | Every bar popup with a list. | |

The chords of one surface alone (the launcher's `Ctrl+K`, `Ctrl+R` and `Ctrl+Space`, the notepad's
`Ctrl+T`, `Ctrl+Tab` and clipboard keys, the control center's `/` and `q`) are on that surface's page.

## What a popup selects at open

The first row, as every list: the power menu opens on Lock and the resources popup on `Monitor…`;
the notifications panel opens on the newest entry; the media popup on the play/pause button; the
quick panel on the row its entry point names (its first row from the bar); the timer on its first
action. See "The first row is selected when a
popup opens" in [decisions.md](decisions.md).

## Reaching a popup from a key

`alpheus-launch --popup <module>` opens the popup of a module as its left click does; the verbs
`--power`, `--quick`, `--notifications` and the rest are in [cli.md](cli.md).
