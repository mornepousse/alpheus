# Captures and notes as on-demand programs

A design, no code. The owner decided that the daemon stays the only resident, and that two features
opened rarely, the captures and the notepad, should become programs started on demand, as the lock, the
prompts and the control center are, with their open time measured. This page says what the two features
do today, where the cut goes, what it costs, what the user would see, and in which steps it can be done.
It ends with what would make each of them stay resident.

Every figure marked **estimate** is computed from figures already in `docs/measurements.md`; nothing was
built or run for this page. `file:line` references are to the tree at `06bff9e81`.

**The short answer.** Neither feature keeps anything resident today, so the daemon's memory gain is its
code pages only: about 0.1 to 0.2 MB of PSS for both together (estimate), under the harness's spread.
The real gain is a smaller root (three overlays leave the host, about 3,400 lines leave the daemon) and a
fault in a selector or in the pad that cannot reach the bar. The price is the open time: 1 to 2 ms today
against an estimated 20 to 50 ms warm. Recommendation: **do the captures' overlays**, keep the recorder's
supervision resident; **do the notepad only if its gate passes**, and expect that it may not.

## 1. What each feature does today

### 1.1 Captures

**Entry points.**

- The socket: `alpheus-launch --capture full|area|area-save|pick|annotate|ocr|record|record-area|stop`,
  and the debug `select` (`docs/cli.md:124`, `:155-160`), routed to `App::capture_verb`
  (`crates/alpheus-daemon/src/shell/socket/glue/mod.rs:205`, `features/captures/app.rs:166`).
- The Tools menu: nine rows of the Captures category (`crates/alpheus-launcher/src/tools/catalog/mod.rs:168-176`),
  run through the same `capture_verb` (`features/tools/app/mod.rs:651`).
- Key bindings: the user binds the verbs in the compositor (`docs/features/captures.md:34`).
- The bar: no module starts a capture. The privacy module's screen glyph shows a recording
  (`features/privacy/app.rs:65-75`).

**Resident state, and who reads it.** `CaptureApp` (`features/captures/app.rs:56-73`) holds the flow, and
only while a capture runs: its output, its area, the pending frame, the frame's deadline and its timer,
the external tool's child with its pidfd watch, and the recording with its pidfd watch. At rest every
field is empty (`features/captures/mod.rs:6`, "Never: hold anything at rest"). `App` also holds the
selector and the picker surfaces (`wayland/mod.rs:260`) and the screencopy global, bound at start
(`wayland/mod.rs:227`, `:411`).

| State | Lives | Read by |
|---|---|---|
| the flow and its generation number | one capture | the answers of the selector, the frame, the worker, the tool (`app.rs:296-311`, `:355-407`) |
| the frame and its shm pool (3.6 MB at 1280 × 720) | from the compositor's answer to the worker's end, or while the picker is open | the worker thread `alpheus-capture` (`app.rs:430-469`), the picker |
| the frame's 5 s deadline | while a frame is awaited | `capture_tick` (`app.rs:241`) |
| the tool's child and its pidfd | while the editor or the recognizer runs | `capture_child_ready` (`app.rs:545`) |
| the recorder's child and its pidfd | while it records | `capture_child_ready`; `is_recording` for the Tools rows (`app.rs:124`, `features/tools/app/mod.rs:378`) |
| `record::LIVE` | while it records | the signal guard, which then waits 2 s more (`startup/mod.rs:653`, `startup/stop.rs:20`) |
| the privacy glyph | while it records, then the off-delay | the bar (`app.rs:636-637`, `:651-652`) |
| "screencopy exists" | always | the Tools rows and the refusal of a verb (`features/tools/app/mod.rs:377`, `app.rs:168`) |

**Files.** `$XDG_RUNTIME_DIR/alpheus/capture.png`, `capture-<n>.png`, `capture-<n>-out.png`,
`capture-<n>.txt`, `pick.txt`, `ocr.txt`, all owner-only and removed on every path; a start removes what a
killed daemon left (`startup/mod.rs:569`, `crates/alpheus-captures/src/model/deliver/mod.rs:56`). The
screenshot and the recording are the user's files (`app.rs:445-446`, `:619-624`).

**With the other features.**

- The host: the selector and the picker are two of the four overlays (`shell/host/facts.rs:34-37`). An
  overlay that opens closes a popup and every other overlay; a grabbing popup closes the capture overlays
  as "replaced" (`shell/host/step.rs:86-107`). A capture of the whole screen waits for a closing menu with
  a `wl_display.sync` (`app.rs:313-327`).
- The keyboard and the pointer: the root routes keys, focus, pointer, scale, configure, output and theme
  events to the two surfaces (`shell/popup/keyboard.rs:63-72`, `:248-251`, `wayland/pointer.rs:28-37`,
  `wayland/layer.rs:28-34`, `:95-99`, `:157-164`, `wayland/outputs.rs:52-53`, `watch/mod.rs:618`). Both
  draw text with the daemon's fonts (the selector's `W×H` label, the picker's `#RRGGBB` card).
- Notifications: the notice goes through the daemon's own server, and only while it serves
  (`app.rs:696-716`). "Saved: <name>" carries the file's name; no log does.
- The clipboard: the copy runs `launcher.toml`'s `copy`, read at each capture (`app.rs:444`).
- The shutdown: selector and picker are cancelled, a tool is killed with its files, the recorder gets
  SIGINT and 2 s (`startup/stop.rs:33-39`, `app.rs:666-689`).

**Rules the tests pin** (names from `docs/features/captures.md:188-270`).

- One capture at a time, an answer belongs to its own capture, a late frame is ignored:
  `one_capture_at_a_time`, `a_late_frame_from_an_old_generation_is_ignored`,
  `a_second_capture_while_one_runs_is_ignored`.
- The frame is asked only after the compositor handled the selector's removal:
  `a_frame_is_asked_only_after_the_selectors_removal_is_settled`, `an_area_capture_has_no_dim_tint`.
- A cancel is silent and copies nothing; a failure is critical: `a_cancel_is_silent_and_never_copies`,
  `a_selector_that_fails_ends_the_capture_as_a_critical_failure`.
- The files: `temp_files_are_0600_and_removed`, `a_start_clears_the_capture_files_a_killed_daemon_left`.
- The recording: `record_spawns_with_the_geometry_and_stop_sends_sigint_to_it_only`,
  `a_recording_lights_the_privacy_glyph_while_it_runs_and_its_watch_goes_with_it`,
  `a_panic_reading_the_recorders_end_ends_the_recording`, `the_shutdown_ends_the_recording_before_anything_goes`,
  `the_capture_rows_follow_their_tool_and_stop_shows_only_while_recording`.
- Source guards: `screencopy_only_in_screencopy_rs`, `the_capture_logs_fixed_words_only`,
  `the_png_is_encoded_on_the_capture_thread_and_copied_through_a_file`,
  `the_frame_deadline_is_armed_only_while_a_frame_is_awaited`.
- Memory: `at_rest_no_wakeups_after_an_area_capture`, `_a_colour_pick`, `_a_screen_capture`, `_a_recording`
  (`tests/memory/shield_kill.rs:353`, `:412`, `:475`, `:539`), `privacy_pss_with_a_capture_and_after`,
  `at_rest_no_wakeups_after_a_capture` (`tests/memory/res_priv_disp.rs:165`, `:195`). No test of
  `tests/cpu/` names a capture or the pad.

### 1.2 Notes

**Entry points.** `alpheus-launch --notes`, a toggle (`docs/cli.md:151`,
`shell/socket/glue/mod.rs:188`, `features/notes/app.rs:191`); the Tools menu's `Notes` row, key `n`
(`crates/alpheus-launcher/src/tools/catalog/mod.rs:162`, `features/tools/app/mod.rs:632`); the user's key
binding (`docs/features/notes.md:44-45`). No bar module opens it.

**Resident state.** `NotesApp` has three fields: the open pad, the save timer and the text a close could
not write (`features/notes/app.rs:37-41`). Closed, the first two are empty. The third, at most 64 KiB, is
there only after a failed save, and is lost if the daemon stops (`app.rs:34-36`).

- The tabs, the text, the layout, the buffers, the scrims, the data device and the paste pipe live in
  `OpenNotes` and are dropped whole at close (`features/notes/surface.rs:105`, `:232-258`).
- Save timing: 2 s after the first unsaved edit, at every close, at a tab switch, at the daemon's stop
  (`app.rs:93-96`, `:252-262`, `startup/stop.rs:32`; `docs/decisions.md:1780`).
- Paste: the pad makes a `wl_data_device` at open from a manager bound once at start
  (`surface.rs:264-272`, `wayland/mod.rs:503`); the pipe is on the loop only while a paste is pending
  (`features/notes/paste.rs:92-136`). Copy and cut start the `copy` command (`app.rs:138`, `:282-289`).
- Focus: one `Overlay` layer surface with exclusive keyboard, on the focused output the daemon knows from
  its compositor session (`surface.rs:228-231`, `:414-426`), and one scrim per output.
- A panic in the pad saves the text and closes the pad, never the bar (`app.rs:211-249`).
- A daemon restart: the stop saves and closes the pad; nothing reopens it.

**With the other features.** The pad is the overlay `Notes` (`shell/host/facts.rs:35`): opening it closes
the launcher, a popup and a capture overlay, and cancels a waiting `--dmenu`; a grabbing popup closes it
as a click outside (`surface.rs:209`, `shell/host/step.rs:86-107`). A second `--notes` within 250 ms of
the open is ignored (`app.rs:121-129`). The keyboard is wanted while the pad is open
(`shell/popup/keyboard.rs:14`). It posts no notification.

**Rules the tests pin** (names from `docs/features/notes.md:228-296`): the note is never in a log
(`the_notes_glue_never_logs_the_text`); files are written only through `state_file`
(`notes_files_are_written_only_through_state_file`); nothing resident while closed
(`nothing_of_the_tabs_is_resident_while_closed`, `the_notes_timer_and_pipe_live_only_while_open`); one
command only (`the_notes_spawn_only_the_copy_command`); the kept text never overwrites a newer file
(`notes_a_kept_text_never_overwrites_a_newer_file`); the stop saves
(`shutting_down_closes_and_saves_the_pad`, `notes_sigterm_saves_an_edit_younger_than_the_autosave`); the
toggle (`notes_toggle_is_debounced_and_a_click_outside_closes`, `notes_replaces_the_launcher_and_back`).
Memory: `notes_pss_open_and_closed`, `notes_tabs_pss_open_and_closed`, `at_rest_no_wakeups_after_notes`
(`tests/memory/small_features.rs:356`, `:367`, `:435`; open at most 1,536 KB of PSS over closed, closed
again at most 256 KB of anonymous memory over before, `:411-424`).

## 2. The cut

The rule for a stub: it stays only for state that must outlive the surface, or that something reads at
rest. Everything else goes to the program.

The mechanisms are the ones the tree has: a **watched child** (`Executor::spawn_watched`: own process
group, a pidfd for the loop, standard output to a private file the caller names, SIGINT if the daemon
dies; `crates/alpheus-common/src/exec/mod.rs:194-204`), its two signals (`interrupt`, `terminate`,
`:227-233`), an exit code, and a `flock` for one instance (`crates/alpheus-lock/src/instance.rs:1`). No
socket line is added, no state file is watched, nothing polls and no timer is armed.

The lock's own start, `systemd-run --user --scope` (`crates/alpheus-common/src/scope.rs:23`,
`features/power/app.rs:43`), is **not** used here. It starts detached: the daemon would have no pidfd, so
no "the pad is open" for the toggle and the host. A locker must outlive a daemon restart; a pad and a
selector need not, and today they do not.

Both programs are found beside the daemon's own executable, never on the `$PATH`, as the Wi-Fi QR card is
(`features/tools/app/mod.rs:382`). A test daemon then starts the programs of its own build, never an
installed one.

### 2.1 Notes: the program `alpheus-pad`

**Moves to the program:** everything in `features/notes/` (the surface, the scrims, the data device and
the paste, the save timer, the copy command, the guard) over the crate `alpheus-notes`, which does not
change. The program reads the theme and `bar.toml`'s `[font]` itself, as the lock does
(`crates/alpheus-lock/src/lib.rs:97-116`), and `launcher.toml`'s `copy`.

**Stays resident:** one object with the child and its pidfd watch, about 120 lines (estimate). Its reason
is one fact read at rest and by others: "the pad is open". The toggle needs it, and so does the host, to
close the launcher before the pad and the pad before the launcher. `wl_data_device_manager` is no longer
bound by the daemon.

| Interface | What |
|---|---|
| argv | `alpheus-pad [--output <connector>]`: the focused output's name, which only the daemon knows |
| open | the verb asks the host as today (`OpenAsk::Overlay(Notes)`), then starts the child |
| close by the verb, the host, the stop | `terminate`: the pad saves and exits |
| daemon dies | the child's SIGINT (PDEATHSIG): the pad saves and exits, as at a stop today |
| the pad closed itself (Esc, click outside, focus left) | the pidfd turns readable; the stub reaps it and tells the host |
| exit code | 0 closed; 2 no surface or bad arguments (as `alpheus-wifi-qr`); anything else is logged as a fixed word |

**Files.** `notes.txt` to `notes-9.txt`, `notes-closed.txt` and `notes-tab` in `$XDG_STATE_HOME/alpheus/`
are the program's alone; the daemon never opens them. The program holds an exclusive `flock` on
`$XDG_RUNTIME_DIR/alpheus/pad.lock` while it runs.

**Failures.**

- The program crashes: at most 2 s of typing is lost, as today (the autosave). Its own panic guard still
  saves first. The stub sees the pidfd, frees the slot, logs `notes: program failed`.
- The daemon restarts while the pad is open: the pad saves and closes. Same as today.
- Two opens: through the daemon the second is the toggle (or ignored within 250 ms). Started by hand
  beside a running pad, the second finds the lock taken, logs one word and exits 0, as a second locker
  does (`crates/alpheus-lock/src/lib.rs:44-48`). Two pads never write the same files.
- The compositor refuses the layer surface: exit 2, one log word, nothing on screen. Today the same case
  is a log word too (`surface.rs:210`).
- The program is missing: the verb answers an error (exit 2) and the Tools row is dim, as a capture tool
  that is not installed.

### 2.2 Captures: the program `alpheus-shot`, and the recorder that stays

**Moves to the program:** the selector, the picker, the screencopy protocol, the frame, the worker that
encodes, saves and copies, and the run of the annotation and recognition tools. That is `select_app/`,
`pick_app/`, `screencopy.rs` and about two thirds of `app.rs`. One run of the program is one capture.

**Stays resident,** with its reason:

- **The recording** (`Recording`, its pidfd watch, `LIVE`, the privacy glyph, the stop, the shutdown's
  2 s): "a recording runs" is read at rest by the bar, the Tools rows and the signal guard. About 250
  lines (estimate), one pidfd while it records.
- **The capture slot**: the child and its pidfd watch, so that a verb sent while one runs is ignored and
  the annotation notice `Ignored: annotation in progress` is still said (`app.rs:258-266`).
- **The notice**: only the daemon can post through its own notification server. The pure `notice`
  (`alpheus-captures`) stays linked by both sides.
- **"Screencopy exists"**: read from the registry's list for the Tools rows, without binding the global.
- **The wait for a closing menu**: when a surface of the daemon is closing, the stub starts the program
  from the `wl_display.sync` answer, so its frame has no menu in it.

| Interface | What |
|---|---|
| argv | `alpheus-shot full|area|area-save|pick|annotate|ocr|select [--output <connector>]` |
| standard output | a private file the stub names (`shot-<n>.end`, as the recognizer's output today): one line, the ending |
| the line | `copied`, `saved <file name>`, `picked <value>`, `annotated`, `text`, `area <x,y wxh>`; or the failure's word |
| exit code | 0 done (the line says how); 1 cancelled, silent; 2 failed (the line says which failure); a signal or another code is `Capture failed` |
| host closes the overlay (a menu, the launcher or the pad opens) | `interrupt`: the program cancels an open selector or picker, and ignores it once the editor runs |
| the daemon stops | `terminate`: the program ends its tool and removes its files |
| daemon dies | the child's SIGINT: an open overlay is cancelled; an open editor goes on and its image is still copied, with no notice |

`record` needs no program: the stub knows the focused output's geometry. `record-area` runs
`alpheus-shot select`, reads `area <x,y wxh>` and starts the recorder as today. The debug verb `select`
becomes that same run.

The program reads `bar.toml`'s `[captures]` and `[font]`, the theme and `launcher.toml`'s `copy` itself.
It keeps the worker thread and the settle `sync` between its own selector and its frame, so the guards'
rules hold unchanged; only their paths move.

**Files.** The private files under `$XDG_RUNTIME_DIR/alpheus/` are the program's while it runs. The stub
removes what is left when the pidfd says the program ended, and at the daemon's start as today, never
while a child runs. `shot-<n>.end` is the stub's: made at the start, read and removed at the end. It may
hold a file name or a colour; it is never logged.

**Failures.**

- The program crashes mid-selection: the pidfd turns readable, the code is not 0, 1 or 2: `Capture
  failed`, critical, and the stale files are removed. Nothing was copied.
- It crashes with the editor open: the editor is its child in its group; the stub's drop of a child
  that still runs kills the group, and the files go. `Annotation failed`.
- The recorder: unchanged, it is the daemon's child.
- The daemon restarts mid-selection: the selector is cancelled, silently. Today the same.
- Two captures: the stub's slot refuses the second (`capture: busy`). Two programs started by hand: the
  second finds `shot.lock` taken and exits 2.
- The compositor refuses the surface, or has no screencopy: exit 2 with the failure's word; `Capture
  failed`, as today (`docs/features/captures.md:29-30`).

One thing to prove by a test: a copy command that stays behind to serve the clipboard must survive the
program's exit and the stub's reaping. Today the default `wl-copy` survives the group kill that ends
`run_with_stdin_file` (`exec/mod.rs:176-177`), so it leaves its group; a custom command may not.

## 3. Costs

### 3.1 What the daemon loses

Nothing in anonymous memory: both features already hold nothing at rest. The daemon loses code.

| | Lines leaving the daemon (non-test) | Binary, estimate | PSS at rest, estimate |
|---|---:|---:|---:|
| Notes: glue 1,406; leaf `alpheus-notes` 2,238 no longer linked | about 3,500 | 90 to 170 KB | 70 to 135 KB |
| Captures: about 1,900 of the glue's 2,325; about 1,300 of the leaf's 1,777 | about 3,200 | 70 to 100 KB | 55 to 80 KB |

What the estimates rest on:

- Bytes per line: the launcher's two crates are 16,546 non-test lines and 399,537 B of symbols
  (`docs/measurements.md:1562-1564`), about 24 B a line.
- Cross-check for the pad: its deliveries grew the binary by 128 KiB, then 32 KiB for the tabs
  (`docs/features/notes.md:305`, `:331`). Hence the range.
- Cross-check for the captures: the tools and the recording are 36 KB (`docs/features/captures.md:294`);
  the recording stays. `png` (78 KB) stays too: the wallpaper and the launcher's preview decode with it.
- PSS: 6,324 of the 7,668 KB of the daemon's executable segment were resident at start
  (`docs/measurements.md:1391-1393`), so about 0.8 KB of PSS per KB of text.

Both together: 0.13 to 0.22 MB of a daemon that reads 9.9 to 11.0 MB (`docs/measurements.md:1537-1539`).
The same page records ±0.3 MB between runs and a +232 KB step from the code's layout alone
(`:1549-1556`). **The gain will not be visible in the PSS tests.** It has to be read on the binary's size
and on `size -A`.

### 3.2 What the programs cost

- Disk: a program over fonts and a layer surface is about 3.5 MB (`alpheus-wifi-qr` 3,572,608 B,
  `alpheus-lock` 3,650,304 B; `docs/measurements.md:724`, `:1361`). Two programs: about +7 MB installed
  for about −0.2 MB in the daemon (estimate).
- Memory while open: a card with its fonts reads 5.4 to 5.6 MB of PSS (`:841`, `:726`). The pad would be
  near that, against +0.8 to +1.0 MB in the daemon today (`docs/features/notes.md:308`). The picker adds
  its frame and pool (+7.6 MB at 1280 × 720, `docs/features/captures.md:288`): about 13 MB at the peak
  (estimate). All of it goes with the process.
- Open time today: the pad's first frame 1.4 to 2.2 ms after the request, 1.0 to 1.3 ms the second time,
  on pc-simu (`docs/measurements.md:500-501`). The selector's is not printed (`open_select.rs:178`).
- Open time of a program, from the cards: the pinentry draws 21 to 23 ms after the request, warm, of which
  16 to 18 ms pass before it connects and about 5 ms cover fonts and the first frame (`:880-881`). The
  polkit card draws 14 to 20 ms after it connects (`:805`). A first run with nothing in the page cache
  took 384 ms (`:808`). The lock takes 305 ms on the P16 and 808 ms on the X230t (`:1339`, `docs/superpowers/audits/2026-12-03-lock-screen.md:44`),
  but that includes the session lock and its forked children, so it is no guide here.
- What dominates, by those figures: the process start and the connection, not the fonts. Each start also
  parses the keyboard's Compose table, which the launcher avoids by keeping its keyboard: about 3 ms on
  pc-simu (`docs/decisions.md`, "The launcher keeps its keyboard after a close").
- Estimate for the X230t, with the factor 2 of `docs/measurements.md:1197-1198`: **40 to 50 ms warm**, and
  several hundred ms the first time after a boot. Against 2 to 4 ms today.

**Fonts.** The pad draws text at all times: it needs the same `Fonts` as the bar (regular, bold for `# `
lines, the fallbacks), from the first frame. The selector needs text only for its `W×H` label, and
`full` needs none. So `alpheus-shot` loads its fonts after its first frame is committed: the dim shows
first, the label with the first drag. The picker's card likewise.

### 3.3 The measure plan

- Method of `docs/measurements.md:7-48`: release, base and tip alternated, three runs a side, each side in
  its own target directory, `nice -n 19`.
- Open time on the **X230t** (i5-3320M), binaries built on pc-simu: from the socket request to the first
  committed frame, 10 opens a run after one warm-up, median and worst; and one first open after the page
  cache was dropped, reported, not bounded. The base needs one print added to the selector, as the pad
  has (`surface.rs:492-493`).
- Memory on pc-simu: the daemon's existing tests of section 1 stay and must still pass (the daemon at
  rest after a cycle: child reaped, watch gone, 0 wake-ups). Each program gets a release memory test of
  its own, as `pinentry_memory.rs` and `wifi_qr_memory.rs`, with first bounds by the house rule (twice
  the highest of three runs, `docs/decisions.md:2127`).
- The daemon's binary: bytes and `size -A`, base and tip.

**Gates proposed.**

| Feature | Passes when, on the X230t, warm | Otherwise |
|---|---|---|
| Captures | request to the selector's dim: median at most 100 ms, worst at most 150 ms | the overlays stay resident |
| Notes | request to the first frame with the keyboard: median at most 50 ms, worst at most 100 ms; and no key typed 100 ms after the request is lost | the pad stays resident |

The pad's line is tighter because one types into it at once; a selector waits for the pointer. Both also
need the daemon's memory suite green and its binary smaller.

## 4. Choices

1. **One binary per feature, or one multi-call binary.** Two binaries: `alpheus-shot` and `alpheus-pad`.
   The prompts set the precedent (`docs/decisions.md:2578`, two binaries over one library), a screenshot
   does not page in the pad's code, and each fails alone. One binary would save about 3 MB of disk
   (estimate). Recommended: two.
2. **Does the recorder's supervision leave the daemon too?** No. The bar needs "recording" at rest; a
   program holding the recorder would have to stay alive for the whole recording (one more process, about
   1 to 5 MB, against +227 to +231 KB in the daemon today, `docs/features/captures.md:292`), and the stop
   would cross two processes. The recorder is about 250 lines and one pidfd.
3. **The pad's text between opens.** It cannot be kept: the process ends. Every close already saves, so
   only the failed save changes. Recommended: when a close cannot write the tab's file, the program
   writes the text to `$XDG_RUNTIME_DIR/alpheus/pad-draft` through `state_file`, with the tab's number and
   the file's fingerprint; the next open applies today's rule (the draft wins only while the file is as
   the pad last saw it). The draft then survives a daemon restart, which today's does not, and still not
   a reboot. This is a question for the owner (5.3).
4. **Packaging.** As the Wi-Fi QR card: built in the `alpheus-demon` package, which already sets the font
   folder (`flake.nix:75-78`), and found beside the daemon. Two lines more in `.github/release/programs`.
   The flake and the release files are the orchestrator's to edit.
5. **CLI.** `alpheus-launch --notes` and `--capture ...` keep their words and codes. `docs/cli.md` gains
   two sections shaped like `alpheus-wifi-qr`'s. Both programs take `-h|--help` and refuse an unknown
   argument with exit 2.

Technical choices made here, the owner need not rule on them: watched children and not scopes; the ending
on a private standard-output file and not a new socket request; the programs read their own
configuration; the output's name in argv; the worker thread kept so that
`the_png_is_encoded_on_the_capture_thread_and_copied_through_a_file` holds as written; `instance::claim`
moved down to `alpheus-base` for the two locks; fonts loaded after the selector's first frame.

## 5. What the user would see, as questions for the owner

1. **Latency.** The pad and the selector would open in an estimated 40 to 50 ms on the X230t, not 2 to
   4 ms, and the first open after a boot may take several hundred ms. Keys typed before the pad has the
   keyboard go to the window below. A `full` screenshot and the picker's frozen frame are taken that much
   later after the key. *Recommendation: accept it for the captures; for the pad, let the gate decide.*
2. **Names.** `alpheus-shot` and `alpheus-pad` (the leaf crate is already `alpheus-notes`).
   *Recommendation: these two.*
3. **A draft kept after a failed save** moves from the daemon's memory to a private file in the runtime
   directory (choice 3). It would survive a daemon restart; it is plain text on a tmpfs until the next
   open. *Recommendation: yes. The other answer is to lose the text when a close cannot save.*
4. **A theme or font change while the pad or a selector is open** is not followed until the next open,
   as for the lock. Today both repaint at once. *Recommendation: accept.*
5. **An editor open when the daemon restarts** would go on, and its image would still be copied, without
   a notice. Today the editor is closed with the daemon. *Recommendation: accept; it loses less.*
6. **Over a fullscreen game.** Same layer and same keyboard request as today, but from a new client. It
   should behave the same; it is to be tried on Mango and Sway by the owner, as the control center's
   focus was.
7. **The key bindings do not have to change.** The verbs stay. A note only: binding `alpheus-shot area`
   directly would save one hop and lose the notice and the "one at a time" rule; binding `alpheus-pad`
   directly would lose the toggle. *Recommendation: change nothing in the compositor's configuration.*
8. **Disk.** About +7 MB installed (estimate). *Recommendation: accept if the gates pass.*
9. **Two processes in `ps` while open**, each near 5 MB, gone at close; the daemon's own figure does not
   visibly move. *Recommendation: say so in the changelog, without a memory claim.*

## 6. The plan

Docs before code. Tests are restructured at the end of a step, the heavy suites on the build machine.
Every step ends with the daemon and the programs working. Sizes are changed lines, rough.

| Step | What | Ends with | Size |
|---|---|---|---:|
| 1 | Docs to the target: `ARCHITECTURE.md` (two L6 rows, "Where each feature is"), `AGENTS.md`, the two feature pages' "How it is built", draft entries of `decisions.md`, `cli.md` | nothing built changes | 300 |
| 2 | Base figures: the selector prints its open time; the open-time measure on the X230t; `instance::claim` moves to `alpheus-base` (a move, its own commit) | the base's numbers in `measurements.md` | 250 |
| 3 | **Pilot.** Crate `alpheus-shot` with `select` only: its loop, the selector's surface, the lock, the stub's slot. `--capture select` runs it; real captures still use the daemon's selector | **Gate 1**: the program's open time on the X230t | 900 |
| 4 | `full`, `area`, `area-save` through the program: screencopy, frame, worker, the ending's line, the notice from the stub | the three verbs work through the program, their tests green | 1,500 |
| 5 | `pick`, `annotate`, `ocr`; `record-area` through `select`. The daemon loses `select_app/`, `pick_app/`, `screencopy.rs`; the host loses `Select` and `Pick`; the root loses their routing | the captures' gate measured, memory suite green | 1,700 |
| 6 | Crate `alpheus-pad`: the glue moved, its loop, the lock, the draft file (if 5.3 is yes); the stub replaces `features/notes/` | **Gate 2**: the pad's open time and the typed-ahead test | 1,900 |
| 7 | The daemon stops linking `alpheus-notes` and binding the data device manager; the host loses `Notes`' surface code; final docs, changelog, measurements | everything green, figures recorded | 600 |

Gate 1 reads the cost of a bare program with a layer surface, so it also predicts the pad: over 100 ms
warm, both stop there, at 900 lines spent. Between 50 and 100 ms the captures go on and step 6 is not
started. Gate 2 can still send the pad back: step 6 is then reverted whole.

**Tests that move.** The unit tests inside the glue files move with them (`pick_app/tests.rs`,
`select_app/tests.rs`, the inline tests of `notes/app.rs`, `surface.rs`, `paste.rs`). The headless
tests stay daemon tests: they send the same verbs and read the same results; their harness must find the
two programs beside the test daemon. The memory tests of section 1 stay, and each program gains its own.
The source guards keep their rules and change their paths (`tests/support/`); none is loosened.
`nothing_of_the_tabs_is_resident_while_closed` becomes "the stub keeps the child and its watch, nothing
else".

**Judge rows** (`crates/alpheus-arch`, the orchestrator's files): two rows of `CRATES` at L6; the two
programs in `CONFINED`'s smithay-client-toolkit list (`tests/it/edges.rs:86-100`); `alpheus-notes` leaves
`MOVED` (`crates/alpheus-daemon/tests/support/files.rs:39`) once the daemon no longer links it, and its
files stay under the no-thread and no-panic guards through the program; `ALLOWED` rows if the daemon's
end-to-end tests name the programs; the snapshot of `alpheus-vocab` when `OverlayKind` loses variants;
the ratchets go down (`App` loses the `select` and `pick` fields). `classify.toml`'s `Notes` and
`Capture` rows do not change: the requests are the same.

**Docs that follow.** `docs/features/captures.md`, `notes.md`, `privacy.md`; `docs/decisions.md` (new:
"The pad and the capture overlays are programs the daemon starts and watches"; amended: "An external
capture tool runs as a watched child of the daemon", "Only screencopy.rs names the capture protocol",
the notepad's save entry); `docs/cli.md`; `docs/measurements.md`; `CHANGELOG.md`; an `AGENTS.md` in each
new crate; `.github/release/INSTALL`.

## 7. Risks, and what would say "do not do it"

**Captures.**

- The gain in memory is about 0.06 to 0.08 MB (estimate) and will not show in a PSS test. If the only
  goal is resident memory, this is not worth 4,000 changed lines; the case is the smaller root and the
  isolation.
- Two clients now order themselves through the compositor: the menu's removal, then the program's frame.
  The stub's `sync` covers it; `an_area_capture_has_no_dim_tint` and a twin for `full` from the Tools
  menu must pass on every compositor of `docs/compositors.md`.
- The copy command must outlive the program (2.2). A failing test here is a stop.
- Do not do it if Gate 1 fails, if the first frame of a `full` capture shows a closing menu on Mango or
  Sway, or if the host cannot cancel the program's overlay without also ending an open editor.

**Notes.**

- The pad is the "quick" notepad. Its open time goes from under one frame to an estimated three on the
  X230t, and a cold first open may be seen. Lost first keys are the likely complaint.
- The pad already holds nothing at rest; its move frees about 0.07 to 0.13 MB of code pages (estimate)
  and costs a 3.5 MB program and 5 MB while open against 1 MB today.
- The draft file is a new place where a note's text rests; it must follow `state_file` and the log rule.
- Do not do it if Gate 2 fails, or if the owner answers no to 5.1 for the pad. **On the evidence in hand
  the pad is the one that should stay resident**: it loses the most (instant open, typing at once) and
  frees no more than the captures do. It is planned last so that stopping before step 6 costs nothing.

**Both.** The launcher was kept resident for 3 ms of keyboard set-up. Moving a typing surface out for
0.1 MB of file pages goes against that same reasoning; moving a pointer-driven overlay out does not.
