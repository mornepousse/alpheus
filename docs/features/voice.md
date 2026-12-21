# Voice: read aloud and dictation

`alpheus-launch --read selection` reads the text you selected (or copied) aloud, sentence by
sentence, with a small pill to pause, change the speed, skip a sentence or stop. `--dictate` records
your voice, recognizes it and types the text at the cursor. Both halves are off until the engine of
each is written in `[voice]`, and an absent `[voice]` binds nothing and arms nothing. The engines are
programs of your own; alpheus owns the text, the queue and the pill.

A text copied from a terminal, a PDF or a page is often wrapped in the middle of its sentences.
Before the split, a line that goes on in lowercase, a line that ends on a comma and a word cut by a
hyphen at the end of a line are joined to the next line (the hyphen goes before lowercase:
`im-`/`portance` reads `importance`; it stays before a capital: `Jean-Pierre`). A blank line, a list
item, and a line in capitals after a full line (a title, a new paragraph) still end a piece.

This page says what exists, how to use it, how to configure it, how it is built, what the tests
enforce and what it costs. The decisions are in [../decisions.md](../decisions.md).

## Use

| Verb | What it does |
|---|---|
| `--read selection` | Reads the newer of the primary selection and the clipboard. While a reading goes: the same selection stops it, a newer one replaces it. A clipboard offer that carries a password-manager hint is never read. |
| `--read area` | Drag an area; its text is recognized (`[captures] ocr`) and read. It stops a reading at the request, before the selector opens, so a selector you cancel leaves nothing playing. |
| `--read sample` | Reads `[voice] sample` (a fixed sentence, `This is how alpheus reads to you.` unless you wrote another) with the speed and voice in effect, through the lexicon, exactly as a selection is read; it replaces a reading in progress and is refused as `--read selection` is (read aloud off, a dictation running). The control center's Voice page runs it as Try. |
| `--read pause`, `faster`, `slower`, `next`, `stop` | The pill's buttons as verbs, for keys. Exit 2 with nothing reading; `faster` and `slower` exit 2 when the speed is fixed. |
| `--dictate` | Starts recording; again, stops, recognizes and types. `--dictate cancel` throws the recording away. |

Tools › Utilities lists Read selection (`--read selection`, with `[voice] tts`) and Dictate (`--dictate`, with `[voice] stt`), dim (`set up in Voice`) without their engine, Enter then opening the Voice tab; Tools › Control center lists the Voice tab.

The pill (an `Overlay` surface at the bottom centre, above the on-screen display's place) shows a
glyph, `3/12`, `…` while a sentence is awaited and `×1.5` when the speed can change, and five
buttons you can click. It never shows a word of the text. While dictating it shows `● recording` or
`transcribing…` and one stop button; a note (`nothing to read`, `nothing heard`, `copied, paste it`,
`nothing to copy with`) stays two or three seconds. Reading and dictating never overlap: the
dictation key ends a reading first, and `--read` is refused with `dictation is running` while
dictating (recording or transcribing). The pill's stop button, while recording, stops and recognizes
(the key again); during `transcribing…` it throws the recording away and nothing is typed; while the
text is being typed or copied it does nothing.

## Configuration

`max_seconds` is also settable from the control center (Settings › Automations; it is dim while `[voice] stt` is not set), at the next recording. The Voice tab's own speed and voice stay in their file. See [settings.md](settings.md).

Keys, defaults and bounds are in [../configuration.md](../configuration.md#voice). A reading engine
is one of two kinds:

- **`{dir}`: one engine per reading, fed one sentence per line.** The engine starts when a reading
  starts, reads a sentence per line on its standard input, writes `<dir>/<k>.wav` and prints that
  path on one line of its standard output, and exits 0 at the end of its input. alpheus writes a line
  only when it can without waiting, and accepts an answer only if it is a regular, non-empty file of
  its own folder (never a link, a hidden name or another path). The engine never outlives its
  reading: stop, a replacement, a failure and the daemon's exit all end it.
- **`{out}`: one run per sentence**, the sentence on standard input and the WAV written to `{out}`.
  Simple, and right for an engine that starts fast (Piper).

`contrib/pocket-tts-lines` is the first kind for Pocket TTS (MIT, French voice `estelle`). Run it with
the Python of the venv Pocket TTS is installed in; the model is fetched once beforehand with your own
`pocket-tts generate --language french` (the engine runs with `HF_HUB_OFFLINE=1`):

```toml
[voice]
tts    = ["/path/to/venv/bin/python", "-I", "/path/to/contrib/pocket-tts-lines", "--voice", "estelle", "--dir", "{dir}"]
player = ["play", "-q", "{file}", "tempo", "{speed}"]   # the speed lives in the player: Pocket TTS has none
stt    = ["whisper-cli", "-m", "/path/ggml-base-q5_1.bin", "-l", "fr", "-nt", "-np", "-f", "{file}"]
```

`contrib/kyutai-tts-lines` is the same protocol for Kyutai TTS 1.6B (`kyutai/tts-1.6b-en_fr`, moshi),
for a machine with an **NVIDIA GPU and CUDA** and a venv of its own (moshi and a CUDA torch). It is a
heavier, more natural voice than Pocket TTS: the default voice, `unmute-prod-website/developpeuse-3.wav`
of the `kyutai/tts-voices` repository, is the very recording `estelle` comes from. `--voice` takes a
path of that repository, `--device` defaults to `cuda`, and without CUDA the engine fails with one
fixed line: there is no CPU fallback. Fetch the model and the voice once beforehand (the engine runs
with `HF_HUB_OFFLINE=1`). On NixOS the venv's torch only sees the driver with
`LD_LIBRARY_PATH=/run/opengl-driver/lib` in the daemon's environment.

```toml
[voice]
tts    = ["/path/to/venv/bin/python", "-I", "/path/to/contrib/kyutai-tts-lines", "--voice", "unmute-prod-website/developpeuse-3.wav", "--dir", "{dir}"]
player = ["play", "-q", "{file}", "tempo", "{speed}"]
```

Piper works either way: `tts = ["piper", "--model", "/path/voice.onnx", "--output_file", "{out}"]`
with its text on standard input (a run per sentence), or behind a small wrapper that follows the line
protocol if its load time matters. **A network voice sends the text off the machine**: alpheus never
does, but an engine that calls a service does what its program says.

### Voices, the saved settings and the sample

`[voice] voices` lists the voices the engine offers, written by you: `voices = [{ name = "Alpha",
value = "voices/alpha.wav" }, ...]` (at most 32). alpheus never asks the engine for them. `{voice}`
in `tts` stands, as one whole argument, for the `value` of the voice in effect; `voices` and
`{voice}` go together (one without the other is refused, naming its key). With no `voices` the engine
runs as written and the Voice page shows no voice row. The first voice is the one in effect until
the page saves another. `python3 -I contrib/kyutai-tts-lines --print-voices` (and the same for
`contrib/pocket-tts-lines`) prints the voices already in the local Hugging Face cache as these lines,
sorted, without importing the engine; alpheus never runs it:

```toml
[voice]
tts    = ["/path/to/venv/bin/python", "-I", "/path/to/contrib/kyutai-tts-lines", "--voice", "{voice}", "--dir", "{dir}"]
voices = [{ name = "developpeuse-3", value = "unmute-prod-website/developpeuse-3.wav" }]
sample = "This is how alpheus reads to you."   # the default; 1 to 512 bytes
```

What the control center's Voice page (or the pill) chooses lives in a small file of alpheus's own,
`$XDG_STATE_HOME/alpheus/voice` (`speed=150`, `voice=Alpha`), never in `bar.toml`, which stays
read-only. The daemon alone writes it (private, 0600) and reads it once, at start, and only when
`tts` is set. The speed is the page's, else `[voice] speed`; the voice is the saved name when
`voices` still offers it, else the first. A speed the pill stepped during a reading is saved once, when
that reading ends or is replaced (not when the daemon stops mid-reading: that step is lost), and a
speed set from the page meanwhile wins over it; the page's Reset removes the file, and a reset during a reading wins over the
pill's speed. A saved voice the configuration no longer offers is kept in the file, the first voice
is used, the daemon logs `voice: saved voice not offered` once and the page says `(saved voice not
offered)`; choosing a voice overwrites it. With a fixed speed (no `{speed}` in `tts` or `player`)
neither speed counts. A file that is not ours is ignored and logged once (`voice: state not ours`);
a write or a removal that fails is logged by kind only (`voice: state not saved (refused)` or `(io)`, and `voice: state not removed` the same way).

A voice is kept by name; the `value`, which may be a path, never crosses the socket and is never
logged: the control center shows names only.

## The control center's Voice page

The ninth tab (key `9`, `alpheus --tab voice`), always listed. It reads `voice-settings` from the
daemon when it is shown and after each change, never on a period; off, with no daemon or with an
older one it has no row and says why. Rows: `Read aloud` (`on` and how the engine is fed), `Speed`
(`-`/`+` or ←/→, a step of ×0.25 from ×0.50 to ×3.00, saved at once; hidden with a fixed speed, which the
page says), `Voice` (←/→ moves, Enter saves; shown only with `voices`), `Try` (reads the sample),
`Pronunciations` (the lexicon's path, Enter opens it in `$VISUAL`, else `$EDITOR`, inside the
window; without either the status line says `set $EDITOR to edit`) and `Reset` (removes the saved
speed and voice). The daemon's refusals show as they are (`dictation is running`, `read aloud is
off: [voice] tts is not set`, `speed 50 to 300 by 5`, `no such voice`). See
[control-center.md](control-center.md#voice).

Dictation types with `wtype` and falls back to the copy command of `launcher.toml` when typing
fails, when `type = []`, or when the text is longer than one page (a page is the executor's input
bound). Where the compositor has no virtual keyboard (GNOME, KDE) the copy is the path and the pill
says `copied, paste it`. In **Herdr** and in an app that sets neither a primary selection nor a
clipboard offer, `--read selection` has nothing to read and the pill says `nothing to read`; select
and copy inside the app first.

## Construction

`features/voice/`: `config.rs` and `argv/mod.rs` (the keys, the placeholders, `{voice}`), `settings.rs` (the saved speed and voice, parsed, printed and ranked against `[voice]`), `split.rs` and `lexicon/mod.rs`
(sentences, the word list), `reader/mod.rs` (the pure queue: acts, no I/O), `dictation/mod.rs` (the pure
state), `pill/mod.rs` (its rows) and `surface.rs` (its layer surface), `app.rs`, `app/read/mod.rs` and
`app/dictate/mod.rs` (the glue: children, loop sources, notices), `files.rs` (the private files); the state file goes through `state_file.rs`. The two verbs of the page, `voice-settings` and `voice-set`, are free functions of `app.rs`, bounded by `alpheus-common/src/wire/voice/mod.rs` (no engine value in the body). The
data-control device is shared with the clipboard history (`features/clipboard/device/mod.rs`); the primary
selection is read on the read key only.

Text goes by standard input only. It is never in an argv, a log line, the pill or on disk outside
`$XDG_RUNTIME_DIR/alpheus` (files `voice-<n>.wav`, `dictation.wav`, `dictation.txt` at 0600, and a
fed engine's folder `voice-reading/` at 0700, removed with its reading). A daemon killed mid-way
leaves them, and the next start removes only those.

No thread. While reading: at most two watched children (the engine, the player) and, for a fed
engine, its answers' pipe on the loop; while dictating: one. One deadline timer serves the recording's
cap and a note's end.

## What the tests enforce

`crates/alpheus-daemon/tests/guardrails_voice.rs`: fixed log words, no text in an argv, only the
reader pauses, only the reader feeds an engine, the pill draws no text of a reading and is one
`Overlay` surface without the keyboard. The reader's and glue's tests are in `features/voice/`
(`ending_a_paused_player_resumes_then_ends_it`, `an_answer_outside_the_folder_fails`,
`a_reading_does_not_begin_while_a_dictation_records`, `giving_up_ends_the_reading_even_when_the_reader_is_over`).
The headless suite (`headless_session/voice.rs`) drives stub engines, players, recorders and typers
on a disposable sway: one engine line by line, descriptors back to rest, stop and replace, a paused
player reaped, a dying and four hostile engines failing once each, the daemon's exit mid-reading.

## Cost

Nothing with `[voice]` absent. With `tts` set and idle: the data-control device only. During a reading,
the pill's surface and pool, the queue and up to three loop sources. Measured on pc-simu against the
base (docs/measurements.md, "The voice"): with `tts` set and idle, +0 to +20 KB of anonymous memory and no
thread, no wake-up and no process over the same bar; during a reading or a dictation, +8 to +32 KB of
anonymous memory over idle, and back to it after (at most +36 KB over six cycles).

The engine is not the daemon, and its figures are never mixed with the daemon's. They are measured on
their own machines by `contrib/pocket-tts-lines` and whisper.cpp, and the user's `[voice] tts` is
what runs.

| Engine figure | pc-simu (24 threads, loaded) | X230t (i5-3320M, 2 torch threads) |
|---|---|---|
| Pocket TTS, first audio (model load plus sentence 0) | 3.7 to 4.2 s | 9.3 to 9.6 s |
| Pocket TTS, steady state | about 0.23x real time (0.15x with `--quantize`) | 0.6 to 0.8x real time |
| Pocket TTS, peak RSS, held while it reads | 1,023 MB | 1,024 MB |
| Pocket TTS, exit after the input ends | 0.4 to 0.6 s | 0.8 s |
| Kyutai TTS 1.6B (RTX A2000 8 GB laptop, p16), first audio (model load plus sentence 0) | 5.9 to 8.5 s | not applicable (needs CUDA) |
| Kyutai TTS 1.6B, steady state | about 0.6x real time | not applicable |
| Kyutai TTS 1.6B, peak RSS / GPU memory, held while it reads | 3.8 to 4.3 GB / about 4.4 GB | not applicable |
| Speed x2 holds (every sentence ready before the one before ends, at x2) | yes, 0 late of 11 | no: 3 to 17 sentences late, worst 1.3 to 2.3 s |
| Speed x1 holds | yes | in 7 of 9 runs; in the other two, one sentence late by 0.07 to 0.29 s |
| `--quantize` | works, peak RSS unchanged | **dies with SIGILL**: the int8 kernels need AVX2 |
| whisper.cpp `tiny-q5_1`, 4.8 / 8 / 19.2 s of speech | 0.65 / 0.86 / 1.14 s, 126 to 127 MB | 2.7 / 3.6 / 5.4 s, 127 MB |
| whisper.cpp `base-q5_1`, same clips | 2.6 to 5.6 s, 192 MB | 5.7 / 7.8 / 11 s, 193 MB |

What to write in `tts`, by machine:

- **A fast machine:** Pocket TTS through `contrib/pocket-tts-lines`. The x2 speed holds and the first
  audio comes in about 4 s.
- **A machine with an NVIDIA GPU:** `contrib/kyutai-tts-lines` for the most natural voice, at about
  0.6x real time (a sentence of 5 s is ready in 3 s) and 4.4 GB of GPU memory while it reads; the
  figures are one machine, a few runs, and are not those of pc-simu or the X230t.
- **A potato machine (an X230t):** either Pocket TTS and a speed of x1 at most (the first audio takes
  about 9.5 s, and every `--quantize` run crashes without AVX2), or Piper, which starts at once and is
  light, at the price of a less intelligible voice.
- **Dictation:** `whisper.cpp` with `tiny-q5_1` (the text in 3 to 5 s on the X230t, about 127 MB);
  `base-q5_1` is the more accurate and slower option (twice the wait, about 193 MB). Both are
  measured on synthetic clips, so their error rates (7 to 45 % for tiny, 7 to 32 % for base) are a
  lower bound; technical words ("pull request", "PipeWire") suffer with both.

A long pause keeps the fed engine and its 1 GB until the reading resumes or stops. The pill shows `…`
during the model's load.
