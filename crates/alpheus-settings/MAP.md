# alpheus-settings: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs         The settings family's pure halves, one module per leaf: the saved settings and the managed window
  center/        The managed control-center window, decided: what a press of any door does, and its command line
    argv.rs      The command line of the managed window's terminal
    press.rs     The step a press takes, from what is seen: which window is ours, and what to do with it
    seen.rs      `Seen`, what a press of a door looks at, and the time a new terminal is given
    step.rs      `Step`, what a press of a door does
  settings/      The settings' pure half: the saved file, its values, and what a change does
    class.rs     Whether a change starts or stops a source: the one question that makes the daemon restart itself (class S)
    file.rs      The settings file: what is in it (`Saved`), how it is read and printed, and how it reaches the disk
    launcher.rs  The launcher keys of the settings, checked and listed with the value an open would read
    overlay.rs   The saved values laid over `bar.toml`'s configuration at start, one key at a time
    saved.rs     `Saved`, the saved values, one table per file their keys are in, and the place of a key in its table
    theme.rs     The theme keys of the settings, checked and listed with the value the theme in effect holds
```
