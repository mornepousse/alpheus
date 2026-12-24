//! `EnvCall`, a `spawn_with_env` as the fake recorded it.

/// A `spawn_with_env` as recorded: its line and its variables.
pub type EnvCall = (String, Vec<(String, String)>);
