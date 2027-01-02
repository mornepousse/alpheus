# Themes and bar styles

The colours everything alpheus draws takes, and the twenty-six styles the bar can have. This page says what
it does, how to use it, how to configure it, how it is built, which rules the tests enforce on it,
and what it costs. It describes the code as it is today.

## What it does

Colours come from a **theme**: one of fifteen compiled-in presets, or your wallpaper through
[matugen](https://github.com/InioX/matugen). Each preset has a dark variant and, but for Nord,
Dracula and Phosphor, a light one; a preset with no light variant stays dark in light mode. The bar,
its popups, the launcher and the control center change together.

A theme is 16 colours named by use (the roles are listed in
[`docs/configuration.md`](../configuration.md#roles)) plus **seven hues**: `red`, `orange`, `yellow`,
`green`, `cyan`, `blue` and `purple`. Each preset takes its roles and its hues from its own palette,
in darker shades in the light variants where the official colour is too pale to read (3:1 on the bar
at least): Nord's bar sits on `nord0` rather than `nord1`, so that its red stays readable.

The **mode** follows the desktop (the portal's `org.freedesktop.appearance` `color-scheme`, read by
the bar, which passes it on to the control center) or is fixed.

![The bar in Tokyo Night (dark), Catppuccin (light) and Gruvbox (dark), then the light theme's menu and calendar (sample data, zoomed ×2)](../images/themes.png)

### Module colours

`module_colors` in `theme.toml` decides how much of each module wears its hue (its values are in
[`docs/configuration.md`](../configuration.md#module_colors)). The mapping is fixed:

| Module | Hue |
| --- | --- |
| window title (its icon) | purple |
| media | purple |
| sound | blue |
| network | cyan |
| Bluetooth | purple |
| battery | green |
| CPU (its icon and figure) | orange |
| RAM | yellow |
| temperature | red |
| network rates (`net`) | cyan |
| disk | blue |
| GPU temperature | purple |
| the timer chip | yellow |

Workspaces, the clock, the tray icons, the notification bell (its count in the accent), the launcher
button and the separators keep their colours, and so do the three indicators the privacy module
draws, the Shield glyph (always green), the failed-units count (always the error colour) and the
power button (the bar's own text colour). **States win over the hue**: a low (`warn`) or critical
(`error`) battery, a hot temperature, a network with limited connectivity, a muted volume, an offline
or down module, an urgent workspace and a tray item that needs attention keep their state colours
whatever `module_colors` says. A charging battery is green at any level (its glyph shows it charges,
so it never warns); under `none` it keeps the accent.

### Bar styles

The bar has twenty-six styles, in three families (the Appearance tab lists them the same way).
`calm` is the default; `flat` is the bar as it was before it. `style` in `theme.toml` takes any of the names
below (they are also in [`docs/configuration.md`](../configuration.md#style)); the old name
`translucent` has been an unknown style since 0.4.6 (the bar falls back to `calm`). A style is always the same bar underneath (the same modules
and text, `calm` and `flat` recording no block); what changes is where its pixels sit, how the band is filled and what is drawn between
or around the groups. Nothing in a style is a literal colour: everything comes from the theme's
roles and hues.

*Every render below: catppuccin (dark), over a fictional wallpaper (sample data, real font, 3072 px
wide so that the text stays readable).*

**Plain**: a full-width bar on the screen's top edge, like `calm`.

![calm](../images/style-calm.png)

- `calm`: one line on `bar_bg`, no separator and no block. The spacing tells the zones apart (the
  left, the moving zone, the fixed block at the right edge; see [the bar](bar.md)): two blank cells
  inside a zone, three between zones. A 2 px accent underline marks the active workspace.

![flat](../images/style-flat.png)

- `flat`: one line on `bar_bg`, groups separated by a dim `·`.

![underline](../images/style-underline.png)

- `underline`: no separators and no grey fills; every group has a 2 px line in the hue of its first
  module (`accent` without one) with a faint glow of that hue rising from it, icons in their hue;
  the active workspace's line and text are `accent`; a 1 px border-colour line runs along the bottom.

![powerline](../images/style-powerline.png)

- `powerline`: full-height blocks in two alternating tones (`pill_bg`, then `raised`, counted from
  the workspaces, which are on `pill_bg`), joined by one-cell arrows pointing toward the centre
  (right on the left half, left on the right half), drawn as anti-aliased triangles in the colour
  of the block they come from, never a font glyph.

![powerline-round](../images/style-powerline-round.png)

- `powerline-round`: the same blocks, each filled with its hue and joined by half-ellipse caps
  (starship's round separator, drawn, not a glyph). A block with no hue (the launcher, the
  workspaces) takes the same two alternating tones as `powerline`, not the accent: with the accent
  the active workspace disappeared (`accent_container` equals `accent` in most presets) and two
  neighbours without a hue merged.

![scrim](../images/style-scrim.png)

- `scrim`: no border, no dot separators and no solid bar fill; a smooth vertical fade of `bar_bg`
  from `0.72 × opacity` at row 0 to transparent at the bottom edge, and a 2 px accent underline
  beneath the active workspace (no full-height `accent_container` block).

![veil](../images/style-veil.png)

- `veil`: no border, no dot separators and no shadow; a uniform translucent veil of `bar_bg` at
  half of `opacity` across the full width, with the same 2 px active-workspace underline as
  `scrim`.

**Band**: one rounded band, 6 px down and in from the top and the sides, 4 px of shadow below it
(`floating`'s placement). Every style of this family is `floating` plus one thing.

![floating](../images/style-floating.png)

- `floating`: the band alone, on `bar_bg`, with a light shadow.

![ghost](../images/style-ghost.png)

- `ghost`: no solid fill; a 1 px accent outline and a veil of `bar_bg` at half of `opacity` (0.4 by
  default, 0.5 at `opacity = 1.0`), no shadow, no blocks. It replaced `translucent`:
  a `translucent` bar therefore moved 6 px down and in, and lost its per-group blocks.

![gradient](../images/style-gradient.png)

- `gradient`: a 2 px outline running from `purple` through `blue` to `cyan`.

![stripe](../images/style-stripe.png)

- `stripe`: a 2 px accent line along the band's bottom edge, between the corners.

![halo](../images/style-halo.png)

- `halo`: a soft accent glow around the band (accent at alpha 0.4 falling linearly to 0 over the
  4 px between the band and the surface's edge). The surface is 2 px off the edges and the band
  sits 4 px inside it, so the band lands where `floating`'s does.

![fade](../images/style-fade.png)

- `fade`: the two ends tinted by `purple` (left) and `blue` (right), at alpha 0.2 fading to the bar
  colour over 35 % of the width.

![raised](../images/style-raised.png)

- `raised`: a 1 px light highlight along the top and a deeper shadow (6 px, not 4).

![capsules](../images/style-capsules.png)

- `capsules`: each group in a capsule, its hue at 18 % over `bar_bg` (`pill_bg` without a hue).

![rails](../images/style-rails.png)

- `rails`: a 2 px vertical line before each group, 55 % of the band's height, in its hue (`fg_dim`
  without one).

![wells](../images/style-wells.png)

- `wells`: the band on `pill_bg`, each group in a recessed well (`bar_bg` darkened by 35 %, its top
  2 px shaded to look inset).

![chips](../images/style-chips.png)

- `chips`: each group a rounded chip (radius 6) on `pill_bg`, its icon in a square of the group's
  hue (`accent` without one), HyprPanel style. An icon showing a state (warn, error) gets no square
  and keeps its colour. Only a group that starts with an icon glyph gets a square.

![dots](../images/style-dots.png)

- `dots`: a dot in the module's hue (0.4 × the band's height across) replaces the icon of every
  hued group; a state (warn, error) colours the dot; a group with no hue keeps its glyph.

![brackets](../images/style-brackets.png)

- `brackets`: each group between two 1 px rounded brackets in its hue (`fg_dim`), 65 % of the
  band's height.

![dividers](../images/style-dividers.png)

- `dividers`: a 1 px hairline in the border colour between adjacent groups; the group under the
  pointer is drawn as a `pill_bg` block. The bar repaints when the pointer enters or leaves a
  group, never per motion inside one.

**Split**: the bar is several pieces on one surface, the gaps between them transparent.

![islands](../images/style-islands.png)

- `islands`: each group in its own rounded `pill_bg` block with a 1 px border, 2 px in from the
  bar's top and bottom; the bar between the blocks is transparent. Full width, on the top edge.

![float-islands](../images/style-float-islands.png)

- `float-islands`: two floating bands, left half and right half, each with `floating`'s margin,
  radius and shadow; the wallpaper shows between them.

![wings](../images/style-wings.png)

- `wings`: two bands attached to the top corners of the screen, only the inner bottom corner
  rounded, nothing between them.

![tab](../images/style-tab.png)

- `tab`: one band hanging from the top edge, inset 48 px from both sides (none on an output under
  296 px wide, where the band spans it), only its bottom corners rounded, with shadow.

![notch](../images/style-notch.png)

- `notch`: the clock in a tab hanging from the top edge at the centre of the screen (two blank
  cells inside each end); the left half and the rest of the right half in two floating bands. The
  tab is drawn while the bar is wide enough to keep it clear of the bands on both sides; on a
  narrower one the clock falls back to its place in the order, and the existing drop order applies. Without the clock module, `notch` is
  two floating bands. The title is cut short before it reaches the tab.

#### Placement and clicks

- **Floating family** (the Band family, `float-islands` and `notch`'s side bands): the surface is
  6 px from the top and the sides, and windows start right under the band (the exclusive zone is
  the bar's own height; the compositor adds the margin). **`wings`, `tab`, `calm`, `flat` and the rest of
  Plain and `islands`** sit on the top edge and reserve the bar's height. `notch`'s surface starts
  at the top edge so the tab can reach it; it reserves 6 px plus the bar's height.
- **A shadow is never reserved**: it falls over the windows, as `floating`'s always did, and takes
  no click.
- **Input** is one rectangle: the bar's rows of the surface. A click in a gap between bands
  (`float-islands`, `wings`, `notch`, and between `islands` blocks) therefore reaches the bar and
  its zone under the pointer; under `notch`, the 6 px strip above the side bands takes clicks
  too, since the rectangle starts at the top edge. Under `halo`, the glow around the band takes no
  input at all, neither a click nor a hover.
- **`tab`'s inset** is 48 px a side; on an output narrower than 296 px (two insets plus 200 px) it
  is 0. A change of the output's size re-places the bar.
- **`opacity`** is read by `ghost`, `scrim` and `veil`; under any
  other style it is ignored, but an out-of-range value still logs its warning.

The groups are the workspaces, the window title, the status modules (sound, network, Bluetooth,
battery, the bell), the resources, the tray, the clock and the launcher button, and one block each
for media, the privacy indicators, the Shield glyph, the failed-units count, the timer chip and the
power button. A module that is absent makes no block. The text inside each block is the same in
every style.

`module_colors = "pills"` fills each block with the hue of its first module. Its text and icons take
whichever of the bar colour or the text colour reads better on that hue, and states still win (a low
battery stays `warn`). Pills apply to eight styles: `islands`, `float-islands`, `floating`,
`capsules` (the capsule takes the full hue), `wells` (so does the well), `brackets` (the inside of
the brackets), `powerline` (the block) and `chips`, where the chip stays `pill_bg` and its text takes
the hue. Under the others (`powerline-round`, already filled with hues, included) `pills` looks like
`full`, as under `flat`.

![pills](../images/style-pills.png)

## Using it

**Changing the colours or the shape.** Edit `theme.toml`, or use the Appearance tab of the control center,
which edits the same keys and has a `Module colours` row (None, Icons, Full, Pills) and a `Style`
row of three lines, Plain, Band and Split, each with a preview (the 26 names; `translucent` is no longer a name). The preview is drawn in terminal cells, so it is an approximation, not the
real pixels.

**A change applies at once.** The bar picks up a new `theme.toml`, `colors.toml` or
`colors-light.toml` by itself, with no restart: one inotify watch, and nothing wakes at rest. A new
style applies at once too; the floating family (the Band styles, `float-islands`, `notch`) moves the
bar 6 px down and in from the sides, and windows start right under it (6 px lower than under the
others), then their usual gaps.

**Clicks.** Clicks in the transparent gaps between blocks or bands (`islands`, `float-islands`,
`wings`, `notch`) still reach the bar. The shadows, and `halo`'s glow, let clicks through to the
window below.

**Blur.** alpheus never asks for blur. On Hyprland, a layer rule on the bar's namespace blurs what is
behind the `ghost` bar, and behind the bands and blocks of the other styles:

```
# hyprland.conf
layerrule = blur on, ignore_alpha 0, match:namespace alpheus-bar
```

**Known limits.**

- An empty `theme.toml` fixes the colour source: if `colors.toml` appears afterwards, it is not
  picked up until the file is edited or the daemon restarts.
- If `~/.config/alpheus` is itself a symlink (home-manager), the watch follows it to its target, so
  replacing the link is not seen until the bar restarts (the bar logs it once at start).
- In solarized dark, the hues and the secondary text stay under 3:1 on the `raised` fill.
- In the Appearance tab, each Enter that applies a theme shows its own toast, so several stack over the
  preview.

## Configuration

`theme.toml` in alpheus's configuration directory; every key of it is in
[`docs/configuration.md`](../configuration.md#themetoml), the fifteen presets in
[Presets](../configuration.md#presets), and the matugen template, its two configurations and the
commands in [Wallpaper colours](../configuration.md#wallpaper-colours-matugen).

The file is read live, and it is lenient: an unknown key, or a value of the wrong kind, is ignored
with one warning and the rest applies.

- With no `theme.toml`, or no `theme` key in it, alpheus uses `wallpaper` when
  `~/.config/alpheus/colors.toml` exists, and `catppuccin` otherwise.
- An unknown name falls back to `catppuccin`, with one line in the log.
- `theme = "wallpaper"` reads the colour files matugen writes, `colors.toml` for the dark mode and
  `colors-light.toml` for the light one.
- An `opacity` out of range is clamped with one log line, under any style, even one that does not
  use it (only `ghost` reads it); it can also be set from the Appearance tab (under `ghost`), which saves it apart (below).

```toml
# ~/.config/alpheus/theme.toml
theme = "nord"
mode = "dark"
style = "islands"      # one of the 26 names of "Bar styles" above
module_colors = "pills"
```

### Saved theme keys

The control center keeps some theme keys in the daemon's settings file, not in `theme.toml`
([settings.md](settings.md)): `opacity`, always, and `theme`, `mode`, `style` and `module_colors` when
`theme.toml` cannot be written (a read-only link into the Nix store: the Appearance tab checks it with
`access(2)` when it opens, and again when a write is refused). They are the `[theme]` table of
`$XDG_STATE_HOME/alpheus/settings.toml`.

- **Precedence**, key by key: the saved value, else `theme.toml`, else the default. A saved `mode`
  with `theme.toml`'s `theme` and `style` is fine.
- **One resolver** lays the saved values over `theme.toml` in every resolve, with the same words and
  clamping as the file: the daemon, the control center, the cards and the lock screen agree. The daemon
  re-resolves at once on a change (it is the file's only writer, so no watch is needed); a hand edit of
  `theme.toml` re-resolves with the saved values laid over it.
- **When `theme.toml` can be written**, Enter writes it as before and resets the keys it wrote that were
  also saved, so a stale saved value never masks the file. Without a daemon and with a saved key, the file
  is written and the status line says the saved value still applies until the bar runs.
- **Reset**: `r` on a row tagged `saved` removes the saved value and the file's, or the default, applies.

## How it is built

The colours are shared by the daemon and the control center, so they live in
`crates/core/alpheus-common/src/theme/`:

- `mod.rs`: the 16 roles and the 7 hues, read from a colour file holding the 16 roles (the 7 keys of earlier
  versions are refused since 0.4.6, as a file with roles missing). It is independent of any display: the
  control center converts them to ratatui colours, the daemon to pixels.
- `presets/mod.rs` (its palettes in `presets/classic.rs` and `presets/own.rs`): the compiled-in themes, each a dark half and (but for Nord, Dracula and Phosphor) a
  light half, taken from the official palettes, with the last six designed for alpheus rather than
  taken from a palette. Role choices follow Catppuccin's UI style guide and map the other families
  by analogy; where an official colour failed the contrast test, the nearest passing palette colour
  is used and the comment says so.
- `settings.rs`: `theme.toml` — which theme, which mode, how the modules take the hues, the per-role
  and per-hue overrides — the resolver that turns them and the wallpaper colour files into `Roles`,
  with one log line per fallback and never a fatal error, and the portal's `color-scheme` value.
- `contrast.rs`: WCAG 2 contrast (relative luminance and the ratio), which the presets' legibility
  test uses.
- `mode_file.rs`: the mode in effect as the daemon publishes it for the control center,
  `$XDG_RUNTIME_DIR/alpheus/mode` holding `dark` or `light`; the control center reads it in mode
  `auto`, so it needs no D-Bus of its own.

In the daemon:

- `watch/`: the hot reload. One inotify instance on the configuration directory, one descriptor on
  the event loop, no thread and no timer. A write, rename, creation or removal of `theme.toml`,
  `colors.toml` or `colors-light.toml` re-resolves the roles once per loop dispatch (the callback
  drains every queued record first), and every surface is repainted once, only when the roles
  changed. While the directory does not exist its parent is watched until it appears, and when it
  goes the watch falls back to the parent; with inotify unavailable, one line is logged and the theme
  files are read at startup only. Nothing here writes to the directory.
- `appearance.rs`: the desktop's light or dark preference. With `mode = "auto"` the portal's
  `color-scheme` is read once (a 2 s deadline, auto-start off) and then followed through one match
  rule narrowed to that key. It rides the one session-bus connection, shared with the tray and the media module: there is
  one connection. It also writes the mode file.
- `placement.rs`: where a bar's layer surface sits, per style. The floating family moves it 6 px
  off the output's top, left and right edges, makes the surface taller by its shadow (4 px, 6 under
  `raised`) and keeps input to the bar's rows; `halo` keeps 2 px of margin and 4 px of glow room
  inside the surface; `wings` and `tab` (inset 48 px, 0 under 296 px) keep the top edge; `notch`
  starts at the top edge; the other styles keep the usual placement.
- `BarStyle` (`alpheus-common/src/theme/settings/style/mod.rs`) maps a name to three internal parts, a shape
  (where the bands are), a surface (how the band is filled) and a decoration (what is drawn on or
  between the groups). Consumers match on a part, never on a name. The parts are not `theme.toml`
  keys: only the 26 names are.
- `paint/styles/blocks.rs`: the `islands` pass (each group a rounded `pill_bg` block with a 1 px border,
  inset 2 px from the bar's top and bottom), the `pills` fill and its text colour (`pills`'
  table), and the premultiplied pixel helpers the other passes share.
- `paint/styles/powerline.rs`, `roundcaps.rs`, `floating.rs`, `halo.rs`, `split.rs`, `surfaces.rs`,
  `decorations.rs`: the arrows, the round caps, the floating band and its shadow, the glow, the
  silhouettes of the split shapes, the band surfaces (ghost, gradient, stripe, fade, raised) and
  the decorations of the band styles (capsules, rails, wells, chips, dots, brackets, dividers).
  Nothing in them allocates per paint; the corner masks are cached and bounded.
- `layout/bar.rs`: the notch's centred clock (`lay_out_notch`).

## Rules it keeps

These are enforced by tests, so a change that breaks one fails the build.

- `every_preset_is_legible_in_both_modes` (`theme/tests/presets.rs`): in every preset and both modes (a
  dark-only preset is checked again as the light mode's fallback), text reaches 4.5:1 on the bar and
  on the popups, text on an accent reaches 4.5:1 on `accent_container`, and secondary text, the four
  state colours and the seven hues reach 3:1 on the bar.
- `fg_is_legible_on_raised_and_pill_bg`: `fg` reaches 3.5:1 on the `raised` and `pill_bg` fills, in
  every preset half.
- `the_new_presets_pass_the_extra_ratios`: the six newest presets keep secondary
  text and every module hue at 3:1 on `pill_bg`, and secondary text on `raised` too.
- `on_accent_is_legible_on_every_hue`: the text on an accent fill reads on every hue and on `warn`.
- `the_rail_and_its_tabs_keep_their_contrast_on_every_fill` (the control center's
  `ui/tests/contrast.rs`): where a hue or secondary text falls short on a fill, the control center
  draws that glyph or word in `fg` instead; the test checks every pair the rail and its tabs draw, in
  every preset and mode.
- `a_preset_is_a_few_hundred_bytes`: a `Roles` is 69 bytes and a `Preset` at most 160, so the fifteen
  presets stay read-only data.
- `the_theme_and_camera_watches_only_read` (`tests/guardrails.rs`): the files of `watch/` and `inotify.rs` never
  write, create or remove a file, and no other file of the daemon names inotify.
- **The styles** (`theme/settings/tests.rs`; in the bar, `layout/tests/bar.rs`, `layout/tests/placement.rs`,
  `layout/tests/spacing.rs`, `input/tests/pointer.rs`, `paint/tests/styles.rs`, `paint/tests/painter.rs`,
  `paint/tests/bar_shapes.rs`, `paint/tests/decorations.rs`): the tests walk `BarStyle::ALL`, so a new style is
  covered by them without a line of its own.
  - `every_style_is_read_and_calm_is_the_default`, `translucent_is_no_longer_a_name`,
    `the_translucent_alias_is_refused_like_any_unknown_style` and `an_unknown_style_lists_the_26_names`: the 26
    names, the old one refused, the warning.
  - `pills_applies_where_the_spec_says`: the eight styles that take pills, and no other.
  - `every_style_paints_a_tiny_bar_without_panic`, `every_style_paints_at_scale_two_inside_its_band`
    and `the_band_is_the_bar_under_every_placement`: every style, at every scale, stays inside its
    band.
  - `every_claimed_opaque_px_is_painted_opaque` and its split and notch variants: the opaque
    region claims no corner, gap or shadow, and the ghost's veil claims nothing.
  - `no_glyph_pixel_is_erased_by_the_band_surfaces`, `..._by_floating` and `..._by_underline`: no
    surface or decoration paints over a glyph.
  - `ghost_veil_follows_opacity` and `the_veil_alpha_is_half_the_opacity_clamped`: the veil.
  - `halo_band_sits_where_floating_does` and `halo_room_holds_only_glow`; `a_click_in_the_halo_glow_does_nothing`
    (`bar_pointer.rs`).
  - `raised_shadow_is_deeper_and_unreserved` (`placement.rs`) and the placement tests: a shadow is
    never in the exclusive zone.
  - `hueless_neighbours_stay_distinct_under_powerline_round` and
    `the_active_workspace_stands_out_under_powerline_round`.
  - `every_module_icon_becomes_a_dot`, `dots_allocate_nothing_per_paint`,
    `every_stroke_reads_on_light_presets` and `the_hovered_group_is_a_pill_block`.
  - `no_hover_repaint_under_other_styles` (`bar_pointer.rs`): only `dividers` repaints on a
    pointer enter or leave.
  - `notch_without_a_centred_clock_is_two_bands` and `notch_reaches_the_top_edge`.
  - `a_retired_translucent_reads_as_calm_and_the_tab_writes_a_real_style` (the control center).
- The headless tests run the real daemon on an isolated compositor:
  `writing_theme_toml_repaints_the_bar_in_the_new_bar_bg`,
  `a_module_colours_change_alone_repaints_the_bar`,
  `a_truncated_colour_file_keeps_the_colours_until_the_full_one`,
  `a_style_set_at_startup_is_painted`,
  `an_invalid_style_warns_once_and_falls_back_to_calm`,
  `an_empty_theme_toml_repaints_on_a_new_wallpaper`,
  `a_truncated_theme_toml_keeps_the_style_and_still_reads_a_new_wallpaper`,
  `mode_auto_follows_the_portal_without_the_tray`,
  `a_fixed_mode_without_the_tray_never_opens_the_session_bus`,
  `switching_to_auto_turns_the_bar_light_and_the_mode_file_follows`,
  `an_empty_theme_toml_follows_the_portal_and_the_mode_file_too` and
  `a_restyle_closes_the_media_popup_on_the_second_output_once` and, for the shapes
  (`tests/headless_session/bar_shapes.rs`),
  `halo_places_windows_and_the_calendar_like_floating`,
  `notch_reaches_the_top_and_reserves_its_rows`, `wings_reserve_the_bar_alone`,
  `float_islands_reserve_like_floating_and_a_gap_click_leaves_the_focus`,
  `tab_loses_its_inset_when_the_output_shrinks` and
  `switching_between_split_shapes_repaints_each_and_closes_the_popup`.

Measured in release, back to back with the version before it (the full tables are in
[measurements](../measurements.md); the tests that measure are named here).

- **The themes, linked in** (the presets, the resolver, the inotify watch and the portal following):
  +144–224 KB, a one-time cost; the binary grew from 5.11 to 5.18 MiB (+76 KiB stripped). The
  fifteen presets are about 1.9 KB of read-only data in all, so an unused one costs nothing more.
- **50 reloads** (3 outputs repainted each time): +0–444 KB (`theme_reloads_no_growth`: 0 KB in four
  of five runs, 444 KB in the first run after a build), and 0 loop wake-ups at rest after a reload.
- **The 23 styles, linked in** (17 more than the six before): within noise, slightly lower
  (`default_bar_at_start` −158…−146 KB, `startup_pss_per_source` `everything` −100…−80 KB); the
  stripped binaries grew by 52 KB (`alpheus-demon`, 8,561,592 to 8,614,840 bytes) and 8 KB
  (`alpheus`). `flat` pays only the style match.
- **Per style at start** (all modules, 3 outputs, `startup_pss_per_style`, flat 10.1–10.2 MB on the
  measuring machine): every other style +0…+314 KB over flat, each under the 512 KB bound. The
  smallest, `underline`, `powerline`, `islands` and `dots`, cost nothing measurable; the floating
  family, `float-islands`, `ghost`, `gradient`, `stripe`, `fade`, `capsules`, `rails`, `wells`
  and `dividers` +116…+126 KB (a taller buffer and more corner masks, created on first use);
  `powerline-round` +138…+142; `raised` +176…+190; `chips` +258…+264 and `halo` +276…+282 (extra
  shapes per module, a larger buffer); `notch` +292…+314.
- **69 style switches** (3 outputs, all 23 cycled three times; the floating family reconfigures
  every bar): +2…+22 KB (`style_switches_no_growth`, bound 768 KB).
- **At rest:** 0 whole-daemon and 0 loop-thread wake-ups in 5 s under each of the 23 styles
  (`at_rest_no_wakeups_under_each_style`, bound 4), and the theme watch adds none.
