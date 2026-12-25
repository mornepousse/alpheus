# alpheus: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs        The control center program's library face: the state and drawing of `alpheus-center`, re-exported
  main.rs       The `alpheus` program: reads the command line and starts the control center
  start/        What the `alpheus` program does: run the control center here, or ask the daemon for its window
    ask.rs      The request the daemon is sent for the options: the tab, then the preset or the tool
    cli.rs      `Cli`, the command line: the options of the control center, and `--terminal`
    mode.rs     `Mode`, what runs: the terminal, the daemon's window, or a refusal
    outcome.rs  `Outcome`, what the daemon's answer leads to, and the terminal opened when no daemon answers
```
