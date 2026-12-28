# Lighten alpheus: less code, cheaper changes, useful tests — design

Date: 2026-11-30. Status: draft, for the owner's review.

## Intent

alpheus must stay cheap to evolve. Today the cost of a change is paid in tokens: an agent reads
large files, rewrites tests that pin internal details, and works around code that no longer earns
its place. The owner wants that cost down, and wants it to stay down over time.

Memory follows the same slope. The owner's live daemon (2026-11-30, `smaps_rollup`): Pss 11.7 MB,
of which `Pss_File` 8.5 MB, `Pss_Anon` 2.1 MB, `Pss_Shmem` 1.1 MB (Rss 16.2 MB is what `htop`
shows, shared libraries counted in full). Three quarters of the cost is mapped code: the stripped
daemon binary is 8.8 MB. Less code, fewer dependencies and less monomorphisation lower
`Pss_File`; the RAM goal and the maintenance goal are one goal.

Starting point: ~178k lines of Rust; `alpheus-daemon` 137k (89k production, 48k unit tests),
38k lines of integration tests; 34 production files and 29 test files over 800 lines; 276 crates
in `Cargo.lock`. Compiler-visible dead code is already near zero (5 `allow(dead_code)`), so the
target is code that compiles and can run but no longer serves.

## Goals

1. **Less useless code**: duplication between crates, single-implementation abstractions, dead
   compatibility paths, replaceable dependencies.
2. **Smaller reading units**: large files split so an agent reads only what its task touches.
3. **More useful tests** (definition below): fewer lines, same or better protection.
4. **Lower `Pss_File`** as a consequence, measured, never at the cost of `Pss_Anon` or wake-ups.
5. **Gains that hold**: two rules in `CONTRIBUTING.md`, each enforced by a guardrail test.

## Non-goals

- **No product-visible change.** Every feature, key, default, CLI flag, D-Bus name, rendering and
  log word stays as it is. A review of which features to keep (option B of the conversation) is a
  later, separate design, only if this pass is not enough.
- No Cargo features to compile parts out (option C): every combination is code to maintain.
- No whole-repo sweep for uniformity's sake (option B of the approaches): code that yields nothing
  measurable is left alone.
- No rewrite of a subsystem in a new style; moves, merges and deletions only, plus the minimum
  glue they need.

## Anti-goals (failure even if it "works")

- A guardrail test loosened, a privacy log rule weakened, or a budget bound raised.
- A test removed without the behaviour it protected being covered elsewhere.
- A lot that costs more tokens than it saves over the next few features (the 0.2.0 lesson).
- A new dependency, thread, timer or poll introduced by the cleanup.

## The useful-test criterion (settled with the owner)

- **Useful**: protects something seen or a project rule (a rendering, a D-Bus message, a budget,
  a privacy guardrail, a config default), and fails only when that behaviour changes. A refactor
  that keeps behaviour does not break it.
- **Useless**: pins an internal detail (a private field, the call order of a helper), or repeats
  another test with a different value without covering a new case. It breaks on every refactor,
  costs reading and rewriting, and protects nothing.

Each test file is sorted into: **keep**, **merge** (into a table-driven test), **lift** (rewrite at
the behaviour level, through the module's public surface), **delete** (covered elsewhere; the
covering test is named in the commit). Kept and rewritten tests still prove they bite by mutation,
as `CONTRIBUTING.md` requires.

## Approaches considered

1. **Measured inventory first, then batches by gain** — *chosen.* One read-only pass ranks
   targets; then batches of 3–5 targets, each measured against `main`. Attacks what pays most,
   every gain is proven, can stop at any time with gains banked. Cost: one session before the
   first visible gain.
2. **Architecture rules first, applied everywhere.** Uniform, but the most expensive in tokens,
   churns code that yields nothing; repeats the 0.2.0 mistake.
3. **As you go** (each feature lot cleans what it touches). Nearly free, but slow, unmeasured,
   and large untouched files stay large.

The owner chose 1, with two rules borrowed from 2 (below).

## Design

### Phase 1 — inventory (read-only, one session)

Produces `docs/superpowers/audits/2026-11-30-lighten-inventory.md`, a ranked list of targets.
Inputs, all from the build machine, release profile:

- **Binary weight**: `cargo bloat --release --crates` and `-n 50` on `alpheus-demon` (dev tool,
  run through `nix shell`, never a dependency of the workspace). Also for `alpheus`,
  `alpheus-surface`, `alpheus-launch`.
- **Dependencies**: `cargo tree -d` (duplicate versions), and per direct dependency what it
  brings and what replacing it would cost.
- **Duplication**: logic present in more than one crate (config parsing, theme, drawing helpers,
  D-Bus codecs between `session_bus` and `sources/dbus`, center vs surface), and single-impl
  traits or wrappers.
- **Dead paths**: compatibility branches for compositors or tools no longer supported by
  `docs/compositors.md`, fallbacks no caller reaches (checked by reading callers, not guessed).
- **Large files**: every production file over 800 lines, with a proposed split along existing
  seams.
- **Tests**: every test file over 800 lines, and a sample of the rest, sorted keep / merge /
  lift / delete.

Each target in the inventory carries: what, where, estimated gain on three axes (lines,
stripped binary bytes, **lines an agent reads for a typical task in that area**), risk, and the
tests that guard it. Ranked by gain over risk. The owner reads the inventory before any batch.

### Phase 2 — batches

The plan (next phase of the flow) turns the top of the inventory into batches of 3–5 related
targets, on one branch. Per batch:

- Behaviour preserved: the full test suite, the headless suite and the guardrails pass before and
  after; a moved test keeps its assertion.
- Measured back to back against `main` per `docs/measurements.md`: stripped binary size, startup
  and steady PSS (`Pss_File`, `Pss_Anon`) of the daemon, and the non-resident parts touched
  (`alpheus`, `alpheus-surface`, `alpheus-launch`). Lines removed, per crate.
- A move or rename is its own commit (AGENTS.md); deletions and merges each their own commit.
- `docs/` updated where it names a moved file; `docs/measurements.md` gets one row per batch.

The pass stops when the next targets of the inventory no longer pay for their batch, or on the
owner's word.

### The two lasting rules

Written in `CONTRIBUTING.md`, each enforced by a test in
`crates/alpheus-daemon/tests/guardrails.rs` (or a workspace-level test if it fits better):

1. **Useful tests**: the criterion above, as text. Not machine-checked; the reviewer agent's
   checklist (`.claude/agents/alpheus-reviewer.md`) gains it.
2. **File size ceiling, as a ratchet**: a production `.rs` file may not exceed 800 lines. Files
   over it today are listed in the test with their current size as their own ceiling; the list
   may only shrink and a listed size may only go down. A new file over 800 fails. Test files get
   the same ratchet at a higher ceiling (builder decides the figure from the inventory, ≤ 1500).

## Constraints

- AGENTS.md rules throughout: fakes and private buses, no session tool called for real, no touch
  of the owner's daemon, no `flake.lock`, English, one change per commit, branch only, merge on
  the owner's go.
- Heavy verification (release builds, memory suite) on pc-simu, at `nice -n 19`.
- Token economy: one implementer and one reviewer per batch, small agents (~150–250k tokens);
  the inventory is one agent or the orchestrating session itself, not a swarm.

## Calls made in writing (owner may correct)

- `cargo bloat` runs through `nix shell nixpkgs#cargo-bloat`; `flake.nix` is not touched. If it
  does not build, `nm --size-sort` on the unstripped release binary.
- The ratchet is a **new** test file, `crates/alpheus-daemon/tests/size_ceiling.rs`, walking every
  crate of the workspace (reusing `guardrails.rs`'s file walker); the existing guardrails are not
  edited.
- An inventory item that would remove or change anything visible (including a compositor path)
  is marked **owner decision** and is not batched without the owner's word.
- A pure file split or move changes no binary: it is measured once per batch, not per commit.
- Heavy checks run on pc-simu over ssh, reading results; no new session is started there.
- The deletion rule (covering test named in the commit) is kept, stricter than the repo default.

## Left to the builder

- The exact seams of each file split, within the inventory's proposal.
- Which duplicated implementation survives a merge (the simpler one that passes all tests).
- The test-file ceiling figure (≤ 1500), set from the inventory: the largest test file that stays.
- The format of the inventory table.

## Success

- Fewer lines in production and tests, reported per crate; stripped daemon binary and
  `Pss_File` down, `Pss_Anon` and wake-ups not up.
- No file over its ratchet ceiling; the two rules in `CONTRIBUTING.md`.
- No guardrail, budget or behaviour test weakened.
