# core: what every product shares

You are working on **core**: `alpheus-common` (executor, configuration, theme, the backends' error
type), `alpheus-base` (log, clock, state files, system calls), `alpheus-paint` (fonts, glyphs,
pixels), `alpheus-surface` (the cell grid, keys, a layer-shell surface's timer).

- Core names no other group: no shell, control or guard crate, ever (the layer check,
  `cargo test -q -p alpheus-arch`).
- Every product builds on it: a change here reaches the bar, the control center and the prompts.
  Keep its API small; a helper only one product uses belongs in that product.
- No UI policy here: core draws pixels and cells, the products decide what they mean.
- Tests of a batch here: `nix develop -c cargo test -q -p alpheus-common -p alpheus-base
  -p alpheus-paint -p alpheus-surface`, then the whole workspace once at the end, on the build
  machine (every product depends on core).
