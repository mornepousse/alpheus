//! The usage text of `alpheus-launch --help`.
//!
//! A move out of `lib.rs`, kept verbatim: that file is near its ceiling.

pub(crate) const USAGE: &str = "\
Usage: alpheus-launch [--toggle | --close | --dmenu [--prompt TEXT] [--index] [--password] [--visible N] [--columns]
                      | --dnd on|off|toggle [--for 1h30m | --until HH:MM] | --clear-notifications | --failed-refresh | --osd brightness|show [--icon GLYPH] [--level N | --label TEXT [--word WORD]] | --custom ID (--text TEXT | --icon GLYPH | --clear) [--hue NAME] [--tooltip TEXT] [--ttl SECS] | --bar toggle|show|hide | --quick [sound|wifi|bluetooth|vpn|shield|dnd|battery] | --popup <module> | --center [TAB] [--preset SLUG | --tool NAME] | --calc | --windows
                      | --timer start DURATION|pomodoro|stopwatch|pause|resume|toggle|stop|skip|popup
                      | --timer shutdown DURATION | --timer shutdown-cancel | --notes | --notes-append TEXT|- [--tag TAG]
                      | --clipboard | --clipboard-clear | --tools | --binds | --kill | --power | --shield on|off|toggle|status|allow | --capture full|area|area-save|pick|annotate|ocr|record|record-area|stop
                      | --wallpaper next | --help]

  (no option), --toggle   open the launcher, or close it if it is open
  --close                 close the launcher
  --dmenu                 show the lines read on standard input, print the chosen one
  -p, --prompt TEXT       with --dmenu: text shown before the input
  --index                 with --dmenu: print the chosen line's position (from 0) instead of
                          its text; -1 for typed text that matches no line
  --password              with --dmenu: show the typed text as dots and no list (standard
                          input is ignored); the text is printed as typed, never logged
  --visible N             with --dmenu: list only the first N lines until something is typed;
                          typing searches every line (not with --password)
  --columns               with --dmenu: read each line as title<TAB>description, drawn under the
                          title and in a card; the whole line is printed (not with --password)
  --placeholder TEXT, --width N, --lines N
                          with --dmenu: accepted for fuzzel's sake, ignored
  --dnd on|off|toggle     the bar's do-not-disturb (notifications module)
  --for DURATION, --until HH:MM
                          with --dnd on: end it after 30m, 2h or 1h30m (1m to 24h), or at the
                          next local HH:MM; either one replaces an earlier end
  --clear-notifications   empty the bar's notification history
  --failed-refresh        read the bar's failed-unit counts again now (the failed module; nothing without it)
  --osd brightness        show the laptop's backlight level (read once; never changed)
  --osd show              show a scriptable pill: --level 0..100 or --label TEXT [--word WORD], with optional --icon GLYPH
  --custom ID             update or clear a declared [[custom]] bar slot: --text TEXT / --icon GLYPH [--hue NAME] [--tooltip TEXT] [--ttl SECS], or --clear
  --bar toggle|show|hide  hide or show the bar on every output (releases its exclusive zone while hidden)
  --quick [sound|wifi|bluetooth|vpn|shield|dnd|battery]
                          open or close the bar's quick settings (at the volume with sound, on the Wi-Fi
                          with wifi, on Bluetooth with bluetooth, on the VPNs with vpn)
  --popup <module>        open a bar module's popup as its left click does, on the focused output (media, privacy,
                          shield, volume, network, bluetooth, battery, resources, notifications, timer, clock, power)
  --center [TAB] [--preset SLUG | --tool NAME]
                          open, focus or close the control center's terminal window, on TAB, with a
                          Diagnostics preset or a tool started (words: a-z, 0-9 and -)
  --calc                  open the launcher as a calculator (Enter copies the result), or close it
  --windows               open the window switcher (the previous window selected), or select the next window when it is open
  --timer start DURATION  start the bar's focus timer: 90s, 25m, 1h30m or a bare number of minutes (1 s to 24 h)
  --timer shutdown DURATION  power off after DURATION (same forms), alongside the timer; shutdown-cancel cancels it
  --timer pomodoro|stopwatch|pause|resume|toggle|stop|skip|popup
                          start a Pomodoro or a stopwatch, pause, resume, toggle or stop the timer,
                          skip to a Pomodoro's next phase, open or close its popup
  --notes                 open or close the quick notepad (its text is kept in $XDG_STATE_HOME/alpheus/notes.txt)
  --notes-append TEXT|- [--tag TAG]
                          append TEXT (or standard input when -) to the active notepad tab without opening it; --tag appends #TAG
  --clipboard             open or close the clipboard history (with [clipboard] enabled in bar.toml)
  --clipboard-clear       empty the clipboard history (pinned entries stay)
  --tools                 open the Tools menu, or close it
  --binds                 open the compositor's key bindings (Mango, Sway), or close them
  --kill                  open the kill list (your processes), or close it
  --power                 open the power menu (lock, log out, reboot, power off), or close it
  --shield on|off|toggle  switch Shield mode (the commands of [shield] in bar.toml; the password prompt is theirs)
  --shield status         print the state, and the blocked USB devices while it is on
  --shield allow          pick a blocked USB device in the launcher's box and allow it
  --capture full          copy a screenshot of the focused output
  --capture area          pick an area (drag, Enter or release to confirm, Esc to cancel), copy its screenshot
  --capture area-save     pick an area, save its screenshot to the pictures folder
  --capture pick|annotate|ocr|record|record-area|stop
                          colour picker, annotate an area, text of an area, record the screen or an area, stop recording
  --capture select        debug: run the area selector alone; nothing is captured
  --wallpaper next        apply the next image of [wallpaper] dir in launcher.toml (after the last one applied), for a timer
  -h, --help              show this help

Exit codes: 0 done or chosen (--osd: also when there is nothing to show; --quick: also without the quick module), 1 menu cancelled,
2 error (another menu open, bad usage, no answer, the bar restarting mid-request, the notifications
or timer module not in bar.toml, the clipboard history off in bar.toml or without a data-control protocol, no [quick] session command for --power, --binds on a compositor with no key bindings source, no [shield] in bar.toml, [wallpaper] off or its folder without an image, a shield command already running, --shield status with the state unreadable, --shield allow with the mode off), 3 alpheus-demon not running (launcher unreachable), or older than
the option used (it answers the verb or a word of it as unknown, or lacks a dmenu flag: --index/--password/--visible/--columns; restarted since the upgrade? until then, use another menu).

--shield allow waits for a choice the same way; Escape exits 1.
--dmenu waits for a choice with no timeout of its own: as long as the
person takes to pick a line, however long that is.
";
