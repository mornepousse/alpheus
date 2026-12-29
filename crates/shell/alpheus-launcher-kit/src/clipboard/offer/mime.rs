//! The MIME types of an offer: the text ones in order, the password managers' hints, the own marker.

/// Read preference, best first, and the own source's offer list.
pub const TEXT_TYPES: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "TEXT", "STRING"];

/// Password-manager hints, by presence: an offer carrying one is never received.
pub const SENSITIVE: [&str; 3] =
    ["x-kde-passwordManagerHint", "application/x-nspasteboard-concealed-type", "ExcludeClipboardContentFromMonitorProcessing"];

/// Added by the daemon's own source, so its re-copy is never read back.
pub const MARKER: &str = "application/x-alpheus-clipboard";

/// What the daemon's own source offers: the text types, then the marker that makes its re-copy
/// skipped when the compositor announces it back (one list for the source and for the verdict).
pub fn own_offer_types() -> impl Iterator<Item = &'static str> {
    TEXT_TYPES.into_iter().chain([MARKER])
}
