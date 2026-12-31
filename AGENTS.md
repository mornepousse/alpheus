# alpheus: instructions for coding agents

alpheus is a light Wayland desktop shell written in Rust: a layer-shell bar daemon with a launcher,
notifications, an on-screen display and quick settings, and a terminal control center. It is a
"potato machine with modern features" project: every feature that is not enabled must cost nothing.

Read [`docs/SCOPE.md`](docs/SCOPE.md) for the why (historical; the guardrails are in
[`CONTRIBUTING.md`](CONTRIBUTING.md) and the rules and invariants of
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)), then the architecture and
[`docs/GLOSSARY.md`](docs/GLOSSARY.md). The rules
every contributor follows are in [`CONTRIBUTING.md`](CONTRIBUTING.md); this file adds the ones that
only an agent needs. Where the two say the same thing, CONTRIBUTING.md is the text.

## The code

The daemon is split into layered crates; a crate names only layers below it (the table of
`crates/shell/alpheus-arch/tests/it/edges.rs`). Find your way with `grep -rn` and the crate's `lib.rs`.

- **L0, base.** `crates/core/alpheus-common`: the executor (`exec`), configuration, theme, the backends' error type; no UI.
  `crates/core/alpheus-paint`: fonts, glyph caches, pixel primitives. `crates/core/alpheus-surface`: the cell grid, keys, the
  deadline timer of a layer-shell surface. `crates/core/alpheus-base`: the log, the clock, state files, system calls.
  `crates/shell/alpheus-ipc`: what the daemon and the control center share over the socket (golden fixtures).
- **L1, config.** `crates/shell/alpheus-config`: every config struct and its parser.
- **L2, vocabulary.** `crates/shell/alpheus-vocab`: plain data two crates share and neither owns; no logic.
- **L3, sources.** `crates/shell/alpheus-compositor`: the compositor model and its four sessions.
  `crates/shell/alpheus-sources`: the readers (resources, sound, PipeWire) and the models the buses fill.
  `crates/shell/alpheus-sources-dbus`: the system bus readers. `crates/shell/alpheus-session-bus`: the one session connection
  (tray, MPRIS, notifications' wire).
- **L4, models and kits.** `crates/shell/alpheus-bar`: what the bar paints, and how a command is started (`run`).
  `crates/shell/alpheus-launcher-kit`: the sources the launcher lists. `crates/guard/alpheus-card`: the card the prompts draw.
  `crates/guard/alpheus-polkit-request`: the request the polkit agent hands its prompt.
  `crates/control/alpheus-center`: the control center's state and drawing (ratatui).
- **L5, leaves** (a feature's pure half; no Wayland, no loop, no socket, no other leaf).
  `crates/shell/alpheus-displays`, `crates/shell/alpheus-timer`, `crates/shell/alpheus-quick`, `crates/shell/alpheus-captures`, `crates/shell/alpheus-notes`,
  `crates/shell/alpheus-launcher`; and the families, one module per feature: `crates/shell/alpheus-popups` (calendar,
  resources, power), `crates/shell/alpheus-status` (battery, media, privacy, osd), `crates/shell/alpheus-notify` (notify, dnd,
  failed, portal, config errors), `crates/shell/alpheus-shield` (shield, auto), `crates/shell/alpheus-settings` (settings, center).
- **L6, programs.** `crates/shell/alpheus-daemon`: the resident bar (`alpheus-demon`): the loop, Wayland, the
  socket and each feature's glue in `crates/shell/alpheus-daemon/src/features/<name>/`. `crates/control/alpheus`: the
  control center. `crates/shell/alpheus-launch`: the socket's client. `crates/shell/alpheus-saver`: the
  screensaver, started on demand. `crates/guard/alpheus-lock`: the lock screen.
  `crates/guard/alpheus-polkit`, `crates/guard/alpheus-polkit-prompt`, `crates/guard/alpheus-keyring-prompt`, `crates/guard/alpheus-pinentry`,
  `crates/guard/alpheus-wifi-qr`: the agent and the cards. `crates/guard/alpheus-guard-tests`: their end-to-end and
  guardrail tests (tests only). `crates/shell/alpheus-arch`: the workspace checks (tests only).

A new feature of the daemon:

1. Its pure code (state, decisions, drawing) is a leaf crate or a module of a family crate, with
   its tests beside it.
2. Its glue (the files that name `App`, Wayland, the loop, the socket) is
   `crates/shell/alpheus-daemon/src/features/<name>/`.
3. Data two features share goes down, never sideways: plain data to `alpheus-vocab`, a model a
   reader fills to `alpheus-sources`, shared drawing or command launch to `alpheus-bar`.
4. A new crate gets its row in the layer table (`cargo test -q -p alpheus-arch` says which).

The layers, the layout of a feature and what the root still holds are in `docs/ARCHITECTURE.md`;
the walk through one event is `docs/tour.md`.

## Commands

Every cargo command runs in the flake's dev shell: `nix develop -c ...`.

```sh
nix develop -c cargo fmt --all --check            # format only the files you touched
nix develop -c cargo clippy --workspace --all-targets -- -D warnings
nix develop -c cargo test --workspace
nix develop -c cargo test -q -p alpheus-arch      # the layers between crates and no symbolic links (light)
nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored
nix develop -c cargo test -q -p alpheus-daemon -p alpheus-guard-tests --test '*_private_bus' --test screencopy_headless -- --include-ignored
RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items
nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1
nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1
nice -n 19 tests/ignored.sh                      # every #[ignore] suite, one cargo line each (--list prints them; heavy)
scripts/mutants.sh <base-ref> <crate>...         # mutation testing of changed lines (heavy, before a release)
nix build .#alpheus-demon .#alpheus .#alpheus-launch
nix flake check
tests/vm/run.sh <host flake> [--on <builder>]     # the session VM test of a host configuration (tests/vm/README.md)
```

- **One compilation at a time, and the heavy suites on the build machine.** Two full builds at once
  froze the owner's machine. Locally: `cargo check`, clippy, the layer check and one crate's tests, with
  `-j 8`. The workspace tests, the headless, memory and `cpu` suites and `cargo doc` run on the
  build machine the owner names, never locally.
- The headless suite starts a disposable sway through `crates/shell/alpheus-daemon/tests/common`; the
  memory and `cpu` suites refuse debug builds. All are heavy: run them at `nice -n 19`.
- A total-PSS test of the memory suite, or a CPU budget or burst of the `cpu` suite, that fails once
  is rerun alone, three times, with `--exact`; only a failure that repeats is a regression. Leak
  bounds read anonymous memory. The tests of `tests/memory/` carry their module in the path
  (`--exact startup_tray::pss_under_budget_and_stable`); `--test memory -- --list` prints every
  path, and a plain filter still matches the bare name.
- **The heavy checks run before a release, not per batch:** mutation testing, the memory and
  `cpu` suites and the VM test (the owner's decision of 2026-12-29: the tooling must stay lighter
  than the shell it guards).
- Measure a cost back to back against a base commit built in its own target directory
  (`docs/measurements.md` gives the method); trust deltas, not absolute figures.

## Rules for agents

The contributor rules (tests first and mutated to prove they bite, fakes and private buses,
anonymized fixtures, budgets, one change per commit, English) are in `CONTRIBUTING.md`. Beyond them:

- **Never call a session tool for real.** `wpctl`, `nmcli`, `bluetoothctl`, `systemctl`,
  `loginctl`, `alpheus-lock`, `hyprctl`, `wm-set`, `alpheus-wm`, `shell-ctl`, `wl-copy`, `xdg-open`, `pkexec` and the rest of
  `CONTRIBUTING.md`'s list act on the machine you run on. Use `FakeExecutor`; never a state-changing
  command (`wpctl set-*`, `nmcli con up`, `bluetoothctl connect`, `dpms`).
- **Never touch the user's running daemon or session.** One `alpheus-demon` runs there: do not run
  `alpheus` or `alpheus-demon` on the session, connect to it, read its `/proc`, signal or kill it.
  Headless tests only through the isolated harness (cleared environment, temporary
  `XDG_RUNTIME_DIR`, own process group); afterwards check with `pgrep` that nothing of yours remains.
- **No `pkill`, `killall` or pattern kills.** Kill only a PID you started, by that PID.
- **Never a real system or session bus in a test.** Fake bus, or a private `dbus-daemon` in an
  `#[ignore]`d isolated test.
- **Never commit `flake.lock`** (except an input bump the owner approved), nor the owner's private notes, nor
  the user's local files (`mpv.conf`, `.tripwire-testcount`, editor or tool state). Stage the files
  of the task by name and read `git diff --cached` before every commit.
- **Never edit the user's system configuration** (the NixOS configuration repository, a user's
  `bar.toml`, `launcher.toml` or `theme.toml`, the compositor's config). A change needed there is
  written as a note for the owner, not made.
- **No private data in fixtures or logs.** A log line is a fixed word: it never carries an SSID,
  a password, a command or argument list, an app, a track or an artist, a device name, a monitor's
  make or model (a connector name such as `DP-1` is allowed), an address or object path,
  a VPN profile name, the launcher's query text, note or clipboard text, a MIME list, a panic
  payload, a unit name, a USB device name or id, or a flag file's path. Each feature's guardrail
  test in `crates/shell/alpheus-daemon/tests/guardrails.rs` pins its own files; a new log line follows it.
- **Merge and push only on the owner's explicit go.** Commit on a branch, never on `main`, never
  switch branches under the owner's feet. A tag or a push is the owner's call.
- **Worktrees** live in `.worktrees/<name>` inside the repository, never as sibling folders, and
  are removed after the merge. Agents working in parallel each use their own `mktemp -d` for
  scratch files and check `git diff --cached` before committing.
- **Never weaken a test to make a change pass.** A test that is wrong is changed in its own
  commit that says why. `.claude/` and the flake are the owner's. Edit files with the editing
  tools, never through a script; a refusal by the hook (which guards the session) is
  reported, never worked around.
- **Prior art first.** Before designing a feature, look at how other bars and shells do it (ironbar,
  ashell, waybar, i3status-rust, cosmic-applets...): reuse ideas and signal lists, not heavy
  dependencies.
- **Consult the owner on product-visible choices** a feature page or `docs/decisions.md` does not settle: stop and ask,
  with a recommendation. Purely technical choices are yours; say which you made.
- **Tidy as you work, never in a sweep.** A leaf never names `App` or another feature's state: it
  takes what it reads as arguments and returns its own small `Out`, which the root maps in
  `startup/route/`. Keep functions short and files small ([`docs/STYLE.md`](docs/STYLE.md)); a
  reviewer checks it, no counter does. A move is its own commit.
- **During a restructuring** (a plan that moves code toward the target; the owner's rule of
  2026-12-21): test at the end of a batch (clippy, workspace tests, fmt), not at each step; no
  per-commit `--exec`, no mutation proof per move; the headless suite once per batch or two, CPU
  and memory before a release. New design logic (the host, a lookup, a service) is the exception:
  its tests are written first. Identical
  behaviour is not required, but every behaviour change is listed in the batch's report, and the
  owner's decisions (`docs/decisions.md`) and the panic guards stay.
- **Lightness first.** No new dependency, thread, timer or polling without a written reason and a
  measurement.

## Commits

- One logical change per commit, subject `type(scope):` then a short statement of what the change does, a body that says
  why (`CONTRIBUTING.md`).
- End the message with the attribution lines the session gives you, as separate trailers
  (`Co-Authored-By: Claude <model> <noreply@anthropic.com>`, then the session line).
- A move or rename is its own commit.

## Token economy

Every turn re-sends the whole context, and every subagent starts without the parent's cache. So:

- **One session per plan or per batch.** When a batch is merged into the plan's branch, the
  orchestrating session ends (`/clear`) and the next one restarts from the plan file and its
  progress notes, not from the conversation.
- **Subagent-driven execution works in batches.** This overrides the per-task loop of the
  `subagent-driven-development` skill: one `alpheus-implementer` takes 2 to 3 related tasks,
  then one `alpheus-reviewer` reviews the batch; the final review of the whole branch stays.
  A product-visible question or a BLOCKED task still stops the batch.
- **Read narrow.** `grep -n` first, then ranges of at most ~80 lines; never `cat` a whole source
  file; `git diff --stat` before a full diff; cargo with `-q` and `| tail`.

## Language

Everything in the repository is English: code, comments, docs, commit messages, logs, UI strings.
The conversation with the owner is in French.

## Where to look

- [`docs/STYLE.md`](docs/STYLE.md): how code and comments are written.
- [`docs/decisions.md`](docs/decisions.md): settled decisions and why; code comments point there.
- [`docs/features/`](docs/features/README.md): one page per feature (what, use, configuration,
  construction, the rules its tests enforce, cost).
- [`docs/adding-a-module.md`](docs/adding-a-module.md): the recipe for a bar module.
- [`docs/configuration.md`](docs/configuration.md): every key and default (from `config.rs`).
- [`docs/cli.md`](docs/cli.md), [`docs/compositors.md`](docs/compositors.md),
  [`docs/measurements.md`](docs/measurements.md), [`CHANGELOG.md`](CHANGELOG.md).
