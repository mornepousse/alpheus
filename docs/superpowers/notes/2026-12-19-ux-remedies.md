# Shared UX remedies and the order of passes

Step 3 of the UX passes (`docs/superpowers/specs/2026-12-19-ux-passes-design.md`), drawn from the
grid (`2026-12-19-ux-grid.md`) and the prior art (`2026-12-19-ux-prior-art.md`). Nothing here is
decided: the owner chooses which remedies to do before any code.

## The count

Verdicts per surface, owner (O) and newcomer (N), sorted by the newcomer's `missing`:

| Surface | O missing | O weak | N missing | N weak |
|---|---|---|---|---|
| The launcher | 0 | 10 | 10 | 11 |
| The bar and its popups | 1 | 11 | 8 | 17 |
| The Tools menu and captures | 2 | 7 | 6 | 9 |
| The configuration | 3 | 3 | 5 | 4 |
| The notepad | 2 | 2 | 4 | 3 |
| Notifications and the OSD | 0 | 8 | 4 | 8 |
| Voice | 2 | 3 | 4 | 3 |
| Quick settings | 1 | 1 | 3 | 1 |
| Clipboard history | 1 | 1 | 2 | 1 |
| Automatic behaviours and hooks | 0 | 2 | 1 | 3 |
| The network extras | 0 | 2 | 0 | 4 |
| Lock and prompts | 0 | 3 | 0 | 3 |
| The control center | 0 | 2 | 0 | 4 |
| The command line | 0 | 0 | 0 | 1 |

The owner's gaps are few: what he misses is mostly `weak` (secondary keys he half-remembers). The
newcomer's are many and share three causes: **only three keys are given** in `docs/install.md`,
**secondary actions are never named on screen** (middle click, wheel, `Ctrl+Enter`, prefixes), and
**a feature that is off leaves no trace**. The control center is the best surface (footer, help,
palette) and the model for the rest.

## The remedies

### R1. A full set of recommended keys

What the user sees: `docs/install.md` and the README give one ready block per compositor with every
surface on a key, not three.

```
SUPER+space launcher   SUPER+x tools      SUPER+s quick      SUPER+a center
SUPER+n notes          SUPER+v clipboard  SUPER+l lock       ALT+Tab windows
Print   screenshot     SHIFT+Print area   XF86MonBrightness* + --osd brightness
```

Rows fixed: Tools menu, notepad, clipboard, captures, lock, window switcher, OSD brightness (Tools,
launcher, notepad, clipboard, captures, lock, OSD surfaces). Cost: `config` (docs only; alpheus still
sets no bind). Prior art: niri's default config ships its binds. **Recommendation: do, first.** It is
the cheapest remedy and the one that fixes the most `missing`.

### R2. The launcher's empty field says what it can do

What the user sees, on an empty query in All mode, the placeholder:

```
  apps · 2+2 maths · ? web · : symbols · " clipboard · $ shell · / tools · ~ files
```

Built from the same table that routes the prefixes (`prefix.rs`), so it cannot drift; a prefix that
is off (`search = ""`, clipboard off) is left out. Rows fixed: the five prefixes, the calculator, `/`
into Tools (launcher, Tools surfaces). Cost: `static` (the field is already drawn). Prior art:
KRunner's help, COSMIC's `?`. **Recommendation: do.**

### R3. Every surface has a complete footer of keys

What the user sees: the launcher's footer always names what `Ctrl+⏎`, `⇧⏎` and `Del` do on the
selected row; the notepad gets a footer (`Ctrl+T New tab · Alt+1-9 Tab · Esc Save and close`); the
calendar (`← → Month`) and the notifications panel (`Del Remove`) too. Rows fixed: `Ctrl+Enter`,
`Delete`, `Ctrl+R`, `Shift+Enter`, notepad tabs and marks, calendar, notification history (launcher,
notepad, bar popups, notifications). Cost: `static`. Prior art: terminal programs' footers; alpheus's
own Tools menu and control center already do it. **Recommendation: do.**

### R4. Tooltips say what the clicks do

What the user sees, resting on the volume module:

```
Volume 40 %
left: quick panel · right: Sound tab · middle: mute · wheel: volume
```

The second line is built from the click table (`[bindings]` included, so a user's own binding shows);
the modules with no tooltip today (launcher, media, privacy, Shield, timer, power) get one. Rows
fixed: middle click, wheel, right click, the bare-glyph modules (bar, media, timer, privacy,
notifications' bell). Cost: `static` (the tooltip and its hover timer exist). Prior art: the anti-example
of waybar and i3status-rust, whose clicks live in the manual. **Recommendation: do.**

### R5. A feature that cannot run says why instead of vanishing

What the user sees in the Tools menu, where today the row is hidden:

```
  Text from area (OCR)      needs tesseract       (dim)
  Read selection            set [voice] tts       (dim)
  Wallpaper                 set [wallpaper] dir   (dim)
  Clipboard                 off · Settings        (dim)
```

Enter on a dim row opens the place that turns it on (the Settings tab, or the docs page). `"` alone
in the launcher says `clipboard history is off`. The Voice tab says what is missing when it opens.
Rows fixed: OCR, annotate, record, read, dictate, wallpaper, clipboard (Tools, voice, clipboard,
launcher). Cost: `static` (the probe already runs when the menu opens). Prior art: desktop settings'
greyed toggles. **Recommendation: do**, but it reverses a settled rule ("each shown only when it can
work", `tools-menu.md`): **the owner's call**.

### R6. A "what is off" page, and the missing toggles in Settings

What the user sees: a page in the control center (Home or Diag) listing every feature that is off or
cannot run, each with its first missing requirement and the key or row that turns it on; and Settings
rows for the opt-ins a newcomer cannot reach without a file: clipboard, wallpaper folder, keyboard
module, OSD kinds, `[failed] notify`, the quick panel's two toggles. Rows fixed: keyboard module,
failed notify, OSD kinds, quick toggles, clipboard, wallpaper, voice, "a feature that is off"
(bar, OSD, quick, clipboard, Tools, voice, configuration). Cost: `static` (drawn on demand from probes
that exist); each Settings row is `config`. Prior art: a `doctor` page. **Recommendation: do the
Settings rows; the page later**, after R5 shows whether it is still needed.

### R7. Errors are said on screen, once

What the user sees, after a typo in `bar.toml`:

```
alpheus — bar.toml ignored, defaults in use
line 12: unknown key `modles`          [Open the file]
```

One notification at the daemon's start (and at a reload) naming the file and the first error, for
`bar.toml` and `launcher.toml`; the same for an `[actions]` program that could not start (btop
absent). Rows fixed: `bar.toml`, `launcher.toml`, resources' `Monitor…`, hooks (configuration,
bar, hooks). Cost: `static`: one notification at an event, no watch, no timer. Prior art: none
needed; today the message goes to the log only (`startup.rs:136-143`). **Recommendation: do.** One typo
silently resetting the whole bar is the grid's worst Q4.

### R8. A welcome card once per version, and a keys page

What the user sees, at the first start of a new version: one notification, `alpheus 0.4.11 —
your keys and what is new`, opening a page that lists the keys of R1 (as bound on this machine where
the cheatsheet can read them) and the changelog's lines for this version. Also reachable any time from
Tools and the control center. Rows fixed: Tools menu, Keybindings cheatsheet, every N `missing` on
Q1 at a lower level (all surfaces). Cost: `config` (a one-line state file of the last version greeted,
compared once at start; written at once, so it never repeats). Prior art: Plasma Welcome and its
every-boot bug, niri's overlay at start. **Recommendation: later**, after R1 to R4: it is the most
visible and the one most likely to annoy; **the owner's call** whether alpheus greets at all.

## Left to the surfaces, or left alone

- The Log out button hidden by default (quick settings): a per-compositor default, in the quick
  settings pass.
- Timed do-not-disturb only from the CLI: choices on the quick row, in the notifications pass.
- `[[sources]]`, `[[tools.entry]]`, `[hooks]`, `[bindings]`: power-user features, documented;
  left alone beyond R6's page naming them.
- The Wi-Fi QR code without a letter: a row in the quick panel's Wi-Fi detail, in its pass.

## The proposed order of passes

1. **Keys (R1)**: docs only, an hour, fixes the most.
2. **Launcher (R2, R3)**: the surface with the most `missing`.
3. **Bar (R4, R3 for the calendar)**.
4. **Errors on screen (R7)**.
5. **What is off (R5, R6)**: Tools, voice, clipboard, wallpaper, Settings rows; needs the owner's
   call on R5 first.
6. **Notepad, notifications, quick settings (R3 and their own remedies)**.
7. **Welcome card (R8)**, if wanted.
8. **Journeys** (step 5 of the spec) over the result.
