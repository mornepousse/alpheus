# Four remedies from the exploration: E3, E1, E2, E4

The owner picked these four of `docs/superpowers/notes/2026-12-20-explore-remedies.md` on
2026-12-20, in this order. Each is its own change; none adds a resident cost.

## E3: install.md says the truth

- The two download blocks of `docs/install.md` carry `v=` the workspace version (`0.4.11` now, not
  `0.4.7`); the tarball's "must print" comment names `<version>` instead of a literal one.
- `site/check.sh` fails when a `v=` line of the repository's `docs/install.md` differs from the
  `version` of `[workspace.package]` in `Cargo.toml`. `docs/releasing.md` step 2 bumps it with the
  rest. (The site reads the docs at the tag: the page it serves today is fixed at the next release.)
- The Mod+Escape row and every compositor block say `alpheus-lock` is not in the packages: build it
  from source (with its PAM service file, as its page says) or bind your own locker.
- A new section "Upgrading and uninstalling": install the new package or tarball over the old one,
  then Reload the bar; remove the package, or the three binaries, the user unit and the state and
  config folders (named).
- A fallback for a key when the daemon is down: `alpheus-launch` exits 3 and says so on stderr;
  `install.md` says so and gives the `||` pattern for a bind.
- Builder's call, owner to check: Reload after an upgrade runs the new binary. `exec_self` executes
  `/proc/self/exe`, which after a package upgrade is the old, deleted file; it now executes the
  path the link names, with its ` (deleted)` suffix taken off, when that path exists, and
  `/proc/self/exe` otherwise.

## E1: the daemon survives a panic

- One loop turn (the dispatch and the work after it) runs under `catch_unwind`. A panic that
  reaches it is logged as a fixed word (`loop: panic`) and ends the loop as a restart in place
  (`exec_self`, same pid): the bar, the bubbles' server and the socket come back.
- At most one such restart a minute: the time of the last one crosses the exec in an environment
  variable, read and removed at start so no child of the daemon inherits it. A second panic within
  the minute ends the daemon with exit code 1, which `Restart=on-failure` relaunches.
- Not changed: the guarded surfaces (launcher, Tools, notes…) keep their own guard; a panic during
  shutdown still aborts.

## E2: settings.toml is never lost

- `state_file::write_private` syncs the temporary file before the rename: every state file
  (settings, notes, recents…) survives a crash whole, old or new, never empty.
- A `settings.toml` that is unreadable, too large or not the user's is not written over: the center's
  changes and resets answer "settings.toml could not be read: fix or remove it", and the daemon
  says it once in a bubble at start, through `config_errors`, like a bad `bar.toml`.
- Keys this version does not know are kept, with their values, when the file is written again (a
  rollback no longer drops a newer version's keys); the log still counts them.

## E4: merges never land red

- The dev shell gains `typos` and `nodejs`, so the policy job runs locally.
- `tests/pre-merge.sh` runs, in order and stopping at the first failure: `typos`, `cargo fmt --all
  --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `sh site/check.sh`, `node --test
  tests/site/*.test.mjs`. Not the tests (the branch already ran them) nor cargo-deny (dependencies
  rarely change; it says so when `Cargo.lock` changed against `main`).
- `CONTRIBUTING.md`'s merge section and `AGENTS.md`'s command list name it: run it before every
  push to `main`.

## Non-goals

No new thread, timer or dependency. No change to how the guarded surfaces recover. No restart
loop: one a minute at most.
