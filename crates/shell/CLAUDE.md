# shell: the bar and its features

You are working on **shell**: `alpheus-demon`, the resident bar (launcher, notifications, OSD,
quick settings, popups...), its feature crates, `alpheus-launch` (the socket's client) and
`alpheus-ipc` (what the daemon shares with the control center). `alpheus-arch` holds the
workspace checks.

- May use: `crates/core/` and the shell's own crates, each only the layers below it (the layer
  table in `alpheus-arch/tests/it/edges.rs`, and `AGENTS.md`'s list). Never the control center
  (`crates/control/`) or the prompts (`crates/guard/`).
- A feature: its pure half in a leaf or family crate, its glue in
  `alpheus-daemon/src/features/<name>/` (`AGENTS.md`, "A new feature of the daemon").
- A change to `alpheus-ipc` reaches the control center too: keep its golden fixtures green and say
  which control test covers the other side.
- A change that needs another group is not made here: say what it needs and stop.
- The daemon is resident: no new thread, timer or polling without a written reason and a
  measurement; every feature that is off costs nothing.
- Tests of a batch here: the crates touched (`nix develop -c cargo test -q -p <crate>`), then
  the workspace and the headless suite once at the end, on the build machine.
- Feature pages: `docs/features/` (all but lock, polkit, keyring-prompt, control-center and
  settings).
