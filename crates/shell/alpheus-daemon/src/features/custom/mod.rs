//! `CustomApp`, push-driven custom bar slots and their optional TTL deadline timer.
//!
//! Nothing runs when the `custom` module is not in `bar.toml`, and no timer is armed unless at
//! least one active slot has a TTL. Every log line is a fixed word: slot text, icons, tooltips and
//! unknown ids are never logged.

use crate::wayland::App;
use alpheus_bar::state::custom::CustomSlot;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_config::modules::custom_config::CustomSlotConfig;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::verbs::custom::CustomVerb;
use alpheus_surface::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::{Duration, Instant};

/// Outcome of applying a `--custom` verb.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CustomOut {
    /// The `custom` module is not enabled: no-op (`Reply::Done`).
    Ignored,
    /// The slot id is not declared in `[[custom]]`.
    Unknown,
    /// State changed (or stayed valid): new ordered slots, next expiry deadline and fixed log word.
    Updated { slots: Vec<CustomSlot>, next: Option<Instant>, log_word: &'static str },
}

/// Pure in-memory table of pushed custom slots, bounded by the declared `[[custom]]` entries.
#[derive(Debug, Default)]
pub(crate) struct CustomState {
    entries: Vec<(String, CustomSlot, Option<Instant>)>,
}

impl CustomState {
    /// Applies `verb` against the declared `config` slots at `now`.
    pub(crate) fn apply(&mut self, verb: &CustomVerb, config: &[CustomSlotConfig], now: Instant) -> CustomOut {
        let id = match verb {
            CustomVerb::Set { id, .. } | CustomVerb::Clear { id } => id.as_str(),
        };
        let Some(slot_cfg) = config.iter().find(|c| c.id == id) else {
            return CustomOut::Unknown;
        };
        let log_word = match verb {
            CustomVerb::Clear { .. } => {
                self.entries.retain(|(k, _, _)| k != id);
                "custom: cleared"
            }
            CustomVerb::Set { id, icon, text, hue, tooltip, ttl } => {
                let effective_ttl = ttl.or_else(|| (slot_cfg.ttl > 0).then_some(slot_cfg.ttl));
                let expires_at = effective_ttl.and_then(|secs| now.checked_add(Duration::from_secs(secs)));
                let slot = CustomSlot { id: id.clone(), icon: *icon, text: text.clone(), hue: *hue, tooltip: tooltip.clone() };
                if let Some(entry) = self.entries.iter_mut().find(|(k, _, _)| k == id) {
                    entry.1 = slot;
                    entry.2 = expires_at;
                } else {
                    self.entries.push((id.clone(), slot, expires_at));
                }
                "custom: updated"
            }
        };
        CustomOut::Updated { slots: self.view(config), next: self.next_expiry(), log_word }
    }

    /// Drops any slot whose TTL has elapsed by `now`; `None` when nothing expired.
    pub(crate) fn expire(&mut self, config: &[CustomSlotConfig], now: Instant) -> Option<(Vec<CustomSlot>, Option<Instant>)> {
        let before = self.entries.len();
        self.entries.retain(|(_, _, exp)| !exp.is_some_and(|at| at <= now));
        if self.entries.len() == before {
            return None;
        }
        Some((self.view(config), self.next_expiry()))
    }

    /// Active slots ordered as declared in `bar.toml`.
    fn view(&self, config: &[CustomSlotConfig]) -> Vec<CustomSlot> {
        let mut out = Vec::with_capacity(self.entries.len());
        for cfg in config {
            if let Some((_, slot, _)) = self.entries.iter().find(|(k, _, _)| *k == cfg.id) {
                out.push(slot.clone());
            }
        }
        out
    }

    /// Earliest active expiration deadline; `None` when no slot has a TTL.
    fn next_expiry(&self) -> Option<Instant> {
        self.entries.iter().filter_map(|(_, _, exp)| *exp).min()
    }
}

/// Daemon wrapper holding the pushed slot state and one optional expiry timer.
pub(crate) struct CustomApp {
    state: CustomState,
    timer: DeadlineTimer,
}

impl CustomApp {
    pub(crate) fn new() -> CustomApp {
        CustomApp { state: CustomState::default(), timer: DeadlineTimer::new() }
    }

    pub(crate) fn verb(&mut self, verb: &CustomVerb, config: &BarConfig, now: Instant) -> CustomOut {
        if !config.modules.contains(&ModuleId::Custom) {
            return CustomOut::Ignored;
        }
        self.state.apply(verb, &config.custom, now)
    }

    pub(crate) fn expire(&mut self, config: &BarConfig, now: Instant) -> Option<(Vec<CustomSlot>, Option<Instant>)> {
        self.state.expire(&config.custom, now)
    }

    pub(crate) fn sync_timer<D: 'static>(
        &mut self,
        handle: Option<&LoopHandle<'static, D>>,
        at: Option<Instant>,
        tick: fn(&mut D, Instant),
    ) {
        self.timer.sync_opt(handle, at, tick);
    }

    pub(crate) fn fired(&mut self) {
        self.timer.fired();
    }
}

impl App {
    /// Answers `alpheus-launch --custom <id> …`, updates the bar and rearms or disarms the TTL timer.
    pub(crate) fn custom_verb(&mut self, verb: &CustomVerb) -> Reply {
        let now = Instant::now();
        match self.custom.verb(verb, &self.bar.config, now) {
            CustomOut::Ignored => Reply::Done,
            CustomOut::Unknown => Reply::Error("unknown custom slot".into()),
            CustomOut::Updated { slots, next, log_word } => {
                log(log_word);
                if self.bar.apply(Msg::Custom(slots)) {
                    self.dirty = true;
                }
                self.custom.sync_timer(self.loop_handle.as_ref(), next, App::custom_tick);
                Reply::Done
            }
        }
    }

    /// Expiry callback for the custom TTL deadline timer.
    pub(crate) fn custom_tick(&mut self, now: Instant) {
        self.custom.fired();
        let next = if let Some((slots, next)) = self.custom.expire(&self.bar.config, now) {
            log("custom: expired");
            if self.bar.apply(Msg::Custom(slots)) {
                self.dirty = true;
            }
            next
        } else {
            self.custom.state.next_expiry()
        };
        self.custom.sync_timer(self.loop_handle.as_ref(), next, App::custom_tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_ipc::launcher_ipc::verbs::custom::CustomHue;

    fn cfg_with(slots: &[(&str, u64)]) -> BarConfig {
        let mut c = BarConfig::default();
        c.modules.push(ModuleId::Custom);
        c.custom = slots.iter().map(|&(id, ttl)| CustomSlotConfig { id: id.into(), ttl, ..CustomSlotConfig::default() }).collect();
        c
    }

    fn set(id: &str, text: &str, ttl: Option<u64>) -> CustomVerb {
        CustomVerb::Set { id: id.into(), icon: None, text: text.into(), hue: Some(CustomHue::Cyan), tooltip: String::new(), ttl }
    }

    #[test]
    fn custom_module_off_ignores_updates_silently() {
        let cfg = BarConfig::default();
        let mut app = CustomApp::new();
        assert_eq!(app.verb(&set("weather", "18C", None), &cfg, Instant::now()), CustomOut::Ignored);
    }

    #[test]
    fn unknown_slot_is_rejected_and_declared_slots_keep_config_order() {
        let cfg = cfg_with(&[("weather", 0), ("nix", 0)]);
        let now = Instant::now();
        let mut app = CustomApp::new();
        assert_eq!(app.verb(&set("missing", "x", None), &cfg, now), CustomOut::Unknown);

        let CustomOut::Updated { slots, next, log_word } = app.verb(&set("nix", "3", None), &cfg, now) else {
            panic!("expected updated");
        };
        assert_eq!((slots.len(), next, log_word), (1, None, "custom: updated"));

        let CustomOut::Updated { slots, next, .. } = app.verb(&set("weather", "18C", None), &cfg, now) else {
            panic!("expected updated");
        };
        let ids: Vec<&str> = slots.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["weather", "nix"], "follows [[custom]] order in bar.toml");
        assert_eq!(next, None, "no TTL arms no timer");

        let CustomOut::Updated { slots, log_word, .. } = app.verb(&CustomVerb::Clear { id: "weather".into() }, &cfg, now) else {
            panic!("expected updated");
        };
        assert_eq!(log_word, "custom: cleared");
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].id, "nix");
    }

    #[test]
    fn ttl_expires_slots_and_advances_deadline() {
        let cfg = cfg_with(&[("a", 60), ("b", 0)]);
        let t0 = Instant::now();
        let mut app = CustomApp::new();

        // Uses slot config ttl = 60 s.
        let CustomOut::Updated { next, .. } = app.verb(&set("a", "1", None), &cfg, t0) else { panic!("updated") };
        assert_eq!(next, Some(t0 + Duration::from_secs(60)));

        // Per-push ttl = 10 s overrides b's 0 and becomes the earliest deadline.
        let CustomOut::Updated { next, .. } = app.verb(&set("b", "2", Some(10)), &cfg, t0) else { panic!("updated") };
        assert_eq!(next, Some(t0 + Duration::from_secs(10)));

        assert!(app.expire(&cfg, t0 + Duration::from_secs(5)).is_none());

        let (slots, next) = app.expire(&cfg, t0 + Duration::from_secs(10)).expect("b expired");
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].id, "a");
        assert_eq!(next, Some(t0 + Duration::from_secs(60)));

        let (slots, next) = app.expire(&cfg, t0 + Duration::from_secs(60)).expect("a expired");
        assert!(slots.is_empty());
        assert_eq!(next, None, "timer disarms once no slot with TTL remains");
    }
}
