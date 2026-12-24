//! `FAILED_SHOWN`, how long a list's entry shows `failed`.

use std::time::Duration;

/// How long a list's entry shows `failed` after what ran on it failed.
pub const FAILED_SHOWN: Duration = Duration::from_secs(4);
