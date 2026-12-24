# alpheus-notify

The notifications family's pure halves, one module per leaf: the centre and its bubbles, do-not-disturb, the
failed-units notice, the captive portal, the configuration errors.

- Layer: L5, a leaf. It may name L0 to L4, never another leaf, never the daemon
  (`crates/alpheus-arch/tests/it/edges.rs`). It names today: bar, base, common, config, sources, vocab.
- Read first: `crates/alpheus-notify/src/lib.rs`, `crates/alpheus-notify/src/notify/center/mod.rs`,
  `crates/alpheus-notify/src/dnd.rs`.
- Its glue (the files that name `App`, Wayland, the loop, the socket): `crates/alpheus-daemon/src/features/notify/`,
  `crates/alpheus-daemon/src/features/dnd/`, `crates/alpheus-daemon/src/features/failed/`,
  `crates/alpheus-daemon/src/features/portal/`, `crates/alpheus-daemon/src/features/config_errors.rs`.
- Never in a log: an app's name, a notification's text, a unit name, a portal's address.

## Tests

- Its own: a `tests/` folder in each leaf (`crates/alpheus-notify/src/notify/tests/`, and the centre's in
  `crates/alpheus-notify/src/notify/center/tests/`); `crates/alpheus-notify/src/dnd.rs` ends with its own.
- Guards that read its files: `the_notification_rules_log_nothing` (`crates/alpheus-daemon/tests/guardrails.rs`),
  `only_the_notify_service_posts_a_bubble` (`crates/alpheus-daemon/tests/guardrails_notify.rs`), `apps_never_logged`
  (`crates/alpheus-daemon/tests/guardrails_settings.rs`).
- Judge (`cargo test -q -p alpheus-arch`): `the_graph_only_depends_down`, `every_crate_is_classified`;
  `every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards`;
  `the_leaves_of_a_family_crate_name_no_sibling`: its modules do not name each other.
