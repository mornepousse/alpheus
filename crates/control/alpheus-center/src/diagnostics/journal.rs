//! `journalctl -o json`: one JSON object per line. Only the fields the view shows are kept;
//! everything else journald adds (hostname, machine and boot ids, the command line…) is dropped
//! at the parse.
//!
//! Never:
//! - launch a tool or open a file: the backend does that, and these only read what it printed;
//! - keep a field the view does not show: what journald or `coredumpctl` adds is dropped at the
//!   parse, so a secret in the environment or a command line is never carried;
//! - trust a text: everything from outside passes `text::clean_line` before it is kept.
//!
//! See: docs/features/control-center.md ("Diag"), docs/decisions.md (the Diag entries),
//! AGENTS.md ("No private data in fixtures or logs").

use super::names::valid_cursor;
use alpheus_common::text::clean_line;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub cursor: String,
    pub time_us: u64,
    pub priority: u8,
    /// `SYSLOG_IDENTIFIER`, else `_COMM`; empty when neither.
    pub ident: String,
    /// `_SYSTEMD_UNIT`, else `_SYSTEMD_USER_UNIT`; empty when neither.
    pub unit: String,
    pub pid: Option<u32>,
    pub message: String,
}

/// Longest message kept, in characters.
pub const MAX_MESSAGE: usize = 1024;

/// The shown text of a field journald gave over 4,096 bytes of (JSON `null`).
pub const TOO_LONG: &str = "[message too long]";

/// The entries of `json`, at most `max`; true when there were more (the extra ones dropped, the
/// first `max` kept so a follow read continues from the last kept cursor). A line that is not
/// a whole JSON object (a read cut mid-line) or whose cursor is not valid is skipped.
pub fn parse_entries(json: &[u8], max: usize) -> (Vec<Entry>, bool) {
    let mut entries = Vec::new();
    for line in json.split(|&b| b == b'\n') {
        let Ok(serde_json::Value::Object(o)) = serde_json::from_slice::<serde_json::Value>(line) else { continue };
        let Some(entry) = entry(&o) else { continue };
        if entries.len() == max {
            return (entries, true);
        }
        entries.push(entry);
    }
    (entries, false)
}

fn entry(o: &serde_json::Map<String, serde_json::Value>) -> Option<Entry> {
    let str_of = |k: &str| o.get(k).and_then(|v| v.as_str());
    let cursor = str_of("__CURSOR").filter(|c| valid_cursor(c))?.to_string();
    let message = match o.get("MESSAGE") {
        Some(serde_json::Value::String(s)) => clean_line(s, MAX_MESSAGE),
        Some(serde_json::Value::Array(bytes)) => {
            let raw: Vec<u8> = bytes.iter().filter_map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok())).collect();
            clean_line(&String::from_utf8_lossy(&raw), MAX_MESSAGE)
        }
        Some(serde_json::Value::Null) => TOO_LONG.to_string(),
        _ => String::new(),
    };
    Some(Entry {
        cursor,
        time_us: str_of("__REALTIME_TIMESTAMP").and_then(|t| t.parse().ok()).unwrap_or(0),
        priority: str_of("PRIORITY").and_then(|p| p.parse().ok()).unwrap_or(6),
        ident: clean_line(str_of("SYSLOG_IDENTIFIER").or_else(|| str_of("_COMM")).unwrap_or(""), 100),
        unit: clean_line(str_of("_SYSTEMD_UNIT").or_else(|| str_of("_SYSTEMD_USER_UNIT")).unwrap_or(""), 256),
        pid: str_of("_PID").and_then(|p| p.parse().ok()),
        message,
    })
}
