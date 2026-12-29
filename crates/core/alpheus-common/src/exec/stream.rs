//! `Stream`, the standard output of a long-running command, read as it comes.

use std::io::Read;

/// Standard output of a long-running command (e.g. `pw-dump -m`), read as a
/// stream. Dropping it kills the command's process group and reaps it.
pub type Stream = Box<dyn Read + Send>;
