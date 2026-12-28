# Feature leads (brainstorm of 2026-12-06)

Ideas gathered while looking for a "modern and useful" feature, inspired by macOS's everyday comfort
and by recent Wayland shells (DankMaterialShell, Noctalia, Caelestia). None is decided. The owner's
interest is marked after each lead: **wanted** (ticked by the owner), **kept** (worth keeping, not
ticked), **dropped** (with the reason).

## Voice

- **Read aloud, native** (macOS Spoken Content). The owner uses his own tool, `lismoi`, every day:
  a key reads the selected text aloud (Google Translate voice, speed ×2). Not perfect yet; what is
  wrong with it is still to be asked. A local voice (Piper) would remove the network and the
  third-party service. **wanted**, first lead to dig.
  - Fails in some apps (Craft Anything, webview or Slint apps, Herdr which copies by itself):
    lismoi reads PRIMARY first, then the clipboard (`lismoi/selection.py`); a stale PRIMARY may win
    over a fresh clipboard (hypothesis). alpheus could read an area by OCR instead (`--capture ocr`),
    which works in any app, and show a reading pill (pause, speed, next sentence, stop), the voice
    staying an external configurable tool like tesseract.
  - Local voices: lismoi's bench found none of the 7 French Piper voices intelligible on technical
    text. Candidates to rerun the bench with (late 2026): Kyutai's Pocket TTS (100M, CPU, French)
    and Phonon 40M French (non-commercial licence). The hard part is French text full of English
    and technical terms, which a pronunciation lexicon helps whatever the engine.
- **Dictation** (macOS Dictation). A key, speak, the text is typed at the cursor; local model, run
  on demand only. **wanted**.
- **Live captions.** Continuous speech-to-text over what plays: a model of 40–500 MB and a busy CPU
  while on; barely real-time on the X230t. **dropped**: heavy in use.

## Launcher

- **Files in the launcher** (Spotlight). Recent files and folders, not only apps. **wanted**.
- **Quick Look** (space on a result previews the image, PDF, video or text without opening an
  app). Only makes sense together with files in the launcher, or on a capture or a clipboard
  image. **kept**, tied to the lead above.
- **Actions on a result** (Spotlight in Tahoe): copy the path, open the folder, send it. **kept**.
- **Query history** (up arrow brings back past searches and commands). **kept**.

## The desktop adapts by itself

- **Optimised charging**: charge cap at 80 % on mains, battery health shown, smarter alerts.
  **wanted**.
- **Smart audio**: a headset connects, the sound moves to it and the music resumes; it leaves, the
  player pauses. **wanted**.
- **Hot corners**: push the pointer into a corner to lock, open notifications, turn the screen off.
  **kept**.
- **Auto-hiding bar**: the most frequent request on waybar's forums; depends on the compositor.
  **kept**.
- **Focus modes** (Work / Game / Night profiles, switched by hand or automatically). The owner
  already had `mode-gaming.sh` and no longer uses it since Mango: no gain. **dropped**.

## Seeing without opening

- **Workspace thumbnails**: hovering a workspace number shows its windows. **kept**.
- **Text of an image, clickable** (Live Text): the area OCR exists (`--capture ocr`); macOS adds no
  area to draw, selection on the image, clickable links, numbers and dates. **kept**, small.

## Phone continuity (over KDE Connect)

- Phone notifications in alpheus's bubbles, with a quick reply. **kept**.
- Shared clipboard between phone and PC. **kept**.
- Send to the phone (AirDrop-like): a file, a capture or a link in one gesture. **kept**.
- Phone and headset battery in the bar or the quick settings. **kept**.

## Acting faster

- **Text replacement**: snippets typed anywhere expand. **kept**.

## Dropped

- **Live activities in the bar** (a temporary chip for a running task: build, download, recording,
  with a notification at the end). Explained twice; the owner does not see a use for it.

## Traces in the owner's configuration

Scripts that patch around a gap, read in `nixos-config/home/scripts/`: `audio-switcher.sh`,
`dns-switch.sh`, `screen-off.sh`, `session-health.sh`, `layout-toggle.sh`, `monitor-toggle`,
`reset-internal-monitor`. Most are taken over or planned by the native Super+X menu; none hides an
everyday annoyance.

## Second round (2026-12-14)

The owner ticked again from the leads above: read aloud, dictation, actions on a launcher result,
smart audio. Phone continuity: nothing ticked, **dropped** for now. New leads, all **wanted**:

- **Symbol picker**: emoji, Unicode characters and Nerd Font glyphs searched in the launcher.
- **Automatic night light**: the screen warms at sunset and back in the morning, no script.
- **Automatic power saving**: on battery or under a threshold, the power-saver profile, a lower
  brightness, fewer animations; back on mains.
- **No sleep during a video**: full screen or media playing keeps the screen on and unlocked.
- **Automatic Shield**: an unknown or public Wi-Fi turns Shield on; a trusted one turns it off.
- **Wi-Fi QR code**: the current network's QR, to join a phone or a guest.
- **Captive portal**: a hotel or station Wi-Fi that wants a login page is detected and opened.

Offered and not ticked: translate the selection, a local LLM on the selection, images in the
clipboard history, an offline dictionary, hot corners, auto-hiding bar, workspace thumbnails,
quick look, query history, text replacement, automatic do-not-disturb, pause on lock, microphone
muted by default, per-device volume, a profile on display hotplug, lock when the phone leaves.

## The control center (2026-12-16)

- **Voice page and quick-panel parity in the control center**: a Voice tab (the reading speed kept
  across readings and restarts, the voice chosen among those the engine offers, a sample read, the
  pronunciation list opened in the editor, the choices in a state file since `bar.toml` is
  read-only), and every row of the quick panel reachable from Super+A (Shield, the battery's charge
  limit, airplane mode, keyboard backlight, night light, VPN, Wi-Fi and Bluetooth lists, timed
  do-not-disturb, the microphone). **wanted** (2026-12-16); spec
  `docs/history/superpowers/specs/2026-12-16-control-center-parity-design.md`.
