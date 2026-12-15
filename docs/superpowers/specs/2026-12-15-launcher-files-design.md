# The launcher finds files: recent files, actions, query history, Quick Look — design

Date: 2026-12-15. Status: draft for the owner. Source: the owner's four choices of 2026-12-15 and the
prior-art notes (`.superpowers/sdd/launcher-files/prior-art.md`, untracked). Choices the owner did
not state are marked **(my call)**.

## Intent

The launcher finds apps, windows, commands, emoji and tools, but not the document you just saved
or downloaded. Spotlight, KRunner and Raycast all do. The owner wants that comfort with no index
and no resident cost: the recent files GTK apps already record, a Raycast-style action list on a
result, an optional history of searches, and a Quick Look built on thumbnails that already exist.

## Goals

1. **Recent files and folders** from `recently-used.xbel`, searchable in the launcher.
2. **Actions on a result:** `Ctrl+K` lists the selected row's actions with their shortcuts; on a
   file row, Open, Open folder, Copy path, Copy name, Preview and the user's own `[[file_actions]]`.
3. **Query history, opt-in:** `Ctrl+R` browses past searches that led to an action.
4. **Quick Look:** `Ctrl+Space` (or the Preview action) shows the file's existing freedesktop
   thumbnail or the first lines of a text file.

## Non-goals

- Searching the whole disk by name (`plocate`, `fd`): a later lead, a prefix through the executor.
- Indexing, watching or caching anything: no inotify, no index file, nothing between opens.
- Generating thumbnails, decoding the files themselves (JPEG, PDF, video), or calling a previewer
  service (GNOME Sushi).
- KDE's own recent list (KActivities, `RecentDocuments/`): GTK's file only.
- A "send" backend: a `[[file_actions]]` entry covers it (`localsend`, `kdeconnect-cli`, …).
- A new `alpheus-launch` verb **(my call:** Tab and the `~` prefix reach the files; `cli.md` is
  unchanged**)**.

## Anti-goals

- A cost while the launcher is closed: no thread, timer, descriptor or memory (rule 3).
- A path, a file name, a query, file text or a thumbnail name in a log line, in the frecency file
  (`launcher-history`) or in a fixture taken from a real machine.
- A stat or a read that can hang the loop on a dead network mount.

## Configuration (`launcher.toml`, read at each open)

```toml
recent_files = 500          # bookmarks kept, newest first; 0 to 2000; 0 turns files off entirely
query_history = 0           # searches kept; 0 to 200; 0 (default) = off: never read, never written
[prefixes]
files = "~"                 # jumps into the Files mode; "" turns the jump off
[[file_actions]]            # at most 9, Alt+1 … Alt+9 in this order
name = "Send to phone"      # 1 to 32 characters, unique
run = ["kdeconnect-cli", "--share", "{path}", "-n", "phone"]
```

- `recent_files` defaults to **500, on** **(my call:** the owner made the query history opt-in, not
  the files; Spotlight and KRunner show recent files by default**)**. 0 means no read, no Files tab,
  no prefix, no file row.
- `query_history` is in `launcher.toml` beside `history` **(my call:** every launcher key lives
  there**)**; bound 200 **(my call)**.
- `prefixes.files` follows the rules of the other mode prefixes (not empty unless off, no leading
  space, none a prefix of another). `~` **(my call:** `/` is the Tools jump; `~` reads as "my
  files"**)**.
- `[[file_actions]]`: `run` is an argv, no shell. Placeholders `{path}`, `{uri}`, `{name}`, `{dir}`
  count only as a whole element, which becomes exactly one argument **(my call**, the `{line}` rule
  of `[[sources]]`**)**; an entry with none of them is refused. A wrong value is an error naming the
  key, as for the other tables. The new keys go in their own config file, not `config.rs` (722
  lines).

## 1. Recent files

**Behaviour.**

- **What is read:** `$XDG_DATA_HOME/recently-used.xbel` (default `~/.local/share`), at each open of
  the app launcher (Mod+Space, `Origin::Apps`) and nowhere else: not for dmenu, script, calculator,
  clipboard, Tools or kill-list opens. No watch: a file saved while the box is open shows at the
  next open. Absent, empty or unreadable: no file rows, the Files tab says "no recent files".
- **Which entries:** `file://` hrefs only (sftp, smb, `recent:` and a `file://` with a host other than
  empty or `localhost` are dropped), decoded to an absolute path; the same path twice kept once.
  Ordered by the later of `modified` and `visited` **(my call)**; the newest `recent_files` kept.
- **Deleted files stay in the list.** Only the rows on the visible page are stat'ed, once per open
  each (the result kept for the open). A missing file is drawn muted with "missing" on its card;
  Open, Open folder and Preview on it say "the file is gone" and the box stays open **(my call)**.
- **Dead mounts (my call).** The scan thread reads `/proc/self/mountinfo` once and marks each entry
  whose longest mount prefix is a network or FUSE filesystem (`nfs*`, `cifs`, `smb3`, `fuse.*`,
  `9p`, `ceph`, …) as remote. A remote entry is never stat'ed or read on the loop: it shows with no
  "missing" check and no text preview (its thumbnail, local, still shows).
- **Ranking and mixing (my call).**
  - **A Files mode**, fifth in the modes row (All, Apps, Windows, Commands, Files), only while
    `recent_files > 0`. Empty query: every recent file, newest first. Typed: the ranker's score on
    the **file name** (folders: the folder's name), ties by recency.
  - **The `~` prefix** jumps into Files, like `>` into Commands.
  - **In All**, for a query of two characters or more, at most **3 file rows**, inserted after the
    third regular result (at the end when there are fewer); never with an empty query, so the home
    list stays the frecency list of today. Prefixed queries (`? : " $`) show no file.
  - **A kind marker, not a section:** a file row has its own tile hue and glyph (file or folder, by
    the xbel MIME type, `inode/directory` for a folder); its second line is the parent folder, `~`
    for the home, cut in the middle when too long. The marks underline the matched characters of
    the name.
  - **Files do not enter the frecency file.** `launcher-history` keeps ids and numbers only; a path
    is private, so file rows rank by the xbel's own recency and never by alpheus's history.

**Construction.**

- `xbel.rs`, pure: bytes in, entries out. A hand scanner, no XML dependency: for each `<bookmark`
  element, its `href`, `modified`, `visited` attributes in any order and the first
  `<mime:mime-type type=…>` inside it; XML entities (`&amp; &lt; &gt; &quot; &apos; &#N; &#xN;`) and
  percent escapes decoded; ISO 8601 `YYYY-MM-DDTHH:MM:SS[.f]Z` to Unix seconds by hand. The href is
  kept as written (Quick Look hashes it). Bounds **(my call):** the file read only if at most 4 MiB
  (larger: one fixed log line, no files), a path at most 4096 bytes, an href at most 3 × that.
  Malformed input yields fewer entries, never a panic.
- Read on the existing scan thread, after the apps and `$PATH`, into `Catalog` **(my call:** one
  delivery, no new thread; 200 KB parse well under the scan's own time**)**. The 200 KB buffer is
  dropped on the thread; only the entries cross (path, href, recency, kind, remote flag).
- A new `Source::File(usize)`, `Identity::File(path)` so the selection survives a refilter, and
  `Mode::Files`; `Mode::CYCLE` becomes the list of the modes this open has.
- The page's stats run in the rank step for the visible page only, like `refresh_marks`.

## 2. Actions on a result

**Behaviour.**

- **`Ctrl+K` opens the action list** of the selected row in place of the result list: one row per
  action, its label and its shortcut on the right (Raycast's panel). `↑` `↓` pick, `Enter` runs the
  picked one, `Esc` or `Ctrl+K` again goes back to the results with the query intact. Typing does
  not filter it **(my call:** at most 14 actions**)**. The footer shows `Ctrl+K Actions` on every row
  that has one.
- **The actions of a file row,** in this order:

  | Action | Key | What it does |
  |---|---|---|
  | Open | `Enter` | the `open` program (`xdg-open`) with the path, in a systemd scope like an app |
  | Open folder | `Ctrl+Enter` | the file manager shows the folder with the file selected (below) |
  | Copy path | `Ctrl+C` | the path on the `copy` program's stdin, never its argv |
  | Copy name | `Ctrl+Shift+C` | the file name, the same way |
  | Preview | `Ctrl+Space` | Quick Look (section 4) |
  | each `[[file_actions]]` | `Alt+1` … `Alt+9` | its `run`, placeholders filled, in a scope |

  A folder row's Open opens the folder; its Open folder shows the parent with it selected. The keys
  work on the row directly, without opening the list. Copy closes the box, like the calculator's.
  An empty `open` hides Open and the folder fallback; an empty `copy` hides the two copies.
- **Apps and the other rows get the list too (my call), with no new action:** `Ctrl+K` lists what
  the row's card already shows (an app's Open and its desktop actions, a command's Run and Run
  detached, a window's Focus, …), with the keys the card already names. One model for every row;
  the card's `←` `→` pick keeps working. Dmenu, script and password modes have no list.
- **Open folder.** `org.freedesktop.FileManager1.ShowItems([uri], "")` on the session bus, with a
  2 s timeout, never on the loop. **(my call:** through the executor, as
  `gdbus call --session --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1
  --method org.freedesktop.FileManager1.ShowItems "['<uri>']" "" --timeout 2`, started with
  `spawn_watched`: the loop hears its end on the pidfd, nothing blocks or polls. The bar's session
  link is not used: it is open only when the tray, media, notifications or the portal need it, and
  opening it for the launcher would keep a connection for good; the tray's allowlist guardrail
  stays as it is.**)** The URI is the href, percent-encoded, so it holds no quote. A non-zero exit, a
  timeout or a missing `gdbus` (checked against the open's `$PATH`) falls back to `open` with the
  parent folder; the file is then not selected. The watched descriptor exists only until `gdbus`
  ends and is listed in `nothing_resident_while_the_launcher_is_closed` with that reason.

**Construction.** `Key` gains `CtrlK`, `CtrlC`, `CtrlShiftC`, `CtrlSpace`, `CtrlR` and `Alt(1..=9)`
(Ctrl+Space was unbound when the old preview toggle went). The list is a view state of the model
(the actions, the picked one), built from the same function that fills the card, so the card and
the list can never disagree. `Activation::File { index, action }` and its argv in `run.rs`, the one
place the launcher builds a command line; `every_launcher_activation_stays_on_the_allowlist` grows
the file rows (Open, the `gdbus` line, the fallback, a user action with a path full of shell syntax
reaching its program as one argument).

## 3. Query history

**Behaviour (owner's choices: opt-in, `Ctrl+R`, only acted-on queries).**

- Off by default (`query_history = 0`): the file is never read nor written, `Ctrl+R` shows the
  message "search history is off" **(my call)**.
- **What is kept:** the query typed when an action ran on a result (Enter, Ctrl+Enter, a shortcut or
  the list), in an `Origin::Apps` open, in All, Apps, Windows, Commands or Files.
- **Never kept:** a query starting with a space; one starting with a prefix (`? : " $`), or typed in
  a mode entered by a prefix (`>`, `w `, `/`, `~`) **(my call:** the Commands mode is
  shell-adjacent**)**; a query whose action ran typed text in a shell; an empty one; one over 256
  bytes **(my call)**; anything in dmenu, script, `--password`, calculator, clipboard, Tools, kill
  list or notes. A query closed with Esc is never kept.
- Newest first; a query already kept moves to the top; the oldest drops past the bound.
- **`Ctrl+R` opens "Recent searches"** in place of the results **(my call:** a list like the
  clipboard history, not a shell-style cycle**)**: typing filters it, `Enter` puts the query in the
  field and returns to the mode it was in (it runs nothing), `Delete` forgets the row, `Esc` or
  `Ctrl+R` goes back.
- **The file:** `$XDG_STATE_HOME/alpheus/launcher-queries`, mode 0600, one query per line (a query
  never holds a newline), written atomically at the activation that adds to it, read at `Ctrl+R` or
  at that activation, never kept between opens. Separate from `launcher-history`, whose "ids and
  numbers only" rule and guardrail stay true. Never logged.

**Construction.** `queries.rs`: pure load, record (the rules above as one `keeps(query, mode,
origin, activation)` function) and save, on the model of `history.rs` (bounded read, atomic write,
0600). The record runs where the frecency is recorded today.

## 4. Quick Look

**Behaviour (owner's choices: existing thumbnail, else a text head, else nothing).**

- `Ctrl+Space` on a file row, or the Preview action, replaces the detail card with the preview;
  `Ctrl+Space` again or `Esc` brings the card back. While it is on, it follows the selection
  **(my call**, Quick Look's habit**)**; on a row that is not a file it shows the card.
- **A thumbnail first:** `$XDG_CACHE_HOME/thumbnails/large/<md5 of the href>.png` (256 px), then
  `normal/` (128 px) **(my call:** large first for the pane's size**)**. The href written by GLib is
  the URI the thumbnailers hashed, so it is hashed as is, never re-encoded. A thumbnail whose
  `Thumb::MTime` differs from the file's mtime is stale and not shown **(my call)**. This covers
  images, PDFs, videos and office files a file manager or tumbler has seen.
- **Else, a text head:** for a local file with a `text/*` MIME type (or JSON, XML, shell, TOML), the
  first 4 KiB, refused if it holds a NUL or is not UTF-8 up to its last whole character; drawn in
  the pane's font, as many lines as fit, tabs as spaces, nothing interpreted.
- **Else "no preview"** with the card's facts (kind, size, modified date). A folder: "no preview".
- Sizes are drawn whole-pane, scaled down to fit, never up, at the output's scale.

**Construction.**

- `md5.rs`: no MD5 exists in the workspace (`sha2` is the keyring's, `digest` comes with it). A
  hand-written RFC 1321 MD5 **(my call:** ~80 lines, the keyring's HMAC precedent; `md-5` would add a
  crate for one hash**)**, tested on RFC 1321's seven vectors.
- The PNG decode reuses the wallpaper's bounded `png` path (`Limits`, the header checked before any
  allocation) with a cap of **512 × 512 and 1 MiB decoded** and a 2 MiB file **(my call)**; JPEG is
  never decoded here. It runs on the loop **(my call:** a 256 px PNG decodes in about a millisecond;
  the builder measures it on the X230t and moves it to a short-lived thread only past 5 ms**)**.
- One preview lives at a time, in the open model; it is dropped on a selection change, on its
  toggle and with the box. The pixels go into the box's buffer after the grid is painted, in the
  pane's rectangle: a scaled RGBA blit over the background, a new primitive in `alpheus-paint`.

## Construction overall

- **The move first.** The launcher has a spec and a plan now, so its first batch moves `launcher/` to
  `features/launcher/`, a move and nothing else, the guardrail lists following by name
  (`CONTRIBUTING.md`, "When code is tidied"). The new files are then born there: `files/xbel.rs`,
  `files/mounts.rs`, `files/md5.rs`, `files/preview.rs`, `actions.rs`, `queries.rs`,
  `config/files.rs`.
- No new `App` field, no new thread, timer or socket: everything lives in the open model and dies
  with the box. `surface.rs` (877 lines, over the ceiling) gets no new code; the activation glue
  that grows goes in a new file beside it.
- Every new log line is a fixed word ("launcher files: unreadable", "launcher files: too large",
  "launcher queries: unwritable") and joins `tests/guardrails.rs`.

## Tests the builder must write

- **xbel:** a synthetic fixture with invented paths (`/home/user/Documents/report.pdf`, a folder,
  `sftp://` and `recent:` hrefs, a remote host, entities, percent escapes, non-UTF-8 bytes, a
  duplicate, attributes out of order, a truncated element, a file over 4 MiB): the right entries,
  order and bounds, no panic (a few thousand random byte mutations of the fixture as a table).
- **Ranking:** Files mode empty and typed, the 3 rows in All after the third result, nothing on an
  empty or prefixed query, `recent_files = 0` hides tab, prefix and rows; selection kept across a
  refilter; only the visible page stat'ed; a remote entry never stat'ed (a fake mount table).
- **Actions:** the exact argv of each action with `FakeExecutor` (Open in a scope, `gdbus`, the
  fallback on exit 1 and on `NotFound`, Copy on stdin and never argv, a user action with
  `{path}` = `/tmp/x; rm -rf ~` as one argument); the list equals the card for every row kind;
  missing file says "the file is gone"; keys work without the list.
- **Query history:** each keep and never-keep rule as a table; off means no file created (a temp
  `XDG_STATE_HOME`); 0600; atomic; dedupe and bound; `Ctrl+R` fill, Delete, Esc; Esc-closed and
  dmenu/password queries never on disk; `launcher-history` still ids only after a file activation.
- **Quick Look:** MD5 against RFC 1321; a thumbnail found by the hash of a fixture href in a temp
  `XDG_CACHE_HOME`, large before normal, stale refused, 1024 px refused before allocation; text head
  shown, NUL and invalid UTF-8 refused, remote never read; a render snapshot of the pane with a
  synthetic thumbnail and with a text head.
- **Guardrails:** no path, query, file text or thumbnail name in a log line of the new files; the
  new descriptor listed in the resident table.
- **Memory (release, below).**

## Cost

Expected **(to measure, not promised):**

- **At rest, closed:** 0 (no thread, timer, descriptor, buffer). The binary grows by roughly
  40–80 KB (scanner, MD5, actions, preview); within the harness's noise at start.
- **Open with files:** the 200 KB read lives only on the scan thread; the entries cost about
  150 B each, so 500 entries ≈ 75 KB plus the ranker's per-row facts: **+0.1–0.3 MB** over an open
  without files, back to closed after the close. Open latency unchanged (the file rows come with
  the catalog, which already arrives after the first frame).
- **Preview open:** at most 1 MiB of decoded thumbnail plus the PNG decoder's state: **+0.3–1.2 MB**
  while shown, freed on close. A text head: 4 KiB.
- **Ctrl+R:** at most 200 × 256 B read, ≈ 50 KB while the list is shown.

**Measured** as `docs/measurements.md` says, release, back to back against `main` built in its own
target directory, three runs each, deltas only:

- `startup_pss_per_source` and `pss_under_budget_and_stable`: the daemon at rest, must equal main;
  `at_rest_no_wakeups` after a few file opens, an Open folder and a preview.
- New `launcher_files_pss_open_and_closed`: a synthetic 500-entry xbel in a temp `XDG_DATA_HOME`,
  `~report` typed; open over closed, closed again over warm-up.
- New `launcher_preview_pss_open_and_closed`: a synthetic 256 px thumbnail in a temp
  `XDG_CACHE_HOME`, preview shown; then closed.
- `launcher_open_latency_under_20ms` and `launcher_open_close_cycles_no_growth` with the xbel present.
- The thumbnail decode time on the X230t (`docs/measurements.md`, "X230t factor").
- `alpheus` and `alpheus-launch` are not touched: no figure for them.

## Docs to update

- `docs/features/launcher.md`: what it does (files, the Files mode and `~`, actions, history, Quick
  Look), the keys table (`Ctrl+K`, `Ctrl+C`, `Ctrl+Shift+C`, `Ctrl+Space`, `Ctrl+R`, `Alt+1…9`, the
  file meaning of `Enter` and `Ctrl+Enter`), configuration, how it is built, rules it keeps, cost.
- `docs/configuration.md`: `recent_files`, `query_history`, `prefixes.files`, `[[file_actions]]`.
- `docs/ARCHITECTURE.md`: the launcher's row in "Where each feature stands" and its description;
  the resident table's new entry. `docs/decisions.md`: "Recent files are read at each open, never
  indexed", "The query history is opt-in and kept apart from the frecency". `docs/measurements.md`:
  the figures. `CHANGELOG.md` under *Unreleased*. `docs/cli.md`: no change.

## Left to the builder

- No test reads the owner's real `recently-used.xbel` or thumbnails, nor calls `gdbus`, `xdg-open` or
  `wl-copy`; the real trial (Thunar's `ShowItems`, a real thumbnail) is the owner's, at the end.
- Whether `gdbus` returns non-zero on `ServiceUnknown` and on its own timeout (read its source or
  man page; the fallback depends on it).
- The list of network and FUSE filesystem types, and the mountinfo escapes (`\040`).
- The blit's scaling filter (box or nearest) and its place in `alpheus-paint`.
- Telling `Ctrl+Shift+C` from `Ctrl+C` in `keys.rs` without breaking the Shift tolerance the other
  Ctrl letters keep.
- The batch order: the move; xbel and the Files mode; actions and file actions; query history;
  Quick Look.

## Settled after the builder check (my calls)

- **Order with the symbol picker.** Three branches in sequence, each rebased on `main` after the
  previous merge: (1) the pure move `launcher/` → `features/launcher/`, with `launcher/config.rs`
  split into a `config/` folder (moves only); (2) the symbol picker
  (2026-12-15-symbol-picker-design.md), whose keys go in `config/symbols.rs`; (3) this spec, whose
  keys go in `config/files.rs`. The guardrail path lists follow each move in its move commit.
- **Ctrl+K scope in this delivery:** file rows and symbol rows only. A symbol row's list is Copy
  (Enter, and Ctrl+C), Copy name (Ctrl+Enter), Type (Shift+Enter, shown only when `type` is set).
  Apps, windows, commands, calculator, clipboard and Tools get the list later; Ctrl+K does nothing
  on them for now.
- **Shift on Ctrl letters** stays ignored (the tested tolerance in `keys.rs`), except Ctrl+Shift+C,
  which becomes its own key.
- **History file.** The "launcher-history holds ids only" test after a file activation asserts that
  no path-shaped id is written; the symbol picker's `sym:<symbol>` ids are allowed.
- **Files in All mode** appear only when the query matches the file name by prefix or by word
  prefix, never by fuzzy match alone; up to 3 rows, after the third result, queries of two
  characters or more.
- **Existence checks** (`stat`) run on the scan thread when the xbel is read, never on the event
  loop; remote and FUSE mounts are skipped as written. A dead local mount can then only slow the
  scan thread, which the launcher already tolerates.
