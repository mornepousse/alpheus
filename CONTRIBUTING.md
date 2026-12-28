# Contributing

Thank you for looking. alpheus is a small, light desktop shell, and a change
is judged on correctness first, then on what it costs in memory, threads and
wake-ups. This page holds every rule a contributor follows, each stated once.
For the shape of the code read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md);
for the words, [`docs/GLOSSARY.md`](docs/GLOSSARY.md).

## What is accepted

- **Lightness first.** A feature that is not enabled costs nothing: no thread,
  timer, wake-up, allocation or file read. A new module is absent from the
  process unless it is in `modules`.
- **No heavy dependency for configuration or convenience.** A new crate needs a
  reason written in the pull request and a measured cost. Prefer a crate
  already in the tree. The tree has no async runtime and must not gain one.
- **Personal setups stay out of the code.** Nothing specific to one machine or
  one distribution's scripts is hard-coded; every command is configurable and
  has a neutral default.
- **Guardrails hold.** alpheus handles no sleep or `dpms`, changes the
  compositor only through configurable commands, with three exceptions, each in
  one file (`zwlr_output_configuration_v1` in `features/displays/wlr.rs`, the
  clipboard's own selection in `features/clipboard/control.rs` and the night light's
  gamma ramps in `features/auto/gamma/mod.rs`), never manages output
  power, and keeps nothing resident while unused. The guardrail tests are
  `crates/alpheus-daemon/tests/guardrails.rs`,
  `crates/alpheus-center/tests/guardrails.rs` and
  `crates/alpheus-common/tests/boundaries.rs`. A change leaves them untouched
  or makes them stricter; it never loosens one to pass. If a guardrail looks
  wrong, open an issue first.
- **Settled decisions** are in [`docs/decisions.md`](docs/decisions.md). A
  change that reverses one says so and says why.

## The rules

- **English only.** Code, comments, docs, commit messages, logs and UI strings.
- **Tests first, and tests that bite.** Write the test, run it, and see it fail
  for the right reason. Make it pass with the least code. Then mutate the code
  on purpose (invert a condition, drop a call, change a constant), see the test
  go red, and restore. A test that stays green under a mutation of the thing
  it covers is not testing it; say so in the pull request and add the smallest
  test that bites.
- **Useful tests.** A test protects something seen or a project rule (a
  rendering, a D-Bus message, a budget, a privacy guardrail, a config default)
  and fails only when that behaviour changes. A test that pins an internal
  detail (a private field, the call order of a helper), or repeats another with
  a different value and no new case, is not useful: merge it into a table,
  lift it to the module's public surface, or delete it. A deleted test is
  covered by another, and the commit body names that test.
- **File size ceiling.** A production `.rs` file has at most 800 lines and a
  test file at most 1 500. `crates/alpheus-daemon/tests/size_ceiling.rs` lists
  the files over their class ceiling with their own size; `guardrails.rs` is
  the one permanent exception. An entry only goes down. A big file is split,
  never its ceiling raised.
- **Never a real session tool in a test.** These tools act on the machine that
  runs the tests, so a test never starts one for real: `wpctl`, `nmcli`,
  `bluetoothctl`, `rfkill`, `systemctl`, `journalctl`, `coredumpctl`,
  `systemd-analyze`, `loginctl`, `alpheus-lock`, `systemd-run`, `brightnessctl`,
  `powerprofilesctl`, `pw-dump`, `usbguard`, `pkexec`, `wm-set`, `alpheus-wm`, `shell-ctl`,
  `wl-copy` and `xdg-open`, and any command a user configures. Everything goes
  through the injectable `Executor` (`alpheus-common::exec`); tests use
  `FakeExecutor`, which answers "not found" to any command it was not
  programmed for, and assert the exact command line.
- **Fakes and private buses only.** Tests never touch the real session or
  system D-Bus, the real compositor, or the real user's files. Use the fake
  bus, a private `dbus-daemon`, the fake compositor sockets, temporary
  directories, or the headless harness in `crates/alpheus-daemon/tests/common`
  (a disposable sway with a cleared environment and its own runtime
  directory). `wtype`, `grim` and `wl-copy` are used there only against that
  sway.
- **Anonymized fixtures.** A capture from a real machine is scrubbed before it
  is committed: Wi-Fi names, VPN names, MAC and IP addresses, device names and
  serials, host names, user names, monitor models. Use neutral invented values.
  A raw capture is never committed.
- **Budgets.** Total resident memory of everything alpheus runs stays at or
  below 15 MB at rest (`docs/decisions.md`, "Everything alpheus keeps resident fits in 15 MB at rest"); the control center's first render stays under 100 ms; the
  daemon makes no wake-up at rest apart from planned timers. Anything that
  becomes resident (a thread, a timer, a connection, a cache) is measured by
  the release memory suite, which refuses debug builds:

  ```sh
  nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1
  ```

  The tests live in `tests/memory.rs` and in the modules of `tests/memory/`; a test there is named by
  its path (`--exact startup_tray::pss_under_budget_and_stable`), and `-- --list` prints them all.

  Build the commit before and after in separate target directories, run the
  same test back to back (three times is the habit) and compare deltas, never
  absolute figures: PSS drifts by about half a megabyte between boots. Leak
  bounds read anonymous memory. Record the result in
  [`docs/measurements.md`](docs/measurements.md), which also gives the method.
- **Every part is measured, resident or not.** Every change measures the RAM
  of every part it touches, not only the resident daemon's: the control center
  (`alpheus`) and `alpheus-launch` have their own release memory tests, run the
  same way (`docs/decisions.md`, "Every part is measured, resident or not"):

  ```sh
  nix develop -c cargo test -q --release -p alpheus --test memory -- --include-ignored --test-threads=1
  nix develop -c cargo test -q --release -p alpheus-daemon --test launch_memory -- --include-ignored --test-threads=1
  ```
- **One logical change per commit**, with a subject that states
  what the change does as a short statement, behind a `type(scope):` prefix
  (`docs: the bar page in the house layout`, `fix(tui): Dvorak navigation keys
  off by default`), and a body that says why. A
  move or rename is its own commit and changes nothing else.
- **When code is tidied.** A new feature is a leaf crate or a module of a family crate (below). A small fix tidies only
  the functions it changes and moves nothing. A move and a change are never in one commit. The
  layout is in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
- **Moves are scripted.** The daemon was split into layered crates this way
  ([`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), "Crates"), and a later move follows it. A move
  is the orchestrator running `scripts/split/move.sh` (a `git mv` and a rewrite map of paths,
  checked by `cargo check`), committed as `refactor(<crate>): move X (scripted)`. Its commit is
  the script's output and nothing else, and a commit that changes code moves nothing;
  `tests_are_kept` in `alpheus-arch` checks that a move kept every test. A move that does not
  compile after its map is a knot, cut by hand in a commit of its own.
- **Ratchets.** `crates/alpheus-daemon/tests/ratchets.rs` counts what makes the daemon costly to
  read: `App`'s fields, methods and free functions, the files at the daemon's root and the
  functions over 60 lines. Each figure only goes down: a count that rises fails, and one that
  falls asks for its constant to be lowered. The `App` counts are reported, not targeted. Inside
  the daemon they count the glue: `App` named under `features/` outside the glue files, one
  feature reaching another's object
  ([`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), "The ratchets"). Between crates, a
  manifest and the judge's edge test (`cargo test -q -p alpheus-arch`) do that work: a leaf cannot
  name `App` or another leaf, so nothing is left to count there.
  A ratchet changes only in a judge commit ("Files and who may edit them").
- **A new feature is a leaf.** Its pure half is `crates/alpheus-<name>`, or a module of a family
  crate when it is small, at layer L5; its glue is `crates/alpheus-daemon/src/features/<name>/`. The
  crate depends only on the layers below it (the edge test of `alpheus-arch` fails otherwise). It never names `App`,
  never touches another feature's state and never touches `App`: its manifest cannot name
  `alpheus-daemon`. It takes explicit arguments and returns its own small `Out`, which the root
  maps in one mapper of `startup/route/`. The root holds one field of the leaf's type, its
  Wayland glue and that mapper, and nothing else new goes on `App`: no method, no free function
  over `App`. Its crate is created by the orchestrator (the `alpheus-arch` table line is a judge
  edit). What two leaves share goes down, never sideways: plain data to `alpheus-vocab`, a model a
  reader fills to `alpheus-sources`, shared drawing and command launch to `alpheus-bar`; each
  crate's `AGENTS.md` says what it holds. A popup or overlay
  is asked of the host and answered by event; the keyboard, the repaint and the overlay
  exclusion are derived by the refresh pass, not commanded. The rules and invariants are in
  [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), "How a feature is laid out" and "The rules of
  the root".
- **Where tests go.** Beside the code they test, in the same crate: the foot of the file while
  they are short, then a `tests.rs` beside the folder's `mod.rs`, a `<subject>_tests.rs` for a
  subject of its own, or a `tests/` folder inside the module for a big suite
  ([`docs/STYLE.md`](docs/STYLE.md), rule 8). A leaf's tests need no Wayland and no `App`; a test
  that needs them belongs to the glue, in the daemon. A test that reads source files or runs the
  binary is in a crate's `tests/`.
- **What the judge asks of something new.** `crates/alpheus-arch` holds only tests; a missing row
  fails with its name. A new crate has its layer in `CRATES` (`every_crate_is_classified`), an
  `AGENTS.md` of at most 25 lines (`every_crate_has_a_short_page_for_agents`) and, when the daemon
  links it, its row in the lists the guards read
  (`every_crate_the_daemon_links_is_moved_or_says_why_not`). A new file of a leaf is under the
  no-thread and no-panic guards
  (`every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`). A new socket
  request or bar module is classified in `crates/alpheus-arch/classify.toml`
  (`every_request_is_classified`, `every_module_is_classified`), and a new log word is in the
  golden list (`every_log_word_is_golden`). A document names only paths and tests that exist
  (`the_living_documents_name_only_what_exists`). The steps of a new feature are in
  [`AGENTS.md`](AGENTS.md) ("The code") and [`docs/adding-a-module.md`](docs/adding-a-module.md).
- **Restructuring.** When a plan moves code toward that target, the owner's rule applies: tests
  run at the end of a batch (clippy, workspace tests, fmt), not at each step, and a move needs no
  mutation proof. New design logic is still tested first and mutated once, at the end of its
  batch. Identical behaviour is not required; each behaviour change is listed in the batch's
  report. The owner's decisions in `docs/decisions.md` and the panic guards are kept.
- **A move keeps the guardrails.** A file that leaves a folder a guardrail scans by prefix joins
  the scan by name or by its new folder, and a moved file is named in every list that named it; a guard never skips a
  file it cannot find. A moved file takes the short header of [`docs/STYLE.md`](docs/STYLE.md) in
  the commit after its move.
- **Style.** [`docs/STYLE.md`](docs/STYLE.md) says how code and comments are
  written: the order of a file, short functions, short headers, comments that say why, names,
  early returns, no `unwrap` outside a documented invariant, a reason on every `unsafe`.

## Files and who may edit them

Every file of the repository is in one of four classes, and each role may edit only some of them.
A hook (`.claude/hooks/judge-guard.sh`) enforces it for the agents.

| Role | Who | May edit |
|---|---|---|
| **Orchestrator** | the main session, with the owner | anything; the only author of judge and spec commits, and the only runner of scripted moves |
| **Implementer** | the `alpheus-implementer` subagent | code, and the **new** tests of its task |
| **Reviewer** | the `alpheus-reviewer` subagent | nothing in the implementer's worktree; scratch in its own |

| Class | What it is | Paths |
|---|---|---|
| **Judge** | what decides whether a change is right | `crates/alpheus-arch/`; every crate's `tests/`; `tests/`; every `tests.rs` and `tests/` module that exists at the base commit, and every `#[test]` function there, inline ones included; snapshots (`*.snap`, `*.api`); `deny.toml`, `rust-toolchain*`, `rustfmt.toml`, `clippy.toml`; any `build.rs`; the test-shaping keys of a `Cargo.toml` (`autotests`, `[[test]]`, `[lib] test`, `[workspace] members`, `[features]`, ...) and the `[workspace.lints]` and `[profile.*]` tables |
| **Spec** | what says what to build | `docs/`, every `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `README.md`, `scripts/split/`, plans and progress notes |
| **Tool** | what runs the work | `.claude/`, `.githooks/`, another agent's worktree, `flake.nix`, `flake.lock` |
| **Code** | everything else | `crates/*/src/`, and the dependency lines of a crate's `Cargo.toml` |

- **A `Cargo.toml` can switch tests off**, so its test-shaping keys are judge: `autotests`, `autobenches`,
  `[[test]]`, `[[bench]]`, `[lib] test|doctest|harness`, `[workspace] members|exclude|default-members`,
  `[features]`, and any `build.rs`. An implementer may still edit its crate's `[dependencies]`.
- **A test that exists at the base is frozen by content, not by path.** A test created in the branch is
  code, free to edit; a base test cannot be weakened, deleted or `#[ignore]`d, and a `git mv` does not
  free it: the tripwires of `crates/alpheus-arch/tests/it/keep.rs` find every base `#[test]` function,
  inline ones included, by name and body, anywhere in the workspace. Changing one takes a judge commit
  that names the test and the reason.

The design these rules came from (2026-12-23) is archived in
[`docs/history/superpowers/specs/2026-12-23-agent-rules.md`](docs/history/superpowers/specs/2026-12-23-agent-rules.md).

Who edits which:

- The **orchestrator** (the main session, with the owner) may edit every class. It alone writes
  judge and spec commits and runs the scripted moves.
- An **implementer** edits code, and the new tests of its task (a test created on the branch since
  its base is code). It changes a base test only through a judge commit that names the test and
  the reason. Its task is one knot of a wave, and it takes two or three at a time.
- A **reviewer** edits nothing in the implementer's worktree.

A test that exists at the base is kept by content, not by path: `tests_are_kept` finds every base
`#[test]` function anywhere in the workspace, with the same body once the move's rewrite map is
applied, so a moved test is still protected. For agents, a hook blocks every judge, spec and tool
file; the human contributor follows the same split by review.

## Removing a key, a name or a format

- A key that leaves is accepted for one release with one log line per start naming it and its
  replacement (never its value), and the CHANGELOG names the version that refuses it.
- The next release refuses it through the file's existing unknown-key rule; no per-key parser path.
- No silent alias without an end date: every one is listed in `RETIRED_KEYS`
  (`crates/alpheus-common/src/config/retired.rs`).
- A path for a state that existed only before v0.1.0 is removed outright.

See `docs/decisions.md`, "A removed key warns for one release, then is refused".

## Commands

Everything runs in the flake's dev shell, which provides the toolchain,
libdbus, libxkbcommon, fonts, sway, `wtype`, `grim` and `wl-clipboard`:

```sh
nix develop -c cargo fmt --all --check
nix develop -c cargo clippy --workspace --all-targets -- -D warnings
nix develop -c cargo test --workspace
nix develop -c cargo test -q -p alpheus-arch      # the judge: layers, moved files, living documents
nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored
nix develop -c cargo test -q -p alpheus-daemon --test '*_private_bus' --test screencopy_headless -- --include-ignored
RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items
nix flake check
```

Format only the files you touched. Without Nix, install `pkg-config`, the
libdbus and libxkbcommon development files ([`docs/install.md`](docs/install.md)),
and a recent stable Rust.

The headless suite starts a disposable sway, so it needs `sway`, `wtype`,
`grim`, `wl-copy` and a `dbus-daemon` on `PATH`, and a font folder in
`ALPHEUS_POLICES` (the dev shell sets it). It never uses your session. The
memory suite and the headless suite are heavy: run them at low priority
(`nice -n 19`) and avoid long parallel builds on a machine that drives your
displays.

## Documentation

- A user-visible feature updates [`docs/configuration.md`](docs/configuration.md)
  for its keys, its page under [`docs/features/`](docs/features/),
  [`docs/comparison.md`](docs/comparison.md), and
  [`docs/measurements.md`](docs/measurements.md) when it costs anything.
- A new module follows [`docs/adding-a-module.md`](docs/adding-a-module.md).
- A crate is tidied by [`docs/tidying-a-crate.md`](docs/tidying-a-crate.md).
- The design of a delivery's size is discussed in an issue (or the pull request) before the
  code. Settled choices go to [`docs/decisions.md`](docs/decisions.md) with the tests that pin
  them, and the feature page documents the result. The authority on what ships today is the
  code, [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and that file.
- A release follows [`docs/releasing.md`](docs/releasing.md).
- Each module's `//!` header says what it is and what it never does; keep it
  true. In a tidied crate a new file gets its `//!` first sentence and its line in the crate's
  `MAP.md` (`the_map_lists_every_file`, `the_map_says_what_the_file_says`).

## What a comment and a doc may say

Comments and documents describe today's tree. `crates/alpheus-common/tests/durability.rs` fails
on a tree that describes yesterday's; each rule has its own module there and its own message.

- F1: no comment of `crates/**` cites a task, a lot, a plan or a spec, or narrates history ("renamed
  from", "now removed", "this delivery").
- F2: every `docs/…` or `crates/…` path a comment cites, and every relative Markdown link of the
  docs, `README.md`, `AGENTS.md` and this file, exists, anchor included (this replaces a link
  checker for internal links; `docs/superpowers/`, `docs/history/` and `docs/wiki/` are archives).
- F3: every crate is named in `AGENTS.md` ("The code") and in the crate table of
  `docs/ARCHITECTURE.md`.
- F4: in `docs/decisions.md`, every test a `Source:` line names is a `fn` of the tree, no entry says
  it is superseded (it moves to `docs/history/decisions-superseded.md`), and every quoted title it
  refers to is a heading.
- F5: every key accepted through a retired path is in `RETIRED_KEYS`
  (`crates/alpheus-common/src/config/retired.rs`), and the test fails when the workspace version reaches
  its `refused_from`: that is the day to refuse it.
- F6: a guard's list of files covers its whole folder. This one lives in the guards themselves
  (`folder_fully_listed`, and the reverse check of the center's allowlist), not in the durability
  target.
- F7: every test target holding an `#[ignore]` test has a line in `tests/ignored.sh`.
- F8: no heading of `docs/measurements.md` names a task or a lot, and the comparison against the
  delivery before is only under "Latest delivery"; the rest goes to `docs/history/`.

## AI-assisted contributions

Contributions made with an AI tool are welcome on the same terms as any other.

- Say which tool you used, in the pull request.
- Understand every line, and be able to explain it and its tests.
- Keep the change narrow and tested, with the checks above run locally.
- No AI-generated images or other media.
- Low-effort generated pull requests or issues are closed.

## Reporting problems

For a security issue see [SECURITY.md](SECURITY.md). For anything else, open an
issue with the compositor and its version, the daemon's log lines (standard
error, prefixed `alpheus-demon:`) and the relevant config file.
