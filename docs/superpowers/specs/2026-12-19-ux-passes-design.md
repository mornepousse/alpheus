# UX passes: finding and fixing what cannot be found

## Intent

alpheus has grown many features, and several are hard to find or badly introduced: a launcher
prefix that only shows a hint once typed, a `Ctrl+Enter` whose action changes with the row, a
cheatsheet buried in Super+X, settings menus new in Super+A, and every feature that is off by
default, which leaves no trace at all. The owner does not want to fix a few known cases; he wants
the question asked of **everything**, so that the gaps come out of a systematic look and not out
of memory.

Two readers judge each feature: the owner in daily use, and a newcomer who installs alpheus
without knowing the project (it is public).

## Goals

- Every user-facing feature is checked against the same four questions (below).
- The result is one wide grid to tick, kept in the repository, that says where each feature is
  weak and why.
- Remedies are chosen per surface, and the ones that serve several surfaces become one shared
  mechanism instead of one fix per surface.
- At the end, newcomer journeys are walked through as a final check.

## Non-goals

- No new feature: a pass makes an existing one findable, it does not add capabilities.
- No visual restyle (colours, shapes, spacing): the Super+X visual pass and the themes settle
  those. A pass only touches look when the look hides something.
- No rewrite of the documentation site.

## Anti-goals (failures even if it works)

- A resident tutorial, onboarding daemon or help that costs memory, a thread, a timer or a wake-up
  while unused. "A feature not enabled costs nothing" holds for help too.
- Hints that nag: shown again and again to someone who already knows, or that crowd the screen of
  a daily user.
- One ad-hoc remedy per surface where a shared one would do.

## The four questions

Asked of each feature, for both readers:

1. **Knowing it exists**: what shows it to you without reading the docs?
2. **Getting there**: how many ways in, and are they consistent with the rest of the shell?
3. **Understanding it once there**: does the screen say what can be done (keys, secondary actions)?
4. **When it is off or broken**: does it vanish silently, or does something say why?

Each cell is `ok`, `weak` or `missing`, with a one-line reason.

## Approaches

- **A. Grid first, then passes by surface** (chosen). The whole grid before any fix, after a
  short look at prior art; then one pass per surface. Everything is seen before anything is
  decided, so shared remedies emerge. Cost: the first step only produces a document.
- **B. Surface by surface directly**, auditing and fixing as we go. Faster first results, but each
  surface risks its own improvised remedy.
- **C. By journeys** ("first start", "join a Wi-Fi", "find a file"). Close to real use, but the
  features no journey crosses fall through, which is exactly the problem. Kept as the final check
  of A.

The owner picked A, with C's journeys as the final check.

## Steps

1. **Prior art.** How other shells and bars make features findable: which-key style key help,
   GNOME and COSMIC hints and first-run tips, hints in empty fields, cheatsheet overlays (ironbar,
   ashell, waybar, Hyprland, niri's hotkey overlay, DankMaterialShell, ...). Ideas only, no
   dependency. At most one research agent. Result: a short note in `docs/superpowers/notes/`.
2. **The grid.** `docs/superpowers/notes/2026-12-19-ux-grid.md`. One row per user-facing feature,
   from the feature pages (`docs/features/`) and the code, not from memory. Columns: feature,
   surface, entry points (keys, clicks, CLI, config), the four questions for each reader,
   off-by-default or not, a remedy idea. Rows grouped by surface.
3. **Shared remedies.** From the grid, the remedies that recur across surfaces, each with its cost
   in memory and wake-ups. Presented to the owner with a recommendation; he chooses.
4. **Passes by surface**, in an order proposed from the grid (most `missing` first), approved by
   the owner. Each pass follows the usual spec, plan, execution and review.
5. **Journeys** as the final check: a handful of newcomer journeys walked against the shell after
   the passes; whatever breaks goes back into the grid.

## Surfaces

The bar and its popups (tray, calendar, media, resources, timer, privacy, failed units, keyboard,
power menu), the launcher (modes, prefixes, calculator, window switcher, command sources, recent
files, symbols, clipboard), the notepad, quick settings, notifications and their history, the OSD,
the Tools menu (Super+X) and captures, the wallpaper, the lock screen, the three prompts (polkit,
keyring, pinentry), the control center (Super+A, its eight tabs and settings menus), voice, the
CLI (`alpheus-launch` flags, script verbs) and the configuration (`bar.toml` and the other files,
themes, `[auto]`, hooks, Shield, displays).

## Constraints

- Lightness first (`CONTRIBUTING.md`, `docs/ARCHITECTURE.md`): any remedy that lives in the daemon
  is measured (memory of the daemon and of the non-resident parts, wake-ups) against a base commit,
  as `docs/measurements.md` describes. Static hint text drawn when a surface opens is the cheap end;
  anything resident needs a written reason.
- Product-visible choices go to the owner with a recommendation; technical ones are the builder's.
- Everything in the repository in English; the conversation with the owner in French.
- Token cost: the grid is filled by the orchestrating session, not a swarm. Few agents, one final
  review per pass.

## Settled for the plan (session's calls, open to the owner's correction)

- **Granularity.** One row per feature page, plus a sub-row for each thing the intent names as
  easy to miss: each launcher mode and prefix, each secondary key (`Ctrl+Enter`, `Ctrl+K`, ...),
  each control-center tab and settings menu, each Tools menu category. Roughly 80 to 120 rows.
- **The newcomer's standard.** Shipped defaults only: alpheus's default configuration, the keys
  `docs/install.md` binds (`SUPER+space`, `SUPER+s`, `SUPER+a` today), the README. Nothing read beyond that. What the newcomer cannot
  reach under that standard is `missing` for them.
- **Question 4 covers** a feature off in the configuration, a missing external tool (OCR, voice
  engine, `playerctl`, ...), a missing compositor protocol, and a backend that fails. Evidence is
  read from the code; a headless render only where reading cannot tell.
- **Shipped only.** Features in `main`; the leads notes stay out of the grid.
- **Prior-art research** may use the web.
- **Where this plan stops.** The plan covers steps 1 to 3 and the proposed order of passes; no code
  changes until the owner has chosen the shared remedies. Each pass of step 4 then gets its own
  spec and plan, and step 5 its own short plan.

## Left to the builder

- The exact grid layout, if it stays one table per surface that can be ticked.
- How evidence for question 3 is gathered (reading the drawing code, headless renders kept under
  `docs/images/`), as long as fixtures stay anonymised.
- The wording of the journeys of step 5, proposed to the owner before walking them.
