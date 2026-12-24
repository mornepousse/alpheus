//! The rule that decides what is read again and when: the clock tick, the focus, the failed domains.

use super::{App, FAILED_RETRY, UNFOCUSED_FACTOR};
use crate::run::worker::domain::Domain;
use crate::run::worker::request::Request;
use std::time::Instant;

impl App {
    /// The clock tick (the real loop calls it each turn): drops expired toasts, runs the Displays
    /// trial's countdown (`displays_tick`) and the journal's follow read (`journal_tick`), then,
    /// unless the Diag tab holds its refresh back (`diagnostics_refresh_held`, the journal view open),
    /// asks the worker to read the shown tab again once its period has passed (`TabSpec::refresh`).
    /// A tab with no period (Power, Theme) is never read on a tick.
    pub fn on_tick(&mut self, now: Instant) {
        self.toasts.retain(|t| t.until > now);
        self.displays_tick(now);
        self.journal_tick(now);
        self.settings_tick(now);
        if self.diagnostics_refresh_held() {
            return;
        }
        // Out of focus every period is five times longer: the window may still be in view, tiled
        // beside the focused one, so it slows down and never freezes. A failed domain keeps its 15 s.
        let slow = if self.focused { 1 } else { UNFOCUSED_FACTOR };
        let Some(tab_period) = self.tab.refresh() else { return };
        // A failed domain is not probed on the normal tick: a broken tool
        // (a wrapper script may report every failure the same way) must not be
        // relaunched at every tab period (1 to 5 s). It's re-read at most every 15 s, and on
        // entering the tab or after an action.
        let mut ds: Vec<Domain> = Vec::new();
        for d in self.tab.read_domains(&self.session) {
            // Shield and the Wi-Fi list cost a command or more: read on entry, after an action and on F5 only.
            if !d.on_period() {
                continue;
            }
            // Each domain has its own period (`Tab::domain_period`), counted from its last read.
            let period = if self.domain_failed(d) { FAILED_RETRY } else { self.tab.domain_period(d).unwrap_or(tab_period) * slow };
            let read_now = match self.last_read.get(&d) {
                Some(t) => now.duration_since(*t) >= period,
                None => true,
            };
            if read_now {
                ds.push(d);
            }
        }
        self.push_refresh(ds, now);
    }

    /// Requests a re-read of `ds` and records the time, domain by domain.
    pub(super) fn push_refresh(&mut self, ds: Vec<Domain>, now: Instant) {
        if ds.is_empty() {
            return;
        }
        for d in &ds {
            self.last_read.insert(*d, now);
        }
        self.requests.push(Request::Refresh(ds));
    }

    /// Whether the last read of `d` failed. The health read (`Domain::Health`) never counts as
    /// failed.
    fn domain_failed(&self, d: Domain) -> bool {
        match d {
            Domain::Volume => self.data.volume.is_failed(),
            Domain::Brightness => self.data.brightness.is_failed(),
            Domain::Dnd => self.data.dnd.is_failed(),
            Domain::KbdBacklight => self.data.kbd.is_failed(),
            Domain::NightQuick => self.data.night_quick.is_failed(),
            Domain::KeepAwake => self.data.keep_awake.is_failed(),
            Domain::Profiles => self.data.profiles.is_failed(),
            Domain::Network => self.data.network.is_failed(),
            Domain::Bluetooth => self.data.bluetooth.is_failed(),
            Domain::Paired => self.data.paired.is_failed(),
            Domain::Audio => self.data.audio.is_failed(),
            Domain::Displays => self.data.displays.is_failed(),
            Domain::Battery => self.data.battery.is_failed(),
            Domain::Shield => self.data.shield.is_failed(),
            Domain::NightAuto => self.data.night_auto.is_failed(),
            Domain::Airplane => self.data.airplane.is_failed(),
            Domain::Vpn => self.data.vpn.is_failed(),
            Domain::Wifi => self.data.wifi.is_failed(),
            Domain::Settings => self.settings.body.is_failed(),
            Domain::Failed => self.domain_diag_failing(d),
            Domain::Health => false,
        }
    }

    /// Asks for all of the shown tab's domains now (entering the tab, after an action).
    pub(super) fn refresh_tab(&mut self, now: Instant) {
        self.push_refresh(self.tab.read_domains(&self.session), now);
    }

    /// The terminal gained or lost the focus (crossterm's focus events). It only sets the flag: the
    /// next tick reads what is due, so focus-follows-mouse passes never cause a burst of reads.
    pub fn on_focus(&mut self, focused: bool) {
        self.focused = focused;
    }
}
