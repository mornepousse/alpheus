//! The lock's hardening, first thing at start, in the parent and in each authentication child: the
//! common `apply`, with one line per protection that failed.

use alpheus_common::process::harden::{Hardening, apply};
use std::io;

/// `apply`, with one line per protection that failed (logged by the caller; never fatal: a lock
/// that cannot harden still locks).
pub fn harden(h: Hardening) -> Vec<String> {
    let (core, dump) = apply(h);
    let mut lines = Vec::new();
    if let Some(e) = core {
        lines.push(format!("core size limit: {}", io::Error::from_raw_os_error(e)));
    }
    if let Some(e) = dump {
        lines.push(format!("not dumpable: {}", io::Error::from_raw_os_error(e)));
    }
    lines
}
