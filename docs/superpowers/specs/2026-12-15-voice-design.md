# Voice: read aloud and dictation — design

Date: 2026-12-15. Status: draft, for the owner; **amended the same day for option B** (Gate A failed:
see "Amendment: option B", which overrides the earlier text where they differ). Source: the "Voice" leads of
`docs/superpowers/notes/2026-12-06-feature-leads.md` (both **wanted**) and the prior-art pass
`.superpowers/sdd/voice/prior-art.md`. Choices the owner did not state are marked **(my call)**.

## Intent

The owner reads with his own Python tool, `lismoi`, every day: a key reads the selected text aloud.
Its faults, in his words: it reads the wrong text in some apps (a stale or empty PRIMARY wins), the
voice is Google's (network, a third party, bad on English and technical terms), and it gives no
control once started. alpheus replaces it, and adds the other half the owner ticked: dictation, the
text typed at the cursor. Both run local engines the user chooses; alpheus owns what is around them
(getting the text, splitting, the queue, the pill, starting and reaping).

alpheus is public: both halves are opt-in, switched on by the presence of their engine's argv in
`bar.toml`; absent, they cost nothing.

## Goals

1. **Read aloud** from two keys: one reads the selection, one lets the user drag an area, recognises
   its text (the existing capture OCR) and reads it. The second works in every app.
2. A **reading pill** with pause, speed, next sentence and stop, showing progress (`3/12`), never the
   text.
3. **Dictation** from one key: start, speak, same key again; the text is typed at the cursor, or
   copied when typing is not possible.

## Non-goals

- Live captions (dropped in the leads: heavy in use), a wake word, hold-to-talk, a dictation history.
- Accessibility-bus reading (AT-SPI: heavy, app-dependent) and a synthetic Ctrl+C to grab a
  selection (it clobbers the clipboard behind the user's back).
- A native virtual keyboard in the daemon (xkb keymaps per character, ~300-400 lines): `wtype`
  first, native only if `wtype` proves flaky on Mango **(my call)**.
- Packaging engines or downloading models: alpheus runs what the user installed.

## Anti-goals

- A resident engine, thread or timer while nothing is read or dictated.
- Text where others can see it: never in an argv (`/proc/*/cmdline`), never in a log, never in the
  pill, never on disk outside the runtime folder.
- A network voice by default: one exists only as an argv the user writes, and the feature page says
  that text then leaves the machine.

## Approaches

- **A. External engines behind argv templates, alpheus owning text, queue and pill (owner's
  choice).** The pattern of `[captures] ocr`: any engine fits, nothing linked, nothing resident.
- **B. speech-dispatcher.** One more resident daemon with its modules; `spd-say` takes text as argv
  and has no pause. Usable as a user's argv, not depended on.
- **C. A linked engine (ONNX, whisper.cpp as a library).** Heavy dependencies in the daemon, a model
  in its memory: refused by the lightness rule.

## Configuration

```toml
[voice]
tts    = ["pocket-tts-lines", "--voice", "estelle", "--dir", "{dir}"]
player = ["play", "-q", "{file}", "tempo", "{speed}"]
speed  = 1.5
lexicon = "~/.config/alpheus/lexicon.txt"
stt    = ["whisper-cli", "-m", "/path/ggml-base-q5_1.bin", "-l", "fr", "-nt", "-np", "-f", "{file}"]
record = ["pw-record", "--rate", "16000", "--channels", "1", "{out}"]
type   = ["wtype", "-"]
max_seconds = 60
```

- `tts`: absent or `[]` by default: read aloud is off, every `--read` verb exits 2. Exactly one of
  `{out}` (an engine run per sentence: the WAV it must write; the sentence on standard input, UTF-8,
  one line) and `{dir}` (one engine per reading, fed one sentence per line: see "Amendment: option
  B"), once; `{speed}` at most once, and never with `{dir}`. **(my call:** no default engine; Pocket TTS is not a package a public default can name**)**.
- `player`: `["pw-play", "{file}"]` **(my call:** PipeWire is already there, a WAV carries its own
  rate**)**; `{file}` once, `{speed}` at most once. `{speed}` may be in `tts` or in `player`, not both;
  in neither, the speed buttons and verbs are hidden. A player that changes tempo by itself:
  `["play", "-q", "{file}", "tempo", "{speed}"]` (sox).
- `speed`: the starting speed, 0.5 to 3.0, default 1.0; `{speed}` is written as a decimal (`1.25`)
  **(my call:** one placeholder; an engine wanting another scale gets a wrapper**)**.
- `lexicon`: absent by default. See "Lexicon" below.
- `stt`: absent or `[]` by default: dictation is off, `--dictate` exits 2. `{file}` once (the
  recording); its standard output is the text, as `[captures] ocr`.
- `record`: `["pw-record", "--rate", "16000", "--channels", "1", "{out}"]`, `{out}` once; stopped by
  SIGINT to its group, as the screen recorder is.
- `type`: `["wtype", "-"]`, no placeholder; the text comes on standard input. `[]`: always copy.
- `max_seconds`: 5 to 300, default 60: a recording is stopped there **(my call)**.

Placeholders follow `[captures]`' rules (`check_placeholders`: whole elements, never the program);
a wrong value is an error naming the key only. Everything goes in `docs/configuration.md`.

## 1. Read aloud

**Getting the selection (owner's choice: PRIMARY, or the clipboard if newer).**

- "Newer" is known from data-control: the device sends a `selection` and a `primary_selection` event
  each time either changes. With `[voice] tts` set, the daemon binds the data-control device (the same
  one as the clipboard history when `[clipboard] enabled`, else its own), keeps the latest offer of
  each kind, and stamps each with its arrival (`Instant`) **(my call)**. No content is read until the
  key: an offer is only held.
- On `--read selection`: the newer of the two offers is read (text types only, the existing
  `ReadBuffer` step, capped at 256 KiB like OCR). An empty or absent PRIMARY falls to the clipboard.
  A clipboard offer carrying a password-manager hint is never read aloud: the pill says `nothing to
  read` **(my call)**. alpheus's own offer is read from memory.
- This settles the Herdr case (it copies by itself: the clipboard is newer) and the stale PRIMARY.
  It does not settle an app that sets neither: the newer, old selection is read; Ctrl+C then the key,
  or the area key, is the answer **(documented)**.
- Protocol: `ext-data-control-v1` carries the primary selection; `wlr-data-control` only from version
  2, so the fallback binds v2 when offered; with neither, `--read selection` reads the clipboard
  alone **(to check by the builder on Mango and Sway)**.
- The clipboard page's rule "the primary selection is never read" changes: it is read on this key
  only, never kept, never in the history. A new entry in `docs/decisions.md` says so.

**Reading an area (owner's choice).** `--read area` runs the capture flow with a new goal, `Read`:
the selector, the screencopy, the existing capture worker and `[captures] ocr`, then the text goes to
the reader instead of the clipboard; the clipboard is not touched **(my call)**. Refused (exit 2) when
`[captures] ocr` is `[]` or there is no screencopy. The owner's `ocr` should read French
(`-l fra+eng`): a note for him.

**Splitting (alpheus's, pure Rust, no dependency).** Whitespace collapsed; a sentence ends at `.`,
`?`, `!`, `…` or `;` followed by a space, or at a blank line or a line break after a line that ends
without punctuation (lists, titles). A short list of abbreviations does not end one (`M.`, `etc.`,
`p.`, `e.g.`, `i.e.`, a single capital letter, a number like `3.14`). A piece over 300 bytes is cut at
its last comma, else its last space; one under 20 bytes joins the next **(my call:** the figures**)**.
A sentence stays under the executor's one page (`MAX_INPUT`), so it reaches the engine through a pipe
in one write.

**Lexicon (my call: in scope).** The hard part in every engine is French text full of English and
technical terms; a replacement list helps whatever the engine and costs a few lines. A plain UTF-8
file, one `word = replacement` per line, `#` comments; whole words, case-insensitive, the longest
entry first, applied to each sentence after splitting. Read at each `--read` (no watch), at most
64 KiB and 2,000 entries; past that, or unreadable, the reading goes on without it and the pill shows
nothing of it; one fixed log line.

**The queue.** (Amended: with `{dir}` in `tts`, one engine per reading fed line by line, see
"Amendment: option B"; what follows stays true of an `{out}` engine.) One engine run per sentence, with one sentence of lookahead: while sentence N plays,
N+1 is synthesised; never more **(owner's choice)**. Per sentence: the engine is started watched
(`spawn_watched` with the sentence on standard input, see Construction) and writes
`voice-<n>.wav` in `$XDG_RUNTIME_DIR/alpheus` (created empty, 0600, by alpheus); its exit 0 with a
non-empty file makes it ready; the player is started on it; the file is removed when the player ends,
or when the sentence is dropped. A sentence not ready when the previous one ends: the pill shows `…`
and playback waits.

- **Pause:** SIGSTOP to the player's group; resume: SIGCONT **(owner's choice)**. The engine
  working on the lookahead runs on. A pause between two sentences holds the next one.
- **Speed:** each step is ±0.25, within 0.5 to 3.0. With `{speed}` in `tts`, the current sentence is
  synthesised again at the new speed and restarts; the lookahead is dropped and redone. With `{speed}`
  in `player`, the current sentence restarts at the new speed from its WAV, nothing synthesised
  **(my call)**. The speed lasts until the daemon stops; it is not written to disk **(my call)**.
- **Next:** the player is ended, the lookahead plays (or is waited for).
- **Stop:** the engine and the player are ended (SIGTERM to their groups, then dropped, which kills
  and reaps), their files removed, the sentences wiped from memory (`wipe`), the pill gone.
- **The read key again while reading (my call):** with a selection newer than the one being read,
  that selection replaces the reading; otherwise it stops. One key both starts and stops, as the
  owner's habit with lismoi. `--read area` while reading replaces it.
- **Dictation while reading:** the reading stops first (the microphone would record the voice).
- **Failures:** an engine that does not start or exits non-zero, or a player that fails: the reading
  stops, one critical notice `Reading failed` (fixed words), one fixed log line. Nothing to read: no
  reading, the pill shows `nothing to read` for 2 s.

**The reading pill.** Its own small layer surface **(my call:** the OSD pill takes no click by a
recorded decision; this one must**)**: `Overlay`, bottom centre, raised above the OSD pill's place so
both can show, no keyboard, input region on the pill only. It shows a glyph, `3/12`, `…` while
waiting, `×1.5` when speed is available, and five buttons: pause/resume, slower, faster, next, stop.
It is made when a reading starts and dropped when it ends, with its pool, as the OSD's. The same
controls are verbs for keys: `alpheus-launch --read pause|faster|slower|next|stop`. The text is never
drawn **(owner's choice)**; no "show sentence" option in this spec.

**Pocket TTS, measured first on the X230t (owner's choice).** (Run on 2026-12-15: Gate A failed on
pc-simu already, the model load alone being 3.1-3.5 s; the owner chose option B. The gate is now
the one of "Amendment: option B".) Before the reader is written, the
builder prepares Pocket TTS (MIT, French voice `estelle`) on pc-simu, copies it to the X230t
(mae@192.168.1.20, i5-3320M: AVX, no AVX2) and measures, on a fixed French technical text:
time to first audio, time per sentence including the model load, real-time factor, peak RSS, at
speed 1 and 2. Two things the prior art leaves open are checked then: whether its CLI reads text from
standard input (if not, a short wrapper calls its Python API: the argv above names it
`pocket-tts-stdin`) and whether it has a speed knob (if not, `{speed}` goes to `play … tempo`).
**Gate:** continuous reading needs load plus synthesis of a sentence under the playing time of the
one before, at the owner's speed (×2 halves that time). If loading the model per sentence breaks
it, the builder stops and brings the figures to the owner with option B: one engine process per
reading, sentences fed line by line, one WAV per line (a wrapper protocol). Option B is not built
without his go.

## 2. Dictation

**Behaviour (owner's choices: a key starts and stops, typed at the cursor, copied as fallback).**

- **Toggle (my call):** `--dictate` starts recording, `--dictate` again stops and transcribes. Prior
  art agrees: hold-to-talk needs release events only the compositor's own bindings give, and Voxtype
  promotes it to toggle to avoid stuck keys. `--dictate cancel` stops and throws the recording away.
- **Recording:** `record` is started watched, writing `dictation.wav` in the runtime folder (0600).
  At `max_seconds` it is stopped as if the key were pressed; one `DeadlineTimer`, armed only while
  recording, does it.
- **Transcription:** on stop, SIGINT to the recorder's group (pw-record then closes its WAV header:
  to verify), then `stt` started watched on the file, its standard output to `dictation.txt` (0600),
  at most 256 KiB. Both files are removed when it ends, whatever the end. The text is trimmed, every
  line break and run of whitespace becomes one space **(my call:** a dictated line break would press
  Enter in a chat box**)**. Empty: the pill says `nothing heard` for 2 s.
- **Typing:** `type` started watched with the text on standard input. Exit 0: done, the pill goes.
  Not started, a non-zero exit, or a text over one page (`MAX_INPUT`, about 4,000 bytes: far over a
  minute of speech): the text is copied through `launcher.toml`'s `copy`, started the same way, and
  the pill says `copied, paste it` for 3 s **(owner's choice for the fallback)**. `wtype` works on
  Mango, Sway, Hyprland and niri (virtual-keyboard), not on GNOME or KDE, where the copy is the path.
- **The pill:** the same surface as the reading pill, another content: `● recording` (static, no
  ticking clock: no timer for it **(my call)**), `transcribing…`, then `copied, paste it` or nothing.
  Its one button is stop.
- **Failures:** recorder or recogniser that does not start or fails: critical notice `Dictation
  failed`, files removed, one fixed log line.
- **Latency, measured before anything is promised (owner's choice).** On the X230t, with whisper.cpp
  built on pc-simu: tiny and base multilingual, quantised (q5_1), on 5, 10 and 20 s French clips:
  wall time from stop to text, peak RSS, and a judgement of the French. The prior art suggests base
  is below real time on this class of CPU (several seconds after a 10 s phrase). The figures go to
  the owner, who picks the model; the feature page states them. Vosk small French is not the default:
  no punctuation, no capitals.

## Construction

- A new feature folder `crates/alpheus-daemon/src/features/voice/`, on `docs/ARCHITECTURE.md`'s
  layout: `mod.rs` (the pure state of a reading and a dictation, what each verb and each child's end
  asks for), `split.rs`, `lexicon.rs`, `pill.rs` (the rows) and `pill/surface.rs` or `app.rs` for the
  Wayland side, `config.rs` (`[voice]` and its checks). `App` gains one field,
  `voice: crate::features::voice::VoiceApp`. The ratchets hold.
- The data-control side stays in `clipboard/control.rs`, the one file that names the protocol: it
  keeps the latest primary offer and the two stamps, and answers a read request with text through the
  existing read step; the voice feature asks, never names the protocol.
- Read area: `captures` gains `Goal::Read` and its verb; its text goes back to `App`, which hands it
  to the voice feature. No change to the other goals.
- IPC: `Request::Read(ReadVerb)` and `Request::Dictate(DictateVerb)` in `launcher_ipc.rs`;
  `alpheus-launch --read selection|area|pause|faster|slower|next|stop` and `--dictate [cancel]`.
  An older daemon exits 3, as the other new verbs.
- **The executor gains two things (my call)** (a third with option B: `spawn_fed`, see
  "Amendment: option B"): `spawn_watched_with_input(prog, args, input, stdout)`,
  `spawn_watched` with the standard input a pipe that gets `input` (at most `MAX_INPUT`, so the write
  never waits) and is closed; and `Watched::pause` / `resume`, SIGSTOP and SIGCONT to the child's own
  group while it is still our unreaped child (the rule `interrupt` follows). Both in `FakeExecutor`,
  which records the input bytes. No text ever goes through a file or an argv.
- Every child is a watched child: its pidfd on the loop, its end judged there, as the capture tools.
  The leftover sweep at start (as `deliver.rs`'s) also removes `voice-*.wav`, `dictation.wav` and
  `dictation.txt`.

**What appears while active, and nothing else.** Reading: at most two watched children (the engine
on the lookahead, the player), so two pidfd sources, plus with a `{dir}` engine its answers' pipe
(three sources); the pill's layer surface and its pool; a 2 s
`DeadlineTimer` only for the `nothing to read` pill. Read area adds the capture's existing selector
and worker thread, for the time of the capture, as `--capture ocr` today. Dictation: one watched
child at a time (recorder, then recogniser, then the typer or the copy), its pidfd, the pill, one
`DeadlineTimer` (the cap, then the 3 s `copied` pill). **No new thread.** At rest with `[voice] tts`
set: the data-control device (shared when the clipboard history is on), woken only when a selection
changes. With `[voice]` absent: nothing. Each new `Generic::new` and timer place joins the
`nothing_resident_while_the_launcher_is_closed` table with its reason.

## Tests the builder must write

- **Pure:** splitting (abbreviations, numbers, the 300-byte cut, the 20-byte join, lists and
  titles); the lexicon (whole words, case, longest first, the caps, a broken line skipped); the
  source choice (newer stamp wins, empty PRIMARY falls through, a hinted clipboard refused, no PRIMARY
  protocol); the config checks (each placeholder rule, `{speed}` in both refused, bounds).
- **Reader on `FakeExecutor`:** the engine's argv carries no text and its input is the sentence;
  exactly one lookahead; pause and resume go to the player only; a speed step re-synthesises the
  current sentence and drops the lookahead (or replays, with `{speed}` in the player); next; stop
  ends both and removes every file; the read key replaces or stops; a failed engine gives one notice.
  With option B, also: one engine per reading, fed line by line, its input closed after the last
  answer; an engine ending early fails once; an answer outside its folder is never played; stop,
  replace and the daemon's drop end the engine and remove the folder; `spawn_fed` never waits on a
  full pipe and refuses a line holding a break or over a page.
- **Dictation on `FakeExecutor`:** toggle, cancel, the cap timer, the recogniser on the recorded
  file, line breaks flattened, typed on stdin, the copy fallback on a failed, missing or too-long
  type, every file removed on every end.
- **Executor:** `spawn_watched_with_input` refuses past `MAX_INPUT`; `pause` and `resume` are never
  sent to a reaped child (as `an_interrupt_is_never_sent_to_a_reaped_pid`).
- **Guardrails:** each new log line is a fixed word (`tests/guardrails.rs` pins the voice files);
  the voice files never put a text in an argv; the resident table; the ratchets.
- **Headless:** the pill appears and goes on the disposable sway, with stub programs written by the
  test into its temporary folder; never `pw-play`, `pw-record`, a real engine or `wtype` against
  the session. No real audio, TTS or STT in any test.

## Cost

Measured as `docs/measurements.md` says, against `main`: `[voice]` absent (must equal main);
`tts` set and idle, the clipboard history off (the data-control device alone; expected a few KB, no
wake-up at rest); during a reading and a dictation, the daemon's delta (the pill, the queue). The
engines' own memory and time are transient, measured on the X230t (above) and written on the feature
page. `alpheus-launch`'s memory test covers the new verbs. With option B the engine child holds its
model for the whole reading: about 1,060 MB RSS on pc-simu for Pocket TTS (the X230t figure from the
amended Gate A), in the engine's process, never in the daemon's, and nothing once the reading ends.

## Docs

`docs/features/voice.md` (new; in `docs/features/README.md`), `docs/configuration.md` (`[voice]`),
`docs/cli.md` (`--read`, `--dictate`), `docs/features/clipboard.md`'s primary-selection rule amended,
`docs/compositors.md` (primary selection, virtual-keyboard per compositor), `docs/decisions.md`
(the primary selection read on the read key; text by standard input only; the reading pill takes
clicks; with option B, "A fed engine lives only for its reading"), `docs/ARCHITECTURE.md` (the
executor's methods, the feature table), `CHANGELOG.md` (Unreleased, Added). With option B the
feature page also gives the line protocol, `contrib/pocket-tts-lines` and the engine's memory
(about 1 GB, in its own process, for the time of a reading).

## Notes for the owner (never made by an agent)

- **Keys go in your compositor config, in nixos-config:** for example on Mango a bind each for
  `alpheus-launch --read selection`, `--read area`, `--read stop`, `--read pause`, and
  `--dictate`. Your choice of keys; lismoi's bind is the natural one for `--read selection`.
- Packages there: Pocket TTS 4.0.1 (a venv: nixpkgs has 2.1.0) and `contrib/pocket-tts-lines`, whisper.cpp and its model, `wtype`,
  `pw-play` and `pw-record` (PipeWire), `sox` if speed goes through the player, tesseract's French
  data, and `[captures] ocr` with `-l fra+eng`.
- lismoi stays until you have tried this on the X230t and on your main machine.

## Left to the builder

- The two X230t measurements first, each with its gate; nothing of the reader or dictation is
  promised before them. Follow the pc-simu habits (check its lock and leftovers first, `flock -o`).
- Which data-control version Mango and Sway offer, and whether a primary event arrives per drag step
  in GTK and Qt apps (the wake-up count to measure).
- Whether pw-record finishes its WAV on SIGINT; whether SIGSTOP of pw-play underruns audibly.
- The pill's glyphs and exact offset above the OSD; the abbreviation list.
- Batch order: executor additions and the pure parts; the reader with the selection; read area;
  the pill; dictation; docs.

## Settled after the builder check (my calls)

- **The two measurement gates.** The executor additions, splitting, lexicon, configuration,
  selection source and dictation's recording and typing go ahead regardless. Only the reading
  queue and the pill wait for the Pocket TTS gate; if it fails, the builder stops on them and
  brings option B to the owner. The whisper gate is not a hard gate: it gives the owner the
  figures to pick the model, and the feature page states them.
- **`--read area` with `[captures] ocr = []`** is refused (exit 2), as written. The voice feature
  carries no OCR argv of its own.
- **Dictation's copy fallback** uses the captures' `copy` command (the same delivery as a capture).
  When it is empty, the text is dropped with a pill "nothing to copy with", never logged; the
  configuration is not refused.
- **The data-control device** moves under one shared owner that the clipboard history and the
  voice feature each request; it exists while either asks for it. With the clipboard off and
  `[voice] tts` set, it exists for voice alone. The move is its own commit, the test that pins
  "the primary offer goes at once" changes on purpose (the clipboard still destroys it when voice
  does not ask), and `docs/decisions.md` records why.
- **A selection change during a reading** does nothing; only a key press replaces or stops it.

## Amendment: option B (2026-12-15)

**Why.** Gate A (`.superpowers/sdd/voice/gates.md`, run of 2026-12-15) failed on pc-simu already:
Pocket TTS 4.0.1 (French, voice `estelle`) takes 4.1-4.7 s per call, of which 3.1-3.5 s is the
start and the model load; synthesis alone runs at about 0.22x real time (0.13x with `--quantize`);
every call peaks at about 1,060 MB RSS. At x2 a sentence plays for 1.7-3 s, so loading the model per
sentence fails 11/11. The X230t was off and is unmeasured. The owner chose **option B** the same day:
one engine process per reading, fed sentence by sentence, the model loaded once; it lives only while
a reading runs and ends with it, never resident when idle.

What Pocket TTS offers (from the gate report): its CLI reads the text from standard input
(`--text -`, the whole of it), has no speed option, and has a `serve` command (a FastAPI server, an
HTTP port and a resident process: refused, see below). It has no line-by-line mode. Hence a wrapper.

### The line protocol (my call)

An engine fed line by line is named by `{dir}` in `[voice] tts` (instead of `{out}`):

- alpheus creates the reading's folder `$XDG_RUNTIME_DIR/alpheus/voice-reading/` (0700, refused if it
  is a link), starts the engine once with `{dir}` replaced by that path, and keeps its standard input
  open.
- alpheus writes **one sentence per line** (UTF-8, no line break inside, at most one page with its
  break: `MAX_INPUT`), and writes the next only when the one before starts playing: the lookahead of
  one sentence stays as the owner chose it.
- For each line, in order, the engine writes one WAV in the folder and **prints its path on one line**
  of standard output (absolute, or a name in the folder), once the file is complete.
- alpheus closes the engine's standard input after the last sentence's answer: the engine ends on the
  end of file, so its memory goes while the last sentence still plays.
- An engine that ends before its last answer, an answer that is not a non-empty regular file directly
  in the folder (no link, no subfolder, no `..`), a line over `MAX_REPLY` (4,096 bytes), or a line
  with no sentence awaited: the reading fails (`Reading failed`, one fixed log line). The answers are
  paths, never logged anyway.

This is Piper's own `--output_dir` mode (one line in, one WAV in the folder, its path printed), so
Piper fits either way **(to verify by the builder on a current Piper; the feature page says which
versions)**. Speed: an engine fed by lines takes no `{speed}` (a change would restart it and pay the
load again); `{speed}` goes in `player` (`["play", "-q", "{file}", "tempo", "{speed}"]`, sox), and a
speed step restarts the current sentence from its WAV, nothing re-synthesised, the lookahead kept.

**Two kinds, one key (my call).** The placeholder decides, as `{speed}`'s place already does: `{out}`
is an engine run per sentence (as before, `spawn_watched_with_input`), `{dir}` is one fed engine per
reading. No `tts_mode` key: one fewer thing to get wrong, and a check refuses both or neither.
Reasons: Piper-like engines that start fast keep working unchanged; a heavy engine opts into the
protocol by its argv alone.

**Refused:** `pocket-tts serve` (an HTTP server: a port any local process can reach, a client in the
daemon, and a process that outlives the reading unless managed); a resident engine started with the
daemon (the anti-goal "a resident engine while nothing is read"); per-sentence files named by
alpheus in the protocol (it would lose Piper's mode for nothing).

### The wrapper: `contrib/pocket-tts-lines` (my call: shipped under `contrib/`, not installed)

A short Python script in the repository's new `contrib/` folder, documented on the feature page.
Reasons: the protocol is alpheus's, so its reference engine belongs beside it and is reviewed with
it; the gate measures exactly that file; a user of Pocket TTS would otherwise rewrite it. It is not
installed by the flake nor packaged (the non-goal "packaging engines" holds): the user runs it with
the Python of his Pocket TTS venv. What it does: loads the model and the voice once
(`--voice estelle`, `--language french`, `--quantize` optional; the calls the installed
`pocket_tts` CLI's `generate` makes), sets `HF_HUB_OFFLINE=1` before importing (no network at
reading time; the model is fetched once by the user's own `pocket-tts generate`), then for each
line of standard input synthesises, writes `<dir>/<k>.wav.part`, renames it to `<dir>/<k>.wav`,
prints the absolute path, newline-terminated, and flushes (alpheus drops an unterminated last
line); at the end of file it exits 0; on any error it exits 1. It never
prints, logs or stores the text.

### alpheus's side

- **The executor gains `spawn_fed` (my call)**, because `spawn_watched_with_input` writes once and
  closes, and `stream` reads but takes no input and is not watched on the loop: `spawn_fed(prog,
  args) -> Box<dyn Fed>`, a watched program (pidfd, own group, PDEATHSIG, standard error `/dev/null`)
  whose standard input and output are pipes kept by the parent, non-blocking. `Fed::send(line)`
  writes the line and its break in one write of at most `MAX_INPUT` bytes (atomic on a pipe, so
  whole or nothing) and **never waits**: a pipe that cannot take it now is an error, not a wait
  (with one sentence of lookahead the pipe never holds more than two). A line holding a break, or
  sent after `close_input`, is refused. `Fed::reply_fd` is the descriptor the loop watches;
  `Fed::replies` returns the complete lines read so far, each at most `MAX_REPLY`. The text still
  never goes in an argv, a file or a log: it goes down the pipe only.
- **The reader** keeps its rules (at most one sentence in the engine, at most one player, the
  lookahead started when the sentence before starts playing). With `{dir}`: the start is
  `StartEngine` then the first line; the k-th answer is sentence k (the engine always answers every
  line in order, since next never skips the line being made); the last answer closes the input; the
  engine's end before it is a failure, after it nothing.
- **Pause:** SIGSTOP to the player only; the engine runs on (on the lookahead, or idle with its
  model loaded). **Stop, a failure, the end of the reading, a replacing key, dictation, the daemon's
  exit:** the engine is ended (SIGTERM to its group, then dropped: killed and reaped) and the folder
  removed with its files. **Next:** the player is ended; the engine is untouched.
- **The read key on a newer selection** stops the reading and starts a new one with a new engine,
  paying the load again **(my call:** reusing the loaded engine would mean telling its pending answer
  from the new reading's; a second of simplicity is worth more than 3-4 s that only a replacement
  pays**)**.
- **Files:** the folder replaces `voice-<n>.wav` for a fed engine; each WAV is removed when its
  sentence has played or is dropped, the folder at the reading's end; the start-up sweep also removes
  a `voice-reading` folder a killed daemon left.
- **What appears while reading** with a fed engine: two watched children (the engine, the player),
  three loop sources (the engine's pidfd and its answers' pipe, the player's pidfd), the pill. No
  thread, no timer added. Idle: nothing of it.

### Memory (stated in Cost and on the feature page)

About 1 GB (1,060 MB RSS on pc-simu) for the whole reading, **in the engine's own process, not the
daemon's**, freed when the reading ends (at the last answer, the engine exits by itself). The
daemon's own delta during a reading stays the queue, the pill and one more source. The X230t figure
and its total memory are written by the amended gate.

### Gate A, amended: option B's steady state on the X230t

Run by the measurement agent with the kit on pc-simu (`~/alpheus-gates`; the copy and run commands are
in `.superpowers/sdd/voice/gates.md`) plus `contrib/pocket-tts-lines`, over the same gate text, fed
the way alpheus feeds it (line N written when the answer of N-1 arrives: playback of N-1 starts then):

- **First audio:** the time from the engine's start to its first answer (load plus the first
  sentence). Expected 3-4 s on pc-simu, more on the X230t. Reported, not gated (see the owner's
  question below).
- **Steady state, the gate:** `gen(N)`, from writing line N to its answer, against `d(N-1) / s`.
  **Pass when `gen(N) <= d(N-1) / 2` for every N >= 1**, with or without `--quantize` (the argv uses
  whichever passes, `--quantize` if only it does). Reported at 1 and 1.5 too.
- Peak RSS of the engine, the X230t's total memory, and the torch thread count used.
- **If it cannot keep up at x2 on the X230t either: STOP again for the owner**, with the figures.
  Nothing of the reader is built before the verdict.

### Questions for the owner (product-visible, not decided here)

1. **First-audio delay.** Option B still loads the model once per reading: 3-4 s before the first
   word on pc-simu, likely more on the X230t, the pill showing `…` meanwhile. Is there a ceiling past
   which you would rather stop (as for the steady state)? My recommendation: no hard gate; the figure
   goes on the feature page, and you judge it on the X230t.
2. **A long pause keeps the engine.** A paused reading holds the engine (about 1 GB) until resume or
   stop. My recommendation: keep it so (no timer; stop frees it at once), rather than ending the
   engine after some minutes paused, which would cost a timer and a reload on resume.

### Answered by the owner (2026-12-15, after option B)

- First-audio delay: no ceiling. The measured figure goes on the feature page; the owner judges it on the X230t.
- A long pause keeps the fed engine (~1 GB) until resume or stop; no timer ends it while paused.
- Dictation stop: if the recorder has not exited 2 s after the stop key, alpheus terminates it (as captures do with their stop limit) and transcribes what was recorded.

### Answered by the owner (2026-12-15, after the X230t gates)

- Ship the voice as it is. The engine is the user's `[voice] tts` command; alpheus does not choose it.
- The docs say: Pocket TTS on a fast machine (x2 holds on a 24-thread machine). On a potato machine
  (X230t: first audio about 9.5 s, gap-free only at x1, `--quantize` crashes without AVX2), either Pocket
  TTS at x1, or Piper (light and instant, less intelligible). lismoi stays until the owner has tried it.
- Dictation: recommend whisper.cpp `tiny-q5_1` (text in 3 to 5 s on the X230t, about 127 MB), with
  `base-q5_1` as the more accurate, slower option.
