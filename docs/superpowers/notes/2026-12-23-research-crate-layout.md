# Research: how large Rust projects split themselves into crates

Date: 2026-12-23. Input to §1 and §3 of `docs/superpowers/specs/2026-12-23-alpheus-shell.md` (the crate
split: about 35 crates of at most 10 k lines, a core crate, one crate per feature, shared pure crates).
The owner's criteria, in order: (1) the context one must load to change one feature; (2) long-term
maintainability; (3) lightness: one binary, a 15 MB budget on old hardware.

Method. Every figure in §1 that is not cited from a web page was counted by this note's author from a
shallow, sparse clone (only `*.rs` and `Cargo.toml`) of each repository at the commit given. "Lines"
are all lines of the `.rs` files owned by a package (its nearest `Cargo.toml` with `[package]`):
code, comments, tests and generated tables alike, so they overstate hand-written production code
(rust-analyzer's test fixtures and wezterm's generated Unicode tables are counted). Fan-in is the
number of workspace crates that list a crate under `[dependencies]` (dev-dependencies excluded).
Treat the figures as orders of magnitude, comparable with alpheus's 177 k source + 53 k test lines.

## 0. The short answer

- 35 crates for 230 k lines (one crate per ~6.6 k lines) is the same density as Zed (one per 6.8 k),
  Bevy (7.4 k), helix (7.8 k) and wezterm (6.1 k). It is not an outlier. rust-analyzer is coarser
  (one per 12 k); niri, cosmic-comp, smithay and tokio keep one big crate of 74 to 156 k lines.
- Nobody publishes a "sweet spot" number. The measured effects are: incremental rebuilds get
  faster when the edited crate has few dependents; clean builds barely move (sometimes slower);
  release builds with fat LTO and one codegen unit do not change shape at all.
- What decides whether a split pays is not the count but the graph: a closed vocabulary at the
  bottom, wide independent leaves, one thin top. matklad: "The most important property of a crate
  is which crates it doesn't (transitively) depend on."
- A crate boundary enforces less than the draft assumes. Cargo forbids cycles; it does not forbid
  a leaf from adding a sibling to its `Cargo.toml`, nor `vocab`'s `pub` surface from growing, nor
  a "sealed" trait from being implemented across crates (a truly sealed trait cannot be). Each of
  these needs one cheap test over `cargo metadata` or over the public API.
- Recommendation (§6): keep the shape, count families rather than features, aim for 20 to 30 crates
  in the first wave, treat 10 k as a review trigger not a cap, and add three graph tests.

## 1. How the big projects lay out their crates

| Project (commit, date) | Crates | Total lines | Median | p90 | Largest | Fan-in hubs |
|---|---|---|---|---|---|---|
| rust-analyzer (f7b00e7, 2026-12-21) | 50 | 599 k | 1.9 k | 42 k | `ide-assists` 112 k, `ide` 65 k, `hir-ty` 62 k | `stdx` 25, `syntax` 17, `span` 17 |
| Zed (424843e, 2026-12-20) | 254 | 1.72 M | 1.2 k | 14.6 k | `editor` 195 k, `project` 132 k, `agent_ui` 98 k | `gpui` 166, `util` 118, `collections` 94, `settings` 93 |
| Bevy (10bb771, 2026-12-22) | 104 | 766 k | 2.1 k | 12 k | `bevy_ecs` 127 k, `bevy_pbr` 42 k | `bevy_ecs` 51, `bevy_reflect` 51, `bevy_app` 46 |
| wezterm (d3ea91d, 2026-12-21) | 68 | 413 k | 0.7 k | 10 k | `wezterm-gui` 178 k | `config` 29, `wezterm-dynamic` 27 |
| helix (ffcec2e, 2026-11-30) | 14 | 109 k | 2.4 k | 16 k | `helix-term` 39 k, `helix-core` 21 k | `helix-stdx` 8, `helix-core` 7 |
| tokio | 12 | 197 k | 1.7 k | 9 k | `tokio` 156 k | — |
| niri (e94de14, 2026-12-21) | 4 | 108 k | 6.8 k | — | `niri` 93 k, `niri-config` 11 k, `niri-ipc` 3 k | — |
| smithay | 6 | 128 k | 1.4 k | — | `smithay` 114 k, `anvil` 10 k | — |
| cosmic-comp | 3 | 75 k | — | — | `cosmic-comp` 74 k, `-config` 1 k, `-ipc` 0.1 k | — |
| cosmic-panel | 3 | 20 k | — | — | `cosmic-panel-bin` 19 k | — |
| cosmic-applets (645a634, 2026-12-17) | 19 | 21 k | 0.8 k | 2.1 k | `cosmic-app-list` 3.5 k | — |
| alacritty | 4 | 34 k | — | — | `alacritty` 21 k, `alacritty_terminal` 12 k | — |
| alpheus today | 14 | ~260 k | — | — | `alpheus-daemon` 230 k (177 k src + 53 k tests) | — |

Shape in every large workspace: a long tail of small crates (Zed: 114 of 254 under 1 k lines;
Bevy 38 of 104; wezterm 39 of 68; rust-analyzer 17 of 50) and a handful of 40 to 200 k giants
that nobody split. The giants are where the domain is genuinely entangled (an editor buffer, a
type checker, an ECS, a GUI front end, a compositor's state).

**rust-analyzer.** Flat `crates/` (matklad, "Large Rust Workspaces",
https://matklad.github.io/2021/08/22/large-rust-workspaces.html: a flat layout "makes the most sense"
from ten thousand to a million lines; "the number of crates ... will probably fit on one screen";
virtual manifest at the root; crate name equals folder name; `version = "0.0.0"` for internal
crates; automation in an `xtask` crate). Its `architecture.md`
(https://github.com/rust-lang/rust-analyzer/blob/master/docs/book/src/contributing/architecture.md)
names three **API boundaries**, `syntax`, `hir` and `ide`, and says of the `hir-*` crates that they
"are not, and will never be, an api boundary". The layering is stated as invariants, not as a
diagram: "`syntax` ... knows nothing about salsa or LSP"; "`base-db` knows nothing about cargo";
"`rust-analyzer` is the only crate that knows about LSP and JSON serialization"; "`ide` crate's API
is build out of POD types with public fields"; "core parts ... (`ide`/`hir`) don't interact with
the outside world and thus can't fail". The core API stays small because the boundary crates are
few (3 of 50) and are facades over internal crates that may change freely. Tests are written
against the boundaries only (rust-analyzer, `ide`, `hir`), so internal crates can be reshaped
without rewriting tests. Invariants are `#[test]`s ("There's no additional checks in CI"); the
`xtask` tidy (`xtask/src/tidy.rs`) checks `Cargo.toml` hygiene (internal deps carry a version,
internal dev-deps do not), licences, trailing whitespace, test attributes; no test checks the
dependency direction itself: the invariants live in prose plus review.
Its "utils" crate, `stdx` (3.9 k lines, 25 dependents), has a one-line charter in its `lib.rs`:
"Missing batteries for standard libraries." Nothing domain-specific may enter.

**Zed.** 254 crates, the densest workspace here. The core API is `gpui` (166 dependents), which at
this commit is no longer a path crate: the root `Cargo.toml` pins it from a git repository
(`zed-industries/gpui`, a fixed `rev`). The cost is visible in the hubs: `util` (11 k lines) has
118 dependents and `settings` 93; the top crate `zed` depends on 136 workspace crates and
`agent_ui` on 62. Zed does not keep its top or its utils small; it keeps leaves independent of each
other and pays with hubs. Its release profile is `lto = "thin"`, `codegen-units = 1`, with
`zed = { codegen-units = 16 }` overridden for the top crate; the dev profile sets `codegen-units =
1` for ~30 named single-file crates ("helps make `cargo build` of a whole workspace a bit faster")
and `opt-level = 3` for proc-macro crates. Architecture rules beyond the graph are custom lints in
`tooling/lints/` (`blocking_io_on_foreground`, `entity_update_in_render`, `notify_in_render`). It
uses `cargo-shear` for unused dependencies (comment in `[workspace.lints.cargo]`). CI: a Namespace
case study (https://namespace.so/customers/zed) reports ~20 min uncached and ~40 min release builds,
2 to 3 min cached.

**Bevy.** 104 crates, one per engine subsystem (`bevy_ecs`, `bevy_render`, `bevy_pbr`...), tied by a
facade `bevy_internal` (61 internal deps) re-exported as `bevy`, with cargo features choosing
subsystems. Crates do not call each other's internals: they communicate through the ECS (resources,
events, plugins), which is Bevy's shared vocabulary, the role `alpheus-vocab` plays in the draft.
`bevy_utils` has been emptied over releases (1.2 k lines left, much moved to `bevy_platform`, 5.7 k).
PR #808 (https://github.com/bevyengine/bevy/pull/808) added `bevy_dylib` and the `dynamic_linking`
feature, the author claiming it "easily improve[s] compilation time by 2x" for dev builds. Bevy's
render restructuring proposal (https://hackmd.io/@bevy/H1WOLVqakl) judges a layout on four
criteria: compile-time performance, modularity (coupling to downstream crates), extensibility,
clarity ("how easily relevant code can be found"). A Bevy contributor wrote in 2024 that splitting
"into even more crates would be awful" despite slow compiles (reported in search results; not
re-verified).

**cosmic (epoch, comp, panel, applets).** `cosmic-epoch` is a meta-repository of submodules: one
repository per component. Inside, the compositor and the panel are each one big crate plus tiny
`-config` and `-ipc` crates (the data other programs share). `cosmic-applets` is the closest analogue
to alpheus's features: 19 crates, one per applet, median 0.8 k lines, compiled into **one multicall
binary** whose `main` dispatches on `argv[0]` (`"cosmic-applet-battery" =>
cosmic_applet_battery::run()`), but each applet then runs as **its own process**: the per-process
cost the draft rejects (§3.10). The crate split there buys build isolation, not runtime sharing.

**niri.** Four crates: the compositor (93 k), `niri-config` (11 k), `niri-ipc` (3 k: `clap`,
`schemars`, `serde`, `serde_json` only, so external clients can depend on it), `niri-visual-tests`.
Features gate optional subsystems (`dbus`, `systemd`, `xdp-gnome-screencast`, Tracy). The pattern:
split off the parts other programs read (config, IPC types), keep the Wayland state in one crate.

**smithay.** One 114 k crate with 27 cargo features gating backends and protocol modules, plus
example compositors (`anvil`, `smallvil`). Compositors built on it (niri, cosmic-comp, anvil) keep
their Wayland state in one crate because `delegate_*!` macros implement `Dispatch` on the state type,
which must be local (the draft's §3.9 delegate analysis agrees).

**helix.** 14 crates in a clean stack: `helix-core` (rope, syntax; no UI, no LSP) <- `helix-view`
(editor state; depends on core, lsp, dap, vcs, event) <- `helix-term` (the binary, 8 internal deps).
`helix-core`'s `Cargo.toml` has no `helix-view`, no tokio: the direction is held by the manifest.
`helix-tui` is a separate rendering crate. `helix-stdx` (2.7 k) is the utils crate.

**tokio.** One 156 k crate with fine-grained cargo features, plus `tokio-util`, `tokio-stream`,
`tokio-macros`, `tokio-test`. A Tokio maintainer judged splitting the main crate costly: "more work
for maintainers. More confusing for users" (as quoted in PoignardAzur's "Subcrate dependencies",
https://poignardazur.github.io/2023/01/24/subcrates). The layout is driven by semver and users,
not by build time.

**wezterm.** 68 crates, 39 under 1 k lines (`filedescriptor`, `promise`, `wezterm-bidi`...), many
published independently (`termwiz`, `portable-pty`), and one 178 k `wezterm-gui` that everything
flows into. Hubs: `config` (29 dependents) and `wezterm-dynamic` (27). Splitting happened at
reusable libraries; the application itself stayed big.

**alacritty.** `alacritty_terminal` (12 k, the emulator; no windowing: deps are `vte`, `regex`,
`serde`, `parking_lot`...) and `alacritty` (21 k, the GUI). One split, at the line other programs
(Zed embeds it) reuse.

**Common rule.** None of these projects writes "only depends down" as a checked rule; each gets
it from a few crates whose `Cargo.toml` provably lacks the heavy or upper dependency (rust-analyzer's
`syntax`, helix-core, alacritty_terminal, niri-ipc). The splits that last sit where a second
consumer exists or where a dependency is excluded (no Wayland, no LSP, no tokio).

## 2. The costs, with published figures

**Clean builds.** The crate DAG is "the simplest source of compile-time parallelism Rust has"
(PingCAP, https://pingcap.com/blog/rust-huge-compilation-units), but "anticipated wins due to
increased parallelism are often erased by other factors" and "a project with more crates ... may do
more work on a full recompile". Measured:
- Feldera (https://feldera.com/blog/cutting-down-rust-compile-times-from-30-to-2-minutes-with-one-thousand-crates):
  ~100 k lines of generated code in one crate, ~1,618 s (~27 min) to build, one core busy
  (`LLVM_passes` 1,333 s of 1,483 s); split into 1,106 crates: 150 s on a 64-core machine, ~7 s link
  with mold. A pathological case (generated code, release-equivalent, 128 threads), not a recipe.
- Bevy game "Mine Crawler", ~20 k lines (https://vladbat00.github.io/blog/001-organising-bevy-projects):
  clean build "didn't show any significant difference" after splitting; `-j1` went from 2 m 48 s to
  2 m 56 s (splitting costs ~5 % of serial work).
- nnethercote (2019): the `rustc` crate took "about twice as long as any other crate", the "long
  pole" serialising the build; splitting it was the fix (summarised in search results).
On a 2 to 4 core build machine (alpheus's X230t has 2 cores; pc-simu is the builder) clean-build
parallelism gains are capped by the core count; expect clean dev builds to stay within ±10 %.

**Incremental builds** are where splitting pays, and only for crates with few dependents. The Rust
compiler performance survey 2025 (https://blog.rust-lang.org/2025/09/10/rust-compiler-performance-survey-2025-results):
incremental rebuilds after small changes are "by far the most common complaint"; 55 % wait more
than ten seconds; "splitting larger crates into smaller ones" is among the most effective
workarounds respondents report; but modifying a crate means "all those dependent crates will
currently have to be recompiled" (no "relink, don't rebuild" yet, still experimental). Measured:
- Mine Crawler: a string literal in a UI crate 12.3 s -> 7.1 s; a field in the core crate
  28.7 s -> 24.5 s in one iteration but 8.9 s -> 10.1 s (slower) in another.
- Materialize (https://materialize.com/blog/compile-times-and-code-graphs/): splitting `*-types` out
  of `*-client` crates cut `cargo check` 45 s -> 23 s while test-binary builds stayed 1 m 40 s ->
  1 m 39 s (link-dominated); a new `-types` crate cut an integration-test loop 2 m 12 s -> 53 s.
Lesson: the win is in `check` and in `cargo test -p <leaf>`; a change to a hub (`vocab`) rebuilds
everything above it, exactly as today.

**Linking.** Linking is always "from scratch" (survey). matklad (Fast Rust Builds,
https://matklad.github.io/2021/09/04/fast-rust-builds.html): with n binaries and m libraries linking
work is m × n, "it's better to minimize the number of artifacts"; every file in `tests/` is its own
binary. For alpheus the cost is in `cargo test --workspace`: 35 crates mean ≥35 unit-test binaries,
each statically linking SCTK, cosmic-text and the rest, plus a doctest pass per crate.
matklad's remedy (https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html): one
`tests/it/main.rs` per crate, `doctest = false` / `test = false` where unused. Rust 1.90 made LLD
the default linker on `x86_64-unknown-linux-gnu` (per its release notes), which shrinks this cost.

**Release build, binary size, runtime.** alpheus's release profile is `lto = true` (fat),
`codegen-units = 1`, `strip = true`. Fat LTO merges every crate into one LLVM module, so cross-crate
inlining, dead-code removal and the final code are the same as for one crate; release build time is
dominated by that serial LTO step and is not shortened by a split. Without LTO the boundary does
matter: "Without #[inline], even the most trivial of functions can't be inlined across the crate
boundary" (matklad, https://matklad.github.io/2021/07/09/inline-in-rust.html); since Rust 1.75 rustc
infers cross-crate inlinability for small functions (`rustc_mir_transform/cross_crate_inline.rs`;
the source skips the inference in incremental builds). That affects only debug/test speed here.
Expected binary-size and PSS delta from the split itself: zero to noise. It must still be measured
(§6), because duplicated monomorphisations can survive LTO (next point).

**Monomorphisation across crates.** "monomorphization happens per crate"; "With optimizations, rustc
doesn't share monomorphizations even with direct dependencies"; generics at boundaries can give
"accidentally-quadratic compilation times across many crates" (Fast Rust Builds). Rule: "do not put
generic code at the boundaries between the crates"; thin generic wrapper over a non-generic inner
function; prefer `&dyn Fn` to `impl Fn` by default. `-Zshare-generics` is not needed by hand: rustc's
default is `self.optimize.objective() != OptimizationObjective::Speed` (`rustc_session/src/config.rs`),
so sharing is on for unoptimised builds and off for `opt-level = 3`. Under fat LTO a duplicated
instantiation is usually inlined or discarded, but identical copies under different crate-qualified
symbols are not merged by default; `cargo llvm-lines` and `cargo bloat` show it. For the draft:
`Shell::run<L: Leaf>` and `Many<T, N>` are generic and live at the boundary. `run` is instantiated
only in the shell (fine: one copy per leaf, as today); `Many<T, N>` instantiated in 35 leaves for
the same `T` is the case to watch.

**Proc macros and features.** Proc macros block dependents until built; `serde`'s `derive` near the
bottom of the graph makes every crate wait for `syn` (Fast Rust Builds: keep serialisation in leaf
crates). Feature unification means a leaf enabling a feature of a shared dependency changes it for
all; `cargo-hakari` ("workspace-hack") exists for that and is not worth it at 35 crates.

**The sweet spot.** No source gives one. The observed medians of large workspaces are 1 to 2 k
lines per crate with p90 at 10 to 15 k; the observed giants (40 to 200 k) are left alone. The
measured gains come from moving frequently edited code out from under hubs, not from crate count.

## 3. Crate boundaries as architecture enforcement

What a crate boundary enforces by itself: private items are invisible (`pub(crate)` really means
"this crate"), and the dependency graph is acyclic. What it does not:
- **Edges are one line of `Cargo.toml`.** A leaf may add `alpheus-quick = { path = ... }` and the
  compiler is happy. The draft's "a sibling import is a compile error" holds only while a test says
  which edges may exist. Tools: `cargo-deny` `[bans] deny = [{ name = "x", wrappers = ["y"] }]`
  ("allows specific crates to have a direct dependency on the banned crate",
  https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html); `cargo-deplint` (lockfile plus
  `[[deny]]` rules, used in CI by Materialize); or a plain `#[test]` over `cargo metadata` (the
  rust-analyzer way: invariants are tests). The last needs no new dependency.
- **`pub` grows.** Splitting "often forces bits of code to be public when they'd rather not be
  public" (Materialize). Countermeasures: `unreachable_pub` (warns on `pub` not reachable from the
  crate root); a snapshot of the public API of the hub crates (`cargo public-api`, nightly rustdoc
  JSON, so a nightly toolchain in the dev shell) so growth is a reviewed diff; rust-analyzer's rule
  that a boundary's API is plain data with public fields.
- **Sealed traits do not cross crates.** The sealed pattern (Rust API Guidelines, C-SEALED,
  https://rust-lang.github.io/api-guidelines/future-proofing.html) puts a supertrait in a private
  module of the defining crate, so only that crate can implement the trait. The draft puts three
  "sealed" traits (`Overlay`, `Deadline`, `View`) in `vocab` and has leaves in other crates
  implement them: impossible if sealed, unenforced if not. Pick one: unsealed traits in `vocab`
  plus a test listing the implementors, or no trait (data in an `Out`).
- **Text tests keep their job.** `leaf_front_door_shape` (what a leaf's `pub fn`s may look like)
  is not something visibility can express; it survives the split.

What keeps boundaries clean over years, from the projects above:
- Boundaries chosen at a **dependency exclusion** (no Wayland, no LSP, no tokio) or a **second
  consumer** (niri-ipc, alacritty_terminal, cosmic `-config` crates) last; boundaries chosen by size
  alone get re-merged or ignored.
- **Few API crates, many free internal ones** (rust-analyzer: 3 boundaries of 50; tests only at the
  boundaries).
- A **charter** for the utils crate (`stdx`: "Missing batteries for standard libraries").

What makes them erode:
- **Hubs that accept anything.** Zed's `util` (118 dependents) and `settings` (93), wezterm's
  `config` (29): every crate depends on them, so every change to them rebuilds the world, and they
  attract code because they are reachable from everywhere. Bevy spent releases emptying
  `bevy_utils`. For alpheus the candidates are `alpheus-common` (already `exec`, theme, config,
  compositor detection, IPC) and `vocab`.
- **A top crate that does the work.** Zed's `zed` (136 deps) and `wezterm-gui` (178 k): glue that
  grows logic. The draft's shell with "one glue file per leaf" is the same risk.
- **Residual crates.** A crate "that shrinks to nothing" needs a ratchet (its module count only
  goes down) or it stays.

## 4. Workspace hygiene

- **Inheritance.** `[workspace.package]` and `[workspace.dependencies]` with `x.workspace = true`
  (Cargo 1.64); `[workspace.lints]` with `[lints] workspace = true` in each member (Cargo 1.74).
  alpheus has both already. `cargo-deny`'s `workspace-dependencies` check can fail any member that
  names a version itself.
- **Lints per workspace, few per crate.** Zed denies `dbg_macro`, `todo`, `redundant_clone`,
  `disallowed_methods` workspace-wide and says it does not restrict style rules "as it slows down
  shipping code". Useful additions for a split: `unreachable_pub`, `missing_docs` on hub crates only.
- **Unused dependencies.** Each new crate's `Cargo.toml` accrues stale deps; `cargo-shear` or
  `cargo-machete` (Zed uses cargo-shear), or `unused_crate_dependencies`.
- **Layout.** Flat `crates/`, folder name = crate name, virtual root manifest, `version = "0.0.0"`
  for unpublished crates (matklad). The draft's `crates/leaves/*` is one level of nesting; matklad
  argues against nesting, but a single glob folder is still one screen.
- **Docs per crate.** rust-analyzer puts the bird's-eye view in one `architecture.md` plus `//!`
  crate docs; matklad's ARCHITECTURE.md essay (https://matklad.github.io/2021/02/06/ARCHITECTURE.md.html)
  asks for a codemap and the invariants "expressed as an absence of something". A 40-line
  `AGENTS.md` per crate is cheap; the crate's `//!` doc rendered by `cargo doc` is the other place
  it could live, and is already checked by `RUSTDOCFLAGS="-D warnings"`.
- **Features.** Cargo features suit libraries with external users (tokio, smithay, bevy); in a
  single binary with runtime config they mostly add a test matrix. alpheus's "disabled costs
  nothing" is already a runtime rule.
- **Profiles.** Zed's per-package `codegen-units = 1` for tiny crates in dev, `opt-level = 3` for
  proc macros, and `debug = "limited"`; the survey reports `line-tables-only` debuginfo saving 2 to
  30 %.

## 5. Where a cross-cutting change lands

- rust-analyzer: a change inside `hir-*` stays behind `hir`; a new IDE feature is one module in
  `ide-*` plus its registration; a new LSP request touches the `rust-analyzer` crate and `ide`. They
  keep such changes rare by having few boundaries and POD types at them.
- Zed: a new setting touches `settings_content` (or `settings`) and the feature crate; a gpui
  change touches 166 crates' build, rarely their code. Rare because gpui's surface is entity/context
  APIs that features use, not types they define.
- Bevy: a new subsystem is a plugin crate registered in `bevy_internal`; cross-crate communication
  goes through ECS events and resources, so most features never name another feature's crate.
- niri/cosmic-comp: there are no boundaries inside the compositor; a cross-cutting change is one
  commit in one crate, found by grep: what alpheus has today.

The draft's §3.6 table matches this: a new ask = `vocab` + two leaves + one shell arm. The
evidence says two things to add: (a) a `vocab` change rebuilds all 35 leaves and the shell, so
`vocab` must change rarely (Zed tolerates this for gpui because gpui is stable); (b) the shell
should be the only crate that names every leaf, and must stay glue (rust-analyzer's top crate is
the only one that knows LSP, and does nothing else).

## 6. Recommendations for alpheus

**Number and grouping.** 35 is within the density of Zed, Bevy, helix and wezterm, and the
published costs do not argue against it. What argues for fewer is the fixed cost per crate for one
maintainer: a `Cargo.toml`, an `AGENTS.md`, a unit-test binary, a line in the edge allowlist. Count
**families**, not features: one crate per feature page where the feature stands alone (battery,
power, calendar, notify+dnd, timer, notes, captures, voice, clipboard); one crate per family where
modes share a kit (launcher, quick), splitting a mode out only when it reaches ~5 k lines or brings
a dependency the rest must not have (`launcher-files` with xbel/md5 is a good one; `launcher-calc`
at a few hundred lines is a module). Do not create a "kit" crate with a single consumer. Expect
20 to 30 crates in the first wave, growing toward 35 as families split; that is a better order
than splitting everything at once.

**Size target.** Keep "at most 10 k production lines" as a review trigger, not a cap: the observed
p90 is 10 to 15 k and the giants that stay entangled are legitimate (the launcher's ranking core may
be one). The useful lower bound is ~1 k lines unless the crate exists to exclude a dependency.

**Layering rule.** Write it as edges, check it as a test over `cargo metadata` (no new dependency):
foundation (`common`, `paint`, `surface`) <- `vocab` <- leaves <- `shell`; `sources-*` beside the
leaves; within a family, kit <- modes <- family root; no edge between leaves of different families;
`dbus`, `calloop`, `wayland-*`, `smithay-client-toolkit` only in the crates allowed to name them
(the existing confinement tests, moved to the graph). The test prints the forbidden edge. Keep the
draft's text tests for what visibility cannot express (`leaf_front_door_shape`).

**How the core API stays small.** (1) `vocab` is data only, ≤12 files, with a snapshot of its
public API (or of its `pub` item list, readable without nightly) that a change must update in the
same commit; (2) resolve the sealed-trait contradiction (§3); (3) a charter line at the top of
`alpheus-common` and `vocab` saying what may not enter, in the `stdx` manner; (4) the shell's `Leaf`
and `run` stay `pub(crate)` in the shell; (5) a ratchet on `alpheus-features` (modules only go
down); (6) no generic type at a leaf boundary except `Many<T, N>`, and check its copies.

**Costs to expect.** Release build time and binary: unchanged (fat LTO, one codegen unit), to be
confirmed. Clean dev build: ±10 %. Incremental: faster for a leaf edit (leaf + shell + link);
unchanged or slower for a `vocab` or `common` edit. `cargo test --workspace`: more link steps,
mitigated by `test = false` / `doctest = false` and one integration binary per crate. Disk: one
incremental directory per crate in `target/`. Agent context: bounded by crate + `vocab` + the
foundation APIs, as §3.3 says, provided the edge test exists.

**What to measure** (back to back against the base commit, `docs/measurements.md` method, on
pc-simu, release numbers also on the X230t where it runs binaries):
1. Stripped binary size (8.6 MB today) and start PSS (10.2 MB) with the same profile: any delta
   beyond noise is a monomorphisation or a duplicate dependency feature.
2. `cargo build --timings` clean, dev and release: total and the critical path (is the shell the
   long pole?).
3. Incremental wall time for four edits: a leaf's function body, a leaf's `pub` signature, a
   `vocab` type, a shell glue file; each as `cargo check`, `cargo build` and `cargo test -p <leaf>`.
4. `cargo test --workspace` wall time and the number of test binaries linked.
5. `cargo llvm-lines -p alpheus-shell` (and on one leaf) for `run::<L>` and `Many<T, N>` copies;
   `cargo bloat --crates` diff for duplicated code.
6. `target/` size after a clean dev build.
7. Lines an agent loads for three real tasks (one small leaf, a launcher mode, a new ask), counted
   from the files it opened, against the same tasks today.

## Sources

- matklad, Large Rust Workspaces: https://matklad.github.io/2021/08/22/large-rust-workspaces.html
- matklad, Fast Rust Builds: https://matklad.github.io/2021/09/04/fast-rust-builds.html
- matklad, Inline In Rust: https://matklad.github.io/2021/07/09/inline-in-rust.html
- matklad, Delete Cargo Integration Tests: https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html
- matklad, ARCHITECTURE.md: https://matklad.github.io/2021/02/06/ARCHITECTURE.md.html
- rust-analyzer architecture: https://github.com/rust-lang/rust-analyzer/blob/master/docs/book/src/contributing/architecture.md
- Rust compiler performance survey 2025: https://blog.rust-lang.org/2025/09/10/rust-compiler-performance-survey-2025-results
- nnethercote, perf book, compile times: https://nnethercote.github.io/perf-book/compile-times.html
- Parallel front-end: https://blog.rust-lang.org/2023/11/09/parallel-rustc/
- PingCAP, Rust huge compilation units: https://pingcap.com/blog/rust-huge-compilation-units
- Feldera, 1,106 crates: https://feldera.com/blog/cutting-down-rust-compile-times-from-30-to-2-minutes-with-one-thousand-crates
- Materialize, compile times and code graphs: https://materialize.com/blog/compile-times-and-code-graphs/
- Organising Bevy projects (Mine Crawler): https://vladbat00.github.io/blog/001-organising-bevy-projects
- Bevy dynamic linking PR #808: https://github.com/bevyengine/bevy/pull/808
- Bevy render crate proposal: https://hackmd.io/@bevy/H1WOLVqakl
- PoignardAzur, Subcrate dependencies: https://poignardazur.github.io/2023/01/24/subcrates
- Zed CI (Namespace): https://namespace.so/customers/zed
- cargo-deny bans: https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html
- cargo-deplint: https://lib.rs/crates/cargo-deplint
- Rust API Guidelines, sealed traits: https://rust-lang.github.io/api-guidelines/future-proofing.html
- rustc `share_generics` default: https://github.com/rust-lang/rust/blob/master/compiler/rustc_session/src/config.rs
- rustc cross-crate inlining: https://doc.rust-lang.org/nightly/nightly-rustc/src/rustc_mir_transform/cross_crate_inline.rs.html
- Repositories counted (Cargo workspaces at the commits in §1): github.com/rust-lang/rust-analyzer,
  zed-industries/zed, bevyengine/bevy, wezterm/wezterm, helix-editor/helix, tokio-rs/tokio,
  YaLTeR/niri, Smithay/smithay, pop-os/cosmic-comp, pop-os/cosmic-panel, pop-os/cosmic-applets,
  pop-os/cosmic-epoch, alacritty/alacritty.
