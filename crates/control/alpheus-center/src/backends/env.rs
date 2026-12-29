//! `Env`, the environment a configured path's `$VAR` is read from.

use std::ffi::OsString;
use std::sync::Arc;

/// What `$VAR` in a configured path expands from: injected by the entry point, never read from the process here.
pub type Env = Arc<dyn Fn(&str) -> Option<OsString> + Send + Sync>;
