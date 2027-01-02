# The launcher

A centred box for apps, open windows, `$PATH` commands, recent files, a calculator, symbols, a web search and the
lines of your own menu scripts, opened and closed by the daemon itself. This page says what it does,
how to use it, how to configure it, how it is built, which rules the tests enforce on it, and what it
costs. It describes the code as it is today.

## What it does

The box has five modes: **All**, **Apps**, **Windows**, **Commands** (the executables on `$PATH`) and **Files** (the recent files; only while `recent_files` is above 0).
Typing ranks the results with [nucleo](https://github.com/helix-editor/nucleo) (Helix's fuzzy
matcher) and then by frecency, which also orders the empty query, most-used first. Nothing of the
launcher stays resident while it is closed, not even a thread.
An open window whose class names an installed app is found by that app's name too, but always ranks
below the app's own row (a client picks its class itself; see decisions.md, "A window's class never
stands for its app"), and its card shows the class as is.

![The alpheus launcher, All mode, sample data (fictional apps and windows), default theme (catppuccin, dark)](../images/launcher.png)

### The calculator

A query that looks like arithmetic shows one row above the other results, or alone with
`alpheus-launch --calc`. It takes `+ - * / % ^`, parentheses, `x` as a multiplication, `0x`/`0b`/`0o`
and `_` in numbers, `pi` and `e`, and `sqrt`, `cbrt`, `abs`, `ln`, `log`, `log2`, `exp`, `sin`, `cos`,
`tan`, `asin`, `acos`, `atan`, `round`, `floor`, `ceil`, `min`, `max`.

Integers are exact (128 bits) and fall back to floating point on overflow; results keep 12
significant digits. `%` is the truncated remainder, as in C and Rust: `-7 % 3` is `-1`. Percentages
also work as `20% of 150` and as trailing adjustments on `+` and `-` (`200 + 15%` is `230`,
`100 + 10% - 10%` is `99`). A result computed from hexadecimal, binary or octal input also shows
`0x…` and `0b…`.

Units convert with `<value> <unit> to <unit>` (or `in`): length (`mm cm m km inch ft yd mi`), mass
(`mg g kg t oz lb`), temperature (`c f k`), data (`b kb mb gb tb pb`, `kib … pib`) and time
(`ms s min h d`). Inches are typed `inch` (or `inches`): `in` is the keyword, so `12 in to cm` gives
no row. A word such as `e`, `pi`, `2048`, `7zip` or `1password` never shows the row.

Three developer conversions are built in and also appear in All mode:

- **Colours**: `#rgb` and `#rrggbb` convert to `rgb(r, g, b)` (with `hsl(h, s%, l%)` and `#rrggbb` or
  `0xrrggbb` alongside); `rgb(r, g, b)` and `hsl(h, s%, l%)` convert to `#rrggbb` (with the other
  forms alongside).
- **Unix permissions**: `chmod 755` or `chmod 4755` (3 or 4 octal digits) converts to symbolic form
  (`rwxr-xr-x`, `rwsr-xr-x`, with octal and binary alongside); `chmod rwxr-xr-x` (or 10 characters
  pasted from `ls -l`, such as `chmod -rwsr-xr-t`) converts to 4-digit octal (with hex and binary
  alongside).
- **IPv4 CIDR subnets**: `192.168.1.0/24` shows the usable host range (`192.168.1.1 - 192.168.1.254`),
  the host count (`254 hosts`) and the netmask (`255.255.255.0`), including `/31` (2 hosts) and `/32`
  (1 host).

`Enter` copies the answer (`3.10685596119 mi`), `Ctrl+Enter` copies `5 km to mi = 3.10685596119 mi`,
through `copy` in `launcher.toml` (`[]` hides the action); the copy is not recorded in the history.
Nothing is resident, and nothing runs per keystroke beyond the parse.

### A timer

With the `timer` module on, `timer <duration> [name]` or `in <duration> [name]` in the All mode puts
one row first, `Start timer: 15m — tea`; Enter starts the countdown. The duration is as for
`--timer start`; after `in` it needs a unit (`in 2` stays a search). The name is cut at 32
characters, and the query is not kept in the query history
([timer](timer.md)).

### The prefixes

A query that starts with `?`, `:`, `"` or `$` in the All mode lists only that prefix's rows. They are
never prefixes under `--password`, in the Apps, Windows and Commands modes, or in script and dmenu
menus, where they are plain text. A prefix alone shows a hint line, not a row.

- `? rust ratatui` shows `Search the web: rust ratatui`; Enter opens `search` (default
  `https://duckduckgo.com/?q={query}`, the text percent-encoded as one parameter) through `open`
  (default `["xdg-open"]`, the URL as the last argument), in a systemd scope like an app, so the
  browser never dies with the bar. Configured `[search_shortcuts]` keywords in `launcher.toml` match
  the first word case-insensitively when followed by whitespace and a query (`?docs serde` shows
  `Search docs: serde` and opens that shortcut's URL template); a bare keyword with no query falls
  back to `search`. Setting `search = ""` with `[search_shortcuts]` keeps `?` active for shortcuts
  alone; `search = ""` with no shortcuts, or `open = []`, turns the prefix off, and a `?` query is
  then searched as text. It is never recorded in the history.
- `:heart` searches the symbols: emoji, everyday Unicode symbols and, when a Nerd Font is configured,
  Nerd Font glyphs, in one list. `:coeur` finds the same ❤️: every emoji and every symbol has its name
  and keywords in English and in French, and the needle is folded (case, accents, `œ`, `æ`, `ß` and
  curly apostrophes), so `:fleche`, `:flèche` and `:arrow` all find `→`. The sets are the 1,906
  fully-qualified emoji of Unicode 16.0 (the skin-tone variants are not rows), 1,468 symbols (arrows,
  maths, currency, box drawing, Greek, punctuation, dingbats, Latin-1's `¡ ¿ × ÷`...) and, only when
  `[font] family` or one of `fallback` contains `Nerd Font`, or `NF`, `NFM` or `NFP` as a whole word (any case, decided at each open), the
  10,615 glyph names of Nerd Fonts (an id the table drops for a shorter one of the same code point stays searchable as an alias), which always rank after every emoji and symbol. A name that starts
  with the needle ranks first, then a keyword that does, then the fuzzy matcher, but only when nothing
  matched by prefix (so `:nf heart` lists Nerd glyphs, not every emoji with an `n` and an `f` in it);
  inside a tier the order is the score, then what you picked before, then emoji, symbols, Nerd, then
  the table's order; at most `rows`. Each row shows the symbol, its name in the language that matched,
  its set, and for a symbol or a glyph its code point. A bare `:` lists the symbols you picked last (a Nerd glyph too, ordered by frecency like the others; a search puts them last),
  and so does a needle that folds to nothing (`:-`).
  Enter copies the symbol through `copy`, `Ctrl+C` does the same, `Ctrl+Enter` copies its name (the id
  of a Nerd glyph), and `Shift+Enter` types it through `type` (`["wtype", "-"]`; unset, it copies
  like Enter; when the typing program cannot start, the symbol is copied instead and a bubble says
  `symbol not typed: copied instead`). The pick is remembered by its symbol alone, never by what you typed
  ([decisions](../decisions.md#a-picked-symbol-is-recorded-in-the-history)). `skin_tone` (`light`
  to `dark`) is applied when a hand or a person is copied or typed; the history keeps the neutral
  one. A symbol your fonts cannot draw stays in the list, dimmed, with its code point in place of
  the usual note (the first one, then ` …` when it has more than one that draws), and only the rows
  on screen are checked. The check is per code point: a flag or a ZWJ sequence whose pieces exist but
  whose ligature does not is not marked. Colour needs an emoji font in `[font] fallback` of `bar.toml` (for example
  `["DejaVu Sans Mono", "Noto Color Emoji"]`, the key replacing the default). A symbol's name sits
  in one column by the width its code points sum to: a sequence that draws two cells wide but sums
  to one (❤️, a keycap, a family) starts its name one cell early. `:!x` is the matcher's negation.
  There is no popularity rank: no source of one may be redistributed under MIT (Unicode's frequency
  table needs written permission, and the sentiment ranking is ShareAlike), so the order is the
  one above and frecency does the rest
  ([decisions](../decisions.md#no-popularity-rank-for-emoji-until-unicode-allows-one)).
- `"` lists the clipboard history (see [Clipboard history](clipboard.md)); only while
  `[clipboard] enabled = true`, otherwise plain text.
- `$ sleep 5 && notify-send hi` shows `Run in a shell: …`; Enter runs `sh -c -- <text>` detached in a
  scope, `Ctrl+Enter` in `terminal_hold`. The text is never recorded or logged.
- `;` lists user text snippets from `$XDG_CONFIG_HOME/alpheus/snippets.toml` (only when at least one
  valid `[[snippet]]` entry is loaded; absent or empty, `;` stays plain text and costs nothing).
  The file is read once when the app launcher opens (bounded to 64 KiB and 256 entries, dropped
  when the box closes: zero resident memory, no watch). Each `[[snippet]]` has `name`, optional
  `key` (no spaces) and `text` (up to 4 KiB, multiline allowed). Typing after `;` ranks exact
  key matches first, then key, name and body text; a bare `;` lists snippets in file order.
  `Enter` and `Ctrl+C` copy the expanded text on `copy`'s standard input; `Shift+Enter` types it
  through `type` when configured (closing the box first, as for symbols), otherwise copies it.
  Placeholders `{date}` (`YYYY-MM-DD`), `{time}` (`HH:MM`), `{datetime}` (`YYYY-MM-DD HH:MM`) and
  `{uuid}` (random v4) are expanded in a single pass at activation time (preview shows live date and
  time and keeps `{uuid}` literal so redraws stay deterministic). Neither snippets nor `;` queries
  are recorded in `launcher-history`, `launcher-queries` or the log.

Of the five, `:` and `$` are always claimed: a query that starts with one never ranks apps (set
`[prefixes]` to something else if you search names that start with them; a configured mode prefix is
taken first). The attribution of the symbol names and the Nerd Fonts licence are in `NOTICE`.

### Recent files

The **Files** tab lists the files and folders GTK applications recorded in
`$XDG_DATA_HOME/recently-used.xbel` (`~/.local/share` by default), newest first (the later of their
`modified` and `visited` times), at most `recent_files` (500 by default; `0` turns the files off
entirely: no read, no tab, no prefix, no row). Typing ranks them on the file name, a folder on its
name. `~` (`prefixes.files`) jumps into the tab, as `>` does into Commands. Empty, the tab says
`no recent files · GTK apps list them`: a terminal editor records nothing there.

- **Read at each open, never indexed.** The file is read on the scan thread when the app launcher
  opens (Mod+Space), after the apps, and nowhere else: not for dmenu, a script, the calculator, the
  clipboard, the Tools menu or the kill list. No index, no watch, nothing between two opens: a file
  saved while the box is open shows at the next open. Only `file://` entries are kept (a `file://`
  with a host other than empty or `localhost`, `sftp:`, `smb:`, `recent:` are dropped), each path once;
  a path that is not valid UTF-8 is dropped; a file over 4 MiB is not read.
- **In All**, a query of two characters or more shows at most three file rows, after the third
  regular result, and only when the name matches by its start or by the start of one of its words (never
  by fuzzy match alone). Never with an empty or a prefixed query.
- **Rows.** A file or folder row has its own glyph; the second line is the folder (`~` for the
  home, cut in its middle when long); the card shows the kind, size and date. A file that is gone stays
  listed, muted and marked "missing"; Open, Open folder and Preview on it say "the file is gone" and the
  box stays open. A file on a network or FUSE mount (read once from `/proc/self/mountinfo`) is never
  `stat`ed nor read: it shows no "missing" mark and no text head. A path that goes through a link into
  such a mount counts as remote. The `stat` runs on the scan thread, never on the loop.
- **Private.** Files never enter `launcher-history`, which keeps ids and numbers only; a file row
  ranks by the xbel's own recency. A path, a name or a query is never logged.

### The action list

`Ctrl+K` replaces the results with the actions of the selected row, each with its keys on the right;
`↑` `↓` pick, `Enter` runs the picked one, `Esc` or `Ctrl+K` returns with the query intact. The keys
work on the row directly, without opening the list. It exists for file, symbol, app, window and
clipboard history rows; on any other row `Ctrl+K` does nothing. A file or symbol row's card is
filled from the same list, so the two never disagree.

An app's list is Open (`Enter`), its `.desktop` actions (the first one `Ctrl+Enter`), Open in
terminal (not for an app that already runs in one) and Copy command (the raw `Exec=` line, field
codes included). A window's is Focus (`Enter`), Copy class and, when it has one, Copy title. Closing
a window is not offered: the launcher never writes to the compositor beyond focus. A clipboard
entry's list is Copy (`Enter`), Type (`Shift+Enter`, with `type` set, for an entry with no line break:
[why](../decisions.md#only-a-one-line-clipboard-entry-is-typed)), Copy as one line (an entry of
several lines), Open URL or Open folder (a one-line address or path; a file is shown in its folder as a file row's is, and a
path on or through a network mount, or with the mount table unreadable, is refused) and Send to Notes. Pinning and forgetting keep their own keys
and are not in the list. An empty `open` or `copy` hides what needs it.

A file row's actions:

| Action | Key | What it does |
| --- | --- | --- |
| Open | `Enter` | the file through `open` (`xdg-open`), in a systemd scope like an app; a folder row opens the folder |
| Open folder | `Ctrl+Enter` | the file manager shows the folder with the file selected |
| Copy path | `Ctrl+C` | the path on the `copy` program's standard input, never its argv; the box closes |
| Copy name | `Ctrl+Shift+C` | the file name, the same way |
| Preview | `Ctrl+Space` | Quick Look (not on a folder) |
| each `[[file_actions]]` | `Alt+1` to `Alt+9` | its `run`, in this order |

A symbol row's list is Copy (`Enter`, `Ctrl+C`), Copy name (`Ctrl+Enter`) and, when `type` is set,
Type (`Shift+Enter`). An empty `open` hides Open and the folder fallback; an empty `copy` hides the
copies. A right click on a row of the list does nothing: it takes a left click or a key.

**Open folder** calls `org.freedesktop.FileManager1.ShowItems` on the session bus through `gdbus call`,
started as a watched child: the loop hears its end on a pidfd, so nothing blocks or polls. The call
carries `--timeout 2`, and D-Bus's own default reply timeout (about 25 s) still bounds it, so the
longest it can take is that plus 2 s. If `gdbus` is missing, fails to start, times out, or ends with any
status but 0 (it exits 1 and prints `Error: ...` on `ServiceUnknown` and on its own timeout; read from
GLib's source from memory, since no test runs `gdbus`), the launcher opens the parent folder with `open`
instead, and the file is then not selected. Closing the box while the call runs drops the call and its
child.

**Your own actions.** `[[file_actions]]` entries are argv lists with no shell. `{path}`, `{uri}`,
`{name}` and `{dir}` count only as a whole element and become exactly one argument, so a name full of
shell syntax reaches the program as one string. `{name}` and `{path}` can begin with `-` (a file called
`-rf`): when the program reads options, put `--` before the placeholder, as in
`run = ["my-tool", "--", "{path}"]`.

### Quick Look

`Ctrl+Space` (or the Preview action) on a file row replaces its card with a preview; `Ctrl+Space`
again or `Esc` brings the card back (the footer then says `Esc Back`). While it is on it follows the
selection, and a row that is not a file shows its card. The preview is, in order:

1. **an existing freedesktop thumbnail**, `$XDG_CACHE_HOME/thumbnails/{x-large,large,normal}/<md5 of
   the file's URI>.png`, the largest that exists, scaled down to fit and never up. The URI is hashed
   as GTK wrote it, never re-encoded. A thumbnail whose `Thumb::MTime` is missing or differs from the
   file's modification time is stale and not shown. At most 512 px on a side, a 2 MiB file and 1 MiB
   decoded, checked on the header before any buffer. Nothing makes a thumbnail: one a file manager
   never made shows none;
2. **else the first 4 KiB of a local text file** (`text/*`, JSON, XML, shell, TOML), refused with a NUL
   byte or invalid UTF-8, tabs as four spaces, as many lines as fit;
3. **else "no preview"** with the card's facts. A folder has no preview.

The reads run on one short-lived thread, `alpheus-preview`, never on the event loop, so a disk that
has spun down stalls the loader and not the bar; the pane shows an ellipsis until it answers. One
loader runs at a time. See "Quick Look loads off the loop" in [decisions](../decisions.md) (the owner
approved the thread on 2026-12-16).

### The query history

Off by default (`query_history = 0`): the file is never opened, read or written, and `Ctrl+R` says
"search history is off". With `query_history` above 0 (at most 200), the query typed when an action ran
on a result is kept in `$XDG_STATE_HOME/alpheus/launcher-queries` (a 0600 file in a 0700 folder, one
query per line, written atomically), newest first, a repeat moving to the top. `Ctrl+R` opens "Recent
searches": typing filters them, `Enter` puts the chosen query in the field (it runs nothing), `Delete`
forgets one, `Esc` or `Ctrl+R` goes back. It works in the five tabs that record.

Never kept: a query closed with `Esc`; an empty one, one that starts with a space (the way to search
without a trace) or over 256 bytes; one that starts with a launcher prefix. The prefix rule: the
configured prefixes (`prefixes.commands`, `windows`, `tools`, `files`, each if not empty, on or off) are
compared whole, so `@x` is kept when `windows = "@@"`; the built-in ones (`?`, `/`, `~`, `:`, `$`, `"`,
`=`, `;`) by their first character, so a prefix switched off later leaves no typed text behind. Also never:
a query whose action ran typed text in a shell, answered a script menu, copied a clipboard row, ran a
Tools row or the calculator; anything in dmenu, `--password` or a script menu. A history file that
exists but cannot be read is left alone, never replaced by one row. Separate from `launcher-history`,
whose rule (ids and numbers only) stays true.

Turning `query_history` back to 0 does not delete the file: it stays on disk, unread. Remove
`$XDG_STATE_HOME/alpheus/launcher-queries` by hand to forget it.

### The window switcher

`alpheus-launch --windows` opens the windows with the previous one selected, so Enter goes back to
the last window. A second `--windows` while it is open steps down the list, as `Tab` does
(`Shift+Tab` up), wrapping, so holding the modifier and pressing the key again walks it. A
`--windows` within 250 ms of the switcher's own open is ignored, because some compositors fire a key
bind twice (Hyprland re-fires a press bind on release). Esc closes. There is no tab strip, no
thumbnail, no scan of apps or `$PATH`, and nothing resident.

### The command sources

A menu script's lines can be searched next to the apps. A `[[sources]]` table in `launcher.toml`
names a `list` command and a `run` command. `list` runs once per open, on the thread that already
scans the applications, after them: 1 s at most, 2,000 lines, 256 KiB. `run` receives the chosen line
as one argument, never through a shell; it is the cleaned line (controls and invisible formatting
characters removed, U+2028 and U+2029 turned into a space), not the script's raw bytes.

A line `Captures · Screenshot zone` shows as **Screenshot zone**, then `Captures` dimmed. It is found
by typing either part. It is never listed on an empty query, in another mode or behind a prefix. Its
use is remembered for the ranking like an app's.

A source that fails, hangs or floods is cut off and logged once, and the launcher opens as usual.
Whatever the list command started is killed with it when the read ends. If the daemon itself is
killed mid-read, the list command dies too, but processes it left in the background do not; a systemd
unit with `KillMode=control-group` (the default) cleans them up.

## Using it

**What the box says.** In the All mode, the empty field lists, dim, each prefix that works as
configured, then the calculator: `? web · : symbols · / tools · ~ files · $ shell · " clipboard ·
> commands · 2+2 maths` (`? web` only with `search` and `open` set, `/` and `~` only with their
`[prefixes]` set, `~` only with `recent_files` above 0, `"` only while the clipboard history is
available). A narrow box cuts the list after its last whole item; the first key typed takes it away.
The footer names what Enter does with the selected row and, where `Ctrl+Enter` does something else,
that too: `Detached` on a command in the Commands mode, `In terminal` on a `$` line, `Copy all`
(the expression and its answer) on the calculator.

**The keys.**

| Key or click | What it does |
| --- | --- |
| typing | filters the results; the first one is selected |
| `Tab`, `Shift+Tab` | the next or the previous mode (in the window switcher, the next or the previous window) |
| `↑` `↓`, `Ctrl+P` `Ctrl+N`, `Page Up` `Page Down`, `Home` `End` | move the selection |
| `Enter` | runs the selection: a command or typed shell text goes to the held terminal, which stays open so you can read the output; on a file row, opens it |
| `Ctrl+Enter` | runs it detached instead, or acts on the row (a clipboard entry's pin, a symbol's name or a Nerd glyph's id); on a file row, shows it in the file manager |
| `Shift+Enter` | on a `:` symbol row or a one-line clipboard entry, types it through `type` after the box closes; without `type`, or on any other row, it does what Enter does |
| `Ctrl+K` | opens the action list of a file, symbol, app, window or clipboard row; again, `Esc` or a pick leaves it |
| `Ctrl+C` | on a file row, copies its path; on a `:` symbol row, does what Enter does; on any other row it does nothing, but like any key it clears a shown message and cancels a pending question |
| `Ctrl+Shift+C` | on a file row, copies its name |
| `Ctrl+Space` | Quick Look on a file row; again to leave |
| `Ctrl+R` | the recent searches (with `query_history` on) |
| `Alt+1` to `Alt+9` | your `[[file_actions]]` on a file row, by the key's position |
| `Backspace`, `Ctrl+W`, `Ctrl+U` | erase a character, a word, the whole query |
| `Delete` | forgets the selected entry, where the mode has one to forget |
| `Esc` | closes the box |
| a left click on the `launcher` module | opens or closes the box |

An app starts in its own systemd scope when a user manager exists, so it never dies with the bar.

**The verbs.** `alpheus-launch` bridges to the daemon over an owner-only socket: `--toggle` (the
default) and `--close`, `--calc`, `--windows`, `--clipboard`, `--notes`, `--tools`, `--power` and
`--dmenu`. Every option and exit code is in [`docs/cli.md`](../cli.md); exit code 3 (the daemon is
not running, or is older than the verb) is the one case where a script falls back to another menu.

**Binding it.** alpheus sets no key bind. For the switcher, for example,
`bind=ALT,Tab,spawn,alpheus-launch --windows` in Mango, or
`bindsym Mod1+Tab exec alpheus-launch --windows` in Sway.

**The dmenu mode.** `alpheus-launch --dmenu` reads lines on standard input, shows them in the box and
prints the chosen one, with fuzzel's dmenu options that scripts use:

| Option | What it does |
| --- | --- |
| `-p`, `--prompt TEXT` | text shown before the input |
| `--index` | print the chosen line's 0-based position on standard output instead of its text, empty lines counted as fuzzel does (`-1`, exit 0, for typed text that matches no line, as fuzzel) |
| `--password` | draw one `•` per typed character, show no list (standard input is read and ignored), print the text as typed; never logged nor kept in the history, wiped from memory on close; not with `--index` |
| `--visible N` | with an empty query, list only the first N non-empty lines; typing searches every line (a script's home menu: its categories first, every entry by typing); not with `--password` |
| `--columns` | read each line as `title<TAB>description`: the description shows under the title and in a card beside the list (a third field is neither drawn nor an error); typing searches the whole line, and the whole line is printed; not with `--password` |
| `--placeholder TEXT`, `--width N`, `--lines N` | accepted and ignored (the box keeps its own size) |

`--columns` is alpheus's own, so a script that falls back to fuzzel leaves it out there.

A running `alpheus-demon` older than `--index`, `--password`, `--visible` or `--columns` (upgraded
but not restarted) refuses them: `alpheus-launch` then exits 3, like an unreachable daemon, so a script falls
back to another menu with the same options.

## Configuration

Some keys are also settable from the control center (Settings › Launcher: `rows`, `search`, `history`, `query_history`, `recent_files`, `skin_tone`, and the wallpaper's `dir` and `remember`). The saved values are laid over `launcher.toml` at each open, from memory, so the next open uses them; see [settings.md](settings.md).

`launcher.toml` in alpheus's configuration directory, read at each open of the launcher, so a change
needs no restart and nothing of it is kept while the box is closed. Absent: the defaults, with no
message. Invalid: the defaults and one line in the daemon's log, never an abort; the open box also
says it on its help line, in the error style, until the first key: `launcher.toml ignored: unknown
field `rowz`, line 2` (the error and its line, a quoted value shown as `"…"`).

Every key is in [`docs/configuration.md`](../configuration.md#launchertoml): the terminals
(`terminal`, `terminal_hold`), `rows`, `history`, `focus`, `copy`, `type`, `skin_tone`, `search`, `open`, `recent_files` and `query_history` at the top
level, the mode prefixes in [`[prefixes]`](../configuration.md#prefixes), and the command sources in
[`[[sources]]`](../configuration.md#sources) (at most 8) and your own file actions in
[`[[file_actions]]`](../configuration.md#file_actions) (at most 9). The bar's own `[font]` and the theme decide
how the box looks.

The `launcher` module (the icon that opens the box, the first module of the default `modules`) is
configured in `bar.toml`; the box itself works without it, through the verbs.

## How it is built

The pure parts first, the Wayland side last. The sources the box lists are the crate `alpheus-launcher-kit`
(`crates/shell/alpheus-launcher-kit/src/`: `usage/`, `desktop/`, `scan/`, `sources/`, `calc/`, `files/`, `symbols/`);
the state, the matching, the drawing and the launch are the crate `alpheus-launcher` (`crates/shell/alpheus-launcher/src/`:
`matching/`, `prefix.rs`, `files/`, `state/`, `view/`, `run/`); the configuration is
`crates/shell/alpheus-config/src/launcher/`; and the glue is `crates/shell/alpheus-daemon/src/features/launcher/` (`host/`,
`show/`, `surface/`). A bare name below is a file of one of these, and a file named below is often a folder of that name since the split
(the Tools menu's own files are in `crates/shell/alpheus-launcher/src/tools/`; see [the Tools menu](tools-menu.md)). The box is
one more layer-shell surface of the daemon, with a transparent scrim per output, built at open and
freed at close.

- `config.rs`: `launcher.toml`, read at each open.
- `usage/history/mod.rs`: the frecency history — which entries were launched, how often, how recently. It holds
  entry ids (`app:<desktop id>`, `cmd:<name>`, `source:<name>:<line>`, `tool:builtin:<id>`,
  `tool:user:<category>/<name>`) and numbers only, never typed text, in
  `$XDG_STATE_HOME/alpheus/launcher-history`.
- `desktop/parse.rs`: the parts of the XDG Desktop Entry specification the launcher uses (the
  `[Desktop Entry]` group and its actions, the value escapes, the localized keys, `Hidden` and
  `NoDisplay`).
- `scan/`: the catalog, rebuilt at each open on a short-lived thread: the `.desktop` files of the
  XDG data directories (no cache, since a NixOS rebuild changes every path) and the executables on
  `$PATH`, bounded everywhere (files, depth, counts). Nothing of it outlives the delivery.
- `sources/capture.rs`: the command sources, read on that same thread through `Executor::capture`.
- `matching/`: the matching and the ranking. `nucleo-matcher` (fzf scoring, smart case, Unicode
  folding), then frecency from the history; the `Ranker` (in `matching/ranker/mod.rs`) owns the
  matcher's scratch memory, built when the launcher opens.
- `calc/evaluate.rs`: the calculator — a hand-written lexer, a recursive-descent parser with a depth counter,
  and evaluation over exact `i128` values that fall back to `f64`. No state, no I/O.
- `prefix.rs`: the prefixes of the All mode.
- `files.rs` and `files/`: the recent files. `xbel.rs` is a hand scanner of `recently-used.xbel` (no XML
  dependency; bytes in, entries out, malformed input yields fewer entries), `mounts.rs` reads
  `/proc/self/mountinfo` to know which entries are on a network or FUSE mount, `recent.rs` reads and
  `stat`s them on the scan thread (delivered as its own mail, `Mail::Files`, after the catalog, so the app
  list never waits on it), `rank.rs` mixes up to three into All, `show.rs` builds Open folder's `gdbus`
  call and its watched pidfd, and `preview.rs` with `md5.rs` is Quick Look (a hand-written RFC 1321 MD5
  names the thumbnail; the `png` crate the wallpaper uses decodes it).
- `actions.rs`: the list of a file or symbol row, one function the card and the keys both read.
- `state/queries/mod.rs`: the opt-in query history (`keeps` in `keeps.rs`, load, record, atomic save), on the model of `history.rs`.
- `symbols.rs` and `symbols/`: the `:` search. `symbols/tables/` holds five generated `.txt` tables,
  each one `&'static str` of `symbol\tname\tkeywords\tfolded\tflags` lines pulled in by
  `include_str!` from an `.rs` wrapper that carries the header: `emoji` and `emoji_fr` (1,906 lines
  each, aligned line for line), `unicode` and `unicode_fr` (1,468) and `nerd` (10,615, one name, no
  French). A table costs one read-only section and no allocation; the French one is read in step
  with the English one, so a row has both names without a lookup. `line.rs` reads a line, `fold.rs`
  folds a needle and a keyword the same way, `matching/symbol_rank.rs` is the tier logic (`matching/tests/symbol_rank.rs`) that
  `Ranker::rank_symbols` calls, and `tone.rs` applies a skin tone to a symbol with one base.
  The Nerd table is the last slice, left out of the search when no Nerd Font is configured, so its
  pages are never read. `type` and `skin_tone` are read in `crates/shell/alpheus-config/src/launcher/skin_tone.rs`.
- `state/launcher/mod.rs`: the state and every key rule — the query, the mode and the prefixes that jump to one,
  the selection, the visible window of results, and what Enter and Ctrl+Enter activate. The Wayland
  side feeds it keys and clicks and applies the `Outcome`. Its methods sit in `state/launcher/`: `keys.rs`
  (the key rules), `rank.rs` (the results of a query), `choose.rs` (Enter, clicks, the clipboard
  rows), `tools.rs` (the Tools mode and the binds level) and `processes.rs` (the kill list); their
  tests are in `state/launcher/tests/`.
- `view.rs`: the box's size and its drawing entry points. Every mode is drawn as the command
  panel's sheet: `view/panel/launcher.rs` turns the model into a `Sheet` (the tabs, the two-line
  rows, the card, the footer's keys) and `view/panel/mod.rs` draws it; `view/rows.rs` keeps the rows of
  the Tools mode's list below its panel's root.
- `run/` (`perform.rs`, with the command lines in `argv.rs`; and `alpheus-bar`'s `run.rs` for the scope, `RunContext` and `launch` every feature shares; `run/launch.rs` holds `Launch`, that context with the launch history's path, which the bar does not know): the only place the launcher builds a command line. Apps start in their own systemd scope
  when a user manager exists, fully detached otherwise, and `Exec` is expanded per the Desktop Entry
  specification.
- `shell/socket/` (`server.rs` the listener, `conn.rs` a connection being read,
  `pending.rs` a client waiting for its answer, `limits.rs`) and `shell/socket/glue/mod.rs`: the daemon's side of
  the launcher socket, owner-only (mode 0600
  and the peer's uid checked), read without ever blocking, every request bounded, with the listener
  and each connection on the event loop and a deadline per request. The socket's path is only ever
  built by `launcher_ipc::socket_path`, so it cannot drift between the daemon and `alpheus-launch`.
- `host.rs`: the launcher as one feature of the `App` — the socket requests decided purely
  (`decide`), the bar button and the toggle, the scan's catalog delivered by generation, the
  compositor's windows pushed into an open box, and a dmenu client's hang-up. Every entry point sits
  behind `guarded`, so an error of the launcher's closes the box, never the bar.
- `surface.rs`: the Wayland side, kept thin. One centred `Overlay` layer surface with exclusive
  keyboard focus, one transparent 1×1 scrim per output scaled by `wp_viewporter` to catch a click
  outside, the `App`'s keyboard (shared with the popups), and buffers from a pool of its own.

**The path of one open.** A verb arrives on the socket; `shell/socket/glue/mod.rs` hands the request to
`host.rs`, which decides what it means and asks `surface.rs` for the box, while the scan thread
builds the catalog (the apps, then the sources) and delivers it by generation, so a late answer for
an earlier open is dropped. Keys reach `model.rs`, whose `Outcome` the Wayland side applies; an
activation goes to `run.rs` and then to the executor. The close drops the surfaces, the ranker and
the catalog, and keeps the keyboard bound (see "The keyboard after a close" below).

### Notes the source files' headers used to carry

- **`.desktop` parser** (`desktop/parse.rs`, `desktop/exec_context.rs`): hand-written (about 400 lines) rather than the `freedesktop-desktop-entry` crate, one dependency fewer for the part of the format the launcher reads. It keeps value escapes (`\s \n \t \r \\`, `\;` in lists), localized keys (`lang_COUNTRY@MODIFIER` lookup order), `Hidden`, `NoDisplay`, `OnlyShowIn`/`NotShowIn`, `TryExec`. Lenient where real files are sloppy (unknown escapes kept, booleans `true`/`1`, desktop names compared case-insensitively), strict where a mistake would launch the wrong thing (`Exec` quoting, unknown field codes).
- **Running things** (`run.rs`): apps start in their own systemd scope when a user manager exists, fully detached otherwise; `Exec` is expanded per the spec and passed as argv, never through a shell; the shell is only for what the user types in the Commands mode; windows are focused through the `focus` template (the shipped `alpheus-wm focus-window` by default), the only write path to the compositor.
- **The tables** (`symbols.rs`, `symbols/tables/`): generated once by `#[ignore]`d tests, each of which reads the files named by `ALPHEUS_<NAME>` and refuses any whose sha256 differs from `ALPHEUS_<NAME>_SHA256`; the URLs, versions and hashes are in each wrapper's header. In this order: `regenerate_the_emoji_tables` (`EMOJI_TEST`, `EMOJI_DATA`, `CLDR_EN`, `CLDR_FR`, `CLDR_DERIVED_EN`, `CLDR_DERIVED_FR`), `regenerate_the_unicode_tables` (`UNICODE_DATA` and the four CLDR files; it needs the emoji table to drop the overlap) and `regenerate_the_nerd_table` (`NERD_GLYPHNAMES`, after the other two). Unicode 16.0 and CLDR 47.0 are Unicode License v3, Nerd Fonts v3.5.1's glyph names MIT (only each id and its code point are stored); the notices are in `NOTICE`. Run one with `cargo test -p alpheus-daemon regenerate_the_nerd_table -- --ignored`.
- **The socket** (`socket.rs`): replies are written blocking but bounded (`REPLY_TIMEOUT` for the whole reply). A client gone before its reply makes `write` fail with EPIPE, which the Rust runtime does not turn into a signal: a logged error, never a dead daemon. Every reply path shuts the connection down right after sending, because `alpheus-launch` reads until EOF and a `--dmenu` client waits with no timeout of its own; a unit test proves it with a duplicated descriptor.
- **The history file** (`history.rs`): `$XDG_STATE_HOME/alpheus/launcher-history`, one line per entry `<last>\t<count>\t<id>` with ids like `app:<desktop id>`, `cmd:<name>`, `source:<name>:<line>`; bounded, written atomically, ids and numbers only.
- **The scan** (`scan/apps.rs`, `scan/commands.rs`, `scan/spawn.rs`): `.desktop` files from the XDG data dirs with no cache (a NixOS rebuild changes every path) and the executables on `$PATH`, bounded in files, depth and counts.
- **The surface** (`surface.rs`): one centred `Overlay` layer surface with exclusive keyboard focus, one transparent 1x1 scrim per output scaled by `wp_viewporter` to catch a click outside, a keyboard shared with the popups, buffers from a pool of its own.
- **The calculator** (`calc/evaluate.rs`): `%` is the truncated remainder, as in Rust and C: it takes the sign of the left operand (`-7 % 3` is `-1`).

## Rules it keeps

These are enforced by tests, so a change that breaks one fails the build.

- `nothing_resident_while_the_launcher_is_closed` (`tests/guardrails.rs`): every place in the daemon
  that can start a thread, arm a timer, watch a descriptor or bind a keyboard is in one table with
  the reason it does not run at rest; a new one fails the test until it is added and justified.
- `every_launcher_activation_stays_on_the_allowlist`: every activation the launcher can produce — of
  every mode, with Enter and Ctrl+Enter, typed shell text included, under both spawners — is one of
  the allowed shapes: an app's argv alone or in its systemd scope, after the terminal for
  `Terminal=true`; a `$PATH` command alone (detached) or held in the terminal; `sh -c` from the
  Commands mode only; the focus template, never wrapped; a command-source entry as its source's `run`
  with the whole line as one argument, never through a shell, from the All mode only. Each shape is
  reached by the test.
- `a_file_row_stays_on_its_allowlist` and `open_folder_stays_on_its_allowlist`
  (`tests/guardrails_launcher.rs`): a file's Open, the `gdbus` line, its fallback and a user action
  (with a path full of shell syntax reaching its program as one argument) are the only shapes a file row
  starts. `open_folder_watches_only_gdbus` pins the one watched child the launcher starts (the
  owner's go, 2026-12-16).
- `the_launcher_files_pure_parts_have_no_panicking_path_and_log_nothing`,
  `the_launcher_files_log_fixed_words` and `the_query_history_logs_a_fixed_word`: no path, name, query,
  file text or thumbnail name in a log line. `the_query_history_is_written_only_by_queries_rs` pins
  the file's one writer and that the key at 0 opens nothing.
- `the_draw_syncs_the_preview_before_it_renders`, `the_draw_is_skipped_only_when_the_rows_and_the_thumbnail_are_unchanged` and
  `the_preview_loader_starts_only_behind_its_running_flag`: Quick Look is loaded off the loop, one
  loader at a time.
- `the_launcher_socket_is_bound_only_in_socket_rs`: the socket is bound in exactly one place, and its
  file name is only ever built by `launcher_ipc::socket_path`.
- `the_launcher_prefixes_log_nothing`: the query text the prefix parser sees is never logged. It runs
  on each keystroke, and clippy denies `unwrap`, `expect` and `panic!` in its crates.
- `the_launcher_guard_never_logs_a_panic_payload`: the guard logs the place only, since a panic's
  message can quote the query, a menu line or a password.
- `launcher_fail_takes_the_launcher_then_releases_the_keyboard_then_returns_early`,
  `seat_and_keyboard_handlers_guard_their_launcher_calls`,
  `keyboard_entry_points_go_through_key_event_and_bind_no_launcher_call` and
  `a_bar_press_swallows_only_a_launcher_it_closed`: the guard's order, and the one path by which a
  key or a press reaches the box.
- `a_clipboard_row_spawns_nothing_from_the_launcher`: no key or click on a clipboard row reaches an
  executor.
- The headless tests run the real daemon on an isolated compositor:
  `toggle_opens_and_closes_the_launcher`, `calc_opens_the_calculator_and_enter_copies`,
  `dmenu_round_trip_and_cancel`, `dmenu_password_shows_dots_and_keeps_nothing`,
  `dmenu_index_prints_the_position`, `dmenu_visible_lists_the_first_lines_and_searches_them_all`,
  `dmenu_client_killed_closes_the_launcher`, `output_unplugged_while_the_launcher_is_open`,
  `the_launcher_and_a_menu_are_never_open_together`,
  `thirty_launcher_closes_by_key_then_an_outside_click_keep_the_bar_alive`,
  `under_sway_the_launcher_lists_and_focuses_a_window`,
  `windows_focuses_the_previous_window_then_steps`,
  `a_source_entry_is_found_by_typing_and_runs_its_whole_line`,
  `the_empty_query_shows_no_source_entry` and `a_hung_source_is_killed_and_nothing_stays_awake`.

## What it costs

Measured in release on the headless harness, back to back with the version before it, 300 synthetic
apps (the full tables are in [measurements](../measurements.md); the tests that measure are named
here).

- **Linked in, never opened** (no `launcher` module even): +0.3–0.7 MB over the delivery before it,
  the one-time cost of a bigger binary (`nucleo-matcher`, `xkeysym`, `xkbcommon`'s Rust bindings) plus
  `libxkbcommon.so` itself (about 60 KB of it). **Closed, never opened:** +0 MB on top, since no thread,
  timer or keyboard exists.
- **Open** (a typed query, the keyboard bound): ≈ +2.0–2.1 MB over closed, at a median open latency
  of ≈ 0.8–1.3 ms (max 1.7–2.9 ms over 20 opens, from the request accepted to the first frame
  committed).
- **The keyboard after a close:** the launcher's close keeps it bound (a popup's close, a capture's
  or a panic still releases it), so the locale's Compose table is parsed once and not at every open:
  ≈ +0.1 MB at rest once a launcher has opened, −3 ms of CPU per open after the first. A daemon whose
  launcher is never opened keeps nothing.
- **50 open and close cycles:** ≈ +0.1–0.2 MB over the post-warm-up baseline, 17 of them closed by a
  typed Esc and the rest by the verb (`launcher_open_close_cycles_no_growth`, whose bound is
  1 MB; the delivery that added it read 148–220 KB across runs), and 0 wake-ups in 5 s at rest after
  use (2 in one of three runs).
- **The symbol tables, linked in:** the binary grew by 660 KiB stripped (9,073,592 to 9,749,432
  bytes), of which 636 KiB are the five tables (346 KB without Nerd, 305 KB for Nerd) in read-only data.
  Nothing changes at start: `Pss_Anon` equal to the base's in 3 pairings, total PSS inside the harness's
  spread, and the launcher closed reads nothing of the tables. The first `:` of a session pages in the
  rows it walks, clean and file-backed, and they stay mapped after the close: the first open reads
  +0.5…+0.8 MB more than the old emoji table's (and a Nerd Font adds +0.4…+0.5 MB of that), then the
  open with `:fleche` typed reads +1.9…+2.2 MB over closed with or without a Nerd Font, as the old `:face`
  did (`launcher_symbols_pss_without_nerd`, `launcher_symbols_pss_with_nerd`,
  `launcher_prefixes_pss_open_and_closed`). The open bound of those tests (1,536 KB) fails in every
  run, the base's included; it is reported, not raised.
- **Typing in `:`:** a keystroke ranks the tables in 0.6…1.2 ms on pc-simu at the worst (the
  one-letter needle, 2.9 ms before the ranking skipped the lines and scores that cannot be shown), about
  3.6 ms on the X230t by the factor 3 against its 4 ms budget; `:smile` costs 8.7…9.2 ms of CPU against
  6 ms before the picker, with a longest burst of 2.6…3.2 ms; see
  [measurements](../measurements.md#the-symbol-picker-2026-12-15).
- **The prefixes and the old emoji table, linked in:** −91…+106 KB at start, which is the harness's
  spread; the binary grew by 64 KiB stripped, of which the emoji table's text was 43 KiB of read-only
  data, paged in only when `:` is used. Open with `:face` typed, +1.2–1.3 MB over closed, and
  +32…+49 KB once closed again (`launcher_prefixes_pss_open_and_closed`).
- **The calculator:** open with `6*7` typed, +778–790 KB over closed, and 0…+16 KB once closed again
  (`launcher_calc_pss_open_and_closed`); 0 loop wake-ups in 5 s after a `--calc` cycle
  (`at_rest_no_wakeups_after_a_calc_cycle`).
- **Command sources:** linked in with none configured, within noise (−4…+92 KB closed, +0.1–0.2 MB
  open). While the box is open each kept line costs about three times its text (the line, its entry
  and its path), so at the bounds (8 sources × 256 KiB) the lines alone come to about 6–8 MB,
  computed and not measured, plus the ranker, released on close. The box open on a 300-line source
  reads ≈ +2.4–2.5 MB over closed, against ≈ +1.9–2.4 MB with no source, so that source's own share
  is about half a megabyte; its entries appear ≈ 15–17 ms after the request (median of 21 opens), the
  box itself showing first at ≈ 1.7–2.2 ms against ≈ 1.6–1.9 ms with no source, with 0 wake-ups at
  rest after (`launcher_sources_pss_latency_and_rest`).
- **A 100,000-line dmenu:** ≈ +6.6–6.8 MB open, back to +0.5 MB one second after it is cancelled.
- **Recent files, the action list, the query history and Quick Look:** nothing while the box is
  closed: no thread, timer, descriptor or buffer. At an app-launcher open the scan thread reads the xbel
  (at most 4 MiB, dropped on the thread) and delivers at most `recent_files` entries, a few hundred
  bytes each, freed with the box. The `gdbus` pidfd exists only until `gdbus` ends; the preview loader
  thread only while a load runs. A thumbnail is at most 1 MiB decoded, a text head 4 KiB, the recall
  sheet at most 200 × 256 bytes, all freed on close. Measured with 500 recent files: `~report` typed is
  +2.3–2.4 MB over closed (bound 3 MB), with the preview of a thumbnail +2.5–2.7 MB (bound 4 MB), the
  closed box returns to within 0.3 MB of before, 20 previews left early keep at most +0.2 MB of
  anonymous memory and no thread, and the loop has 0 wake-ups at rest after file opens, an Open folder
  and a preview (`launcher_files_pss_open_and_closed`, `launcher_preview_pss_open_and_closed`,
  `at_rest_no_wakeups_after_launcher_files`); closed, start and latency read within the harness's
  spread of `main`'s ([measurements](../measurements.md#launcher-files-2026-12-16)).
