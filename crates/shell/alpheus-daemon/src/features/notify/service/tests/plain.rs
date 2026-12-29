//! A notice of the shell's own stays as long as the server's default, like any bubble that asks
//! for no time of its own.

use crate::features::notify::service::types::plain_notice;
use alpheus_notify::notify::timeouts::{Timeouts, timeout};
use std::time::Duration;

#[test]
fn a_plain_notice_stays_for_the_default_time() {
    let t = Timeouts { default: Duration::from_secs(5), min: Duration::from_secs(2), max: Duration::from_secs(9) };
    let n = plain_notice("Copied instead", "");
    assert_eq!(timeout(n.urgency, n.expire_ms, &t), Some(t.default));
}
