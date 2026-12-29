//! `OfferData`, the types an offer announced so far, kept on its proxy as they arrive.
//!
//! Never: log, or show an offer's types.

use alpheus_launcher_kit::clipboard::offer::mime::{MARKER, SENSITIVE};
use std::sync::Mutex;

/// An offer announcing more types than this has the rest ignored.
const MAX_TYPES: usize = 64;

/// The types an offer announced so far, kept on its proxy as they arrive. No `Debug`: a type list
/// is never printed.
#[derive(Default)]
pub(crate) struct OfferData(Mutex<Announced>);

/// The kept types (at most `MAX_TYPES`) and, apart from that cap, the first password hint and
/// whether the own marker came: a hint announced late is never lost to the cap.
#[derive(Default)]
struct Announced {
    types: Vec<String>,
    hint: Option<&'static str>,
    own: bool,
}

impl OfferData {
    pub(super) fn push(&self, mime: String) {
        let mut a = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if a.hint.is_none() {
            a.hint = SENSITIVE.into_iter().find(|s| *s == mime);
        }
        a.own |= mime == MARKER;
        if a.types.len() < MAX_TYPES {
            a.types.push(mime);
        }
    }

    /// The kept types, plus the hint and the marker when the cap dropped them.
    pub(super) fn types(&self) -> Vec<String> {
        let a = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut types = a.types.clone();
        if let Some(h) = a.hint.filter(|h| !types.iter().any(|t| t == h)) {
            types.push(h.to_string());
        }
        if a.own && !types.iter().any(|t| t == MARKER) {
            types.push(MARKER.to_string());
        }
        types
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_hint_past_the_type_cap_is_still_seen() {
        use alpheus_launcher_kit::clipboard::offer::{skip::Skip, verdict::Verdict, verdict::verdict};
        let data = OfferData::default();
        for i in 0..MAX_TYPES {
            data.push(format!("application/x-filler-{i}"));
        }
        data.push("text/plain".to_string());
        data.push("x-kde-passwordManagerHint".to_string());
        let types = data.types();
        assert!(types.len() <= MAX_TYPES + 2, "still bounded");
        assert_eq!(verdict(types.iter().map(String::as_str), false), Verdict::Skip(Skip::Sensitive));
        let data = OfferData::default();
        for i in 0..MAX_TYPES {
            data.push(format!("application/x-filler-{i}"));
        }
        data.push(MARKER.to_string());
        let types = data.types();
        assert_eq!(verdict(types.iter().map(String::as_str), false), Verdict::Skip(Skip::Own));
    }
}
