//! `HealthInputs`, what the health rows are made from, and the rows.

use crate::app::center::tabs::diagnostics::health_read::HealthRead;
use crate::app::center::tabs::diagnostics::health_row::{HealthRow, row};
use crate::app::center::tabs::diagnostics::section::Section;
use crate::app::center::tabs::diagnostics::wayland_health::WaylandHealth;
use crate::backends::diagnostics::check_result::CheckResult;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::config::center::check::Check;
use crate::diagnostics::units::FailedUnit;
use alpheus_common::text::clean_line;

/// What the Session health rows are made from.
pub struct HealthInputs<'a> {
    pub read: Option<&'a HealthRead>,
    pub failed_user: &'a Section<FailedUnit>,
    pub daemon: Option<&'a PokeAnswer>,
    /// The declared checks and their last outcomes (none until read).
    pub checks: &'a [(Check, Option<CheckResult>)],
}

/// The Session health rows, in order: the compositor, `WAYLAND_DISPLAY`, the systemd user
/// environment, the failed user units, the daemon, then the declared checks. A check whose answer
/// has not come yet has no row.
pub fn health_rows(i: &HealthInputs) -> Vec<HealthRow> {
    let mut rows = Vec::new();
    if let Some(h) = i.read {
        session_rows(&mut rows, h);
    }
    match (&i.failed_user.items, &i.failed_user.error) {
        (Some(v), _) if v.is_empty() => rows.push(row(true, "no failed user unit", None)),
        (Some(v), _) => rows.push(row(false, format!("{} failed user unit{}", v.len(), if v.len() == 1 { "" } else { "s" }), None)),
        (None, Some(e)) => rows.push(row(false, format!("failed user units unreadable: {e}"), None)),
        (None, None) => {}
    }
    match i.daemon {
        None => {}
        Some(PokeAnswer::Done) => rows.push(row(true, "the alpheus daemon answers", None)),
        Some(PokeAnswer::Unreachable(_)) => rows.push(row(false, "the alpheus daemon does not answer", None)),
    }
    for (check, result) in i.checks {
        let Some(r) = result else { continue };
        let name = clean_line(&check.name, 40);
        let fix = check.fix.as_ref().map(|f| clean_line(f, 200));
        rows.push(if r.ok {
            row(true, name, None)
        } else if r.detail.is_empty() {
            row(false, name, fix)
        } else {
            row(false, format!("{name}: {}", r.detail), fix)
        });
    }
    rows
}

/// The rows of one health read: the compositor, `WAYLAND_DISPLAY`, the systemd user environment.
fn session_rows(rows: &mut Vec<HealthRow>, h: &HealthRead) {
    rows.push(match &h.compositor {
        None => row(false, "no compositor detected: outside a session?", None),
        Some(c) if c.answers => row(true, format!("{} answers", c.name), None),
        Some(c) => row(false, format!("{} does not answer", c.name), None),
    });
    rows.push(match &h.wayland {
        WaylandHealth::Unset => row(false, "WAYLAND_DISPLAY is not set", None),
        WaylandHealth::Missing(n) => row(false, format!("WAYLAND_DISPLAY {n}: no such socket"), None),
        WaylandHealth::Reachable(n) => row(true, format!("WAYLAND_DISPLAY {n} reachable"), None),
    });
    match &h.systemd_env {
        Err(e) => rows.push(row(false, format!("systemd user environment unreadable: {e}"), None)),
        Ok(theirs) => env_rows(rows, h, theirs),
    }
}

/// One row per variable of this session that systemd's user environment lacks or has differently,
/// or one ok row when they all match.
fn env_rows(rows: &mut Vec<HealthRow>, h: &HealthRead, theirs: &[(String, String)]) {
    let before = rows.len();
    for (name, ours) in &h.own_env {
        let fix = Some(format!("systemctl --user import-environment {name}"));
        // The compositor variable's value is a path or a signature: only its name is shown.
        let plain = name == "WAYLAND_DISPLAY";
        match theirs.iter().find(|(n, _)| n == name) {
            Some((_, v)) if v == ours => {}
            Some((_, v)) if plain => {
                rows.push(row(false, format!("systemd --user has {name}={v} (this session: {ours})"), fix));
            }
            None if plain => rows.push(row(false, format!("systemd --user has no {name} (this session: {ours})"), fix)),
            Some(_) => rows.push(row(false, format!("systemd --user has a different {name}"), fix)),
            None => rows.push(row(false, format!("systemd --user has no {name}"), fix)),
        }
    }
    if rows.len() == before {
        rows.push(row(true, "systemd --user environment matches this session", None));
    }
}

/// "✓ all good" or "✗ N problems".
pub fn health_summary(rows: &[HealthRow]) -> String {
    match rows.iter().filter(|r| !r.ok).count() {
        0 => "✓ all good".into(),
        1 => "✗ 1 problem".into(),
        n => format!("✗ {n} problems"),
    }
}
