# Decisions awaiting confirmation at the trial

Each entry below still carries `Status: awaiting confirmation at the trial` in `docs/decisions.md`.
Mark each "settled" (the status line is then removed) or "reopen". Statuses in `decisions.md` are unchanged until then.

65 entries.

| Entry | Date | settled / reopen |
|---|---|---|
| The timer is drawn at rest | 2026-11-15 |  |
| The timer counts wall-clock time | 2026-11-15 |  |
| One deadline, armed only while a timer runs | 2026-11-15 |  |
| The clock's minute tick re-checks the timer | 2026-11-15 |  |
| A late end is applied once | 2026-11-15 |  |
| A change applies a due end first | 2026-11-15 |  |
| Under do-not-disturb the end goes to the history only | 2026-11-15 |  |
| The 24-hour stopwatch stop is silent | 2026-11-15 |  |
| `done` is cleared by looking, and is never saved | 2026-11-15 |  |
| The state file is hostile input | 2026-11-15 |  |
| The popup lists what the state allows | 2026-11-15 |  |
| The popup's one-second tick exists only while it is open | 2026-11-15 |  |
| The verb opens the popup under the chip | 2026-11-15 |  |
| Logs carry fixed words and numbers only | 2026-11-15 |  |
| Reboot and power off ask first, and a second activation confirms from 0.4 s to 3 s | 2026-10-13 |  |
| Nothing is selected when the power menu opens | 2026-10-13 |  |
| A held key repeats only to move, in the power menu | 2026-10-13 |  |
| The resources history is kept always, as whole samples | 2026-11-15 |  |
| The resources popup spans 60 times the interval | 2026-11-15 |  |
| Every resources item keeps its block in the popup | 2026-11-15 |  |
| Each resources graph has a set scale; the network's follows its peak, with a floor | 2026-11-15 |  |
| The resources popup has no timer of its own | 2026-11-15 |  |
| The left click opens the resources popup and the right click runs `[actions] resources` | 2026-11-15 |  |
| A muted app stream still lights the microphone | 2026-10-16 |  |
| A compositor's screencast release counts after a one-second hold | 2026-10-16 |  |
| The privacy popup lists apps and selects nothing | 2026-10-16 |  |
| A burst of camera triggers is scanned at most one second after its first | 2026-10-20 |  |
| A video node udev has not opened to the user yet is watched again when its attributes change | 2026-10-20 |  |
| An unknown Shield state is never read as off | 2026-11-21 |  |
| A Shield switch succeeds when the flag reaches its target | 2026-11-21 |  |
| A running Shield command is never killed at its deadline | 2026-11-21 |  |
| Shield commands and reads run on a short-lived thread | 2026-11-21 |  |
| A Shield verb for the state already held runs nothing | 2026-11-21 |  |
| The picker line starts with the checked vendor and product ids | 2026-11-21 |  |
| The blocked USB devices are read when asked, never watched | 2026-11-21 |  |
| The Shield flag may not share a directory with alpheus's configuration | 2026-11-21 |  |
| The Shield flag is watched in the theme watch's inotify instance | 2026-11-21 |  |
| The Tools menu reaches the clipboard, the shield and the diagnostics tab through one file | 2026-11-21 |  |
| A built-in replays the daemon's own verb after the box has closed | 2026-11-21 |  |
| Every action of the Tools menu closes the box, toggles included | 2026-11-21 |  |
| A tab opens in the managed window unless `[actions] open_tab` is set | 2026-12-01 |  |
| Everything a built-in spawns runs in its own scope | 2026-11-21 |  |
| The Tools menu reads states and choices one job at a time on a short-lived thread | 2026-11-21 |  |
| A rule is matched on the whole app name, any case | 2026-11-15 |  |
| The do-not-disturb file holds one of three forms | 2026-11-15 |  |
| The user's choice wins over a capture | 2026-11-15 |  |
| A timed do-not-disturb ends on the wall clock | 2026-11-15 |  |
| A battery alert is given only while the server serves | 2026-11-15 |  |
| A click on a slider's bar sets the level of the cell | 2026-10-11 |  |
| The selected slider row is banded across the whole row | 2026-10-11 |  |
| Only the arrow keys repeat in the quick panel | 2026-10-11 |  |
| The quick panel's outputs detail stays open after a choice | 2026-10-11 |  |
| A session button closes the quick panel | 2026-10-11 |  |
| Do not disturb shows in the quick panel only with the notifications module | 2026-10-11 |  |
| The wheel moves the quick panel's window only when the lines do not fit | 2026-10-11 |  |
| The quick panel reads the sink list through a shared tap | 2026-10-11 |  |
| The Wi-Fi password lives in one boxed buffer that is wiped | 2026-10-11 |  |
| An SSID that nmcli would misread is never passed to it | 2026-10-11 |  |
| A failed Wi-Fi attempt deletes its new profile only when sure | 2026-10-13 |  |
| alpheus never handles a VPN secret | 2026-11-15 |  |
| Space on the VPN row takes the active profile down, else brings the last used one up | 2026-11-15 |  |
| A VPN attempt lives in the panel only, and taking a profile down is no attempt | 2026-11-15 |  |
| A toggle's state that cannot be read shows `·`, never off | 2026-10-11 |  |
| The do-not-disturb detail marks and opens by the current state | 2026-11-15 |  |
| A pairing is answered by alpheus's own agent, for that device only | 2026-10-20 |  |
