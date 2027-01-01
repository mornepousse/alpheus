//! What the tests share: an entry as the centre keeps it, the time it is seen at, and a count of seconds.

use crate::notify::{entry::Entry, shown::Shown};
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Duration;

/// A live notification as `Center` keeps it (fictional apps and texts), at 14:02.
pub(super) fn entry(id: u32, app: &str, summary: &str, body: &str) -> Entry {
    Entry {
        id,
        revision: 1,
        identity: app.to_lowercase(),
        app: app.to_string(),
        glyph: 'M',
        summary: summary.to_string(),
        body: body.to_string(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        at: 14 * 60 + 2,
        live: true,
        read: false,
        resident: false,
        value: None,
    }
}

/// 14:30 on day 0 (1970-01-01): the entries' own day.
pub(super) const NOW: u32 = 14 * 60 + 30;

pub(super) fn shown(e: &Entry) -> Shown<'_> {
    Shown { entry: e, critical: false }
}

pub(super) fn texts(b: &Boxed) -> Vec<String> {
    b.rows.iter().map(|g| g.text().trim_end().to_string()).collect()
}

pub(in crate::notify) fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}
