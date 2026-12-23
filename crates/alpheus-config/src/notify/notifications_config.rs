//! `[notifications]`, its rules and `[osd]`.

use crate::notify::notify_rule::{NOTIFY_RULE_APP_MAX, NOTIFY_RULES_MAX, NotifyRule};
use crate::notify::rule_action::RuleAction;
use serde::Deserialize;

/// The bounds of `[notifications]`.
pub const NOTIFY_TIMEOUT_LIMIT: u32 = 600;
pub const NOTIFY_VISIBLE_MAX: u8 = 8;
pub const NOTIFY_WIDTH_MIN: u16 = 24;
pub const NOTIFY_WIDTH_MAX: u16 = 80;
pub const NOTIFY_HISTORY_MAX: u16 = 200;

/// `[notifications]`: the bubbles' timeouts, count and width, and the
/// history's length.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    /// Seconds a bubble stays when the app sends -1.
    pub timeout: u32,
    /// An app's own timeout is clamped to `timeout_min..=timeout_max` seconds; 0 means `timeout_max`.
    pub timeout_min: u32,
    pub timeout_max: u32,
    /// Bubbles shown at once (1 to 8); the others wait.
    pub max_visible: u8,
    /// A bubble's width in cells (24 to 80).
    pub width: u16,
    /// Entries the panel keeps (0 to 200; 0: none).
    pub history: u16,
    /// Do not disturb while the privacy graph shows a screen capture (needs `privacy` in `modules`).
    pub dnd_while_sharing: bool,
    /// `[[notifications.rules]]`: per app, first match wins, at most `NOTIFY_RULES_MAX`.
    pub rules: Vec<NotifyRule>,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        NotificationsConfig {
            timeout: 5,
            timeout_min: 2,
            timeout_max: 20,
            max_visible: 4,
            width: 40,
            history: 50,
            dnd_while_sharing: false,
            rules: Vec::new(),
        }
    }
}

pub(crate) fn check_notifications(n: &NotificationsConfig) -> Result<(), String> {
    if !((1..=n.timeout).contains(&n.timeout_min) && (n.timeout..=NOTIFY_TIMEOUT_LIMIT).contains(&n.timeout_max)) {
        return Err(format!(
            "notifications: need 1 ≤ timeout_min ≤ timeout ≤ timeout_max ≤ {NOTIFY_TIMEOUT_LIMIT} s (got {}, {}, {})",
            n.timeout_min, n.timeout, n.timeout_max
        ));
    }
    if !(1..=NOTIFY_VISIBLE_MAX).contains(&n.max_visible) {
        return Err(format!("notifications.max_visible {} out of range 1 to {NOTIFY_VISIBLE_MAX}", n.max_visible));
    }
    if !(NOTIFY_WIDTH_MIN..=NOTIFY_WIDTH_MAX).contains(&n.width) {
        return Err(format!("notifications.width {} out of range {NOTIFY_WIDTH_MIN} to {NOTIFY_WIDTH_MAX} cells", n.width));
    }
    if n.history > NOTIFY_HISTORY_MAX {
        return Err(format!("notifications.history {} out of range 0 to {NOTIFY_HISTORY_MAX}", n.history));
    }
    if n.rules.len() > NOTIFY_RULES_MAX {
        return Err(format!("notifications.rules: at most {NOTIFY_RULES_MAX} (got {})", n.rules.len()));
    }
    for (i, r) in n.rules.iter().enumerate() {
        let at = i + 1;
        let app = r.app.trim();
        if app.is_empty() {
            return Err(format!("notifications.rules[{at}]: app empty"));
        }
        if app.len() > NOTIFY_RULE_APP_MAX || app.chars().any(|c| c.is_control() || alpheus_base::text::invisible(c)) {
            return Err(format!("notifications.rules[{at}]: app too long (over {NOTIFY_RULE_APP_MAX} bytes) or with control characters"));
        }
        if r.action.is_none() && r.urgency.is_none() {
            return Err(format!("notifications.rules[{at}]: needs action or urgency"));
        }
        if r.action == Some(RuleAction::Drop) && r.urgency.is_some() {
            return Err(format!("notifications.rules[{at}]: drop takes no urgency"));
        }
    }
    Ok(())
}
