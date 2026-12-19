# Shared UX remedies and the order of passes

Step 3 of the UX passes (`docs/superpowers/specs/2026-12-19-ux-passes-design.md`), drawn from the
grid (`2026-12-19-ux-grid.md`) and the prior art (`2026-12-19-ux-prior-art.md`). Nothing here is
decided: the owner chooses which remedies to do before any code.

## The count

Verdicts per surface, owner (O) and newcomer (N), sorted by the newcomer's `missing`:

| Surface | O missing | O weak | N missing | N weak |
|---|---|---|---|---|
| The launcher | 0 | 9 | 9 | 11 |
| The bar and its popups | 0 | 11 | 6 | 18 |
| The configuration | 3 | 3 | 5 | 4 |
| The Tools menu and captures | 1 | 8 | 3 | 12 |
| Quick settings | 1 | 1 | 3 | 1 |
| Voice | 0 | 4 | 2 | 4 |
| Notifications and the OSD | 0 | 5 | 1 | 7 |
| Automatic behaviours and hooks | 0 | 2 | 1 | 3 |
| Clipboard history | 1 | 1 | 1 | 2 |
| The notepad | 0 | 2 | 0 | 4 |
| The network extras | 0 | 2 | 0 | 4 |
| The control center | 0 | 2 | 0 | 4 |
| Lock and prompts | 0 | 3 | 0 | 3 |
| The command line | 0 | 0 | 0 | 1 |

The owner's gaps are few: what he misses is mostly `weak` (secondary keys he half-remembers). The
newcomer's share three causes: **secondary actions are never named on screen** (prefixes, middle
click, wheel, `Ctrl+Enter`), **a feature that cannot run leaves no trace** where it would be
looked for (Tools rows hidden, a typo in `bar.toml` silently resetting the bar), and **only three
keys are given** in `docs/install.md`, so much is reachable but only the long way (`/` in the
launcher, Settings). The control center is the best surface (footer, help, palette; the Voice tab
already says what is missing) and the model for the rest.

## The remedies

### R1. A full set of recommended keys

What the user sees: `docs/install.md` and the README give one ready block per compositor with every
surface on a key, not three, chosen per compositor so they do not clash with its stock binds (stock
Sway uses `$mod+l` and `$mod+v`):

```
launcher  tools  quick  center  notes  clipboard  lock  windows (Alt+Tab)
Print screenshot · Shift+Print area · brightness keys + --osd brightness
```

Rows fixed: Tools menu, notepad, clipboard, captures, lock, window switcher, OSD brightness. Mostly
`weak` rows become `ok` (they are reachable today, the long way). Cost: `config` (docs only; alpheus
still sets no bind). Prior art: niri ships its binds. **Recommendation: do, first**: the cheapest.

### R2. The launcher's empty field says what it can do

What the user sees, on an empty query in All mode, the placeholder:

```
  apps · 2+2 maths · ? web · : symbols · " clipboard · $ shell · / tools · ~ files
```

Built from both tables that route prefixes, the fixed ones (`prefix.rs`: `?`, `:`, `"`, `$`) and the
configurable `[prefixes]` (`/`, `~`, `>`, `w `), so it cannot drift; a prefix that is off
(`search = ""`, clipboard off) is left out. Rows fixed: the prefixes, the calculator, `/` into Tools.
Cost: `static` (the field is already drawn). Prior art: KRunner's help, COSMIC's `?`.
**Recommendation: do.** The launcher is the surface with the most `missing`.

### R3. Every surface names all its keys

What the user sees: the launcher's footer always names what `Ctrl+⏎`, `⇧⏎`, `Del` and `Ctrl+R` do
on the selected row (today `Ctrl+⏎` shows only on clipboard and process rows, `Del` only in clipboard
and recall, `Ctrl+R` and `Alt+digit` never); the notepad's help row gains `ctrl+w`, `alt+1-9`; the
calendar gets `← → month`; the notifications panel `del remove`. Rows fixed: `Ctrl+Enter`, `Delete`,
`Ctrl+R`, `Shift+Enter`, notepad tabs, calendar, notification history. Cost: `static`. Prior art:
terminal programs' footers; alpheus's own Tools menu and control center already do it.
**Recommendation: do.**

### R4. Tooltips say what the clicks do

What the user sees, resting on the volume module:

```
Volume 40 %
left: quick panel · right: Sound tab · middle: mute · wheel: volume
```

The second line is built from the click table (`[bindings]` included, so a user's own binding shows);
the modules with no tooltip today (launcher, media, privacy, Shield, timer, power) get one. Rows
fixed: middle click, wheel, right click, the bare-glyph modules. Cost: `static` (the tooltip and its
hover timer exist). Prior art: the anti-example of waybar and i3status-rust, whose clicks live in the
manual. **Recommendation: do.**

### R5. A Tools row that cannot run says why instead of vanishing

What the user sees in the Tools menu, where today the row is hidden:

```
  Text from area (OCR)      needs tesseract       (dim)
  Read selection            set [voice] tts       (dim)
  Wallpaper                 set a folder          (dim)
  Clipboard                 off · Settings        (dim)
```

Enter on a dim row opens the place that turns it on (the Settings row, the Voice tab, or the docs
page). `"` alone in the launcher says `clipboard history is off`. Rows fixed: OCR, annotate, record,
read, dictate, wallpaper, clipboard. Cost: `static` (the probe already runs when the menu opens). Prior
art: desktop settings' greyed toggles; the Voice tab already does it. **Recommendation: do**, but it
reverses a settled rule ("each shown only when it can work", `tools-menu.md:18`): **the owner's call**.

### R6. A "what is off" page

What the user sees: a page in the control center (Home or Diag) listing every feature that is off or
cannot run, each with its first missing requirement and the Settings row or key that turns it on.
Settings already holds most opt-ins (`modules` with `keyboard`, `clipboard.enabled`,
`launcher.wallpaper.dir`, `osd.kinds`, `notifications.rules`); missing are `[failed] notify` (a plain
row to add) and the quick panel's two toggles, which are commands and so file-only by a settled rule
(`settings.md`). Rows fixed: "a feature that is off", failed notify. Cost: `static` (drawn on
demand from probes that exist). Prior art: a `doctor` page. **Recommendation: later**, after R5:
with dim rows in Tools, the page may not be needed. Add the `[failed] notify` row in the bar pass.

### R7. Errors are said on screen, once

What the user sees, after a typo in `bar.toml`:

```
alpheus — bar.toml ignored, defaults in use
line 12: unknown key `modles`
```

One notification naming the file and the first error, when the file is read: `bar.toml` at the
daemon's start, `launcher.toml` at the launcher's open (said in the box instead, as it is open);
the same for an `[actions]` program that could not start (btop absent). `config.toml` already shows
its warning on the control center's status line; `bar.toml` and `launcher.toml` only log it
(`startup.rs:136-143`). Rows fixed: `bar.toml`, `launcher.toml`, resources' `Monitor…`. Cost:
`static`: one message at an event, no watch, no timer. **Recommendation: do.** One typo silently
resetting the whole bar is the grid's worst Q4.

### R8. A welcome card once per version, and a keys page

What the user sees, at the first start of a new version: one notification, `alpheus 0.4.11 —
your keys and what is new`, opening a page that lists the keys of R1 (as bound on this machine where
the cheatsheet can read them) and the changelog's lines for this version. Also reachable any time from
Tools and the control center. Rows fixed: every N gap on Q1 at a lower level. Cost: `config` (a
one-line state file of the last version greeted, compared once at start; written at once, so it never
repeats). Prior art: Plasma Welcome and its every-boot bug, niri's overlay at start.
**Recommendation: later**, after R1 to R4: the most visible and the most likely to annoy; **the
owner's call** whether alpheus greets at all.

## Left to the surfaces, or left alone

- The Log out button hidden by default (quick settings): a per-compositor default, in the quick
  settings pass.
- `[[sources]]`, `[[tools.entry]]`, `[hooks]`, `[bindings]`: power-user features, documented;
  left alone beyond R6's page naming them.
- The Wi-Fi QR code without a letter: a row in the quick panel's Wi-Fi detail, in its pass.

## The proposed order of passes

1. **Keys (R1)**: docs only.
2. **Launcher (R2, R3)**: the surface with the most `missing`.
3. **Bar (R4, R3 for the calendar, the `[failed] notify` row)**.
4. **Errors on screen (R7)**.
5. **Tools rows that cannot run (R5)**, after the owner's call.
6. **Notepad, notifications, quick settings (R3 and their own remedies)**.
7. **What is off page (R6) and welcome card (R8)**, if still wanted.
8. **Journeys** (step 5 of the spec) over the result.

## The owner's choices (2026-12-19)

The list and the order of passes are approved as proposed. R5 is wanted: a Tools row that cannot run
shows dim with its reason, which replaces the rule "each shown only when it can work". R8 (the welcome
card) waits until after R1 to R4.

Pass 7, decided after R5: no "what is off" page (R6). Diag's session health, the Settings pages
(each row dim with what to add) and the dim Tools rows already answer it; what remained, the
`[failed] notify` switch, is in Settings › Notifications. No welcome card (R8): the Tools menu's
keybinding cheatsheet is the keys page, and the changelog says what is new; alpheus does not greet.
