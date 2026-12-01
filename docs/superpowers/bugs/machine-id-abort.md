# The daemon aborts on `Peer.GetMachineId` without a machine-id

Found 2026-12-01 by the review of the menus plan's Lot 7 (`feat/menus-unify`); pre-existing on
`main` (`8b447fee`), not introduced by that branch.

## Symptom

`nix build .#alpheus-demon` fails: the daemon's lib test binary dies with SIGABRT in the nix
sandbox. libdbus prints `D-Bus library appears to be incorrectly set up … Failed to open
"/etc/machine-id"`, then aborts. The last test printed varies with thread scheduling; the culprit
is `peer_is_answered_on_every_path_as_before`. `nix flake check` passes only because it builds the
fmt check alone.

## Reproduction

On pc-simu (over ssh, `nice -n 19`, a remote worktree removed after): `nix build .#alpheus-demon`
at `8b447fee`. Fails identically there and on every later commit of `feat/menus-unify`.

## Cause (from the review, to confirm)

- `216fcc73` (2026-11-30) added `peer_is_answered_on_every_path_as_before`
  (`crates/alpheus-daemon/src/session_bus/watcher.rs` ~375-397). It sends `Peer.GetMachineId`.
- The watcher answers it through `dbus::channel::default_reply`, which calls
  `ffi::dbus_get_local_machine_id()` (dbus-0.9.12 `channel.rs:111`). libdbus aborts the process
  when neither `/etc/machine-id` nor `/var/lib/dbus/machine-id` exists. The nix sandbox has none.
- Production impact: any session-bus client sending `Peer.GetMachineId` to the daemon on a host
  without a machine-id (container, minimal chroot) aborts the daemon.

## Expected

The daemon never aborts on a bus request. `GetMachineId` is answered with the machine-id when one
exists, an error reply otherwise. `nix build .#alpheus-demon` passes in the sandbox.

## Direction (owner's choice, 2026-12-01: a dedicated `/flow bug` session)

- Branch `fix/…` from `main`; never on `main`.
- Answer `Peer.GetMachineId` in the watcher's own dispatch: read `/etc/machine-id`, then
  `/var/lib/dbus/machine-id`, error reply when both are absent; never through libdbus's
  `dbus_get_local_machine_id`. The paths injectable so a test uses a fixture directory.
- Failing test first (a missing machine-id answers an error, no abort), mutation that bites.
- Then `feat/menus-unify` is rebased onto the fix before its final review.

## Resolution (2026-12-01, `fix/machine-id-abort`)

Cause confirmed by reading dbus-0.9.x `channel.rs` `peer()`: `GetMachineId` calls
`ffi::dbus_get_local_machine_id()` unconditionally. The watcher now answers
`org.freedesktop.DBus.Peer.GetMachineId` itself (`/etc/machine-id`, then `/var/lib/dbus/machine-id`,
32 hex digits once trimmed, `Error.Failed` otherwise); `Ping` and unknown Peer methods still go through
`default_reply`. The root is injectable (`Watcher::with_root`, test only). The machine-id is never logged.
