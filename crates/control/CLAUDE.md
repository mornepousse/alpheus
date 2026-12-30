# control: the control center

You are working on **control**: `alpheus`, the terminal control center (ratatui), opened by
Super+A or by hand. It is not resident: it starts, reads, draws, and leaves.

- Crates: `alpheus` (the binary and its pty tests), `alpheus-center` (state, the worker that reads
  the system, the drawing).
- May use: `crates/core/`, and `alpheus-ipc` (`crates/shell/alpheus-ipc`) for what it shares with
  the daemon over the socket. Nothing else of the shell: the layer check
  (`cargo test -q -p alpheus-arch`) refuses it.
- A change to `alpheus-ipc` changes the daemon's side too: its golden fixtures say so. Keep it to
  the smallest step and say which daemon test covers the other side.
- A change that needs another group is not made here: say what it needs and stop.
- The loop has one timer (`TURN`); the worker is the only extra thread. Session tools are only
  called through the backends, faked in tests.
- Tests of a batch here: `nix develop -c cargo test -q -p alpheus -p alpheus-center`; the
  release `cpu` and `memory` tests of `alpheus` before a release, on the build machine.
- Feature pages: `docs/features/control-center.md`, `settings.md` (the Settings tab).
