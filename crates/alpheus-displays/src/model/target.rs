//! `Target`, the state wanted for one head, every head's target and the no-op diff.

use super::head::Head;
use super::resolve::resolve_mode;
use alpheus_common::displays::step::Step;

/// The refusal of a configuration that leaves every screen off.
pub const NO_SCREEN: &str = "refused: no screen would stay on";
/// Two scales closer than this are the same.
const SCALE_TOLERANCE: f64 = 0.005;
/// Mode index of an enabled head whose mode is unknown: it is left as it is.
/// The applier must not send a mode for it, and `is_noop` takes it as
/// unchanged. Its other fields are the head's own, sanitised.
pub const KEEP: usize = usize::MAX;

/// Desired state of one head: (mode index or `KEEP`, x, y, scale,
/// transform); `None` = disabled. A scale that is not finite and positive
/// reads as 1.0 and a transform above 7 as 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub name: String,
    pub state: Option<(usize, i32, i32, f64, u8)>,
}

fn sane_scale(s: f64) -> f64 {
    if s.is_finite() && s > 0.0 { s } else { 1.0 }
}

fn sane_transform(t: u8) -> u8 {
    if t > 7 { 0 } else { t }
}

/// Every head's target: its step if any, else what it is now.
pub fn targets(heads: &[Head], steps: &[Step]) -> Result<Vec<Target>, String> {
    if let Some(s) = steps.iter().find(|s| !heads.iter().any(|h| h.name == s.output)) {
        return Err(format!("{}: no such screen", s.output));
    }
    let mut out = Vec::with_capacity(heads.len());
    for h in heads {
        let state = match steps.iter().rev().find(|s| s.output == h.name) {
            Some(Step { active: Some(a), .. }) => {
                let i = resolve_mode(h, a.mode).ok_or_else(|| format!("{}: no such mode", h.name))?;
                Some((i, a.x, a.y, sane_scale(a.scale.as_f64()), sane_transform(a.transform)))
            }
            Some(_) => None,
            None => h.enabled.then(|| {
                let mode = h.current.filter(|&c| c < h.modes.len()).unwrap_or(KEEP);
                (mode, h.x, h.y, sane_scale(h.scale), sane_transform(h.transform))
            }),
        };
        out.push(Target { name: h.name.clone(), state });
    }
    if out.iter().all(|t| t.state.is_none()) {
        return Err(NO_SCREEN.into());
    }
    Ok(out)
}

/// Whether applying `targets` would change nothing.
pub fn is_noop(heads: &[Head], targets: &[Target]) -> bool {
    heads.len() == targets.len()
        && heads.iter().all(|h| {
            let Some(t) = targets.iter().find(|t| t.name == h.name) else { return false };
            match (&t.state, h.enabled) {
                (None, false) => true,
                (Some((i, x, y, s, tr)), true) => {
                    (*i == KEEP || Some(*i) == h.current)
                        && *x == h.x
                        && *y == h.y
                        && *tr == sane_transform(h.transform)
                        && (s - sane_scale(h.scale)).abs() <= SCALE_TOLERANCE
                }
                _ => false,
            }
        })
}
