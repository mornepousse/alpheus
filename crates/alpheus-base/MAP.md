# alpheus-base: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs            The daemon's plain helpers: nothing that names a feature, a surface, a bus or a protocol
  log.rs            The daemon's one log line: `log::write`, used everywhere instead of `eprintln!`, and the panic hook beside it
  text.rs           Text from outside made safe to draw, in one place
  width.rs          The width of a text in cells, in one place
  files/            Files on disk: the state files and their hardened writer, a folder's images, a test's temp folder
    images.rs       A folder's images by name: the listing, capped, and the name guard
    state_file.rs   The small files the daemon keeps, and the one hardened writer they share
  sys/              The system under the daemon: its raw calls, its clock, its file watch, and its commands
    argv.rs         Filling the placeholders of an argv template
    calls.rs        The daemon's raw system calls, each wrapped once
    clock.rs        The local time and the strftime-style formatting the bar uses: the common clock
    nonblocking.rs  The daemon's only executor: a wrapper that refuses the one call that blocks
    inotify/        The one inotify wrapper: a watch instance, its descriptor, and the records read from it
      event.rs      `Event`, one inotify record
      events.rs     `Events`, the records of a read buffer, in order
```
