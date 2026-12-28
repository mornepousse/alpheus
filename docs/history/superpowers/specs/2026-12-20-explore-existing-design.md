# Exploring the existing: four axes before any fix

Owner's request, 2026-12-20, after v0.4.11: an exploratory pass over what alpheus already does, to
find where it can still improve. No new feature in view. The UX, coherence, cleaning and security
passes have each had their grid; four axes never had one.

## Intent

Find the weak points a person meets that no pass has looked at, with evidence, and hand the owner
a short list of remedies to choose from. The method is the UX passes' (`2026-12-19-ux-passes-design.md`):
a wide grid first, nothing fixed while it is filled, then a remedies note the owner picks from.

## The four axes, in this order

1. **Felt speed on a weak machine.** Time from a key to the surface on screen (Super+X Tools,
   Mod+Space launcher, Super+A control center, the OSD, the quick panel), the daemon's start to its
   first frame, a popup's first open against its second. Measured through the isolated headless
   harness, release builds; on the X230t (the reference potato) when it is reachable, on pc-simu
   otherwise, stated in each row.
2. **Recovery.** A source thread that panics, the compositor restarting, an output unplugged while a
   panel is open, the session bus going away and coming back, a full disk when a state file is
   written, a malformed state file. Existing headless tests first; reading the code where none tests.
3. **The cost of changing alpheus.** CI duration per job and step, tests that depend on the wall
   clock or on load (the minute tick bit three this week), files and functions at their ratchet
   ceilings, incremental build time of the daemon.
4. **Installing on someone else's machine.** The packages on a clean Debian 13, Ubuntu 24.04 and
   Fedora 42, `docs/install.md` followed to the letter, the defaults a stranger gets, what breaks
   without Nerd Fonts, without PipeWire, without NetworkManager.

## Grid format

One note per axis in `docs/superpowers/notes/2026-12-20-explore-<axis>.md`. One row per point:
what was checked, the evidence (a figure, a test name, a file and line, a command's output), a
verdict `ok`, `weak` or `broken`, and a remedy idea with its cost class (`static`, `config`,
`resident`, plus `ci` and `test` for axis 3). Figures carry the machine and the commit.

Then one remedies note, `2026-12-20-explore-remedies.md`: the weak and broken rows grouped into
remedies, each with its cost and what it would change for the owner, ordered by value.

## Non-goals and anti-goals

- No fix during the grid. A fix comes from the remedies note, on the owner's choice.
- Nothing on the owner's session, on the X230t's or pc-simu's running sessions: the harness only,
  own worktrees, own PIDs. Measurements on pc-simu under its exclusive lock.
- No new dependency, thread or timer proposed without its measured cost.
- No re-run of what the UX, coherence or security grids already cover.

## Left to the builder

Which scenarios each axis times or breaks, beyond the lists above; how to time a key to a frame in
the harness (a committed frame seen by the headless compositor is the end point).
