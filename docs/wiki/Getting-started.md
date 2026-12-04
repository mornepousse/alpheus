# Getting started

alpheus reads its settings from a few optional TOML files in `~/.config/alpheus/` (or
`$XDG_CONFIG_HOME/alpheus/` when that variable is set). With no file at all you get the defaults,
and no message. This page shows the first edit and what to expect after it.

## A first `bar.toml`

```toml
# ~/.config/alpheus/bar.toml
# A taller bar, and a clock that shows the date as "2026-12-04".
height = 28

[clock]
date = "%Y-%m-%d"
```

Make the folder if it does not exist (`mkdir -p ~/.config/alpheus`), save the file there, then
restart the daemon (below).

## Which file is read when

| File | Configures | Read |
|---|---|---|
| `bar.toml` | the bar, its modules, notifications, OSD, quick panel and the other daemon features | once, when `alpheus-demon` starts |
| `theme.toml` | colours, light or dark, bar style | watched, applied live |
| `launcher.toml` | the launcher | at each open of the launcher |
| `config.toml` | the control center | once, when the control center starts |

## Restarting the daemon

Only one `alpheus-demon` runs per session: a second one refuses to start (it logs
`alpheus-demon is already running` and exits). To apply a `bar.toml` edit, stop the running one,
for example with `kill` and its pid, then start it again the way your session starts it.

```sh
pgrep -x alpheus-demon     # its pid
kill <pid>
```

## If it does not work

An invalid file never crashes anything: alpheus falls back to the defaults for that file and prints
a warning. For `bar.toml`, `launcher.toml` and `theme.toml` the warning goes to the daemon's
standard error, so run it from a terminal or read its journal; for `config.toml` it shows on the
control center's status line.

The trap: `bar.toml`, `launcher.toml` and `config.toml` reject unknown keys, so **one typo (or an
unknown module name) discards the whole file**, not only the line. If your bar looks untouched
after an edit, read the warning first. `theme.toml` is lenient: a bad key is ignored with a
warning and the rest applies.

Reference: [Where the files are and when they are read](https://github.com/mornepousse/alpheus/blob/main/docs/configuration.md#where-the-files-are-and-when-they-are-read).
