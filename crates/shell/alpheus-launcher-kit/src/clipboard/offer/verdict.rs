//! `Verdict`, what to do with an offer, from its MIME types.

use super::mime::{MARKER, SENSITIVE, TEXT_TYPES};
use super::skip::Skip;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Read(&'static str),
    Skip(Skip),
}

/// Sensitive first, then the own marker, then the quiet window, then the first text type offered.
pub fn verdict<'a>(mimes: impl IntoIterator<Item = &'a str>, quiet: bool) -> Verdict {
    let offered: Vec<&str> = mimes.into_iter().collect();
    if SENSITIVE.iter().any(|s| offered.contains(s)) {
        return Verdict::Skip(Skip::Sensitive);
    }
    if offered.contains(&MARKER) {
        return Verdict::Skip(Skip::Own);
    }
    if quiet {
        return Verdict::Skip(Skip::Quiet);
    }
    match TEXT_TYPES.into_iter().find(|t| offered.contains(t)) {
        Some(t) => Verdict::Read(t),
        None => Verdict::Skip(Skip::NoText),
    }
}
