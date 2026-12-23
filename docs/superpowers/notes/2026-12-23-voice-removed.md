# Voice removed: what is left to do on your side (2026-12-23)

Voice (read aloud and dictation) is out of alpheus since 2026-12-23 (`docs/decisions.md`, "Voice was
removed"). Agents never edit your system configuration, so these are for you, Mae, in your NixOS
configuration and your home. Only the first one has a visible effect if it is skipped.

## Must be done

- **The `[voice]` section of your `bar.toml`.** Delete the whole section (`tts`, `player`, `speed`,
  `lexicon`, `voices`, `sample`, `stt`, `record`, `type`, `max_seconds`). Left in place it is now a
  configuration error: the bar says `the voice feature was removed: delete the [voice] section,
  line N` and runs on its defaults (your modules, colours and bindings are ignored until it is gone).

## Dead, to clean up

- **Compositor key bindings** (Mango, and Sway as the fallback) that run `alpheus-launch --read
  selection|area|sample|pause|faster|slower|next|stop` or `alpheus-launch --dictate [toggle|cancel]`.
  They now fail as unknown options (exit 2) and do nothing else.
- **A `tab_10` key** in the control center's `[keys]`, if you set one. The control center has nine
  tabs; Settings is the ninth, on `9` (`tab_9`). The tab keys are `tab_1` to `tab_9`.
- **`--tab voice`** (or `read`, `speech`) in a binding or a script that opens the control center: the
  tab no longer exists.
- **A `voice.max_seconds` saved from the Settings tab.** Nothing to do: it is counted with the
  unknown keys (`settings: N unknown keys ignored` in the log) and ignored. Remove the line from the
  settings file if you want the log quiet.

## Packages and files only voice used

- **The speech engine**, whichever you installed: the Python venv of Pocket TTS or Kyutai TTS
  (moshi) and their models in the Hugging Face cache (`~/.cache/huggingface`, about 1 GB for Pocket
  TTS, several for Kyutai), or Piper and its `.onnx` voice.
- **whisper.cpp** (`whisper-cli`) and its model file (`ggml-tiny-q5_1.bin` or `ggml-base-q5_1.bin`).
- **`sox`** (`play`), only if you used it as `[voice] player` for the speed and nothing else needs it.
- **The lexicon file** your `[voice] lexicon` pointed to (the pronunciation list, for example
  `~/.config/alpheus/lexicon.txt`): alpheus never reads it again.
- **The state file** `~/.local/state/alpheus/voice` (the saved speed and voice). Harmless, never read
  again; delete it when you like.

## Stays

- **`wtype`**: the launcher still types a picked symbol with it (`Shift+Enter`, `launcher.toml`
  `type`), and the flake's dev shell keeps it for the launcher's headless tests.
- **`pw-play` and `pw-record`**: they come with PipeWire.
- **`tesseract`**: `--capture ocr` still uses it (only the "read an area aloud" verb is gone).
- **`contrib/pocket-tts-lines`, `contrib/kyutai-tts-lines` and `contrib/tests/print_voices.sh`** are
  still in the repository when this note is written: they were the engines' feeders and have no
  caller left. Removing them is a repository change, not a system one.
