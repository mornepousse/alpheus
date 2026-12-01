# Lighten alpheus: inventory

Date: 2026-11-30. Base: `main` at `08df73e5` (0.3.0). Plan: `docs/superpowers/plans/2026-11-30-lighten.md`
(Lot 1). Spec: `docs/superpowers/specs/2026-11-30-lighten-design.md`.

Every figure below was produced on pc-simu in a remote worktree of `08df73e5`
(`~/projets/alpheus/.worktrees/lighten-base`, removed afterwards), release profile, at
`nice -n 19`. The command that produced each table sits next to it. The figures of this
document are the `main` figures every later batch compares against.

Setup, once (the local branch carries the spec and plan, `main` is never pushed):

```sh
git push pc-simu refactor/lighten                       # local, carries 08df73e5
ssh pc-simu 'cd ~/projets/alpheus && git worktree add --detach .worktrees/lighten-base 08df73e5'
ssh pc-simu 'cd ~/projets/alpheus/.worktrees/lighten-base && nice -n 19 nix develop -c cargo build -q --release --workspace'
```

## Figures

### 1. Binary sizes

`[profile.release]` already sets `strip = true`, so the files cargo leaves in `target/release` are
the stripped ones (a second `strip` changes nothing).

```sh
nix develop -c sh -c 'for b in alpheus-demon alpheus alpheus-surface alpheus-launch; do
  cp target/release/$b /tmp/s-$b; strip /tmp/s-$b; echo $b $(stat -c %s target/release/$b) $(stat -c %s /tmp/s-$b); done'
```

| Binary | Stripped bytes | `.text` (unstripped build) | Unstripped file |
|---|---:|---:|---:|
| `alpheus-demon` | 9 077 688 (8.66 MiB) | 6.8 MiB | 10.2 MiB |
| `alpheus-surface` | 4 891 656 (4.67 MiB) | 3.6 MiB | 5.4 MiB |
| `alpheus` | 2 065 408 (1.97 MiB) | 1.5 MiB | 2.3 MiB |
| `alpheus-launch` | 410 384 (0.39 MiB) | 0.29 MiB | 0.48 MiB |

The spec quotes 8.8 MB for the daemon (the owner's Nix store build); this build is 9.08 MB
(decimal). Compare batches against this table, never against the spec's figure.

### 2. What weighs in each binary (`cargo bloat`)

`strip = true` hides the symbols, so cargo-bloat runs on a second build of the same commit with
the profile's strip overridden, in its own target directory. Nothing is added to `flake.nix` or
`Cargo.toml`.

```sh
export CARGO_TARGET_DIR=$PWD/target-bloat CARGO_PROFILE_RELEASE_STRIP=false
nix develop -c nix shell nixpkgs#cargo-bloat -c sh -c '
  cargo bloat --release -p alpheus-daemon  --bin alpheus-demon    --crates -n 0
  cargo bloat --release -p alpheus-daemon  --bin alpheus-demon    -n 50
  cargo bloat --release -p alpheus-daemon  --bin alpheus-demon    --filter alpheus_daemon -n 0 -w   # per module, summed by hand
  cargo bloat --release -p alpheus         --bin alpheus          --crates -n 0
  cargo bloat --release -p alpheus-surface --bin alpheus-surface  --crates -n 0
  cargo bloat --release -p alpheus-launch  --bin alpheus-launch   --crates -n 0'
```

cargo-bloat says its numbers are guesswork (inlined code is booked to the caller): read them as
orders of magnitude. `.text` figures; the 66 % of the file that `.text` is, the rest being data,
relocations and unwind tables.

**`alpheus-demon`, by crate** (`.text` 6.8 MiB):

| Crate | KiB | % of `.text` | Pulled in by |
|---|---:|---:|---|
| `alpheus_daemon` | 2 630 | 37.7 | the code itself (module split below) |
| `std` | 1 130 | 16.3 | |
| `harfrust` | 380 | 5.5 | cosmic-text (shaping) |
| `skrifa` | 317 | 4.6 | cosmic-text (glyf, autohint) |
| `wayland_client` | 253 | 3.7 | smithay-client-toolkit |
| `toml` | 225 | 3.2 | `toml` (config, launcher config) |
| `serde_core` | 211 | 3.0 | serde (derive) |
| `zeno` | 207 | 3.0 | cosmic-text via swash (rasteriser) |
| `read_fonts` | 198 | 2.9 | cosmic-text |
| `cosmic_text` | 178 | 2.6 | alpheus-paint |
| `dbus` | 154 | 2.2 | `dbus` |
| `dbus_crossroads` | 132 | 1.9 | `dbus-crossroads` (the tray watcher alone) |
| `alpheus_common` | 101 | 1.5 | |
| `calloop` | 91 | 1.3 | sctk |
| `fontconfig_parser` | 66 | 1.0 | cosmic-text feature `fontconfig` |
| `serde_json` | 61 | 0.9 | compositor IPC, pw-dump |
| `smithay_client_toolkit` | 57 | 0.8 | |
| `swash` | 49 | 0.7 | cosmic-text |
| `roxmltree` | 44 | 0.6 | fontconfig_parser |
| `png` stack (`miniz_oxide`, `yazi`, `flate2`, `crc32fast`) | 31 + 21 + 4 + 5 | 0.9 | `png` (captures) |
| `nucleo_matcher` | 19 | 0.3 | launcher |

`alpheus_daemon`'s 2.6 MiB by module (symbols summed from the `--filter` run, top of 1 521
symbols; inlining blurs the edges, `wayland` in particular absorbs what `App` inlines):

| Module | KiB |
|---|---:|
| `wayland` | 622 |
| `config::Raw` deserialize visitor (**one symbol**) | 224 |
| `sources::dbus` | 171 |
| `startup` | 164 |
| `launcher::tools` | 109 |
| `pipewire` | 77 |
| `launcher::view` | 62 |
| `config` (other) | 58 |
| `launcher::matching` | 49 |
| `compositor::hypr` | 47 |
| `outputs` | 41 |
| `launcher::model` | 39 |
| `launcher::scan` | 38 |
| `compositor::niri` | 37 |
| `session_bus::codec` | 37 |

Top single symbols (`-n 50`): `config::Raw`'s `Deserialize::visit_map` 223.6 KiB (3.2 % of
`.text`: the 35 `#[derive(Deserialize)]` section structs of `bar.toml` inlined into one visitor,
plus five more `toml::…::deserialize_any::<…>` instantiations of 22 to 30 KiB each),
`launcher::view::render` 42.9, skrifa glyf hint engine 42.0, `wayland::App::new` 38.4,
`startup::run` 35.9, `compositor::hypr::Snapshot::parse` 27.2, `sources::niri::session` 16.1.

**`alpheus-surface`** (`.text` 3.6 MiB): `std` 668, `alpheus_center` 418, `harfrust` 380,
`alpheus_common` 317, `skrifa` 317, `zeno` 207, `read_fonts` 198, `cosmic_text` 178,
`alpheus_surface` 126, `wayland_client` 116, `toml` 81.
**`alpheus`** (1.5 MiB): `std` 521, `alpheus_center` 420, `alpheus_common` 315, `toml` 81,
`serde_core` 50, `ratatui_core` 29, `crossterm` 27.
**`alpheus-launch`** (295 KiB): `std` 242, `alpheus_launch` 37, `alpheus_common` 5.

Raw outputs are reproducible with the commands above (about 8 minutes of build on pc-simu).

### 3. Dependencies

```sh
nix develop -c cargo tree -d -e normal --depth 0 --prefix none | sort -u         # duplicate versions
nix develop -c cargo tree -p alpheus-daemon -e normal --depth 1                  # per crate; same for the others
nix develop -c sh -c 'for d in cosmic-text smithay-client-toolkit dbus dbus-crossroads nucleo-matcher png serde serde_json toml unicode-normalization unicode-width xkeysym libc ratatui; do echo $d $(cargo tree -p $d -e normal --prefix none | sort -u | wc -l); done'
nix develop -c cargo tree -i miniz_oxide@0.8.9 -e normal --depth 2 --prefix none # who holds each duplicate
```

`Cargo.lock` holds 276 packages; 186 distinct non-workspace crates in the normal graph of the
whole workspace.

**Duplicate versions in the normal graph** (6 pairs):

| Crate | Versions | Held by |
|---|---|---|
| `skrifa`, `read-fonts`, `font-types` | 0.40 / 0.44, 0.37 / 0.41, 0.11 / 0.12 | cosmic-text pulls skrifa 0.40 itself and `swash` 0.2.10 pulls skrifa 0.44 |
| `hashbrown` | 0.16.1 / 0.17.1 | ratatui-core (`kasuari`, `lru`) |
| `miniz_oxide` | 0.8.9 / 0.9.1 | `png` 0.18 (0.8.9, direct) and `flate2` (0.9.1, also through `png`) |
| `syn` | 2.0.119 / 3.0.6 | build-time proc macros only (no binary weight) |

The font triple costs real bytes (two skrifa/read-fonts in the binary is part of the 380 + 198 KiB);
it is cosmic-text's own pin, not ours to change without bumping cosmic-text.

**Direct dependencies by crate** (normal; transitive count = unique crates the dependency alone
brings, itself included):

| Crate | Direct dependencies |
|---|---|
| `alpheus-daemon` | alpheus-common, alpheus-paint, cosmic-text (46), dbus (3), dbus-crossroads (4), libc, nucleo-matcher (3), png (11), serde (9), serde_json (5), smithay-client-toolkit (53), toml (7), unicode-normalization (2), unicode-width (1), xkeysym (9) |
| `alpheus-paint` | alpheus-common, cosmic-text, libc, smithay-client-toolkit |
| `alpheus-surface` | alpheus-center, alpheus-common, alpheus-paint, libc, ratatui (84), smithay-client-toolkit, xkeysym |
| `alpheus-center` | alpheus-common, ratatui, libc |
| `alpheus` | alpheus-center, alpheus-common, libc, ratatui |
| `alpheus-common` | serde, serde_json, toml, libc |
| `alpheus-launch` | alpheus-common |

Unique non-workspace crates per binary graph: `alpheus-surface` 166, `alpheus-daemon` 118,
`alpheus` 98, `alpheus-center` 97, `alpheus-paint` 97, `alpheus-common` 20, `alpheus-launch` 20.
`alpheus-surface` is the widest graph: it carries both ratatui and the whole font stack.

### 4. Lines

```sh
# per crate: production-class, src/**/tests.rs, tests/ (blank lines and comments included)
for c in crates/*; do
  prod=$(find $c/src -name '*.rs' ! -name tests.rs ! -path '*/tests/*' -print0 | xargs -0 cat | wc -l)
  unit=$(find $c/src \( -name tests.rs -o -path '*/tests/*' \) -name '*.rs' -print0 | xargs -0 -r cat | wc -l)
  integ=$(find $c/tests -name '*.rs' -print0 2>/dev/null | xargs -0 -r cat | wc -l)
  echo $(basename $c) $prod $unit $integ; done
```

| Crate | "Production" `src/` | `src/**/tests.rs` | `tests/` | Inline `mod tests {…}` inside the first column | Production proper |
|---|---:|---:|---:|---:|---:|
| `alpheus-daemon` | 88 761 | 48 210 | 36 120 | 12 792 (+ 966 in `painter/shape_tests.rs`) | 75 003 |
| `alpheus-center` | 13 127 | 6 822 | 532 | 2 135 | 10 992 |
| `alpheus-common` | 12 605 | 2 805 | 161 | 3 481 | 9 124 |
| `alpheus-surface` | 1 904 | 1 316 | 0 | 31 | 1 873 |
| `alpheus-launch` | 1 305 | 0 | 908 | 540 | 765 |
| `alpheus-paint` | 1 142 | 276 | 0 | 78 | 1 064 |
| `alpheus` | 101 | 71 | 367 | 0 | 101 |
| **Total** | **118 945** | **59 500** | **38 088** | **19 057 + 966** | **≈ 98 900** |

Reading the table: the spec's "89k production" for the daemon counts the 12.8k lines of tests
that still live inline in 80 production files (`#[cfg(test)] mod tests { … }` to the end of the
file) and `shape_tests.rs`. **Production proper is about 99k lines, tests about 79k plus 38k
integration.** The inline figure is heuristic (from the `#[cfg(test)]` line that precedes a
braced `mod` to the end of the file; 134 files).

**Files over 800 lines** (full list; paths relative to `crates/`):

*Production class, 34 files* (33 production, plus `alpheus-daemon/src/painter/shape_tests.rs`
which is a test file by content and goes to Task 3). The plan says 35 and the spec 34: this
count, with the same command, is 34. "Tests" is the inline `mod tests {…}` or `testing` module
inside the file; "Prod" what remains once they move out.

| Lines | File | Tests inline | Prod after a pure test move |
|---:|---|---:|---:|
| 1980 | alpheus-daemon/src/config.rs | 0 | 1978 |
| 1919 | alpheus-daemon/src/launcher/emoji/table.rs | generated data | 1919 |
| 1901 | alpheus-daemon/src/sources/resources.rs | 1019 | 881 |
| 1832 | alpheus-daemon/src/launcher/model.rs | 0 | 1830 |
| 1771 | alpheus-daemon/src/quick/mod.rs | 0 | 1769 |
| 1761 | alpheus-daemon/src/wayland.rs | 0 | 1759 |
| 1505 | alpheus-daemon/src/popup.rs | 364 | 1141 |
| 1286 | alpheus-launch/src/lib.rs | 538 | 748 |
| 1235 | alpheus-daemon/src/launcher/host.rs | 494 | 741 |
| 1215 | alpheus-daemon/src/sources/dbus/dbusrs_bus.rs | 455 | 760 |
| 1185 | alpheus-daemon/src/launcher/surface.rs | 309 | 876 |
| 1154 | alpheus-center/src/app/mod.rs | 203 (`testing`) | 950 |
| 1135 | alpheus-common/src/theme/presets.rs | 274 | 861 (data tables) |
| 1132 | alpheus-daemon/src/timer/app.rs | 0 | 1130 |
| 1112 | alpheus-daemon/src/watch.rs | 509 | 603 |
| 1088 | alpheus-daemon/src/power/mod.rs | 623 | 465 |
| 1083 | alpheus-common/src/launcher_ipc.rs | 0 | 1081 |
| 1080 | alpheus-common/src/exec.rs | 0 | 1078 |
| 1034 | alpheus-center/src/app/displays.rs | 0 | 1034 |
| 1029 | alpheus-daemon/src/quick/app.rs | 0 | 1027 |
| 1012 | alpheus-daemon/src/sources/dbus/bt_act.rs | 277 | 735 |
| 998 | alpheus-daemon/src/quick/wifi.rs | 0 | 996 |
| 987 | alpheus-daemon/src/startup.rs | 0 | 985 |
| 966 | alpheus-daemon/src/painter/shape_tests.rs | whole file | (test file) |
| 947 | alpheus-daemon/src/launcher/view.rs | 0 | 945 |
| 931 | alpheus-daemon/src/notify/mod.rs | 0 | 929 |
| 929 | alpheus-daemon/src/outputs/app.rs | 417 | 511 |
| 916 | alpheus-daemon/src/session_bus/codec.rs | 0 | 914 |
| 916 | alpheus-daemon/src/launcher/matching.rs | 0 | 914 |
| 911 | alpheus-daemon/src/launcher/tools/nav.rs | 0 | 909 |
| 888 | alpheus-daemon/src/quick/bt.rs | 0 | 886 |
| 833 | alpheus-common/src/diagnostics/report.rs | 0 | 831 |
| 829 | alpheus-common/src/displays/profiles.rs | 386 | 443 |
| 827 | alpheus-daemon/src/launcher/tools/app.rs | 0 | 825 |

*Unit-test files (`src/**/tests.rs`), 21 files:* launcher/model/tests.rs 2811, quick/tests.rs 2412,
launcher/view/tests.rs 2360, sources/dbus/tests.rs 1883, painter/tests.rs 1788, config/tests.rs 1571,
outputs/control/tests.rs 1415, session_bus/codec/tests.rs 1183, segments/tests.rs 1143,
alpheus-common exec/tests.rs 1131, launcher/tools/nav/tests.rs 1120, alpheus-center
app/displays/tests.rs 1006, layout/tests.rs 997, quick/wifi/tests.rs 957, notify/tests.rs 956,
alpheus-center app/diagnostics/tests.rs 930, pipewire/tests.rs 903, launcher/tools/catalog/tests.rs 902,
launcher/matching/tests.rs 902, quick/bt/tests.rs 830, session_bus/mpris/tests.rs 806 (all daemon
unless noted).

*Integration (`tests/`), 8 files:* alpheus-daemon headless_session.rs 10 578, guardrails.rs 7 318,
memory.rs 6 164, common/mod.rs 2 716 (harness), tray_private_bus.rs 1 518, support/sni.rs 1 013
(helper), notifications_private_bus.rs 893, and alpheus-launch client.rs 908. With the 21 above and
`shape_tests.rs`: 30 files over 800 lines of tests or test support.

### 5. Baseline memory (release suites, `main` at `08df73e5`)

Three runs of each, one after the other under `flock /tmp/alpheus-memory.lock`, on the release
build of `08df73e5`, `nice -n 19`, `--include-ignored --test-threads=1 --nocapture`. All 19 runs
passed. Not the whole 110-test daemon suite: the figures tests below (the full suite is a pass/fail
gate for batches, run by `Lot` reviews, and was not rerun here: about 1 hour).
**One local, uncommitted instrument in the remote worktree only**: two `eprintln!` lines in
`memory.rs::pss_under_budget_and_stable` printing `Pss_File` and `Pss_Anon` (the suite asserts
total PSS and anonymous memory but prints no `Pss_File`, which `common::Daemon::file_pss_kb`
already reads). Nothing of it is committed; a batch measuring `Pss_File` repeats that two-line patch
on the base and on its branch.

```sh
nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1 --nocapture --exact pss_under_budget_and_stable
#   same with --exact startup_pss_per_source, --exact startup_pss_with_the_tray_under_15_mb
nix develop -c cargo test -q --release -p alpheus --test memory -- --include-ignored --test-threads=1 --nocapture
nix develop -c cargo test -q --release -p alpheus-daemon --test launch_memory -- --include-ignored --test-threads=1 --nocapture
nix develop -c cargo test -q --release -p alpheus-daemon --test center_memory -- --include-ignored --test-threads=1 --nocapture   # alpheus-surface
```

**Daemon, `pss_under_budget_and_stable`** (3 outputs, `[resources] interval = 1`, busy Sway and
pw-dump; startup read after 3 s, steady after 8 300 events and 5 plug cycles). KB:

| Run | Startup PSS | Startup `Pss_File` | Startup `Pss_Anon` | Steady PSS | Steady `Pss_File` | Steady `Pss_Anon` |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 10 941 | 8 749 | 1 200 | 12 275 | 9 239 | 2 044 |
| 2 | 10 957 | 8 749 | 1 216 | 12 253 | 9 197 | 2 064 |
| 3 | 10 957 | 8 749 | 1 216 | 12 242 | 9 198 | 2 052 |

`Pss_File` at startup is 8 749 KB in all three runs (≈ 80 % of the PSS): it is the mapped binary,
the fonts and the shared libraries, the figure the lightening pass can move. Steady-state spread:
≤ 33 KB total. Budgets: startup 15 MB, steady 15 MB.

**Daemon, `startup_pss_per_source`** (PSS KB per source set, runs 1 / 2 / 3; anonymous in
brackets, run 1):

| Sources | PSS | Anon (run 1) |
|---|---|---:|
| bar only | 9 238 / 9 234 / 9 234 | 1 016 |
| + sound | 9 567 / 9 899 / 9 899 | 1 056 |
| + D-Bus | 10 087 / 10 087 / 10 087 | 1 076 |
| + resources | 9 362 / 9 374 / 9 374 | 1 012 |
| + launcher | 9 238 / 9 234 / 9 234 | 1 016 |
| everything | 10 433 / 10 429 / 10 517 | 1 152 |
| + osd kinds | 9 671 / 9 671 / 9 671 | 1 056 |
| + wallpaper | 10 468 / 10 468 / 10 520 | 1 152 |

(`+ privacy`, `+ clipboard`, `+ failed`, `+ keyboard` equal "everything" within 10 KB.)

**Daemon with 10 tray items** (`startup_pss_with_the_tray_under_15_mb`): 10 627 / 10 631 / 10 631 KB.

**Non-resident parts:**

| Part (suite) | Measure | Run 1 | Run 2 | Run 3 |
|---|---|---:|---:|---:|
| `alpheus` TUI (`alpheus` memory) | PSS start / every tab / after 20 cycles, KB | 3 576 / 3 732 / 3 840 | 3 576 / 3 732 / 3 832 | 3 576 / 3 732 / 3 832 |
| `alpheus` anonymous, KB | | 712 / 868 / 976 | 712 / 868 / 968 | 712 / 868 / 968 |
| `alpheus-launch` (`launch_memory`) | `--toggle` PSS, `--dmenu` 300 lines PSS, KB | 802 / 841 | 802 / 841 | 802 / 841 |
| `alpheus-surface` (`center_memory`) | PSS open / every tab / after 20 cycles, KB | 9 084 / 9 870 / 9 946 | 9 088 / 9 866 / 9 986 | 9 088 / 9 834 / 10 050 |
| `alpheus-surface` anonymous, KB | | 1 116 / 1 560 / 1 636 | 1 120 / 1 556 / 1 676 | 1 120 / 1 524 / 1 740 |

The surface's wake-ups at rest over 5 s: 138 (loop thread 53) against 238 for the terminal version,
bounds 175 and 60 (run 1; the suite asserts them).
Run-to-run spread of every total: ≤ 1 % except the surface's cycle growth (± 100 KB).

## Production targets

Estimates are read off the code and the figures above; **a gain is not claimed until the batch
measures it** against the table of §1 and §5. IDs are stable handles for Task 4's ranking.
"Owner decision" = removes or changes something a user, a config file or a compositor can reach.

### 2.1 Duplication and single-implementation abstractions

Method: (a) a script comparing every 8-line window of normalised production lines across files
(blank lines, comments and lone braces dropped); (b) name-based hunt for helpers of the same
purpose in several crates; (c) `grep -nE "^\s*(pub )?trait "` (30 traits) then the count of
`impl … Trait for`.

```sh
python3 -I dup.py     # 8-line windows shared by two production files; prints file pairs with a count
grep -rnE "^\s*(pub(\([a-z]+\))? )?trait " crates --include='*.rs' | grep -v /tests
grep -rnE "impl(<[^>]*>)? +(\w+::)*Trait(<[^>]*>)? +for " crates --include='*.rs'
```

**What the window scan found.** Copy-paste is rare: 23 shared windows between
`launcher/surface.rs` and `notes/surface.rs` (lines 263… of one, 127… of the other), 6 between
`captures/pick_app.rs` and `select_app.rs`, 4 between `backends/diagnostics.rs` and `displays.rs`, 3
between `popup.rs` and `alpheus-surface/src/surface/window.rs`, and one or two between a dozen
other pairs. Nothing between `alpheus-center` and `alpheus-surface` (the surface is a thin layer over
the center: `Front` and `Screen` implementations, no copied logic), nothing between
`alpheus-common/theme` and the daemon (`theme` has one implementation, `parse_hex` and
`luminance` are single), and nothing between `alpheus-paint` and the daemon's `painter/`
(layered through `GridPaint`). The config parsers are not duplicates: `alpheus-common/config.rs`
(248 lines) is the control center's file, `alpheus-daemon/config.rs` is `bar.toml`.
There is no big mechanical win in deduplication; the targets below are structural.

| ID | What | Where | Estimated gain | Risk / guard |
|---|---|---|---|---|
| DUP-1 | The boxed layer-surface glue is written six times: open, configure, scale, resize, pool, pointer, close of the launcher, the notes pad, the capture selector and picker, the OSD and the bubbles | `launcher/surface.rs` (1185), `notes/surface.rs` (598), `captures/select_app.rs`, `captures/pick_app.rs`, `osd/surface.rs`, `notify/bubbles_surface.rs`; the exact windows are 8-line pieces of `Drop`, `*_resize`, `*_draw` and `hit_cell` shapes | 150 to 300 lines (to confirm by reading in the batch: the exact copies are only ~60 lines, the rest is the same shape with different names) | Medium. Wayland paths; guarded by `headless_session` and each surface's unit tests; needs the headless suite and the memory suite (surfaces are on the resident path) |
| DUP-2 | Two decoders of a D-Bus variant into a value enum: `codec::value`/`props`/`variant`/`strings` into `Value` (cleans every string through `text::clean`) and `dbusrs_bus::prop`/`props`/`dicts`/`sig` into `Prop` (keeps raw strings, object paths, byte arrays) | `session_bus/codec.rs:138-216` and `sources/dbus/dbusrs_bus.rs:266-340`; the two enums are `session_bus/codec.rs` `Value` and `sources/dbus/props.rs:17` `Prop` | 80 to 150 lines | Medium. The two differ on purpose (privacy cleaning of `Value::Str`; paths and bytes only in `Prop`); a shared integer/array reader behind both is the safe cut, a single enum is not. Guarded by `session_bus/codec/tests.rs` (1183 lines), `sources/dbus/tests.rs`, `dbus_private_bus.rs`, `guardrails.rs` |
| DUP-3 | The compositor's name and environment variable written twice, with a **different spelling**: daemon `CompositorName::name` (`sources/mod.rs:40-53`, the log line says `"niri"`) and the center's `describe` (`alpheus-center/src/app/diagnostics.rs:226-233`, says `"Niri"`) | `alpheus-daemon/src/sources/mod.rs`, `alpheus-center/src/app/diagnostics.rs` | 15 to 20 lines, and the single-impl extension trait `CompositorName` (its only implementor is `Compositor`, its only caller `sources/mod.rs:67`) goes | Low, but the two spellings are visible text (a log line, a diagnostics line): keep both or ask. **Owner decision** only if one spelling is unified |
| DUP-4 | Nine "clean this text for drawing or logging" functions, each with its own rule: `text.rs:27 clean`, `notes/text.rs:15 clean`, `notify/mod.rs:206 clean`, `launcher/sources.rs:61 clean`, `launcher/tools/binds/mod.rs:391 clean` (a call to `common::text::clean_line`), `hooks/mod.rs:249 clean_value`, `media/mod.rs:535 clean_text`, `common/displays/wire.rs:101 clean`, `common/text.rs:37 clean_line` | various | 30 to 50 lines; most are one-liners on `invisible()` | Low value, privacy-sensitive: each variant is pinned by the privacy guardrails and the rules differ (tab, length, control characters). Candidate only to share `invisible`-aware filter; otherwise leave alone |
| DUP-5 | Backlight and keyboard backlight readers share `tree`/`reread` shapes | `backlight.rs`, `kbd_backlight.rs` | ≤ 30 lines (one shared 8-line window) | Low value |
| SINGLE-1 | Eight "backend" traits each with **one** production implementor and held only as `Arc<dyn …>` in `Backends`: `Sound`, `Brightness`, `Network`, `Bluetooth`, `Energy`, `Notifications`, `Power`, `Diagnostics` (plus `DaemonPoke`, 2 impls, and `Displays`, 2 impls with a fake used by the center's tests). Tests do not implement them: they run the real implementor on `FakeExecutor`. | `alpheus-common/src/backends/{sound,brightness,network,bluetooth,energy,notifications,power,diagnostics}.rs` (`pub trait` at lines 45, 21, 31, 29, 30, 18, 144, 72); the only `dyn` is in `backends/mod.rs:118-127` | 100 to 150 lines (declarations and docs), 8 vtables; bytes negligible | Low to medium: the executor is the real test seam. API of `alpheus-common` changes for `alpheus-center`/`alpheus` callers (`Arc<dyn Sound>` to `Arc<WpctlSound>`), no visible change |
| SINGLE-2 | `painter.rs:257 trait Pieces` (private, one impl `for Fonts`, `:484`) | `alpheus-daemon/src/painter.rs` | ≈ 40 lines of trait declaration repeated from the impl | Low; it is the seam that lets `painter.rs` split, decide with SPLIT work. `GridPaint` (`painter.rs:213`) is **not** a candidate: `Fonts` lives in `alpheus-paint`, so the extension trait is required (orphan rule), its comment says so |
| SINGLE-3 | Other single-implementor traits (all justified by fakes in tests, listed so they are not rediscovered): `DeferredRedraw`, `WindowsFeed` (`startup.rs:243,275`, impl for `App` and a test double), `Outbox` (`session_bus/bus.rs:370`), `Signaller`, `Files`, `Subnet`, `Bus`, `Wake`, `Destroy`, `Shared`, `Screen` (two distinct traits of that name, `external_tools.rs:23` and `surface/handover.rs:57`), `Front`, `Launcher`, `Executor`, `Watched` | | none | Keep: each has a production and a test implementor |

### 2.2 Dead paths and compatibility branches

Method: `grep -rniE "legacy|backward|deprecated|compat|no longer|older|kept for|still accept"` over
production code; `docs/compositors.md` support matrix read in full; every `pub` item defined once
and named nowhere else in production code (word-count over all production files, script
`unused.py`); `allow(dead_code)` (5, all in test support or documented); each candidate's callers
read (`grep -rnw`) and quoted below.

**No dead compatibility branch exists in production code.** The `legacy` hits in `watch.rs:688`,
`painter/shape_tests.rs:880-898`, `grid.rs:13` are tests and a test name about an old *theme file
format*; the parser they exercise (`theme/settings.rs`) is reachable from `theme.toml`, so any
such path is an owner decision, not dead code. What exists:

| ID | Item | Evidence (callers read) | Class | Gain |
|---|---|---|---|---|
| DEAD-1 | `sources::dbus::LOGIN1` (`sources/dbus/mod.rs:94`, `pub const LOGIN1 = "org.freedesktop.login1"`) | `grep -rnw LOGIN1 crates`: the definition is the only occurrence, in production or tests | **Dead** (not reachable from a config; a `pub const` in a library crate raises no compiler warning) | 1 line |
| DEAD-2 | Production methods whose only callers are tests: `Quick::bt_scope` (`quick/mod.rs:1615`; callers: `quick/tests.rs:401` only), `ClipHistory::has_unpinned` (`clipboard/history.rs:188`; `clipboard/history/tests.rs:73,76`), `Scan::asks_target` (`launcher/tools/diag.rs:77`; `diag/tests.rs:41,42`), `PipewireTap::is_open` (`pipewire/tap.rs:52`; `pipewire/tests.rs:416,418`), `Flow::waits_for_tool` and `Finish::touches_the_clipboard` (`captures/mod.rs:358` and near it; `captures/tests.rs:109,186,189,190,347,350,412`), `ToolsState::holds_binds`, `root_letters` (`tools/nav.rs:509,413`; `launcher/model/tests.rs:2685,2722,2733,2738`, `nav/tests.rs:1006,1014`), `app::diagnostics::unit_question` (`center/app/diagnostics.rs:151`; `diagnostics/tests.rs:924,928`), `DbusRsBus::socket_fd` (`dbusrs_bus.rs:636`; `tests/dbus_private_bus.rs:218`) — **keep**: it exists for `the_connection_is_close_on_exec` (`dbus_private_bus.rs:215-222`), the only guard that a spawned child does not inherit the system-bus connection; no covering test | `grep -rnw` for each: all occurrences outside the definition are in `tests.rs` or `tests/` files | Test-only accessors; no user path reaches them | 9 removable items (`socket_fd` kept), ≈ 50 lines **together with** the assertions that use them; decide in Task 3 (a test that only checks such an accessor is a *lift* or *delete* candidate) |
| DEAD-3 | `tests`-only `pub` helpers in production files (`sources/dbus/fake.rs` `with_names`, `with_wifi`, `units_gets`; `exec/fake.rs`), `shield::ERR_ALL` (`shield/mod.rs:222`, used in `shield/tests.rs:503-511`), `bus::testing::critical_notify_call` (`session_bus/bus.rs:737`, inside `#[cfg(test)] pub mod testing`, used by `session_bus/notifications/tests.rs:148`) | callers in tests only | Test support in production modules | 0 |
| OWNER-1 | **`[resources] graph`**: accepted, parsed, bound-checked (0 to 60, `config.rs:571` `GRAPH_MAX`, `:624` field, `:649` default, `:1813-1814` validation) and **never used**; `docs/configuration.md:180` and `:468` say "Ignored; accepted so older files stay valid" | a user's `bar.toml` can carry the key and must still parse (`deny_unknown_fields` on `ResourcesConfig`, `config.rs:619`) | **Owner decision** (config-reachable). Keep unless the owner says old files may fail | ≈ 8 lines |
| OWNER-2 | **Hyprland and niri support**: compositor modules `compositor/hypr.rs` 635 and `compositor/niri.rs` 258 (+ `niri/tests.rs`), event sources `sources/hypr.rs` 310 and `sources/niri.rs` 109, the `Compositor::{Hyprland,Niri}` variants and arms in ~25 files (`popup.rs:173-190` `is_hyprland`/`bar_exclusive_during_grab`, `wayland.rs:747-750`, `actions.rs:301`, `startup.rs:471`, `launcher/tools/app.rs:118-126` `binds_dialect`, `outputs`, `common/displays` doc comments), fixtures `tests/fixtures/{hypr,niri}-*`, their tests, and two columns of the support matrix | `docs/compositors.md` lists Hyprland and niri as supported ("yes: socket events", "yes: event stream"), detection order 2 and 4; Mango and Sway are "added last" and described as "less proven". Nothing in the code is unreachable: `detect()` returns them whenever `HYPRLAND_INSTANCE_SIGNATURE` / `NIRI_SOCKET` is set | **Owner decision.** Not dead: reachable by environment. About 1 310 lines in four files plus matching arms, **≈ 110 KiB of `.text`** (hypr ≈ 58, niri ≈ 53 from the per-module sum; `Snapshot::parse` alone is 27 KiB) | ≈ 1 300 to 1 800 lines with tests; ≈ 1.6 % of the daemon's `.text`. Visible: a feature removal, two documented compositors |
| OWNER-3 | `compositor::sway`/`mango` are the maintained ones; "Other layer-shell" columns are placeholders only | no code | none | none |

`alpheus-common/fallback.rs` (the terminal/message fallback of `alpheus` and `alpheus-surface`,
48 lines) is **alive**: its two callers are the two binaries (`docs/cli.md`). `retired.rs` is a crash
fix (the 2026-10-06 and 2026-10-09 aborts), its own test proves the hazard exists on this calloop
(`retired.rs:177`), keep. Mango's `sources/mango.rs` and the Sway modules are the supported ones.

### 2.3 Dependencies

Weight from §2 (`.text` of `alpheus-demon`, KiB), what the dependency does here, cost to replace.

| Dependency | `.text` (KiB) | What it does here | Replacing it | Verdict |
|---|---:|---|---|---|
| `cosmic-text` 0.19 (+ harfrust, skrifa, read-fonts, zeno, swash, fontdb, yazi, unicode-bidi, rangemap…) | ≈ 1 500 (22 % of `.text`) | Shaping and rasterising the bar's text, every surface, in `alpheus-paint/fonts.rs` and the daemon | Not replaceable at this scale: any in-tree replacement is a text shaper (thousands of lines) and loses ligatures, fallback fonts, emoji. **Feature trim only**: the default features are `std`, `fontconfig`, `swash`, `sys-locale` (`cargo tree -e features -i cosmic-text`). `fontconfig` brings `fontconfig_parser` 66 + `roxmltree` 44 = 110 KiB, used for generic-family and alias resolution | Measure `default-features = false, features = ["std","swash"]`; if the chosen font changes for a user (a `monospace` alias), it is an **owner decision**. Gain up to ≈ 110 KiB `.text`, 6 lines of glue at most |
| `smithay-client-toolkit` 0.21 (+ wayland-client, wayland-protocols*, calloop, xkbcommon…) | ≈ 460 (wayland_client 253, calloop 91, sctk 57, protocols) | The Wayland client, layer-shell, seat, keyboard repeat, the event loop | Not replaceable | Keep. `wayland-protocols-experimental` and `-misc` are pulled by sctk's own default; `default-features = false` is already set |
| `toml` 1.2 + `serde_core`/`serde` derive | toml 225 + toml_parser 30 + serde_core 211 + the `Raw` visitor 224 + `config` 58 ≈ 750 | `bar.toml`, `launcher.toml`, `theme.toml`, state files | Replacing the parser is a rewrite of every config. **The derive is the weight**: 35 `Deserialize` structs inlined by LTO into one 224 KiB visitor, plus five `deserialize_any` instantiations of 22 to 30 KiB | Candidate **BIN-1** below: deserialise `bar.toml` section by section from the `toml::Table` (each section's visitor then stands apart), measure. Possible gain 100 to 250 KiB, cost ≈ 60 to 100 lines of glue in `config.rs`; no visible change |
| `dbus` 0.9 (libdbus) | 154 | Blocking system and session buses | Not replaceable (libdbus is the wire) | Keep |
| `dbus-crossroads` 0.5 | **132** | One object: the tray's `StatusNotifierWatcher` (`session_bus/watcher.rs`, 250 lines, its only user) | Hand-written method dispatch on `dbus::Message`, which the same module family already does everywhere else (`router.rs`, `bus.rs`): about 80 to 120 lines of glue, minus the crossroads setup | **BIN-2**: replace. Gain ≈ 100 KiB `.text` (5.6 KiB attributed to the watcher itself; the rest is crossroads' generic machinery). Guarded by `tray_private_bus.rs` (1518 lines) and the tray tests |
| `serde_json` 1 | 61 | Sway, niri, Mango, Hyprland IPC, `pw-dump`, state | Hand parsing is more code than it saves | Keep |
| `png` 0.18 (+ flate2, fdeflate, miniz_oxide ×2, crc32fast) | ≈ 70 | The capture encoder on its short-lived thread (`captures/encode.rs`) | A stored-only PNG writer (no deflate) is 40 to 60 lines but files grow ×3 to ×10 | Not worth it; the duplicate `miniz_oxide` (0.8.9 and 0.9.1, `png` + `flate2` both held by `png`) is png's own graph |
| `nucleo-matcher` 0.3 | 19 | Launcher fuzzy matching | Keep |
| `unicode-normalization`, `unicode-width`, `xkeysym` | < 5 each | Grid, media text, keys | Keep |
| `ratatui` 0.30 (+ ratatui-core, widgets, crossterm) | in `alpheus`: ratatui_core 29 + widgets 16 + crossterm 27; **84 crates** in the graph | The control center, in `alpheus` and `alpheus-surface` | A rewrite of the TUI | Out of scope |

Targets from this section, with the estimates above: **BIN-1** (config deserialisation size),
**BIN-2** (drop `dbus-crossroads`), **BIN-3** (cosmic-text `fontconfig` off, needs measurement and
possibly the owner).

### 2.4 Large files: proposed splits

The first lever is free: **8 of the 33 files fall under 800 lines by moving their inline tests to a
sibling `tests.rs`** (a pure move, its own commit each, 0 net lines, smaller reading unit): `launch/lib.rs`,
`launcher/host.rs`, `sources/dbus/dbusrs_bus.rs`, `watch.rs`, `power/mod.rs`, `sources/dbus/bt_act.rs`,
`outputs/app.rs`, `common/displays/profiles.rs`. For 5 more it is the first step before a seam split
(`resources.rs`, `popup.rs`, `launcher/surface.rs`, `center/app/mod.rs` (`testing`), `theme/presets.rs`).
Splits keep the type; `impl` blocks move to submodules of the same module (the existing seams are the
`impl` blocks, the pure helpers that precede them, and the `tests.rs` files already moved out). Line
ranges are the file's today.

| ID | File (lines) | Proposed files (about lines) |
|---|---|---|
| SPLIT-01 | `daemon/config.rs` (1980; the file header comment is 156 lines of documentation) | `config.rs` (ModuleId, `BarConfig`, `Raw`, load, ≈ 650); `config/bindings.rs` (`Verb`, `Binding`, `ButtonBindings`, `check_bindings`, 357-570, ≈ 215); `config/resources.rs` (resources, battery, media, privacy, failed, 570-760, ≈ 190); `config/captures.rs` (captures, shield, 759-985, ≈ 230); `config/notify.rs` (notifications, rules, osd, 1056-1235, ≈ 180); `config/quick.rs` (quick, power, 1235-1550, ≈ 320); `config/timer.rs` (timer, clipboard, keyboard, displays, hooks, 985-1056 and 1552-1645, ≈ 160). `config/tests.rs` is already there. Coupled with BIN-1 |
| SPLIT-02 | `launcher/emoji/table.rs` (1919) | None: generated by `launcher::emoji::tests::regenerate_the_emoji_table` ("Do not edit by hand"). An agent never reads it; **exempt from the ceiling by name** in Task 5's list |
| SPLIT-03 | `sources/resources.rs` (1901) | `resources/tests.rs` (the inline `mod tests`, 882-1901, 1019 lines, pure move); `resources/gpu.rs` (`GpuDriver`, `Card`, `pick_card`, `read_amdgpu`, `idle_ms`, `GpuUsage`, 336-580, ≈ 245); `resources/net.rs` (`default_route`, `net_counters`, `disk_percent`, `on_network_fs`, 211-335, ≈ 125); `resources/sensors.rs` (`hwmon_*`, `pick_sensor`, `Sensor`, 110-210, 582-700); core `Reader` ≈ 400 |
| SPLIT-04 | `launcher/model.rs` (1832; one `impl Launcher`, 266-1803 = 1 540 lines) | `model/tools.rs` (tools drill, chips, adopt, 389-640 and 953-1250, ≈ 520); `model/processes.rs` (`proc_*`, `signal_result`, 612-715 and 1550-1606, ≈ 200); `model/keys.rs` (`key`, `key_repeat`, `apply`, `take_prefix`, 801-950, ≈ 150); `model/rank.rs` (`rank`, `rank_tools`, `refilter`, 1275-1465, ≈ 190); `model/choose.rs` (`primary`, `secondary`, `clear`, `pin`, `delete`, `click`, 1508-1790, ≈ 280); core ≈ 450 |
| SPLIT-05 | `quick/mod.rs` (1771; types 1-765, `impl Quick` 765-1753 = 990) | `quick/keys.rs` (`key`, `rows_key`, `act`, `press`, `scroll`, 955-1335, ≈ 380); `quick/follow.rs` (`open_*`, `follow_*`, `*_scope`, `bt_*`, 1458-1660, ≈ 200); `quick/rows.rs` (`Row`, `Line`, `RowSpec`, `present`, `shown`, `lines`, 155-300 and 640-765, ≈ 270); setters 1677-1753 stay; core ≈ 750 |
| SPLIT-06 | `wayland.rs` (1761; a `wayland/` directory exists) | `wayland/buffers.rs` (buffer plan and pool helpers, `pick_buffer`, 88-340, ≈ 250); `wayland/handlers.rs` (`CompositorHandler`, `OutputHandler`, `LayerShellHandler`, `SeatHandler`, `ShmHandler`, 1125-1575, ≈ 450); `wayland/pointer.rs` (`PointerHandler`, click decisions, `popup_pointer_kind`, 1073-1124 and 1408-1558, ≈ 200); core ≈ 850, then `App::new`/draw extracted if needed |
| SPLIT-07 | `popup.rs` (1505) | `popup/tests.rs` (1142-1505, pure move); `popup/keys.rs` (`KeyTo`, `key_to`, `popup_key_of`, `Keyboard`, `KeysDown`, `KeyboardHandler`, 374-515 and 1046-1118, ≈ 215); `popup/placement.rs` (`Anchor`, `Placement`, 78-190, ≈ 110); core ≈ 800 |
| SPLIT-08 | `launch/lib.rs` (1286) | `lib/tests.rs`: tests 749-1286 (538), pure move; prod 748 |
| SPLIT-09 | `launcher/host.rs` (1235) | tests 742-1235 (494), pure move; prod 741 |
| SPLIT-10 | `sources/dbus/dbusrs_bus.rs` (1215) | tests 761-1215 (455), pure move; prod 760 (later `dbusrs_bus/decode.rs`, 216-576, with DUP-2) |
| SPLIT-11 | `launcher/surface.rs` (1185) | tests 877-1185 (309); `surface/layout.rs` (pure free functions `box_frame`…`should_log_keyboard_error`, 45-240, ≈ 200); core ≈ 680 |
| SPLIT-12 | `center/app/mod.rs` (1154) | `app/testing.rs` (`pub(crate) mod testing`, 951-1152, 203); `app/types.rs` (`Loadable`, `Data`, `SliderId`, `ToggleId`, `Item`, `Palette`, `Confirm`, `Overlay`, `Search`, `Toast`, `Status`, 77-320, ≈ 245); core ≈ 700 |
| SPLIT-13 | `common/theme/presets.rs` (1135) | tests 862-1135 (274), pure move; the remaining 861 are data tables: split by family (`presets/dark.rs`, `presets/light.rs`) only if the tables divide cleanly, else exempt by name |
| SPLIT-14 | `timer/app.rs` (1132) | pure helpers with no `App` (`hold_after`, `shutdown_at`, `effects`, `change_line`, `end_line`, `step`, 143-425, ≈ 280) to `timer/effects.rs`; `Loaded`/`Dropped`/`LoadCtx` (350-420) to `timer/load.rs`; core ≈ 780 (needs a read of 440-1130 for the `impl App` seams) |
| SPLIT-15 | `watch.rs` (1112) | tests 604-1112 (509), pure move; prod 603 |
| SPLIT-16 | `power/mod.rs` (1088) | tests 466-1088 (623), pure move; prod 465 |
| SPLIT-17 | `common/launcher_ipc.rs` (1083; a `launcher_ipc/` directory exists) | `launcher_ipc/verbs.rs` (the eight verb enums and their `impl`s, 56-316, ≈ 260); `launcher_ipc/decode.rs` (`RequestDecoder`, `parse_header`, `dmenu_flags`, `decode_reply`, 579-866 and 905-973, ≈ 400); `launcher_ipc/client.rs` (`exchange`, `exchange_waiting`, `read_reply`, 974-1082, ≈ 110); core (`Request`, `Reply`, encode) ≈ 350 |
| SPLIT-18 | `common/exec.rs` (1080; `exec/fake.rs`, `exec/tests.rs` exist) | `exec/system.rs` (`SystemExecutor` and `impl Executor for` it, spawn helpers, pidfd, 237-500, 653-1078, ≈ 700); `exec/capture.rs` (`Cutter`, `read_until`, `ChildStream`, 501-652, ≈ 150); core (types, the two traits, 1-236) ≈ 240 |
| SPLIT-19 | `center/app/displays.rs` (1034) | `displays/plan.rs` (placement and plan functions `place_label`…`wrap`, 153-356, ≈ 200); `impl App` 356-1033 (680) stays but its keys vs mouse vs apply could go to `displays/keys.rs` after a read |
| SPLIT-20 | `quick/app.rs` (1029) | `quick/follow_app.rs` (the `taken_*`, `panel_*`, `WifiFollow`, `wifi_scope`, `spawn_logged`, `quick_spawn_secret` free functions, 115-446, ≈ 330); `impl App` 447-1006 stays (560) |
| SPLIT-21 | `sources/dbus/bt_act.rs` (1012) | tests 736-1012 (277), pure move; prod 735 |
| SPLIT-22 | `quick/wifi.rs` (998) | `wifi/attempt.rs` (`Attempt`, `Outcome`, `Kind`, `Pick`, `Field`, 163-396, ≈ 230); `wifi/rows.rs` (`network_row`, `password_row`, label helpers, 100-160 and 962-998, ≈ 100); core `Wifi` ≈ 650 |
| SPLIT-23 | `startup.rs` (987; `startup/` exists) | `startup/mail.rs` (`Mail`, `dispatch_msg`, `on_message`, the two `DeferredRedraw`/`WindowsFeed` traits, 87-300, ≈ 210); `startup/wanted.rs` (`Wanted`, `wanted*`, `*_wanted`, 302-380, ≈ 80); core `run`, `App::…` ≈ 700 |
| SPLIT-24 | `launcher/view.rs` (947) | `view/rows.rs` (the row builders `input_row` … `entry_row`, 150-460, ≈ 310); `view/preview.rs` (`capped_wrap`, `preview_lines`, 487-670, ≈ 185); core `layout`, `render`, hints ≈ 450 |
| SPLIT-25 | `notify/mod.rs` (931) | `notify/text.rs` (`cut`, `fit`, `clean`, `strip_markup`, `*_text`, `action`, `glyph_for`, `app_label`, 182-377, ≈ 195); core ≈ 730 |
| SPLIT-26 | `outputs/app.rs` (929) | tests 512-929 (417), pure move; prod 511 |
| SPLIT-27 | `session_bus/codec.rs` (916) | `codec/menu.rs` (`MenuProps`, `MenuNode`, `Layout`, 651-915, ≈ 265); `codec/signal.rs` (`Signal`, `signal`, `properties_updated`, 273-475, ≈ 205); core ≈ 440 |
| SPLIT-28 | `launcher/matching.rs` (916) | `matching/ranker.rs` (`Ranker`, `Prepared`, `impl Ranker`, 161-735, ≈ 575); core types and `group_*` helpers ≈ 340 |
| SPLIT-29 | `launcher/tools/nav.rs` (911) | one `impl ToolsState` of 710 lines: split by level after a read (rows vs navigation vs async jobs); target ≈ 3 files of 300 |
| SPLIT-30 | `quick/bt.rs` (888) | `bt/rows.rs` (`device_row`, `push_device`, `kind_glyph`, 150-170 and 840-887, ≈ 90) plus `bt/keys.rs` (≈ 250 after a read); core ≈ 550 |
| SPLIT-31 | `common/diagnostics/report.rs` (833) | `report/redact.rs` (`Redactions` and the text scanners `eq_ci` … `redact_emails`, 83-565, ≈ 490); core (`ReportUnit` … `build`, time helpers) ≈ 340. Seam is clean: the scanners take and return text |
| SPLIT-32 | `common/displays/profiles.rs` (829) | tests 444-829 (386), pure move; prod 443 |
| SPLIT-33 | `launcher/tools/app.rs` (827) | `Scheduler` (381-461) and `RealFiles` (138-195) to `tools/app/schedule.rs` and `files.rs` (≈ 140): 827 to ≈ 690 |

`painter/shape_tests.rs` (966) is a test file by content: Task 3.

Expected effect, if every SPLIT lands: no file over 800 in production but the exempt data tables
(emoji table, presets) and a few cores that need a second pass (`wayland.rs` core ≈ 850, `config.rs`
≈ 650, `quick/mod.rs` ≈ 750). **Reading a typical task** goes from 1 500 to 1 900 lines (the whole of
`model.rs`, `quick/mod.rs`, `wayland.rs` or `config.rs`) to 400 to 700. The split moves code only, so
`.text` is unchanged: its gains are on the reading axis, not the binary or RSS. Order for the batches:
pure test moves first (zero risk, 13 files), then the splits whose seam is already a free-function
block (`SPLIT-31`, `-25`, `-24`, `-27`, `-18`, `-17`), then the big `impl` splits (`-04`, `-05`, `-06`,
`-01`).

## Test targets

Plan Task 3 (Lot 1). Read-only audit of the test files at `main` `08df73e5`. Criterion: the spec's
"useful-test criterion" (useful = protects something seen or a project rule and fails only when the
behaviour changes; useless = pins an internal detail or repeats another test with another value).

### How this was measured (read this first)

Everything below is an **estimate** from a partial read. What was actually done:

- `wc -l` and `#[test]`/`#[ignore]` counts for every test file (exact).
- The full list of test names of the 29 files over 800 lines (read, except
  `alpheus-center` displays/diagnostics, `launcher/tools/catalog`, `quick/bt`, `quick/wifi`,
  `outputs/control`, `notifications_private_bus`, `tray_private_bus`, `mpris`, whose names were not
  listed: those rows rest on the duplicate scan only).
- A mechanical duplicate scan over every `#[test]` body (lines normalised: numbers and string
  literals masked, Jaccard over the set of lines >= 0.6, bodies >= 5 lines). It finds copy-paste
  families, not behavioural overlap. It found **0 pairs in 14 of the 20 mid-size files** and
  <= 5 pairs in the rest: the tests here are rarely textual duplicates.
- About 35 test bodies read in full (headless tooltips, theme, rest-at-wakeups; memory
  `quick_wifi_pss_*`/`quick_vpn_pss_*`; launcher model clipboard/kill-list; quick wifi/vpn windows
  and timers; config `*_refused_with_reason`; matching caches; painter memo; launch client;
  scan non-UTF-8 pair).
- For the 10-file sample of smaller files: names plus the duplicate scan, bodies only where cited.
- **Nothing was run.** No mutation was applied; every "delete" and "merge" below still needs its
  batch step B4 (mutate, see red) before it lands.

Overall finding: the tests are mostly behaviour-level and distinct. The real gains are (1) the
oversize files, which are split by seams that already exist, (2) setup boilerplate repeated
across tests (the memory suites' measurement protocol; the headless daemon boot and rest-check),
(3) families of near-identical tests that are tables in waiting. Proven deletions are rare (1 found).

### Constraints found in the existing guardrails (they bound what a split may do)

`crates/alpheus-daemon/tests/guardrails.rs` is frozen (Global Constraints), and it reads the
layout of the other files. A move that ignores this turns a guardrail red or, worse, vacuous.

1. `a_test_that_schedules_a_shutdown_configures_a_harmless_poweroff` (guardrails.rs:4368)
   does `include_str!("headless_session.rs")` and `include_str!("memory.rs")` and asserts
   `scheduling >= 4`. If those files become a directory of modules, the scan reads only the root
   text. So the root files `headless_session.rs` and `memory.rs` **must stay at their paths and
   keep the shutdown-scheduling tests plus `TIMER_POWEROFF_BAR`** (headless_session.rs:8163-8346,
   memory.rs:4229, 4335-4374); every other test can move to `tests/headless_session/*.rs`
   and `tests/memory/*.rs`, each declared from the root as `#[path = "headless_session/x.rs"] mod x;`
   (a plain `mod x;` in a test crate root resolves to `tests/x.rs`, which Cargo would also pick up as
   its own test target). Submodules reach the harness through `crate::common` (the root already has
   `mod common;`), never a second `#[path = "../common/mod.rs"]`, which would compile it twice.
   `stray_clipboard_spawns` still passes: the moved files name the harness's `wl_copy` only. Cargo keeps the target name, so `--test headless_session` and `--test memory`
   still work. Test paths gain a module prefix: any doc or `--exact` instruction naming a test
   (AGENTS.md's memory rerun) needs the prefix; grep the docs in the move commit.
2. `stray_clipboard_spawns` (guardrails.rs:5906-5990) pins `HARNESS = "alpheus-daemon/tests/common/mod.rs"`
   and `THIS_FILE`, walks every `tests/**.rs`, and fails on any other file naming `wl-copy` or
   `wl-paste` in code. Consequences: `common/mod.rs` stays and keeps `wl_copy`/`wl_paste`;
   splitting `guardrails.rs` into sibling files is unsafe (its clipboard tests name those
   programs and would be flagged as strays).
3. `source_files()` (guardrails.rs:346) and the alpheus-center guardrail (line 396) treat as
   production code every `src/**.rs` whose **file name is not `tests.rs`**. A unit-test split
   into `tests/mod.rs` + `tests/kill.rs` would be scanned as production (their `unwrap`/`panic!`
   would trip the no-panic scans). So a unit `tests.rs` can only be split **by splitting its production
   module**, each new submodule carrying its own file named `tests.rs`. The test splits below
   therefore ride on Task 2's production splits (a coupling the batches must keep).
4. The `*_private_bus.rs` and `headless_*`/`memory` files are `#[ignore]`d; they only run with
   `--include-ignored`: any move must be checked by running that suite (pc-simu), not just the default run.

### Per-file sorting

Columns: tests in file (exact); keep / merge / lift / delete as test counts (estimate); `merge`
is the number of tests that fold into tables (the table count is in the notes); "gain" is lines saved
(estimate, excludes the pure file splits, which move lines and save none).
"basis": N = names read, B = bodies sampled, D = duplicate scan only.

| # | file | lines | tests | keep | merge | lift | delete | gain | basis |
|---|------|------:|------:|-----:|------:|-----:|-------:|-----:|-------|
| 1 | `daemon/tests/headless_session.rs` | 10 578 | 356 | 330 | 26 | 0 | 0 | -550 | N, B |
| 2 | `daemon/tests/guardrails.rs` | 7 318 | 205 | 205 | 0 | 0 | 0 | 0 | N |
| 3 | `daemon/tests/memory.rs` | 6 164 | 111 | 97 | 14 | 0 | 0 | -600 | N, B |
| 4 | `daemon/src/launcher/model/tests.rs` | 2 811 | 157 | 140 | 14 | 3 | 0 | -130 | N, B |
| 5 | `daemon/tests/common/mod.rs` (helper) | 2 716 | 0 | - | - | - | - | 0 | structure |
| 6 | `daemon/src/quick/tests.rs` | 2 412 | 95 | 58 | 14 | 23 | 0 | -150 | N, B |
| 7 | `daemon/src/launcher/view/tests.rs` | 2 360 | 113 | 101 | 12 | 0 | 0 | -90 | N, B |
| 8 | `daemon/src/sources/dbus/tests.rs` | 1 883 | 89 | 73 | 16 | 0 | 0 | -150 | N, D |
| 9 | `daemon/src/painter/tests.rs` | 1 788 | 65 | 52 | 11 | 2 | 0 | -70 | N, B |
| 10 | `daemon/src/config/tests.rs` | 1 571 | 96 | 80 | 16 | 0 | 0 | -100 | N, B |
| 11 | `daemon/tests/tray_private_bus.rs` | 1 518 | 49 | 44 | 5 | 0 | 0 | -60 | D |
| 12 | `daemon/src/outputs/control/tests.rs` | 1 415 | 61 | 57 | 4 | 0 | 0 | -35 | D |
| 13 | `daemon/src/session_bus/codec/tests.rs` | 1 183 | 38 | 33 | 5 | 0 | 0 | -50 | N |
| 14 | `daemon/src/segments/tests.rs` | 1 143 | 68 | 50 | 18 | 0 | 0 | -120 | N |
| 15 | `common/src/exec/tests.rs` | 1 131 | 68 | 62 | 6 | 0 | 0 | -50 | N, D |
| 16 | `daemon/src/launcher/tools/nav/tests.rs` | 1 120 | 55 | 47 | 8 | 0 | 0 | -60 | N, D |
| 17 | `daemon/tests/support/sni.rs` (helper) | 1 013 | 0 | - | - | - | - | 0 | structure |
| 18 | `center/src/app/displays/tests.rs` | 1 006 | 50 | 46 | 4 | 0 | 0 | -40 | N |
| 19 | `daemon/src/layout/tests.rs` | 997 | 45 | 36 | 9 | 0 | 0 | -90 | N |
| 20 | `daemon/src/quick/wifi/tests.rs` | 957 | 38 | 34 | 4 | 0 | 0 | -40 | D |
| 21 | `daemon/src/notify/tests.rs` | 956 | 58 | 48 | 10 | 0 | 0 | -60 | N |
| 22 | `center/src/app/diagnostics/tests.rs` | 930 | 39 | 35 | 4 | 0 | 0 | -35 | D |
| 23 | `launch/tests/client.rs` | 908 | 46 | 33 | 13 | 0 | 0 | -150 | N, B |
| 24 | `daemon/src/pipewire/tests.rs` | 903 | 49 | 42 | 7 | 0 | 0 | -45 | N |
| 25 | `daemon/src/launcher/tools/catalog/tests.rs` | 902 | 34 | 31 | 3 | 0 | 0 | -30 | D |
| 26 | `daemon/src/launcher/matching/tests.rs` | 902 | 49 | 44 | 3 | 1 | 1 | -45 | N, B |
| 27 | `daemon/tests/notifications_private_bus.rs` | 893 | 22 | 20 | 2 | 0 | 0 | -30 | D |
| 28 | `daemon/src/quick/bt/tests.rs` | 830 | 36 | 33 | 3 | 0 | 0 | -30 | D |
| 29 | `daemon/src/session_bus/mpris/tests.rs` | 806 | 31 | 29 | 2 | 0 | 0 | -20 | D |
| | **29 files** | 54 969 | 2 123 | 1 860 | 233 | 29 | 1 | **about -2 830** | |

(The 800-line files add `ui/tests.rs` 794 and `launch` etc. below the line; not listed.)

Of the 233 "merge" tests, about 95 tables result: the test count falls by about 140.

#### Notes per file (what the groups are)

**1. headless_session.rs** (10 578; 356 tests, 347 `#[ignore]`, each starts a disposable sway).
Mostly one real scenario per test with distinct fixtures: keep. 8 non-ignored tests are
self-tests of the safety harness (`the_harness_leaves_displays_out...`, `the_fifo_fake_pw_dump...`,
`a_reaped_group_child_is_left_alone...`, `every_test_compositor_has_its_own_name`...): **keep**.
- *merge* (26 -> ~10, also saves a sway start each): `tooltips_false_shows_nothing_on_a_module` +
  `tooltips_false_gives_no_timer_and_no_tooltip` + `no_timer_while_the_pointer_is_elsewhere`
  (Jaccard 0.85; same body, three bars/hover points; keep the three (bar, pointer) inputs);
  `the_calendar_opens_on_the_clock_and_closes_on_escape` + `a_second_click_closes_it` (0.71; keep
  the Escape and the second-click closers); `quick_kbd_backlight_right_sends_brightnessctl_leds` +
  `quick_airplane_space_blocks_through_rfkill` (0.75; keep both key/recorder pairs);
  `clipboard_enter_copies_back_without_a_new_entry` + `clipboard_clear_keeps_pins` (0.77: only
  if the second keeps its pin assertion); the `*_at_rest_no_wakeups*` family
  (tools x3, bubbles, osd x2, radios, bluetooth, privacy, shield: 10 tests whose tail is the same
  "5 s of no wake-up, thread count unchanged" block); the six `connections_of` media/bell/portal tests
  (`with_the_tray_the_media_module_adds_no_connection`, `without_the_tray_in_mode_auto...`,
  `without_the_tray_in_a_fixed_mode...`, `switching_to_auto_joins...`) as one table of
  (tray, mode, modules) -> expected connection count.
- Not a test merge but the larger gain, **lift into helpers** (no behaviour change): the boot sequence
  `Sway::start` + `FakeHyprland::start` + `start_daemon_with` + `ready` appears 112-128 times
  (3-4 lines each), and the rest check (`away_from_the_minute`, `rest_over_5_s`, assert 0 + thread
  count) 46 `main_thread_wakeups` sites. Estimated -300 (boot) -250 (rest block): the -550 above.
- *delete*: none proven. Do not delete here: no headless test duplicates another, and the
  unit tests do not exercise sway/Wayland. Two to read before claiming otherwise:
  `a_rejected_bar_toml_fails_the_harness` and `the_harness_leaves_displays_out_for_a_base_build`
  (harness self-tests; probably keep).
- *Split* (a move, own commit; see Constraint 1): the 14 `// ----` seams already in the file give the
  modules: tools menu (513-1906, ~1400), menus/tooltips/tray (1906-3662, ~1750 -> split in two),
  bell+bubbles+panel (3662-4608, ~950), osd (4608-5257, ~650; osd kinds 5021-5257), quick/wifi/bt/
  vpn (5257-6219, ~960), launcher sources/windows/compositors (6219-7042, ~820), power/resources/privacy/
  sharing/camera (6756-7646), displays/hooks/timer/shutdown (7646-8494; the **root keeps
  8163-8346 shutdown tests**), notes/vpn/failed/clipboard/shield/capture (8494-10578, ~2000 -> split in
  two or three). Result: about 12 files of 500-1500 lines plus a root of ~400.

**2. guardrails.rs** (7 318; 205 tests). All are rules or privacy guardrails: **keep, edit nothing**
(Global Constraints). No file split is safe (Constraint 2 and the `include_str!` reads). The only
verbatim move that looks possible is the scanner helpers and their 25 self-tests
(`without_comments`, `production_code*`, `function_body`, lines 1131-1720, ~590 lines) into
`tests/support/scan.rs` behind a `mod`; it needs a header edit of guardrails.rs and the moved
tests would need to be proven still run (they live in the same binary only through `mod`). It
saves 8% and leaves the file at ~6 700: **not recommended**; proposal = leave as is and list it as
a permanent exception to the ceiling (owner decision, see below).

**3. memory.rs** (6 164; 111 tests, 110 ignored, release only). The measurement protocol
(idle -> open -> closed -> N cycles, `pss_and_shm_kb`, `anon_kb`, `smaps_by_mapping`, the
multi-line `eprintln!` report, the three bound assertions) is **copied** with different setup in
the `*_pss_open_and_closed` / `*_detail_*` tests: 46 `pss_and_shm_kb()` sites, 153 `eprintln!`,
108 `require_release(...)`, 29 `fake_stdin_recorder`/launcher-ready preambles. The duplicate scan flags
`quick_wifi_pss_detail_open_and_closed` vs `quick_vpn_pss_detail_open_with_10_profiles_and_after`
(0.80, 74 vs 68 lines), `at_rest_no_wakeups_after_the_wifi_detail` vs `..._vpn_detail` (0.71),
`launcher_calc_pss_open_and_closed` vs `launcher_prefixes_pss_open_and_closed` (0.74),
`launcher_open_latency_under_20ms` vs `..._with_a_process_state_toggle` (0.75), `tools_pss_...` vs
`kill_list_pss_...` (0.64). Plan: one helper `measure_open_cycles(scenario)` taking the open/close
closures, the per-scenario bounds and the label, then each test is setup + a bounds struct.
**Every test keeps its own budget numbers and its mutation** (a budget must not be loosened or shared).
Estimated -450 (protocol) and -150 (wifi/vpn/bt detail and at-rest pairs as tables of
scenarios): about 14 tests -> 6, about -600. Memory tests must be re-measured on pc-simu, release,
under `flock`, before and after, the numbers equal (they are the budget evidence). *Split* by the
existing seams (failed-units 4462, tools 4859, wallpaper 5338, shield 5582, kill list 5802...) into
`tests/memory/*.rs`, root keeps the shutdown/`TIMER_POWEROFF_BAR` tests (Constraint 1).

**4. launcher/model/tests.rs** (2 811; 157). Names read; they already go through `Launcher`'s
public key/click API. Keep 140. *merge* (14 -> 5): the held-key rule (`a_held_enter_on_clear_neither_asks_nor_confirms`,
`held_ctrl_enter_and_delete_do_nothing_on_a_history_row_but_arrows_repeat`,
`a_held_enter_or_ctrl_enter_does_nothing`, `a_held_letter_runs_nothing`,
`a_held_letter_that_drilled_types_nothing_below`, `a_held_space_or_slash_types_nothing`) as one
table (level, key, repeat -> outcome); `an_empty_copy_hides_the_action` + `an_empty_copy_copies_no_emoji`
(0.62); `ctrl_enter_never_confirms_its_own_question` + `an_enter_after_the_question_ran_out_asks_to_quit_only`
(0.62); `a_question_never_falls_on_another_process_when_its_row_vanishes` + `a_pid_reused_between_samples_counts_as_gone`
(0.64, keep the pid-reuse input). *lift* (3): the clipboard tests that write `l.selected = 3` and
`set_now(...)` directly (24 and 33 sites in the file; the clear-question timing family
`clear_confirmation_never_expires`, `the_instant_is_single_use*`) are about the clock/selection
internals; they read fine today but break if `selected` stops being a plain field: rewrite 3 of them
through `Key::Down` presses when touched, not as a batch of their own. *Split*: with the production
split of `launcher/model` (clipboard, kill list, tools/binds, calculator), each submodule gets its
own `tests.rs`: 4 files of ~600-800.

**5. tests/common/mod.rs** (2 716, helper, no test). Seams: `Sway` + virtual input (41-340), `FakeHyprland` (362),
`Daemon` struct/options + `GroupChild`/`TempDir` (444-607), the pw-dump fakes (608-720), `start_daemon*`
(721-937), wtype/wl-copy (938-1090), recorders/fakes (1095-1360), `impl Daemon` (1361-1570),
`PrivateBus`/`Peer` (1576-1757), then `pub mod` lines for the support files. Split into submodules
re-exported from `mod.rs` so no `use common::...` changes; `mod.rs` keeps `wl_copy`/`wl_paste` and
the cleared-environment spawn code (Constraint 2; the isolation harness is a safety net, so the move
commit changes nothing else and the headless suite is rerun after it). Target: `mod.rs` ~1100.

**6. quick/tests.rs** (2 412; 95). The file mixes every row of the panel. *merge* (14 -> 5):
`the_window_follows_the_selection_in_the_{wifi,vpn}_detail` (+ the bluetooth one in `quick/bt`) as a
table; `the_wifi_attempt_rides_the_panel_s_one_timer` + `the_vpn_rides_the_panel_s_one_timer`
(setups differ: share a `deadline_walk(q, key, timeout)` helper and keep both inputs; modest gain);
the 7 `kbd_backlight_*` and the 5 `airplane_*` tests (each family shares a `World`, a row and a recorder);
the `a_held_*` tests of the VPN, shield and sound rows. *lift* (23): 49 sites write `q.selected = Row::X`
and 43 read `q.top`, `q.vpn.open`, `q.wifi.*`. These pin the panel's internal fields where the
user path is "arrow keys": lift only when a test is touched; they are the main future refactor
tax of this file, so list them as a **ratchet rule** (new tests go through `key`) rather than a batch.
*Split* with the production split of `quick/` (wifi/ and bt/ already have theirs): vpn, shield,
kbd_backlight, airplane, dnd rows -> 4 `tests.rs`, ~500-700 each.

**7. launcher/view/tests.rs** (2 360; 113). Snapshot and layout tests of what is drawn: **keep** by
the criterion (these protect the rendering). *merge* (12 -> 5): `the_search_row_and_its_help` +
`the_shell_row_and_its_help` + `an_emoji_row_keeps_its_name_visible` (0.82/0.64; one
table of query -> row text, help text, panel lines); `a_kill_list_row_*` /
`the_command_line_is_dim...` / `a_signalled_row_is_dim...` (kill-list view: 3 tests with the same
`kill_list` setup); the five `*_snapshot` binds tests; `a_click_on_a_{tab,chip,bind_tab,tools_row}_maps_to_it`
as a hit-map table. Do **not** touch the `*_snapshot` expected text. *Split* by production: tools view,
binds view, kill-list view, clipboard view -> ~4 files.

**8. sources/dbus/tests.rs** (1 883; 89). Fake-bus protocol tests (what is read, when, what is
published): keep 73. *merge* (16 -> 7): `a_network_signal_with_the_vpn_tap_closed_calls_no_vpn` +
`a_network_signal_after_the_vpn_row_closed_calls_no_vpn` (0.68, 21 lines each: two different closers,
keep both); `another_domains_signal_piggybacks_once_per_interval` + `a_failed_count_is_not_piggybacked_before_its_interval`
(0.83); `a_domain_outage_blanks_only_that_domain...` + `a_bus_outage_blanks_everything...` (0.75, 35
lines each) + `a_wedged_bluez...` + `bus_loss_blanks_everything_even_after_good_reads` (0.65) as one outage
table (kind, expected blanks); `resume_from_sleep_re_reads_every_shown_domain` + `going_to_sleep_re_reads_nothing`
(0.71); `messages_has_six_and_bt_none_when_down` + `messages_has_eight_and_vpn_none_when_down`; the
three `*_signals_point_to_their_domain` / `wifi_signals_are_told_apart` / `bt_changes_are_told_apart`
(table of signal -> domain, keeping each domain's distinct inputs). Split along `sources/dbus/`:
`outage`, `piggyback`, `panels` -> 3 files.

**9. painter/tests.rs** (1 788; 65). Pixel tests of what is drawn: keep. *merge* (11 -> 4): the three
`the_{osd,resource,timer}_glyphs_are_in_the_font` (one table of glyph sets); the four `underline_*`;
the six `plot_*`; `the_off_track_stands_out...` + `a_tile_stands_out...` (0.66). *lift* (2):
`glyph_shaping_memo_speeds_up_paint` is a wall-clock comparison (300 iterations, `after < before`): it is
flaky on a loaded machine and pins an internal cache; its behaviour half is
`memoized_shaping_is_pixel_identical_to_reshaping_every_glyph`. The speed claim is a cost rule, so
this is an **owner decision** (move it to a bounded count of shaping calls, or drop it); and
`the_masks_are_one_per_radius_and_scale` (a private cache count: keep only if it guards the
"bounded caches" rule, else lift to a memory bound).

**10. config/tests.rs** (1 571; 96). Each module has a `*_defaults_and_settings` and a
`*_refused_with_reason` test, already internally table-driven (`for (t, want) in [...]`): they pin
the config defaults and messages (project rules): **keep**, no cross-module table (they have
different structs). *merge* (16 -> 7): `osd_kinds_*` (5), `kbd_backlight_keys_*` + `airplane_keys_*` +
the two `a_relative_*_dir_is_refused`, the 8 `bindings_*` / `a_binding_*` tests (one "binding table":
text -> ok | error word), `tray_icons_*` pairs. Hold the exact error words.

**11-12. tray_private_bus.rs, outputs/control/tests.rs**: duplicate scan only. Pairs found:
`a_silent_fake_never_answers` + `a_registration_never_silent_fake_never_reads_at_all` (0.81);
`a_late_change_that_never_lands_is_not_a_change_elsewhere` + `a_done_before_the_answer_is_not_a_change_elsewhere`
(0.62); `a_refused_try_opens_no_trial` + `a_configuration_never_sent_answers_invalid_not_refused` (0.60).
The rest keep. `tray_private_bus.rs` (1 518) drops under 1 500 with its -60 and needs no split; confirm by a read.

**13. codec/tests.rs** (1 183): decoders against bounds; keep. *merge*: `a_unicast_setting_changed_is_never_the_portals`
+ `a_unicast_player_signal_is_refused`; `layout_bounded_to_500_entries_and_depth_8` + `graft_and_patch_keep_the_bounds`;
the `actions_come_in_pairs_at_most_6` + `a_notify_with_200_actions_keeps_6`; the two `long_text_is_cut_to_256_characters`
/ `notify_fields_are_cleaned_and_capped...` pair (keep each cap's number). 

**14. segments/tests.rs** (1 143; 68): rendering of each module's cells: keep the colours/glyph
tests. *merge* (18 -> 6): the boundary tests `battery_tint_boundary_at_19_and_20`,
`peripheral_tint_boundary_at_19_and_20`, `bluetooth_battery_tint_boundary_at_19_and_20`,
`resources_temperature_tint_boundary_at_84_and_85` (one table of (module, level, tint)); the three
`*_visibility_always_low_never`/`coarse_visibility_...`; the `short_layout_*` x3; the five `keyboard_segment_*`;
the `media_glyphs_are_one_cell_each` + `bell_glyphs_are_one_cell_each`.

**15. exec/tests.rs** (1 131; 68): real child-process behaviour (groups, pidfd, signals): keep 62
(these protect "never leak a process", a project rule). *merge* (6 -> 2): `spawn_with_env_hands_the_variables`
+ `spawn_with_env_removes_the_unset_names` (0.69); `capture_keeps_what_came_before_the_deadline_and_kills_the_group`
+ `capture_ends_with_the_command_even_if_a_child_keeps_the_pipe` + `timeout_also_kills_grandchildren`
(0.67-0.73: one table of (command, deadline, expect)). This is the production `exec` module's
`tests.rs`: its split follows `exec`'s own (spawn / capture / watched).

**16. tools/nav/tests.rs** (1 120; 55). Behaviour of tool navigation through the model: keep. *merge*
(8 -> 3): `a_held_enter_does_nothing_in_tools` + `ctrl_enter_and_tab_do_nothing_in_tools`;
`a_scan_asks_its_target_then_runs_with_it_whole` + `a_flat_search_choice_of_the_scan_asks_too` (0.61);
`enter_on_a_confirm_tool_in_all_asks_in_the_tools_mode` + `a_confirm_choice_from_all_asks_at_its_own_row`.
**Cross-layer overlap to check** (not proven, no delete claimed): the confirm/held-key rules are also tested
in `launcher/model/tests.rs` (`a_confirm_tool_s_letter_asks_first`, `a_held_letter_runs_nothing`); reading both may
let a pair go.

**17. support/sni.rs** (1 013, helper for the tray tests): stays under the 1 500 ceiling; no action.

**18-22, 24-25, 27-29** (displays, layout, wifi, notify, diagnostics, pipewire, catalog,
notifications_private_bus, bt, mpris): names read for displays, layout, notify, pipewire (the rest by
the duplicate scan). Layout: nine "X is its own block, removed before Y" ordering tests
(`privacy_is_its_own_block...`, `shield_is_its_own_block...`, `failed_is_its_own_block...`,
`the_timer_is_a_block_of_its_own...`, `media_*`, `the_bell_*`, `the_keyboard_leaves_right_after_the_title`)
are one table of (module list, width, expected order): -90, the best of this group.
Notify: the merge-window tests (`an_identical_notification_within_one_second_merges`,
`a_merge_never_swallows...`, `a_token_back_ends_a_merge...`, `ten_bubbles_then_one_per_second...`) and the 5 DND tests
as tables. Wifi: `a_timeout_with_the_device_activated_on_another_network_deletes_the_new_profile` + `a_timeout_with_the_device_not_activated...`
(0.75, 10 lines each). Pipewire: `the_default_source_is_followed_like_the_sink` + the sink twin;
`bounds_8_devices_32_profiles` with `the_graph_is_bounded`. These files are 800-1 000 lines: after the
merges they sit at 750-950 and need no split.

**23. alpheus-launch/tests/client.rs** (908; 46): thirteen tests are one shape
"verb sends its request, answers Done -> exit 0; an old daemon answers an unknown request -> exit 3, one
request, the verb in stderr": `calc_`, `timer_`, `windows_`, `notes_`, `kill_`, `clipboard_clear_`,
`tools_and_power_` `..._sends_its_request_and_an_old_daemon_exits_3` (14 lines each, 0.69),
`a_daemon_without_the_{wifi,bluetooth,vpn}_word_exits_3` (11 lines each, 0.78), `an_old_daemon_refusing_quick_exits_3`,
`a_daemon_without_visible_exits_3_without_a_retry`. One table of (args, expected `Request`, old-daemon
error text, stderr word): 13 tests -> 3 (Done path, old-daemon path, the quick words). The per-verb
**request** is the distinct input and stays a row each. About -150 and the file ends ~750.

**26. launcher/matching/tests.rs** (902; 49): behaviour of ranking: keep 44. **delete (1)**:
`fold_cow_matches_fold_key_even_without_an_ascii_uppercase_letter` (a private helper's equality, 4
lines). Covering test: `optimized_ranking_matches_a_reference_full_sort_on_a_large_tied_list`
(its own doc comment says a `fold_cow` bug that mistakes "no ASCII uppercase" for "nothing to fold" must be caught
there, with `"École"`/`"ÉCOLE"`/`"Ångström"` in its words), plus `name_typed_whole_folds_accents_like_nucleo`.
B4 mutation to run before deleting: make `fold_cow` return the borrow when the string has no ASCII uppercase and
confirm the large-tied-list test goes red. **lift (1)**:
`per_list_facts_are_computed_once_until_the_lists_change` asserts a private counter `r.preparations`; the "same ranking as
a fresh Ranker" half is behaviour and stays, the counter is the "computed once per open" cost rule
(AGENTS "lightness"): keep the counter only if no bench/memory test covers it; owner/reviewer call.

### Sample of ten smaller files (400-800 lines)

Duplicate scan on 14 files, names read for `startup`, `launcher/scan`. Result: the sampled
files are keep-heavy; the passes there are not worth a batch.

| file | lines | tests | finding | gain |
|------|------:|------:|---------|-----:|
| `daemon/src/startup/tests.rs` | 621 | 35 | the 12 `wanted_*`/`*_wants_*`/`only_the_sources_the_modules_need` tests are one table (modules -> sources wanted); the rest keep | -90 |
| `daemon/src/launcher/scan/tests.rs` | 560 | 23 | `a_non_utf8_override_is_ignored` + `a_non_utf8_name_in_an_otherwise_valid_override_is_ignored` (identical but for `Type=`: two rows) | -6 |
| `center/src/ui/appearance/tests.rs` | 572 | 31 | `every_style_preview_matches_its_snapshot` + `every_block_style_preview_at_80_columns...` (0.71, snapshot tests: keep both inputs) | -8 |
| `daemon/tests/center_surface.rs` | 610 | 17 | `center_a_key_switches_tab` + `center_a_click_on_the_rail_switches_tab` (0.70); `center_a_stop_while_hidden...` + `center_closing_the_box...` (0.73, `#[ignore]`d surface tests: merge saves a sway start) | -30 |
| `common/src/launcher_ipc/tests.rs` | 680 | 36 | 0 duplicate pairs: keep | 0 |
| `daemon/src/session_bus/host/tests.rs` | 622 | 32 | 0 pairs: keep | 0 |
| `daemon/src/quick/vpn/tests.rs` | 575 | 23 | 0 pairs: keep | 0 |
| `daemon/src/sources/dbus/wifi/tests.rs` | 558 | 30 | 0 pairs: keep | 0 |
| `common/src/theme/settings/tests.rs` | 557 | 37 | 0 pairs: keep | 0 |
| `daemon/src/shield/tests.rs`, `hooks/tests.rs`, `osd/tests.rs`, `actions/tests.rs`, `timer/app/tests.rs`, `notify/panel/tests.rs`, `tests/{dbus,media}_private_bus.rs`, `launcher_socket.rs` | 370-760 | 15-43 each | 0 pairs each: keep | 0 |

Conclusion: below about 800 lines a duplicate/useless-test pass pays nothing measurable (0 pairs in
13 of 14 files scanned; about -135 lines over about 6 000 read). The pass stops paying there.

### Test-file ceiling

**Proposed ceiling: 1 500 lines** for any test file (unit `tests.rs`, `tests/*.rs`, helper modules
under `tests/`), with one permanent listed exception.

After the planned merges and splits:

- Files that need the split to come under 1 500 (all are **moves**, own commits):
  `headless_session.rs` (10 578 -> a root of ~400 plus ~12 modules of 500-1 500), `memory.rs`
  (6 164 -> -600 -> a root of ~400 plus ~5 modules), `common/mod.rs` (2 716 -> ~1 100 plus 6 submodules),
  `launcher/model/tests.rs` (2 680 after merges -> 4 files by the production split), `quick/tests.rs` (2 260 -> 4),
  `launcher/view/tests.rs` (2 270 -> 4), `sources/dbus/tests.rs` (1 730 -> 3), `painter/tests.rs`
  (1 720 -> 2: shapes/plots vs glyphs/fonts, along the production split of the painter).
- Files that stay in 800-1 500 and need nothing: `config/tests.rs` (about 1 470 after merges: just under, so
  hold it with the ratchet), `tray_private_bus.rs` (about 1 460), `outputs/control` (about 1 380), `codec`
  (about 1 130), `segments`, `exec`, `nav`, `sni.rs` (1 013), `displays`, `layout`, `wifi`, `notify`, `diagnostics`, `client.rs`
  (about 760 after its table), `pipewire`, `catalog`, `matching`, `notifications_private_bus`, `bt`, `mpris`.
- **Stays above 1 500: `crates/alpheus-daemon/tests/guardrails.rs`, 7 318 lines** (205 tests, frozen
  by the Global Constraints; it also cannot be split safely, Constraint 2 and the `include_str!` reads). It is the
  one listed entry of the ratchet (its own line count may only go down). **Owner decision**: either accept this
  permanent exception, or allow a one-time, test-neutral edit of `guardrails.rs`'s header (module
  declarations, `THIS_FILE` list) so that it can become a directory: that edit loosens nothing but
  is "editing" the file the constraint protects, so it is not proposed without the owner's word.
- If Task 2 does not split a production module, its `tests.rs` stays over 1 500 (Constraint 3) and
  the ratchet lists it with its current size: `launcher/model` 2 811, `quick` 2 412, `launcher/view` 2 360,
  `sources/dbus` 1 883, `painter` 1 788. The batches must therefore take **the production split and the
  tests split of one module in the same batch**.

### Summary

- Counts (29 files over 800 lines, 2 123 tests): keep about 1 860, merge about 233 (-> about 95 tables),
  lift 29 (23 in `quick/tests.rs`, handled as a rule, not a batch), delete 1 proven (`fold_cow_matches_fold_key...`).
- Estimated lines saved: about -2 830 in the 29 files, about -135 in the ten-file sample: about **-3 000
  lines (about 3% of the 97 600 test lines)**. The splits move about 30 000 lines and save none.
- Top 5 test targets, by gain over risk:
  1. memory.rs measurement-protocol helper + wifi/vpn/bt detail tables (-600, low risk, must re-measure on pc-simu);
  2. headless_session.rs boot + rest helpers and its 26-test merges, then the 12-way split (-550, split is a move;
     keeps shutdown tests in the root);
  3. alpheus-launch `client.rs` table of 13 near-identical tests (-150, trivial risk, fast);
  4. sources/dbus + segments + layout tables (-150 / -120 / -90, rendering and protocol inputs kept per row);
  5. the splits of `common/mod.rs`, `launcher/model`, `quick`, `launcher/view`, `painter` along their production
     splits (about 0 saved lines, the biggest "lines an agent reads for one task" gain).

## Ranked targets

Gains are the estimates of the sections above; none is claimed before its batch measures it (B6).
Axes: **lines** (net lines removed), **bytes** (stripped `alpheus-demon`, from the `.text`
attribution of §2), **read** (lines an agent reads for a typical task in that area, before -> after).
Test-side ids (`T-…`) refer to "Test targets" above. Ranked by gain over risk, owner decisions last.

| Rank | ID | What | Where | Lines | Bytes | Read | Risk | Guarding tests | Owner |
|---:|---|---|---|---:|---:|---|---|---|---|
| 1 | SPLIT-08, -09, -10, -15, -16, -21, -26, -32 | Move inline tests to a sibling `tests.rs` (pure moves) | `launch/lib.rs`, `launcher/host.rs`, `dbusrs_bus.rs`, `watch.rs`, `power/mod.rs`, `bt_act.rs`, `outputs/app.rs`, `displays/profiles.rs` | 0 | 0 | 1 100-1 300 -> 450-760 | Trivial | The moved tests themselves (same count) | |
| 2 | T-CLIENT | One table for the 13 near-identical "request sent, old daemon exits 3" tests | `alpheus-launch/tests/client.rs` | -150 | 0 | 910 -> 760 | Trivial | the table, mutations of the 13 | |
| 3 | DEAD-1, DEAD-2, T-FOLD | Delete `LOGIN1`; test-only accessors (DEAD-2, minus `socket_fd`) lifted, or deleted with their assertions only where a covering test is named per item; delete `fold_cow_matches_fold_key…` (covered by `optimized_ranking_matches_a_reference_full_sort_on_a_large_tied_list`) | `sources/dbus/mod.rs`, 11 sites of DEAD-2, `matching` tests | -60 to -80 | ~0 | small | Low | callers quoted in DEAD-2; the covering test | |
| 4 | BIN-2 | Drop `dbus-crossroads`: hand dispatch of the tray watcher on `dbus::Message`, as `router.rs` does | `session_bus/watcher.rs` | +0 to -100 net (crossroads setup out, ~100 glue in) | ~-100 KiB | 250 -> 330 | Medium | `tray_private_bus.rs`, tray unit tests, guardrails | |
| 5 | BIN-1 + SPLIT-01 | `bar.toml` deserialised section by section from `toml::Table`; `config.rs` split along its sections | `daemon/config.rs` (1 980) | +60 to +100 glue | -100 to -250 KiB | 1 980 -> ~650 | Medium | `config/tests.rs` (whole), headless boot, guardrails; every config error message (key path, line, column) identical before and after, pinned by a test added first — a wording change is an **owner decision** | |
| 6 | SPLIT-31, -25, -24, -27, -18, -17 | Splits along an existing free-function seam (with `launcher/view/tests.rs` split alongside SPLIT-24) | `report.rs`, `notify/mod.rs`, `launcher/view.rs`, `codec.rs`, `exec.rs`, `launcher_ipc.rs` | 0 | 0 | 830-1 080 -> 340-700 | Low | the modules' tests, unchanged | |
| 7 | T-MEMORY | One measurement-protocol helper in `memory.rs`, tables for wifi/vpn/bt detail tests (every budget number kept), then split with the root kept at its path | `tests/memory.rs` (6 164) | -600 | 0 | 6 164 -> ~400 + modules | Low-medium (figures must match before/after on pc-simu) | the memory suite itself, guardrails `include_str!` | |
| 8 | T-HEADLESS | Boot and rest-check helpers, 26 merges, then the 12-way split, shutdown tests and `TIMER_POWEROFF_BAR` kept in the root | `tests/headless_session.rs` (10 578) | -550 | 0 | 10 578 -> ~400 + modules | Medium (heavy suite, `include_str!` guardrail) | the headless suite, guardrails | |
| 9 | SPLIT-04 + model tests, SPLIT-05 + quick tests, SPLIT-28, SINGLE-2 + painter | Big `impl` splits, each with its `tests.rs` in the same batch (Test Constraint 3) | `launcher/model.rs`, `quick/mod.rs`, `matching.rs`, `painter.rs` | 0 to -40 | 0 | 1 500-1 900 -> 400-750 | Medium | modules' tests, headless | |
| 10 | T-TABLES | Tables in `sources/dbus`, `segments`, `layout` tests (one row per distinct input) | daemon unit tests | -360 | 0 | small | Low | the tables, B4 mutations | |
| 11 | SPLIT-06, -07, -11, -12, -14, -19, -20, -22, -23, -29, -30, -33, -03, -13 | Remaining splits (some need a read first: -14, -19, -29, -30) | see §2.4 | 0 | 0 | 830-1 900 -> ≤ 800 | Low-medium | modules' tests, headless for `wayland.rs`/`popup.rs` | |
| 12 | DUP-1 | Shared layer-surface glue for six boxed surfaces | launcher, notes, captures ×2, OSD, bubbles | -150 to -300 | small | — | Medium (Wayland, resident path) | headless, memory, each surface's tests | |
| 13 | SINGLE-1 | Eight one-implementor backend traits become concrete types | `alpheus-common/src/backends/*` | -100 to -150 | negligible | — | Low-medium (API across 3 crates) | center tests on `FakeExecutor` | |
| 14 | DUP-2 | Shared integer/array reader behind `Value` and `Prop` (never one enum) | `codec.rs`, `dbusrs_bus.rs` | -80 to -150 | small | — | Medium (privacy cleaning differs on purpose) | codec tests, `dbus_private_bus.rs`, guardrails | |
| — | OWNER-2 | Drop Hyprland and niri support | ~25 files | -1 300 to -1 800 | ~-110 KiB | — | High, visible | — | **owner decision** |
| — | BIN-3 | cosmic-text without `fontconfig` | `alpheus-paint` | ~0 | up to -110 KiB | — | Font alias resolution may change | — | **owner decision** if a font changes |
| — | OWNER-1 | Retire the ignored `[resources] graph` key | `config.rs` | -8 | 0 | — | Old `bar.toml` files would fail to parse | — | **owner decision** |
| — | DUP-3 | Unify the compositor name table (`niri` vs `Niri`) | `sources/mod.rs`, center `diagnostics.rs` | -15 to -20 | 0 | — | Low, but the spelling is visible | — | **owner decision** on the spelling |
| — | T-GUARD | `guardrails.rs` (7 318) as the one permanent ceiling exception, or a test-neutral header edit to make it a directory | `tests/guardrails.rs` | 0 | 0 | — | — | — | **owner decision** (recommended: exception) |
| — | T-TIMING | `glyph_shaping_memo_speeds_up_paint` is a wall-clock test: keep, bound otherwise, or drop | painter tests | — | — | — | Flaky on a loaded machine | — | **owner decision** |

### Proposed batches

- **Lot 3** — the eight pure test moves of rank 1 (one move commit each; `size_ceiling.rs` entries removed).
- **Lot 4** — rank 2, 3 and T-TABLES (rank 10): small deletions and tables, B4 mutations for each.
- **Lot 5** — BIN-2, then BIN-1 + SPLIT-01: the two binary-size targets, measured (B6) one by one.
- **Lot 6** — the free-function splits of rank 6.
- **Lot 7** — T-MEMORY and T-HEADLESS (both heavy suites, both touch the `include_str!` guardrail).
- **Lot 8** — rank 9: the big `impl` splits with their tests.
- **Lot 9 (optional)** — the rest of rank 11.

### Where the pass stops paying

After Lot 8. Ranks 12-14 (DUP-1, SINGLE-1, DUP-2) bring 100-300 lines each at medium risk on the
resident or privacy path; DUP-4 and DUP-5 are not worth a batch (one-line variants each pinned
by a privacy guardrail); test files under 800 lines hold almost no duplicates (13 of 14 sampled
had none). The total expected by Lot 8: about -3 500 to -4 000 lines (mostly tests), -200 to
-350 KiB on `alpheus-demon` (2 to 4 %), and no production file an agent must read above ~800
lines but the generated emoji table and the presets data.
