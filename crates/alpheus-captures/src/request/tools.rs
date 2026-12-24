//! `Tools`, which external tools `[captures]` names.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// Which external tools `[captures]` names (a key set to `[]` names none): a verb whose tool is
/// missing is refused.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tools {
    pub annotate: bool,
    pub ocr: bool,
    pub record: bool,
}

/// Which external tools `config` names.
pub fn tools_named(config: &alpheus_config::commands::captures_config::CapturesConfig) -> Tools {
    Tools { annotate: !config.annotate.is_empty(), ocr: !config.ocr.is_empty(), record: !config.record.is_empty() }
}
