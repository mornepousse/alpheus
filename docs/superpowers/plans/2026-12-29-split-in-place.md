# Split in place (steps 1 to 3) Implementation Plan

> **For agentic workers:** run in batches (AGENTS.md, "Token economy"): moves are scripted by the
> orchestrator, an implementer takes the design tasks of a batch, one review at the end of the
> branch.

**Goal:** Inside the present repository, cut the code into four products so that each builds and
tests with its own crates and core only, with no visible change.

**Architecture:** `alpheus-common` keeps only what two products share. The shell–center protocol
and the shared readers go to a new crate `alpheus-ipc` (shell group), the center-only modules to
`alpheus-center`, polkit's request to `alpheus-polkit`. The last compile-time links between
products become run-time ones, the layer check learns the groups, and the crates move into one
folder per product.

**Spec:** `docs/superpowers/specs/2026-12-29-split-by-product.md`

## Global Constraints

- No run-time contract of the spec changes (C1 to C14): socket path and `alpheus-launcher/1`
  header, reply bodies, file names and formats, binary names and arguments, folder names.
- No visible change: same messages, same files read and written, same programs started.
- Groups: **core** = alpheus-common, alpheus-base, alpheus-paint, alpheus-surface; **shell** =
  alpheus-daemon, alpheus-launch, alpheus-ipc, alpheus-arch and every crate only they use (the
  spec's table); **control** = alpheus (bin), alpheus-center; **guard** = alpheus-lock,
  alpheus-polkit, alpheus-polkit-prompt, alpheus-keyring-prompt, alpheus-pinentry,
  alpheus-wifi-qr, alpheus-card.
- Allowed edges between groups: any group → core; control → alpheus-ipc. Nothing else.
- Restructuring rule (2026-12-21): checks at the end of a batch, not per move; the one piece of
  new logic (the Wi-Fi card lookup, C1) is tested first.
- A move is its own commit. No re-export to keep an old path alive: callers name the new path.
- Heavy suites on pugin or pc-simu-vpn; locally one compilation at a time, `-j 8`.

## Review Focus

1. A center built from the cut tree talks to a daemon built from the old tree: the protocol's
   bytes are pinned as golden fixtures before anything moves (A1).
2. The lock and the cards read theme.toml, bar.toml `[font]` and the mode file as before: the
   theme tests stay in core and pass unchanged.
3. The Wi-Fi card is found on the `PATH`; when it is missing, the center's Share row and the
   Tools item hide (C1).
4. The dnd state file keeps its name and folder after `DND_FILE` moves (A2).
5. The guard tests that leave `alpheus-daemon/tests` still run: same test count before and after
   (C2).

Batch end check (each batch): `cargo clippy --workspace --all-targets -D warnings` and
`cargo test -q -p alpheus-arch` locally; workspace tests and the headless suite on the build
machine.

---

## Batch A: the protocol leaves core

Order (found while running A1): B1 runs before A2 and A3, because core's center modules use the
protocol and the readers; moving those first into alpheus-ipc, which depends on core, would be a
cycle. Order: A1, B1, A2, A3, B2.

### Task A1: `alpheus-ipc` and the protocol's golden fixtures (implementer)

- Create `crates/shell/alpheus-ipc` (depends on alpheus-common and alpheus-base only); its row in
  `CRATES` of `crates/shell/alpheus-arch/tests/it/edges.rs`.
- Test `crates/shell/alpheus-ipc/tests/golden.rs`: for each verb of `launcher_ipc::verbs` and each reply
  body of `wire`, a fixed value encodes to the bytes of `tests/golden/<name>.bin` and decodes back;
  a sample `displays.toml` and bar.toml's `[quick]` and `[power]` tables read the same (C5, C7).
  The fixtures are recorded once from the present code by an `#[ignore]`d `record_golden` test.
- Until A2, the test names `alpheus_common::…`; A2 changes only its `use` lines.

### Task A2: the protocol modules move (orchestrator, scripted)

- `crates/core/alpheus-common/src/{launcher_ipc, wire, center_control, dnd}`, `settings` but its
  `keys` (`theme::saved` reads them, and theme stays in core), and
  `backends/daemon.rs` → `crates/shell/alpheus-ipc/src/`; callers' imports and `Cargo.toml` follow.
- `DND_FILE` → `crates/core/alpheus-base/src/files/state_file.rs` (base already re-exports it); a test
  beside it pins the old literal.
- One commit per module.

### Task A3: the shared readers move (orchestrator, scripted)

- To `crates/shell/alpheus-ipc/src/`: `displays`, `radios`, `backends/{sound, bluetooth, network}`,
  `backends/power/{session_commands, action, keep_awake, raw_toggle}`, `config/{power_menu, terminals}`,
  `diagnostics/query/preset.rs`. One commit per module.
- `radios/quick_argv.rs` keeps one definition of the command lines (grep shows one).
- Batch end check.

## Batch B: core keeps only what two products share (orchestrator, scripted)

### Task B1: the center's modules move to `alpheus-center`

- `alpheus-common/src/config/center` → `alpheus-center/src/config/`; `diagnostics` → `alpheus-center/src/diagnostics/`; the rest of `backends` (airplane, battery,
  brightness, diagnostics, displays client, energy, env, kbd, night, notifications, portal, power
  but `session_commands`, `action`, `keep_awake` and `raw_toggle`, which go to alpheus-ipc with
  `session_commands` in A3; set, settings, shield) → `alpheus-center/src/backends/`. `query` goes
  too, all but `preset`, which A3 moves to alpheus-ipc.
  `backends::{error, result}`, `config::{font, toggle_state, toml_errors}` stay in core.
- `crates/shell/alpheus-daemon/tests/wiki.rs` (it reads `config::center::Config`) →
  `crates/control/alpheus-center/tests/wiki.rs`.
- `crates/control/alpheus-center/src/lib.rs`: the re-exports of core's modules become `mod` declarations.
- Core tests that use a moved module move with it or are split (`files/read.rs`,
  `files/replace.rs`, `config/tests/{argv,window,terminals,power_menu}.rs`,
  `tests/connect_now_descriptors.rs`).
- A module a shell crate still names (grep `alpheus_common::backends::<m>` outside the center)
  stops its move: it belongs to alpheus-ipc instead.

- `wiki.rs` moved whole in B1 (118db0229), but it also reads bar.toml and launcher.toml through
  alpheus-config (shell): before D1 it is split, the bar, launcher and theme examples back in
  the daemon's tests, the config.toml examples in the center's.

### Task B2: polkit's request and the retired-key helper

- `alpheus-common/src/polkit_request` → a new crate `crates/guard/alpheus-polkit-request` (no
  dependency, guard group): a module of alpheus-polkit would have made the prompt depend on the
  agent and its D-Bus, which `the_polkit_prompt_carries_no_dbus` forbids.
  `config/retired` → `crates/shell/alpheus-config/src/`.
- Batch end check.

## Batch C: the last compile-time links become run-time ones

### Task C1: the Wi-Fi card is found on the `PATH` (implementer, tests first)

- One lookup `fn wifi_qr_program(path_dirs: &[PathBuf], beside: &Path, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf>`
  in `crates/shell/alpheus-ipc/src/radios/wifi_qr.rs`, used by `radios/quick_argv.rs` and
  `crates/control/alpheus-center/src/app/center/run/mod.rs`; the old beside-only lookups go.
- Tests: found in the first `PATH` folder that has it; beside the program when no `PATH` folder
  has it; `None` when neither; a center with `None` shows no Share row and no Tools item.
- `crates/guard/alpheus-wifi-qr/src/network/nm.rs`: its own `valid_uuid`, so it no longer names
  `alpheus_common::backends::network`.

### Task C2: the guard tests leave the daemon (orchestrator, scripted)

- Create `crates/guard/alpheus-guard-tests` (test-only, `publish = false`, empty `lib.rs`, guard group).
- Move `crates/shell/alpheus-daemon/tests/{keyring_prompt_headless, pinentry_headless,
  polkit_prompt_headless, wifi_qr_headless, keyring_memory, pinentry_memory, polkit_memory,
  wifi_qr_memory, polkit_private_bus, guardrails_keyring, guardrails_polkit, guardrails_wifi_qr}.rs`,
  `tests/common/{gcr_client, pinentry, locker}.rs` and `tests/support/polkit.rs` to its `tests/`;
  copy the sway harness parts they call (`tests/common/{mod, sway, drive, images, fixtures}.rs`),
  trimmed.
- `crates/shell/alpheus-daemon/Cargo.toml` drops its dev-dependencies on alpheus-keyring-prompt and
  alpheus-card.
- `crates/core/alpheus-common/tests/boundaries.rs`: each assertion goes to the group whose crates it
  names; core keeps its own.
- On the build machine: `cargo test -p alpheus-guard-tests -- --include-ignored --list` counts the
  same tests the moved files had. Batch end check.
- As done: no test calls `drive`, `images` or `fixtures`, so they were not copied. The one test that
  started the daemon (the prompt's dim) covers sway's own bar instead. The two site pictures of
  guard cards moved too, and the daemon also drops alpheus-polkit-request. `alpheus-lock` and
  `alpheus-common/tests/durability.rs` still include daemon test files by `#[path]`: D2 to settle.
- D2 as done: each of the two has its own trimmed copy. A test that reads another crate's files now
  finds it by name (`alpheus_common::workspace`), so the move commits rewrote paths only. Guardrails
  that still read across products by design: core's durability and argv rules (the whole workspace),
  the daemon's read of the control center's tab slugs.

## Batch D: the groups are checked, then get their folders

### Task D1: the layer check knows the groups (orchestrator)

- `crates/shell/alpheus-arch/tests/it/edges.rs`: a group beside each row of `CRATES`, and
  `no_crate_names_another_product`: a crate's normal and dev dependencies are in its group or in
  core, plus alpheus-ipc for control. Run on the tree before Batch C, it names the daemon's
  dev-dependency on alpheus-card; after, it passes.

### Task D2: one folder per product (orchestrator, scripted)

- `crates/<name>` → `crates/<group>/<name>` for `core`, `shell`, `control`, `guard`; one commit
  per group, `git mv` and the path rewrites only: workspace `members` and path dependencies,
  `flake.nix`, the CI, `tests/ignored.sh`, and the paths cited in the docs (a script rewrites
  `crates/<name>` → `crates/<group>/<name>`; `git grep` shows none left).
- `nix build .#alpheus-demon .#alpheus .#alpheus-launch` on the build machine after the last.

### Final

- Workspace tests, headless and private-bus suites on the build machine; one whole-branch review;
  the owner's go to merge.
- Then the owner's decision point: a few weeks of `git log --name-only` by group, to see whether
  changes stay within one product, before any separate repository. From the merge commit
  `<m>`, the number of commits that touch 0, 1, 2, 3 or 4 product folders:

  ```sh
  git log --format='@%h' --name-only <m>..main | awk -F/ '/^@/{if(c!="")print c, n; c=substr($0,2); delete g; n=0; next} $1=="crates" && NF>2 && !($2 in g){g[$2]=1; n++} END{if(c!="")print c, n}' | awk '{t[$2]++} END{for(k in t) print k" groups: "t[k]" commits"}'
  ```

  Mostly "1 groups" says the products already live apart; many "2 groups" or more (core aside)
  says a repository per product would cost a release dance per change.

- Done (2026-12-30): every task, the whole-branch review and its fixes; on the build machine the
  workspace tests (7325), the daemon's headless suite (384), the lock's (31), the private-bus
  suites, the guard tests (debug; their memory tests in release), `nix build` of every package and
  `nix flake check`. Sizes against main: `alpheus-demon` +11 KB, `alpheus` +27 KB (0.95 %), the
  other binaries unchanged.
