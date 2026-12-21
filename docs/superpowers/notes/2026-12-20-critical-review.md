# Critical review, 2026-12-20

Four read-only reviewers (architecture, lightness, tests and process, product) read `main` at
v0.4.11 (03c57549). Items marked (checked) were confirmed by hand on `main`; the rest are the
reviewers' observations, to be checked before acting.

## Block 1: what breaks for a public user (in progress: fix/public-ready)

- (checked) `alpheus-lock` is not in the release packages (`.github/workflows/release.yml:26,126`),
  yet the docs bind `Mod+Escape` to it. Same for `alpheus-keyring-prompt`, `alpheus-pinentry`,
  `alpheus-wifi-qr` (`docs/install.md`).
- (checked) Window focus defaults to the owner's private `wm-set` script
  (`features/launcher/config.rs:95`); workspace clicks too (`docs/compositors.md`). The code
  already detects the compositor.
- (checked) The release workflow does not depend on CI; 0.4.10 and 0.4.11 were tagged on red CI
  (27 failures in the last 60 runs of `main`).
- One unknown key drops the whole `bar.toml`; `settings.toml` overrides `bar.toml` silently.

## Block 2: real lightness, outside the daemon

- (checked) The control center's Home tab refreshes nine domains every second
  (`alpheus-center/src/app/tab.rs:49`): `wpctl`, `nmcli` twice, `bluetoothctl`,
  `powerprofilesctl` (a Python script). Other tabs every 2 s.
- (checked) `SystemExecutor::run` spawns threads and polls `waitid` every 5 ms
  (`alpheus-common/src/exec/system.rs:337`): 200 wake-ups/s while a command runs. Use a pidfd.
- (checked) The `quick` module keeps sound, network, Bluetooth and power-profile sources alive with
  its panel closed (`modules.rs:260`).
- The launcher rescans every `.desktop` and stats all of `$PATH` on each open (`launcher/scan.rs`).
- The full bar is damaged and the grid rebuilt on each change (`wayland.rs:862,906`).
- The resources timer never pauses, even locked (`startup.rs:758`).

## Block 3: proof that does not gate anything

- `memory` and `cpu` suites, `headless_lock`, the prompt cards never run in CI (`ci.yml:123,139`).
  Five memory tests stayed red on `main` until 943b3b39.
- The README's ~12 MB is a harness figure; the live-session figure predates dbus-rs, the launcher
  and the tray; `pw-dump` is not counted.
- The zero-wake test accepts 4 wake-ups in 5 s and 12 threads (`startup_tray.rs:425,429`).
- Text-grep guardrails (`guardrails.rs`, 5527 lines, a permanent size exception) are easy to fool
  (`Command as C`) and pin call order; move structural rules to types and clippy
  `disallowed_methods`, keep grep for privacy.
- End-to-end tests use log lines as oracles; flaky minute-tick fixes one by one.
- No mutation tooling: "mutated to prove it bites" rests on the agent's word.

## Block 4: architecture

- `App` still has 530 methods (532 before the feature move); behaviour stayed in `impl App`.
- (checked) `alpheus-lock` depends on the whole `alpheus-daemon` crate (`Cargo.toml:20`);
  `harden` and `Secret` are duplicated between lock and card.
- Session bus: owner depends on whether the tray is on; no reconnection.
- About 108 deep imports between features; `launcher` and `notify` act as shared libraries.
- Two Bluetooth backends (`bluetoothctl` in the center, BlueZ D-Bus in the daemon); two `nmcli`
  connect builders.
- `dnd` mirrored on `App`; four `DeadlineTimer`s still on `App`.

## Block 5: product and process (owner's call)

- Identity: the roadmap yardstick is parity with DankMaterialShell and Noctalia; 32 feature pages,
  321 config keys. Proposal: a core (bar, launcher, notifications, OSD, quick panel) and "extras".
- User docs mix internal content (PSS, guardrail names, agent specs); split into `docs/dev/`.
- Install docs pin 0.4.7, untested package names, no uninstall or troubleshooting; the flake's
  default package is the TUI.
- Naming: `alpheus-demon`, `ALPHEUS_POLICES`, app id `alpheus` vs `alpheus-tui` in examples.
- Process volume: 3400 commits in 80 days, 863 of them docs; archive merged plans and specs.

## Keep

Needs-based startup (an absent module costs no thread, child or timer), `poll(-1)` sources, lean
dependencies (no tokio, no zbus), the isolated harness and the VM test, fixed-word logs, native
polkit, keyring, pinentry and lock.

## Follow-ups

- The lock treats `PAM_NEW_AUTHTOK_REQD` as `AccountRefused` (`crates/alpheus-lock/src/pam.rs`,
  about line 199) and calls `pam_acct_mgmt`, so an expired password, `/etc/nologin` (the Fedora
  login stack's `pam_nologin`) or `pam_faillock` can keep a user locked out; swaylock does not call
  `acct_mgmt`. To decide with the owner.
- `docs/install.md` still says `wm-set` (line 152) and "no compositor client" (lines 155-157),
  installs three programs from the tarball (line 45) and does not say to copy `alpheus-wm` after a
  `cargo build` (line 104): to fix after the other session merges.
