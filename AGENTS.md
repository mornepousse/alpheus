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

- `crates/alpheus-common`: the executor (`exec`), configuration, theme, compositor detection,
  backends shared by the other crates. No UI, no Wayland.
- `crates/alpheus-paint`: the painting core shared by the daemon, the lock and the card: fonts and capped
  glyph caches, pixel primitives, the frame of a boxed surface. No ratatui, no D-Bus.
- `crates/alpheus-surface`: what a layer-shell surface of alpheus shares, for the bar and the lock: the cell
  grid and its painting, keys, the deadline timer, retired Wayland objects. No D-Bus, no thread.
- `crates/alpheus-base`: the daemon's plain helpers, moved out of it by wave A of the split (`log`,
  `sys`, `clock`, `text`, `nonblocking`); nothing that names a feature, a surface, a bus or a protocol.
- `crates/alpheus-config`: the crate every config struct and its parser will move into (wave A of the
  split); empty until the config split is done.
- `crates/alpheus-vocab`: the data that crosses from one crate to another and that neither side
  defines (wave A of the split): the views the bar paints, the asks, the popup kinds. Types,
  constants and accessors of a few lines; no logic, no I/O.
- `crates/alpheus-compositor`: the normalised compositor model (`compositor/`), the four sessions
  that read it (`hypr`, `niri`, `mango`, `sway`) and `peer` (wave B of the split). Its fixtures are
  in its `tests/fixtures/`; its fakes and example state are behind its `testing` feature.
- `crates/alpheus-sources`: the readers below the buses (wave B of the split): `system`,
  `resources`, `backlight`, `sound`, `pipewire/`, and `supervise`, the supervision of a source thread;
  and the plain data the bus crates fill, kept there so that the bar and the status leaves link no
  D-Bus (`tray`, `uplink`, `players/`, `value`, `clamp`).
- `crates/alpheus-sources-dbus`: the system bus readers and the battery's charge-limit core, under
  `dbus/` (wave B of the split); the daemon still names them `sources::dbus`. Its recorded answers
  are in its `tests/fixtures/`; its fake bus is behind its `testing` feature.
- `crates/alpheus-session-bus`: the session bus under `session_bus/` (wave B of the split): the one
  connection, its codec, the tray's watcher and host, MPRIS, the notification server's wire; the
  daemon still names it `session_bus`. It names `PROPERTIES`, `BUS_DRIVER` and `dbusrs_bus::sig` of
  `alpheus-sources-dbus`, nothing else; `bus::testing` is behind its `testing` feature.
- `crates/alpheus-bar`: what the bar paints (wave B of the split): `state`, `modules/`, `layout/`,
  `segments/`, `actions/`, `tooltips/`, `placement`, `painter/`, `background`, `grid`, `icons`,
  `list/`, with their tests and snapshots; no feature, no Wayland. The painter's PNG writer is
  behind its `testing` feature.
- `crates/alpheus-displays`: the first leaf crate (wave C of the split): the outputs' model (`model/`)
  and the decisions of the displays control (`control/`), with their tests; it names `alpheus-common`
  alone. The glue (`app/`, the wlr protocol file) stays in the daemon's `features/displays/`.
- `crates/alpheus-popups`: a family of leaves (wave C), one module each: the calendar's month
  (`calendar/`), the resources rows (`resources/`), the power menu (`power/`). Pure halves only; each
  feature's glue stays in the daemon's `features/<name>/`.
- `crates/alpheus-status`: a family of leaves (wave C), one module each: the battery's alert
  (`battery/`), the media players and their popup (`media/`), the privacy indicators and the
  camera's watch (`privacy/`), the on-screen display's pill (`osd/`). It links no bus crate:
  the players' wire state is `alpheus-sources`'s. In both families a module never names the module
  beside it (`alpheus-arch`, `family.rs`).
- `crates/alpheus-timer`: the focus timer's pure half (wave D): the model, its steps, the popup, the
  shutdown countdown and the lock screen's lookup, under `model/`. The glue stays in the daemon's
  `features/timer/app/`.
- `crates/alpheus-notify`: a family of leaves (wave D), one module each: the notifications centre, its
  text and the bubbles' rows (`notify/`), do-not-disturb (`dnd`), the failed-units notice (`failed/`),
  the captive portal's machine (`portal/`), the configuration errors said once (`config_errors/`).
  It links no bus crate: the centre's contract (`Centre`, `Wire`) is `alpheus-sources`'s. The glue,
  the server's aliases and `notify/panel/` stay in the daemon's `features/<name>/`.
- `crates/alpheus-shield`: a family of two leaves (wave D), one module each: Shield mode's model, its
  worker and the USB listing (`shield/`), and the automatic behaviours' machines (`auto/`: power
  saving, Shield on an untrusted Wi-Fi, smart audio, the night light). It links no bus crate: the
  uplink's model is `alpheus-sources`'s. The glue (`shield/app/`, `auto/app/`) and the gamma controls
  (`auto/gamma/`) stay in the daemon's `features/<name>/`.
- `crates/alpheus-quick`: the quick settings panel's pure half (wave D), one leaf, one module
  (`model/`): the panel's rows, keys, drawing and follow-up, with its details as modules of it
  (`wifi/`, `bt/`, `vpn/`, `shield/`, `dnd`, the battery panel `battery/`) and the plain reads the
  wiring fills (`dnd_read`, `taken`). It links no bus crate: Bluetooth's plain calls are
  `alpheus-sources`'s. The glue (`app/` with `center` and `wifi_follow`, `bt_app.rs`, `spawn.rs`)
  stays in the daemon's `features/quick/`.
- `crates/alpheus-captures`: the captures' pure half (wave E), one leaf, one module (`model/`): the flow of one
  capture, the frame and its maths, the paths, the delivery, the selector's and the picker's models, the recorder,
  the external tools. No Wayland, no loop, no socket: the daemon's `features/captures/` is the glue
- `crates/alpheus-notes`: the notepad's pure half (wave E), one leaf, one module (`pad/`): the text and its lines,
  the marks, the keys, the model of one pad, the tabs and their files (`store/`), the switch between them, what a pad
  keeps across a close, the drawing. No Wayland, no loop, no socket: the daemon's `features/notes/` is the glue
  (`app.rs`, `surface.rs`, `paste.rs`).
- `crates/alpheus-settings`: the settings family's pure halves (wave E), two leaves that do not name each other:
  `settings/` (the file and its values, their laying over `bar.toml`, what a change restarts, the launcher's and the
  theme's keys) and `center/` (the managed control-center window's press). No Wayland, no loop, no socket: the
  daemon's `features/settings/` (`SettingsApp`, `app/`, `apply/`, `clock_tick.rs`) and `features/center/` (`run.rs`,
  `app.rs`) are the glue.
- `crates/alpheus-launcher-kit`: the sources the launcher lists (wave F), a kit beside `alpheus-bar` and below every
  leaf, each module self-contained: `calc/`, `desktop/`, `scan/`, `sources.rs`, `files/` (the recent files' readers),
  `symbols/` (the tables), `history/`, `clipboard/` (the history and the rules of an offer), `processes/` (the kill
  list's table). It names base, common and config; no Wayland, no bus, not `alpheus-bar`.
- `crates/alpheus-launcher`: the launcher's pure half (wave F), a leaf above the kit: `matching/` (the ranker, the
  symbols' ranking), `model/` (the modes), `queries/`, `run/` (what a choice runs, through the executor it is handed),
  `actions/`, `files/` (the recent files' rank, preview and Open folder's items), `tools/` (the Tools menu's catalog,
  navigation, readers and key binds), `view/`. It names the kit, `alpheus-bar`, the compositor's model, the readers,
  config, base, common, paint and surface; no Wayland, no bus, no other leaf. The daemon's `features/launcher/`
  (`host/`, `surface/`, `show/`), `features/tools/`, `features/clipboard/` and `features/processes/` are the glue.
- `crates/alpheus-center`: the control center's state and drawing (`app/`, `ui/`), a ratatui library.
- `crates/alpheus`: the control center program (`alpheus`), a thin binary over `alpheus-center`; without a TTY it asks the daemon for its managed terminal window.
- `crates/alpheus-daemon`: the resident bar (`alpheus-demon`): layer-shell through
  smithay-client-toolkit, cosmic-text, calloop; sources on their own threads feed one `Mail`
  channel; state, then grid, then painter. It also draws the wallpaper.
- `crates/alpheus-launch`: its own crate, the small client of the daemon's socket (`alpheus-launch
  --toggle`, `--dmenu`, `--quick`, ...); it depends on `alpheus-common` only.
- `crates/alpheus-lock`: the lock screen (`alpheus-lock`): `ext-session-lock-v1`, PAM in forked
  authentication children, the password only in a locked buffer.
- `crates/alpheus-polkit`: the polkit agent's resident (`alpheus-polkit`): registers with polkitd,
  no Wayland, no thread; it starts a prompt per request.
- `crates/alpheus-card`: the card the three prompts draw (card, field, `Secret`, layer-shell loop,
  the lock that keeps one card on screen, `harden`); no crypto, no D-Bus.
- `crates/alpheus-polkit-prompt`: the polkit card, one process per request, over `alpheus-card`.
- `crates/alpheus-wifi-qr`: the Wi-Fi QR card (`alpheus-wifi-qr`): the connected network's profile and
  password read through `nmcli`, encoded with `qrcodegen`, drawn over `alpheus-card`; no D-Bus.
- `crates/alpheus-keyring-prompt`: gcr's prompter on the session bus (the keyring unlock card, the
  `sx-aes-1` crypto).
- `crates/alpheus-pinentry`: gpg-agent's PIN card (Assuan on stdin and stdout).
- `crates/alpheus-arch`: the judge, dev-only: tests over the workspace's sources, manifests and test set
  (tripwires, rule rows, the edge test); implementers do not edit it.

The daemon is being split into crates, wave by wave; the target, the layers and the ratchets are in
`docs/ARCHITECTURE.md` ("Target: the daemon split into crates"), and where a new feature goes is in
`CONTRIBUTING.md`.

The map of modules and the walk through one event are in `docs/ARCHITECTURE.md` and `docs/tour.md`.

## Commands

Every cargo command runs in the flake's dev shell: `nix develop -c ...`.

```sh
nix develop -c cargo fmt --all --check            # format only the files you touched
nix develop -c cargo clippy --workspace --all-targets -- -D warnings
nix develop -c cargo test --workspace
nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --include-ignored
nix develop -c cargo test -q -p alpheus-daemon --test '*_private_bus' --test screencopy_headless -- --include-ignored
RUSTDOCFLAGS="-D warnings" nix develop -c cargo doc --workspace --no-deps --document-private-items
nix develop -c cargo test -q --release -p alpheus-daemon --test memory -- --include-ignored --test-threads=1
nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1
nice -n 19 tests/ignored.sh                      # every #[ignore] suite, one cargo line each (--list prints them; heavy)
nix build .#alpheus-demon .#alpheus .#alpheus-launch
nix flake check
tests/vm/run.sh <host flake> [--on <builder>]     # the session VM test of a host configuration (tests/vm/README.md)
```

- The headless suite starts a disposable sway through `crates/alpheus-daemon/tests/common`; the
  memory and `cpu` suites refuse debug builds. All are heavy: run them at `nice -n 19`.
- A total-PSS test of the memory suite, or a CPU budget or burst of the `cpu` suite, that fails once
  is rerun alone, three times, with `--exact`; only a failure that repeats is a regression. Leak
  bounds read anonymous memory. The tests of `tests/memory/` carry their module in the path
  (`--exact startup_tray::pss_under_budget_and_stable`); `--test memory -- --list` prints every
  path, and a plain filter still matches the bare name.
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
  test in `crates/alpheus-daemon/tests/guardrails.rs` pins its own files; a new log line follows it.
- **Merge and push only on the owner's explicit go.** Commit on a branch, never on `main`, never
  switch branches under the owner's feet. A tag or a push is the owner's call.
- **Worktrees** live in `.worktrees/<name>` inside the repository, never as sibling folders, and
  are removed after the merge. Agents working in parallel each use their own `mktemp -d` for
  scratch files and check `git diff --cached` before committing.
- **Never loosen a guardrail test to make a change pass.** Open an issue or ask the owner.
- **Judge, spec and tool files are not yours.** The classes are in `CONTRIBUTING.md` ("Files and
  who may edit them"): tests and snapshots that exist at the base, `crates/alpheus-arch/`, the
  test-shaping keys of a `Cargo.toml`, the docs and `AGENTS.md` files, `scripts/split/`, `.claude/`
  and the flake. A hook blocks an implementer's or a reviewer's edit of one; when a task needs
  one changed, stop and ask the orchestrator, never work around the hook. Scripted moves are the
  orchestrator's too.
- **A real-use stop closes each wave of the split.** The owner runs the daemon built at the end of
  the wave on his session and says go; no agent starts it, and the next wave waits for him.
- **Prior art first.** Before designing a feature, look at how other bars and shells do it (ironbar,
  ashell, waybar, i3status-rust, cosmic-applets...): reuse ideas and signal lists, not heavy
  dependencies.
- **Consult the owner on product-visible choices** a feature page or `docs/decisions.md` does not settle: stop and ask,
  with a recommendation. Purely technical choices are yours; say which you made.
- **Tidy as you work, never in a sweep; new code follows the leaf rule.** A new feature is a leaf
  (in the target its own crate at L5, `CONTRIBUTING.md`; ask the orchestrator where it goes before
  wave A): it never names `App` and never touches another
  feature's state, takes what it reads as explicit arguments, and returns its own small `Out`
  that the root maps in one `match`. It adds nothing new on `App` (no field, no method, no free
  function over `App`); the root holds the leaf's object and calls it. Its only `App` contact is
  its Wayland glue (a `Dispatch` impl, a `QueueHandle<App>` parameter), in a file the ratchet
  lists. The rule, the target and the invariants I1 to I11 are in `docs/ARCHITECTURE.md`, which
  also says where the code has not caught up. The daemon's root gets no new file, and a function
  over 60 lines is listed (`crates/alpheus-daemon/tests/ratchets.rs`). A move is its own commit.
- **During a restructuring** (a plan that moves code toward the target; the owner's rule of
  2026-12-21): test at the end of a batch (clippy, workspace tests, fmt), not at each step; no
  per-commit `--exec`, no mutation proof per move; the headless suite once per batch or two, CPU
  and memory at the milestones. New design logic (the host, a lookup, a service) is the exception:
  its tests are written first and its mutations proved once, at the end of its batch. Identical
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
