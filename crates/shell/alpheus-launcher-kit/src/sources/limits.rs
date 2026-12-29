//! The bounds of one read of a source's list: a second, 2,000 lines, 256 KiB.

use alpheus_common::exec::captured::limits::CaptureLimits;
use std::time::Duration;

/// A source's `list` gets this long in all, from its spawn.
pub const LIST_DEADLINE: Duration = Duration::from_secs(1);
/// Lines read at most per source.
pub const MAX_SOURCE_LINES: usize = 2_000;
/// Bytes read at most per source.
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
pub const LIMITS: CaptureLimits = CaptureLimits { deadline: LIST_DEADLINE, max_bytes: MAX_SOURCE_BYTES, max_lines: MAX_SOURCE_LINES };
