//! `Env`, the environment the health checks read, given to the worker and never read by it.

use std::ffi::OsString;
use std::sync::Arc;

/// The environment the health checks read: the process's own in the real worker (`run.rs`), an
/// empty one everywhere else, so a test never finds (nor connects to) the session's compositor.
pub type Env = Arc<dyn Fn(&str) -> Option<OsString> + Send + Sync>;

/// No variable set at all.
pub fn empty_env() -> Env {
    Arc::new(|_| None)
}
