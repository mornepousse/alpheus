//! What the controller does by itself once the screens settled.
//! It applies the matching profile, at most three times a minute, then the DisplayLink cap.

use super::{
    AUTO_WINDOW, Controller, LOG_LOWERED, LOG_NO_PROFILE, LOG_TOO_MANY, LOG_TWINS, MAX_AUTO_APPLIES, MAX_AUTO_HISTORY, Purpose, WATCHDOG,
};
use crate::control::action::DisplayAction;
use crate::model::head::to_output;
use crate::model::resolve::over_cap;
use crate::model::target::{is_noop, targets};
use alpheus_common::displays::profiles::Profile;
use alpheus_common::displays::profiles::matching::{ProfileMatch, match_profile};
use alpheus_common::displays::profiles::plan::plan_profile;
use std::time::Instant;

impl Controller {
    /// The debounce ended: the matching profile (when `auto`), then the cap.
    pub(super) fn evaluate(&mut self, profiles: &dyn Fn() -> Vec<Profile>, now: Instant) -> Vec<DisplayAction> {
        self.evaluated = Some(self.identities());
        self.changed = false;
        self.lowered.clear();
        self.auto_retry = None;
        let mut out = Vec::new();
        if self.auto {
            let profiles = profiles();
            let outs: Vec<_> = self.heads.iter().map(to_output).collect();
            match match_profile(&profiles, &outs) {
                ProfileMatch::Matches(p) => {
                    match plan_profile(p, &outs).ok().and_then(|pp| targets(&self.heads, &pp.plan.steps).ok()) {
                        // Already shown: nothing sent, nothing counted.
                        Some(t) if is_noop(&self.heads, &t) => {
                            return self.send(t, Purpose::Auto { profile: p.name.clone() }, 0, now + WATCHDOG, now);
                        }
                        Some(_) if self.too_many_applies(now) => {
                            if self.skip_line_due(now) {
                                out.push(DisplayAction::Log(LOG_TOO_MANY));
                            }
                            self.auto_retry = self.oldest_apply().map(|at| at + AUTO_WINDOW);
                        }
                        // A refusal is remembered: `evaluated` holds this set.
                        Some(t) => {
                            self.note_auto(true, now);
                            return self.send(t, Purpose::Auto { profile: p.name.clone() }, 0, now + WATCHDOG, now);
                        }
                        None => out.push(DisplayAction::LogProfile(p.name.clone())),
                    }
                }
                ProfileMatch::Ambiguous => out.push(DisplayAction::Log(LOG_TWINS)),
                // Silent without a profile at all (no displays.toml, or an empty one).
                ProfileMatch::NoMatch if !profiles.is_empty() => out.push(DisplayAction::Log(LOG_NO_PROFILE)),
                ProfileMatch::NoMatch => {}
            }
        }
        out.extend(self.cap(now));
        out
    }

    /// This set of screens already had `MAX_AUTO_APPLIES` automatic applies in the last
    /// `AUTO_WINDOW` (older ones forgotten).
    fn too_many_applies(&mut self, now: Instant) -> bool {
        let fresh = |e: &(Vec<String>, Instant)| now.saturating_duration_since(e.1) < AUTO_WINDOW;
        self.auto_applies.retain(fresh);
        self.auto_skips.retain(fresh);
        let ids = self.evaluated.as_ref();
        self.auto_applies.iter().filter(|(s, _)| Some(s) == ids).count() >= MAX_AUTO_APPLIES
    }

    /// When the evaluated set's oldest remembered apply was sent.
    fn oldest_apply(&self) -> Option<Instant> {
        let ids = self.evaluated.as_ref();
        self.auto_applies.iter().filter(|(s, _)| Some(s) == ids).map(|(_, at)| *at).min()
    }

    /// The skip line, once per window for this set.
    fn skip_line_due(&mut self, now: Instant) -> bool {
        let ids = self.evaluated.as_ref();
        if self.auto_skips.iter().any(|(s, _)| Some(s) == ids) {
            return false;
        }
        self.note_auto(false, now);
        true
    }

    /// Remembers an apply (or a skip line) for the evaluated set, the oldest dropped past the cap.
    fn note_auto(&mut self, apply: bool, now: Instant) {
        let list = if apply { &mut self.auto_applies } else { &mut self.auto_skips };
        if list.len() >= MAX_AUTO_HISTORY {
            list.remove(0);
        }
        list.push((self.evaluated.clone().unwrap_or_default(), now));
    }

    /// DisplayLink heads above 120 Hz lowered, once per head per identity set.
    pub(super) fn cap(&mut self, now: Instant) -> Vec<DisplayAction> {
        let mut targets = self.current();
        let mut out = Vec::new();
        for (h, t) in self.heads.iter().zip(&mut targets) {
            if self.lowered.contains(&h.name) {
                continue;
            }
            if let (Some(i), Some(state)) = (over_cap(h), &mut t.state) {
                state.0 = i;
                self.lowered.push(h.name.clone());
                out.push(DisplayAction::Log(LOG_LOWERED));
            }
        }
        if !out.is_empty() {
            out.extend(self.send(targets, Purpose::Cap, 0, now + WATCHDOG, now));
        }
        out
    }
}
