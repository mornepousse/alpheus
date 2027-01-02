# The calm default bar: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repository, AGENTS.md overrides the per-task loop: one implementer takes 2 to 3 tasks, one reviewer reviews the batch.

**Goal:** a sober default bar whose fixed block at the right edge never moves: a new default
style `calm`, two new modules (`vpn`, `peripherals`) that take the coming-and-going parts out of
`network` and `battery`, a default order in zones, and fixed value widths.

**Architecture:** all on the existing cell grid. Core gains one style and one default; the config
gains two module ids, a new default order and the insertion of the new ids into hand-written
lists; `alpheus-bar` splits two segments, pads values, and spaces the calm style by zone.

**Tech Stack:** Rust workspace (`alpheus-common`, `alpheus-config`, `alpheus-bar`,
`alpheus-center`, `alpheus-daemon` tests).

**Spec:** `docs/superpowers/specs/2027-01-02-calm-default-bar-design.md` (read it first).

## Global Constraints

- No new dependency, thread, timer, poll or wake-up (AGENTS.md "Lightness first").
- No live graph, gauge or chamfer in the default; the `compact` keys and the micro-bars stay opt-in and unused by default.
- The full window title stays, elastic.
- A hand-written `modules` list keeps its order.
- English everywhere in the repository; one logical change per commit; tests first, proved to bite.
- Every existing style still draws; a test changed because behaviour changed on purpose changes in the same commit, with the reason in the message.

## Decisions this plan takes (the spec left them to the builder)

- **A new style `calm`**, the new default (`#[default]`), placed **first** in `BarStyle::ALL`
  (so the control center's walk from `flat` to `islands` keeps its 20 steps). `flat` is
  unchanged: whoever names it keeps today's look. The style list grows to 26.
- **`[clock] center` defaults to `true`.**
- **`module_colors` defaults to `"none"`.**
- **Hand-written lists:** at load, a list naming `network` but not `vpn` gets `vpn` right after
  `network`; a list naming `battery` but not `peripherals` gets `peripherals` right after
  `battery`. Nothing is lost on upgrade; `[battery] peripherals = "never"` still hides them.
- **Network states:** `NetState::Absent` (no network manager at all) still hides the module;
  `Offline` keeps its icon (already so). No change.
- **Counts above 99** (notifications) grow past the two reserved cells: rare, not worth a `99+`.

## Review Focus

1. A headset, a VPN, a tray item or a timer appearing: the volume icon's column does not change (Task 4's `the_fixed_block_never_moves`).
2. A value crossing a digit (`9%`→`10%`→`100%`, `3`→`12` unread, `99°`→`100°`): no icon of the fixed block moves (Task 3, Task 4).
3. An old `bar.toml` with `modules = [..., "network", ..., "battery", ...]`: VPN and peripheral batteries still show (Task 2).
4. Two VPNs up: the moving-zone indicator shows `󰖂 2`, network shows the link only (Task 3).
5. A narrow screen: the new modules leave in `REMOVAL` order, no panic at any width (Task 4).

---

### Task 1: the `calm` style and the neutral default colours (core)

**Files:**
- Modify: `crates/core/alpheus-common/src/theme/settings/style/mod.rs` (variant, `ALL`, `name`, `parts`, `#[default]`)
- Modify: `crates/core/alpheus-common/src/theme/settings/module_colors.rs` (`#[default]` on `None`)
- Test: `crates/core/alpheus-common/src/theme/settings/tests.rs`
- Follow-ups the compiler or tests name: `crates/control/alpheus-center` (style count, rail, previews, snapshots), `crates/shell/alpheus-bar` style matches.

**Interfaces:**
- Produces: `BarStyle::Calm`, `BarStyle::Calm.name() == "calm"`, `BarStyle::Calm.parts() == (HeightKind::Full, Surface::Solid, Decoration::Clean)` (use the real type names of `parts`), `BarStyle::default() == BarStyle::Calm`, `BarStyle::ALL[0] == BarStyle::Calm`, `ModuleColors::default() == ModuleColors::None`.

- [ ] **Step 1: Write the failing tests** in `settings/tests.rs`:
  - rename `every_style_is_read_and_flat_is_the_default` to `every_style_is_read_and_calm_is_the_default`: `assert_eq!((BarStyle::default(), parse_settings("").0.style), (BarStyle::Calm, BarStyle::Calm));`, `assert_eq!(names.len(), 26);`, and `style = "calm"` round-trips.
  - `calm_is_flat_without_separators`: `assert_eq!(BarStyle::Calm.parts().decoration, Decoration::Clean); assert_eq!(BarStyle::Calm.parts().surface, Surface::Solid); assert!(!BarStyle::Calm.uses_opacity());`
  - `module_colors_default_to_none`: `assert_eq!(load_settings(&TempDir::new("mc-default")).0.module_colors, ModuleColors::None);` (replace the old `Icons` default assertion in the existing module-colours test).
- [ ] **Step 2:** `nix develop -c cargo test -q -j 8 -p alpheus-common` → the three fail.
- [ ] **Step 3: Implement** the variant and the two defaults.
- [ ] **Step 4:** `nix develop -c cargo test -q -j 8 -p alpheus-common -p alpheus-center -p alpheus-bar` → pass; update the center's and the bar's tests that pinned `Flat`/`Icons` as defaults or 25 styles (a test that relied on the default now names `Flat`/`Icons` explicitly when it is about them; snapshots re-accepted only after reading the diff).
- [ ] **Step 5: Commit** `feat(theme): a calm default style and neutral module colours`.

### Task 2: two module ids, the default order, and old lists (config)

**Files:**
- Modify: `crates/shell/alpheus-config/src/bar/module_id.rs` (`Vpn`, `Peripherals`, `ALL`, `name`, `defaults`, `bindable`)
- Modify: `crates/shell/alpheus-config/src/bar/bar_config.rs` (insertion after parsing `modules`)
- Modify: `crates/shell/alpheus-config/src/modules/clock_config.rs` (`center: true`)
- Test: `crates/shell/alpheus-config/src/bar/tests/` (the module-id and bar-config tests), `crates/shell/alpheus-daemon/tests/config_errors.rs`

**Interfaces:**
- Produces: `ModuleId::Vpn` (`"vpn"`, placed in `ALL` right after `Network`), `ModuleId::Peripherals` (`"peripherals"`, right after `Battery`), both bindable. `ModuleId::defaults()` returns exactly:
  `Launcher, Workspaces, Window, Clock, Tray, Media, Timer, Privacy, Failed, Peripherals, Bluetooth, Vpn, Shield, Resources, Network, Volume, Battery, Notifications, Osd, Quick, Displays, Power`.
- Produces: `fn with_split_modules(modules: Vec<ModuleId>) -> Vec<ModuleId>` in `bar_config.rs` (pure), applied to a hand-written list at load.

- [ ] **Step 1: Write the failing tests:**
  - `the_default_order_is_left_then_moving_zone_then_fixed_block`: `assert_eq!(ModuleId::defaults(), vec![/* the list above */]);`
  - `an_old_list_gains_vpn_and_peripherals_after_their_parents`: `assert_eq!(with_split_modules(vec![Window, Network, Battery, Clock]), vec![Window, Network, Vpn, Battery, Peripherals, Clock]);`
  - `a_list_naming_them_is_left_alone`: `assert_eq!(with_split_modules(vec![Vpn, Network, Peripherals]), vec![Vpn, Network, Peripherals]);` and `with_split_modules(vec![Clock]) == vec![Clock]`.
  - `the_clock_is_centred_by_default`: `assert!(ClockConfig::default().center);`
  - in `config_errors.rs`, the unknown-module line now lists `` `vpn` `` after `` `network` `` and `` `peripherals` `` after `` `battery` ``.
- [ ] **Step 2:** `nix develop -c cargo test -q -j 8 -p alpheus-config` → fail.
- [ ] **Step 3: Implement.** `defaults()` becomes the explicit list; `ALL` keeps the table's order (Task 3 adds the rows at the same indices).
- [ ] **Step 4:** `nix develop -c cargo test -q -j 8 -p alpheus-config` then `nix develop -c cargo test -q -j 8 -p alpheus-daemon --test config_errors` → pass (the daemon may not build until Task 3 adds the rows: run it at the end of Task 3 then).
- [ ] **Step 5: Commit** `feat(config): vpn and peripherals modules and the calm default order`.

### Task 3: split network and battery, pad the fixed block (bar segments)

**Files:**
- Modify: `crates/shell/alpheus-bar/src/layout/segments/mod.rs` (`network` without the VPN pieces; new `vpn`; padded volume, notifications, network portal)
- Modify: `crates/shell/alpheus-bar/src/layout/battery.rs` (`chip` laptop only; new `peripherals`; tooltip unchanged)
- Modify: `crates/shell/alpheus-bar/src/layout/segments/resources.rs` (padded figures, one cell between them)
- Modify: `crates/shell/alpheus-bar/src/state/modules/table.rs` (rows for `Vpn` and `Peripherals` at their `ALL` indices)
- Test: `crates/shell/alpheus-bar/src/layout/tests/segments.rs`, `battery.rs`, `resources.rs`

**Interfaces:**
- Consumes: `ModuleId::Vpn`, `ModuleId::Peripherals` (Task 2).
- Produces: `pub(crate) fn vpn(feed: &Feed<NetState>) -> Option<Segment>` (None unless `Online` with `vpns > 0`; `󰖂` or `󰖂 N`, `Style::ACCENT`); `pub(crate) fn peripherals(feed: &Feed<PowerState>, config: &BatteryConfig, mc: ModuleColors) -> Option<Segment>` (today's peripheral loop, same rules). Rows: `Vpn` → `needs: Needs::NETWORK`, `popup: Quick`, `popup_needs_quick: true`, `tooltip: Some(tooltips::network)`, `GroupKind::Status`; `Peripherals` → `needs: Needs::BATTERY`, `popup: Quick`, `tab: Some("power")`, `tooltip: Some(battery::tooltip)`, hue green, `GroupKind::Status`.
- Produces: fixed widths: percentages `{:>3}%`, temperature `{:>3}°`, memory `{:>4}` (e.g. `8.0G`), notification count `{:>2}`, network portal mark reserved (`icon + " !"` vs `icon + "  "`).

- [ ] **Step 1: Write the failing tests:**
  - `network_draws_the_link_only`: with `vpns: 2`, `draw(&network(..)).0 == "\u{…}"` (the Wi-Fi glyph only, no `󰖂`).
  - `the_vpn_indicator_counts_and_signals`: `vpn` with `vpns: 0` → `None`; `1` → `"󰖂"`, styles all accent; `2` → `"󰖂 2"`.
  - `the_battery_chip_is_the_laptop_only` and `peripherals_follow_their_settings` (move today's peripheral assertions from the chip to `peripherals`; a desktop with peripherals only: chip `None`, peripherals `Some`).
  - `fixed_block_values_keep_their_width`: volume at 8, 64, 100 → equal `text_width`; battery at 9, 100 → equal; resources with cpu 8 and 100, temp 67 and 100 → equal; notifications 3 and 12 → equal; network full reach vs portal → equal.
- [ ] **Step 2:** `nix develop -c cargo test -q -j 8 -p alpheus-bar` → fail.
- [ ] **Step 3: Implement**, then the rows.
- [ ] **Step 4:** `nix develop -c cargo test -q -j 8 -p alpheus-bar -p alpheus-config` and `nix develop -c cargo test -q -j 8 -p alpheus-daemon --lib --test 'guardrails*' --test config_errors` → pass (update the layout snapshots whose only change is the padding, after reading them).
- [ ] **Step 5: Commit** `feat(bar): the VPN and the peripherals leave network and battery; fixed widths`.

### Task 4: zone spacing and the never-moving block (bar layout)

**Files:**
- Modify: `crates/shell/alpheus-bar/src/layout/spacing.rs` (`Spacing::Zones`, `fn zone(m: ModuleId) -> Zone`, the joints)
- Modify: `crates/shell/alpheus-bar/src/layout/bar.rs` (`REMOVAL` gains `Peripherals` after `Tray` and `Vpn` after `Bluetooth`)
- Test: `crates/shell/alpheus-bar/src/layout/tests/spacing.rs`, `tests/bar.rs`

**Interfaces:**
- Produces: `enum Zone { Left, Clock, Moving, Fixed }` with `zone()`: Left = launcher, workspaces, window, keyboard; Clock = clock; Moving = tray, media, timer, privacy, custom, failed, peripherals, bluetooth, vpn, shield; Fixed = resources, network, volume, battery, notifications, quick, power (osd and displays draw nothing). `spacing(BarStyle::Calm) == Spacing::Zones`; other styles unchanged. Joints under `Zones`: `2` cells between two segments of one zone, `3` between zones (the centred clock and the elastic title already separate the rest).

- [ ] **Step 1: Write the failing tests:**
  - `calm_spaces_by_zone`: under `Calm`, the grid text of volume then battery has exactly two blank cells between them; media then bluetooth two; bluetooth then resources three.
  - `the_fixed_block_never_moves`: build a `Bar` with the default config and `Calm`, output width 1024 px at the test font; record the column of the volume glyph; then apply in turn a Bluetooth device, a VPN (`vpns: 1`), a peripheral battery, a tray item, a running timer, volume 8→100, unread 3→12; after each, `assert_eq!(column_of_volume_glyph, first)`.
  - `narrow_screens_drop_the_new_modules_in_order`: from wide to narrow, `Peripherals` goes right after `Tray`, `Vpn` right after `Bluetooth`; `extreme_sizes_without_panic` still passes with both new modules present.
- [ ] **Step 2:** `nix develop -c cargo test -q -j 8 -p alpheus-bar` → fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** `nix develop -c cargo test -q -j 8 -p alpheus-bar -p alpheus-center -p alpheus-arch` → pass.
- [ ] **Step 5: Commit** `feat(bar): the calm style spaces by zone and keeps the fixed block still`.

### Task 5: renders and docs

**Files:**
- Modify: `crates/shell/alpheus-bar/src/paint/doc_renders.rs` (sample bar with volume, Bluetooth, peripherals, VPN; `style-calm.png`)
- Regenerate: `docs/images/style-*.png` (every style changed width by the padding), `docs/images/bar.png` if it is drawn from the same sample
- Modify: `docs/features/themes.md`, `docs/features/bar.md`, `docs/features/battery.md`, `docs/features/network.md` (or the page that documents the VPN badge), `docs/configuration.md` (`modules` default, `vpn`, `peripherals`, `center`, `module_colors` defaults), `docs/decisions.md` (one entry: the calm default, zones, fixed widths, the owner's two decisions), `CHANGELOG.md` (`## Unreleased` → `### Changed`: the default look and order; how old lists gain the two modules), `README.md` pictures.

- [ ] **Step 1:** `ALPHEUS_RENDER_DIR=<abs scratch dir> nix develop -c cargo test -q -j 8 -p alpheus-bar --lib render_every_style_for_the_docs -- --ignored`; look at `style-calm.png` and two other styles; copy into `docs/images/`.
- [ ] **Step 2:** the docs above; `nix run nixpkgs#typos -- --format brief` clean.
- [ ] **Step 3: Commit** `docs(bar): the calm default, its zones and fixed widths` (images in their own commit `docs(images): renders with the calm default`).

## After the tasks (the orchestrator)

- Full check on pc-simu like CI: fmt, clippy `--all-features`, workspace tests, typos, `cargo doc`, headless suite.
- Show the owner the renders and the headless bar shot before any merge.
