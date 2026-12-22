//! The whole value of `{voice}`.

use std::ffi::OsStr;

/// The value of `{voice}`, whole: built only by `VoiceConfig::voice_arg` from an entry, so no text of a
/// reading, a request or a state file can reach an argv through it (`tests/guardrails_voice.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceArg(pub(super) String);

impl VoiceArg {
    pub fn as_os(&self) -> &OsStr {
        OsStr::new(&self.0)
    }
}
