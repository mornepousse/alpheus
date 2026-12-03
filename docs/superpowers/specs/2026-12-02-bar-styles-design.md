# Bar styles: repair powerline and underline, add a family of new looks

Date: 2026-12-02. Status: approved by the owner.

Mockups (HTML, Catppuccin Mocha, sample data): `2026-12-02-bar-styles-mockups.html`, next to this
file. Each new style below names its mockup letter. The mockups are the reference for the look,
not for exact pixels: the real bar is a monospace cell grid drawn by the painter.

## Intent

Two of today's six styles look wrong. `powerline` paints every block the same grey, its arrows turn
round in the middle of the bar and their tips are clipped, so it reads as tabs, not powerline.
`underline` is incoherent: some groups get a coloured line, others a grey fill with no line, and the
dim `·` separators look like leftovers. `translucent` is near-identical to `islands` in a render.
The owner's favourite is `floating`.

The owner looked at twenty mockups (two passes) and wants all twenty as named styles. alpheus is a
shareable product; a wide choice of looks is a feature, provided that a style nobody picked costs
nothing.

## Goals

- `powerline` and `underline` keep their names and get the repaired looks (B and G).
- Eighteen more named styles (see the table), selectable by `style = "<name>"` in `theme.toml` and
  in the control center's Theme tab, live like today (one inotify watch, no restart).
- `translucent` becomes `ghost` (K); the old name still reads as `ghost`.
- `flat` stays the default; `flat`, `islands` and `floating` do not change.
- At rest, every style wakes nothing and starts no thread or timer; the per-style memory and
  wake-up tests cover every style.

## Non-goals

- Exposing the building blocks (shape, surface, decoration) as `theme.toml` keys. They stay
  internal; they may be exposed later without breaking a config.
- Animations of any kind.
- Blur: alpheus still never asks for it (the Hyprland layer rule in `themes.md` keeps working).
- New module positions in general (a `center` list in `bar.toml`): only `notch` moves the clock,
  see below.
- Pixel-exact reproduction of the mockups.

## Anti-goals

- A cost for the user who keeps `flat`: no new allocation, thread, timer, wake-up or measurable
  PSS at rest. Binary growth is measured and reported.
- A redraw per pointer motion (see `dividers`).
- Breaking an existing `theme.toml`: every old value of `style` keeps working.

## The styles

Names are the values of `style`. "Floating band" is today's `floating` surface: 6 px from the top
and sides, rounded, light shadow.

| Name | Mockup | Look |
|---|---|---|
| `flat` | — | unchanged (default) |
| `islands` | — | unchanged |
| `floating` | — | unchanged |
| `powerline` | B | full-height blocks in two alternating tones (`pill_bg` and one step darker), icons in their hue, arrows pointing toward the centre on both sides (left part `▶`, right part `◀`), each arrow drawn into the next block with no gap and no clipped tip |
| `powerline-round` | D | the same blocks filled with their hue, dark text, joined by half-circle caps overlapping the next block (starship style) |
| `underline` | G | flat bar, no `·` separators, no grey fills; every group underlined (2 px) in the hue of its first module, with a faint gradient of that hue rising from the line; icons in their hue; the active workspace marked as today |
| `float-islands` | H | two floating bands, left part and right part, each with the floating margin, radius and shadow; the wallpaper shows between them |
| `tab` | I | one band attached to the top edge, inset from both sides, only its bottom corners rounded, with shadow |
| `wings` | J | two bands attached to the top corners of the screen (left part, right part), inner bottom corner rounded; nothing drawn between them |
| `ghost` | K | the floating band with no solid fill: a thin outline in the accent and a light veil at `opacity`; replaces `translucent` |
| `capsules` | L | the floating band; each group in a capsule tinted with its hue at low strength |
| `rails` | M | the floating band; a thin vertical line in its hue before each group |
| `gradient` | N | the floating band with a 2 px outline running from `purple` through `blue` to `cyan` |
| `notch` | O | the clock in a tab hanging from the top edge at the centre of the screen; the left part and the rest of the right part in two floating bands |
| `stripe` | P | the floating band with a 2 px accent line along its bottom edge |
| `wells` | Q | the floating band one step lighter; each group in a darker recessed well (inner shadow) |
| `chips` | R | the floating band; each group a rounded chip on `pill_bg` whose icon sits in a square of its hue (HyprPanel style) |
| `halo` | S | the floating band with a soft accent glow around it |
| `dots` | T | the floating band; a small dot in the module's hue replaces the icon |
| `brackets` | U | the floating band; each group between two rounded brackets in its hue |
| `fade` | V | the floating band, its two ends tinted by `purple` (left) and `blue` (right) fading to the bar colour toward the centre |
| `raised` | W | the floating band with a light top highlight and a deeper shadow |
| `dividers` | X | the floating band; a hairline between groups; the group under the pointer gets `pill_bg` |
| `translucent` | — | read as `ghost`; never written by the Theme tab |

Hues come from the theme's seven hues and the module mapping of `themes.md`; states still win over
hues (a low battery stays `warn`) in every style, as today. All colours are theme roles or hues: no
style carries a literal colour.

### Behaviour that differs from a plain band

- **Clicks between bands** (`float-islands`, `wings`, `notch`): the gap is transparent, and clicks
  in it still reach the bar, as under `islands` today (its input region is the whole surface). The
  exclusive zone reserves that strip anyway, so no window sits under a gap. *(Agent's call: one
  input rectangle, no multi-rectangle region.)*
- **Exclusive zone**: shapes that sit 6 px down (`float-islands`, `notch`'s side bands and the
  floating-band family) reserve what `floating` reserves; shapes attached to the top edge (`tab`,
  `wings`, `powerline*`, `underline`) reserve the bar height, like `flat`. A shadow is never
  reserved: it falls over the windows, as `floating`'s does today. *(Agent's call.)*
- **`notch`**: the clock leaves its place in the module order and is drawn centred on the output;
  if the bar is too narrow for the notch plus both parts, the clock falls back to its place in the
  order (the existing drop order then applies). A bar without the clock module draws `notch` as two
  floating bands. *(Builder's call on the exact threshold, in cells.)*
- **`dividers` hover**: the highlight changes only on entering or leaving a group, through the
  pointer enter/motion handling the tooltips already use; a redraw per group change, none per
  motion inside a group. Measured like the other styles.
- **`ghost` has no blocks**: one band, as in mockup K, with `floating`'s spacing and placement.
  A `translucent` user's bar therefore moves 6 px down and in and loses its per-group blocks
  (accepted with the rename). Its opaque region is empty (the veil is translucent).
- **`ghost` opacity**: `opacity` (0.3 to 1.0, clamped with one log line) sets the veil, as it set
  `translucent`'s bar; the outline stays opaque.
- **`module_colors = "pills"`**: applies to every style that draws a block per group (`islands`,
  `float-islands`, `capsules`, `wells`, `chips`'s text part, `brackets`'s inside, `powerline`);
  under the others it looks like `full`, as under `flat` today. `powerline-round` is
  already filled with hues. *(Builder's call per style where this list is unclear; each choice goes
  in `themes.md`.)*

### The Theme tab

The `Style` row lists the 23 names (not `translucent`), grouped by family in this order: plain
(`flat`, `underline`, `powerline`, `powerline-round`), floating band (`floating`, `ghost`,
`gradient`, `stripe`, `halo`, `fade`, `raised`, `capsules`, `rails`, `wells`, `chips`, `dots`,
`brackets`, `dividers`), split shapes (`islands`, `float-islands`, `wings`, `tab`, `notch`). The
six existing styles keep their terminal-cell preview. A new style's preview is built from its
building blocks (shape, then decoration in cells), not written by hand per style; where cells
cannot show a surface (halo, fade, raised, gradient), the preview shows the floating band and the
style's name says the rest. *(Agent's call.)* The row's layout for 23 entries
(scrolling list, wrapped rows, or a sub-list) is the builder's call, consistent with the tab's other
long rows.

## Approaches considered

1. **One hand-written painter path per style.** Simple to read one at a time; twenty paths repeat
   the same placement, outline and shadow code. Rejected.
2. **Three public axes in `theme.toml` (`shape`, `surface`, `decoration`).** Every combination
   becomes possible, including ugly or absurd ones the project would then have to support. Rejected
   for now (non-goal).
3. **Named styles over internal building blocks (chosen).** Each style is a fixed combination of a
   shape (where the bands are: full width, floating band, two floating bands, top tab, wings,
   notch), a surface (solid, ghost, gradient outline, stripe, halo, fade, raised) and a decoration
   (none, blocks, arrows, round caps, underline, capsules, rails, wells, chips, dots, brackets,
   dividers). Each block is drawn once; `BarStyle` maps a name to its triple. The owner picked the
   named styles; the internal split is the agent's technical choice.

## Constraints

- Every existing style test and per-style measurement (`at_rest_no_wakeups_under_each_style`,
  `startup_pss_per_style`, the painter's `shape_tests.rs`, the opaque-region tests in
  `background.rs`, `placement.rs`) extends to every new style: a table over `BarStyle::ALL`, not a
  test per style written by hand.
- The opaque region and the input region stay exact per style (no claiming of transparent gaps or
  shadows), as `background::opaque_rects` and `placement::input_rect` do today.
- Layer-shell only: one surface per output, as today. A shape with two or three bands is drawn on
  that one surface with transparent gaps, not as several surfaces. *(If the builder finds a shape
  needs more, stop and ask.)*
- The cell grid stays the layout unit; curves, outlines, gradients and shadows are pixel passes
  around it, like `floating.rs` and `powerline.rs` today.
- English in the repository; renders for `docs/images/`: one per style in `themes.md`
  (anonymised sample data, as for the six today); the README shows a selection of about six, one
  per family plus the default. *(Agent's call.)*
- Measure binary size and PSS per style against the base commit (`docs/measurements.md`), daemon
  and control center.

## Prior art (to do at the start of the plan)

A short study with Craft Anything, one agent: how waybar themes, ironbar, HyprPanel and
oh-my-posh/starship draw powerline separators (glyph versus drawn shape), chips and split bars, and
how bars that offer many styles expose them. Ideas and signal lists only, no dependency.

## Decided by the owner

- All twenty mockups become named styles (2026-12-02).
- `powerline` → B, `underline` → G, `translucent` → K (`ghost`), keeping the old names working.
- `flat` stays the default; the Theme tab groups the styles by family.

## Settled by the agent after the builder check

Gap clicks reach the bar; shadows are never reserved; `ghost` has no blocks; new previews come from
the building blocks; the README shows a selection. Each is marked *(Agent's call)* above.

## Left to the builder

- Exact sizes (outline width, glow radius, stripe thickness, notch padding) within the mockups'
  spirit; each recorded in `themes.md`.
- The internal module layout of shapes, surfaces and decorations.
- Lot order. Suggested: repair `powerline` and `underline` (and `ghost`) first; then the
  floating-band family (surfaces and decorations, no placement change); then the split shapes
  (`float-islands`, `wings`, `tab`, `notch`), which touch placement, input and exclusive zones.
