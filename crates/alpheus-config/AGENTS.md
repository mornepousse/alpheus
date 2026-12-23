# alpheus-config

Every config struct and its parser. Nothing that acts on one, nothing that names a feature, a surface, a bus or a
protocol.

- Layer: L1, configuration. It may name L0 (`crates/alpheus-arch/tests/it/edges.rs`). It names today: `alpheus-base`,
  `alpheus-common`.
- Read first: `crates/alpheus-config/src/lib.rs`, `crates/alpheus-config/src/bar/mod.rs`,
  `crates/alpheus-config/src/launcher/launcher_config.rs`.
- Never in a log: an error names the key and the line, never the value (`a_type_error_never_quotes_the_value`).

## Tests

- Its own: each role's `tests/` folder: `crates/alpheus-config/src/bar/tests/`,
  `crates/alpheus-config/src/launcher/tests/`, `crates/alpheus-config/src/tools/tests/`
  (`a_toml_error_names_its_line_and_never_the_value`).
- Guards that read its files: `the_file_is_read_through_the_table_of_keys`
  (`crates/alpheus-daemon/tests/guardrails_settings.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`.
