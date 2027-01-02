# The calm default bar: design

Date: 2027-01-02. Status: design approved in conversation; look to be confirmed on renders before
any code is kept.

## Intent

alpheus's bar reads today like a classic Linux bar: every module laid out on its own, separators
between them, wide gaps, and the whole width used. The owner wants the **default** look, the one a
new install and the site show, to have its own character: modern, sober, readable at a glance.
The same amount of information stays on the bar; it is grouped instead of spread.

A second defect comes with it: icons move. When a headset connects, the tray gains an item or a
value grows a digit, the volume icon slides. The eye has to look for it again. What is always there
must always be in the same place.

## Goals

- One default look, calm and dense: no separators, tight gaps, three clear zones.
- The full window title stays (not the app name alone); it is the elastic part of the bar.
- A fixed block at the right edge that never moves, and a moving zone to its left that absorbs
  every module that comes and goes.
- Values in the fixed block keep a fixed width, so a digit more never slides an icon.
- One signal colour, for what needs attention (an alert, VPN, recording); the rest neutral.

## Non-goals

- No new style added to the 25 existing ones as the answer: this is the default.
- No change to a user's own `modules` list: a list written by hand keeps its order.
- No proportional font and no pixel placement outside the cell grid (approach C, rejected).

## Anti-goals (a failure even if it works)

- Anything "geek gamer": chamfered or angled shapes, live graphs, sparklines, animated gauges. The
  resource micro-bars of the last batch are not part of the default.
- Any cost at rest: no new thread, timer, poll or wake-up; lightness stays the rule.
- Losing information to gain space (the `compact` keys of the last batch drop the volume figure and
  the headset name; they stay opt-in, the default does not use them).

## Constraints

- The bar is drawn on a monospace cell grid (`alpheus-bar::layout`); every icon and space is one
  cell. The design stays on it.
- The title is already elastic: segments after it are right-aligned, so a segment appearing to the
  left of the fixed block only shortens the title.
- `modules` in `bar.toml` is the order, left to right; its default is the module table's order
  (`alpheus-bar/src/state/modules/table.rs`). Keyboard and custom are opt-in.
- Every theme and every style must still draw; the pixel and layout tests of `alpheus-bar` pin
  today's looks.

## Approaches

- **A. Tighten on the grid (chosen).** Remove the separators from the default style, tighten the
  gaps (one cell inside a group, three between groups), tighten inside multi-value modules
  (resources: one cell between figures instead of three), reorder the default modules into a
  moving zone and a fixed block, fix the width of the fixed block's values. Cheap, no risk to
  lightness, visible at once; the monospace feel stays.
- **B. Grid plus pixel placement for the right block.** Closer to the owner's mockups (half-cell
  gaps, thinner icons), but a real change to the painter, to measure. Kept as the next step only if
  A still reads as a terminal.
- **C. A proportional font and a new painter.** The nicest, but a rewrite with a risk to lightness
  and to every theme. Rejected.

The owner picked A, with throwaway renders first.

## The design

### Zones

```
[launcher] [1 2 3] [title, elastic…]     [clock]     [moving zone ←]   [fixed block]   ⏻
```

- **Left:** launcher, workspaces, the full window title (elastic, cut with `…`).
- **Centre:** the clock (the `[clock] center` of the last batch), as in the mockups. If the screen
  is too narrow, the usual order returns (already implemented).
- **Moving zone**, right of the title: the modules that come and go, ordered from the most
  short-lived (far left) to the most lasting (next to the fixed block): `tray · media · timer ·
  privacy (mic/camera) · custom · failed · peripheral batteries · Bluetooth · VPN · Shield`. When
  one appears, the title gives way; nothing to its right moves.
- **Fixed block**, at the right edge, always in this order: `resources · network · volume · laptop
  battery · notifications · quick · power`. A module of the fixed block never disappears while its
  source exists: a disconnected network shows its crossed icon instead of vanishing (today
  `NetState::Absent` hides it: to decide per state, see "Left to the builder"). Nothing inside a
  fixed-block module comes and goes either:
  - **Peripheral batteries leave the battery module** (owner's decision): the battery module of the
    fixed block draws the laptop battery only; the batteries of a mouse, a headset or a controller
    (today drawn by the same module, `peripherals = "always"`) are drawn in the moving zone, next
    to Bluetooth.
  - **The VPN badge leaves the network module** (owner's decision): network shows the link only
    (Wi-Fi, Ethernet, down); the VPN (today the ` 󰖂` / ` 󰖂 N` suffix of the network segment,
    `alpheus-bar/src/layout/segments/mod.rs`) becomes its own indicator in the moving zone, in the
    signal colour. The captive-portal ` !` suffix is a state of the link and stays in network, with
    its width reserved.
  - **The quick-settings button** (`quick`, in today's defaults) sits in the fixed block between
    notifications and power (builder's call, taken by the designer).

### Fixed widths

Each value of the fixed block reserves its widest form, padded after the value so the number stays
next to its icon (owner's decision on the renders; the `min_width` idea of i3bar/swaybar):
percentages three digits (`8%  ` … `100%`),
temperature three (`67°`), memory four (`8.0G`), the notification count two. The padding is blank
cells of the grid: no cost. It is a property of each segment's content, so it applies under
**every** style, not only the default one (designer's call: it fixes the moving icons for
everyone).

### Spacing and colour

- The default style loses its `·` separators (decoration `Clean`: the active workspace is
  underlined, not a filled block).
- The groups of this spacing are the **zones** (left, moving zone, fixed block), not today's
  per-module `GroupKind`s (designer's call): two cells between two modules of one zone, one cell
  between an icon and its value and between the figures of the resources module; the zones
  themselves are apart by the elastic title and the centred clock. The renders decide whether two
  cells read well; one cell is the fallback if the block still looks spread.
- One signal colour: neutral icons and text, by making `"none"` the default of `module_colors`
  (designer's call; a user who sets the key keeps their value),
  the theme's warn/error colour only for an alert (battery low, temperature hot, CPU/RAM over their
  threshold, VPN up, recording). The clock keeps its bold time and dim date.

### What changes for users

- A new install gets the calm look and the new default order.
- Someone with their own `modules` list keeps their order; they gain the fixed widths under any
  style, and the tighter spacing through the default style.
- The peripheral batteries and the VPN indicator are new modules of the moving zone in the default
  list. Nothing is inserted into a `modules` list, hand-written or saved (owner's decision): without
  `vpn`, `network` draws the VPN badge as before; without `peripherals`, `battery` draws the
  peripherals as before. Only a list that names them gets the split.
- Whether today's `flat` is redefined as the calm look or the calm look is a new default style name
  is left to the builder (below), with the owner's final word.

## Decided in conversation

- Default look, not an extra style; sober and readable; no chamfers, no live graphs.
- Keep the full window title.
- Approach A, lightness always.
- Fixed block at the right edge, moving zone to its left, fixed value widths, default order only.
- Peripheral batteries go to the moving zone, next to Bluetooth (not beside the volume, not hidden).
- The VPN leaves the network module for its own indicator in the moving zone.

## Designer's calls (for the owner to check)

- `quick` in the fixed block, between notifications and power.
- Fixed value widths under every style.
- `module_colors` defaults to `"none"`.
- Zones are the spacing groups: two cells between modules of a zone.

## Left to the builder

- Whether the calm look redefines `flat` or becomes a new default style; whatever keeps the style
  list from growing and the tests readable. Say which, for the owner to confirm.
- Which network states keep the module shown (crossed icon) versus hidden (no adapter at all).
- The exact padding rules per module, as long as no icon of the fixed block moves when a value
  changes within its range.
- Renders of the result (`alpheus-bar/src/paint/doc_renders.rs`, and the README / `docs/images`
  pictures of the default) for the owner to judge before merging.
