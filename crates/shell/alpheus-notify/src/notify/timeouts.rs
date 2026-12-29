//! `Timeouts`, how long a bubble stays: by its urgency and the app's own choice.

use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub default: Duration,
    pub min: Duration,
    pub max: Duration,
}

impl Timeouts {
    pub fn of(cfg: &NotificationsConfig) -> Timeouts {
        let s = |n: u32| Duration::from_secs(n.into());
        Timeouts { default: s(cfg.timeout), min: s(cfg.timeout_min), max: s(cfg.timeout_max) }
    }
}

/// How long a bubble stays: None (sticky) when critical; a negative `expire_ms` is the default, 0
/// is `max`, any other is clamped to `min..=max`. The config refuses a `min` above `max`, but this
/// function does not rely on it (`Center::new` takes any config without checking it), so it never
/// panics. See docs/decisions.md, "A bubble's timeout follows its urgency".
pub fn timeout(urgency: Urgency, expire_ms: i32, t: &Timeouts) -> Option<Duration> {
    if urgency == Urgency::Critical {
        return None;
    }
    Some(match expire_ms {
        ..0 => t.default,
        0 => t.max,
        // `.max(t.min).min(t.max)` rather than `clamp`: `clamp` panics when min is above max.
        ms => Duration::from_millis(u64::from(ms.unsigned_abs())).max(t.min).min(t.max),
    })
}
