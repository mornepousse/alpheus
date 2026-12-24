//! The reads a session makes by itself: the initial ones, the panels already open, the first publication.

use crate::battery::upower;
use crate::session::charge::charged;
use crate::session::connected::Run;
use crate::session::publish_gate::{asked, publish_if_changed};
use crate::session::reads::{bt_into, read, read_all, vpn_into, wifi_into};
use crate::session::units::{units_done, units_soft};
use crate::wire::domain::Domain;
use alpheus_base::log::write as log;
use alpheus_paint::memory::release_memory;
use alpheus_sources::panel_scope::PanelScope;
use std::io;

impl Run<'_, '_> {
    pub(super) fn publish(&mut self) -> bool {
        publish_if_changed(&mut self.last, &self.s, self.publish)
    }

    pub(super) fn charged(&mut self) -> io::Result<()> {
        charged(&mut self.charge, self.bus, &mut self.s, self.log_state)
    }

    pub(super) fn units_done(&mut self) -> io::Result<bool> {
        units_done(&mut self.link, self.bus, self.s.units, self.units_read)
    }

    /// `units_done` where its failure only waits in `err`; false: the loop is gone.
    pub(super) fn told(&mut self, err: &mut Option<io::Error>) -> bool {
        match self.units_done() {
            Ok(more) => more,
            Err(e) => {
                *err = Some(e);
                true
            }
        }
    }

    /// The failed-units count read now, its failure softened for the link.
    pub(super) fn reread_units(&mut self) -> io::Result<bool> {
        let r = read(self.bus, Domain::Units, &mut self.s, self.log_state);
        units_soft(r, &mut self.link, self.bus.now())
    }

    /// Every wanted domain read; the link told when the count was skipped or failed softly.
    pub(super) fn read_wanted(&mut self) -> (Option<io::Error>, bool) {
        let mut units_ok = false;
        let failed = read_all(self.bus, self.domains, &mut self.s, self.log_state, &mut units_ok);
        if self.domains.contains(&Domain::Units) && !units_ok && failed.is_none() {
            self.link.attempted(self.bus.now());
        }
        (failed, units_ok)
    }

    pub(super) fn ask_wifi(&mut self, snap: (PanelScope, u64)) -> io::Result<()> {
        let r = asked(snap, &mut self.s.wifi_open, |scope| self.reader.rescope(self.bus, scope));
        wifi_into(r, &mut self.s)
    }

    pub(super) fn ask_bt(&mut self, snap: (PanelScope, u64)) -> io::Result<()> {
        let r = asked(snap, &mut self.s.bt_open, |scope| self.bt_reader.rescope(self.bus, scope));
        bt_into(r, &mut self.s)
    }

    pub(super) fn ask_vpn(&mut self, snap: (PanelScope, u64)) -> io::Result<()> {
        let r = asked(snap, &mut self.s.vpn_open, |scope| self.vpn_reader.rescope(self.bus, scope));
        vpn_into(r, &mut self.s)
    }

    /// The initial reads: the domains, then each panel already open when this session starts (a
    /// reconnection). A word left waiting from the previous session is answered by this read:
    /// drained, never read twice. Returns the failure, if any, and whether the count was read.
    fn first_reads(&mut self) -> (Option<io::Error>, bool) {
        let (mut failed, units_ok) = self.read_wanted();
        self.wifi.drain();
        self.wifi_seen = self.wifi.snapshot();
        if let Err(e) = self.ask_wifi(self.wifi_seen) {
            failed = Some(e);
        }
        self.bt.drain();
        self.bt_seen = self.bt.snapshot();
        if let Err(e) = self.ask_bt(self.bt_seen) {
            failed = Some(e);
        }
        self.vpn.drain();
        self.vpn_seen = self.vpn.snapshot();
        if let Err(e) = self.ask_vpn(self.vpn_seen) {
            failed = Some(e);
        }
        (failed, units_ok)
    }

    /// The initial reads and publication, then what waits for it. False: the session is over.
    pub(super) fn start(&mut self) -> io::Result<bool> {
        let (mut failed, units_ok) = self.first_reads();
        if !self.publish() {
            return Ok(false);
        }
        // Right after the initial publish: the startup
        // GetAll/GetManagedObjects/EnumerateDevices replies are done allocating
        // by now, and `malloc_trim` is cheap (a few µs) — freeing here, rather
        // than waiting for a first signal that may be seconds or minutes away,
        // gives the lower startup footprint (budget: 15 MB) sooner.
        release_memory();
        // The count was read: the loop is told, and systemd subscribed to (after the publish, so the
        // wait for the bus never delays the bar's first state).
        if units_ok && !self.told(&mut failed) {
            return Ok(false);
        }
        if let Some(e) = failed {
            return Err(e);
        }
        // The one activation (module doc): after the publish, so its wait never delays the others.
        if self.domains.contains(&Domain::Battery) {
            upower::activate_if_absent(self.bus, &mut |m| log(m));
            // The start rule: after the first publish, so the call never delays the bar's first state.
            let c = self.charged();
            if !self.publish() {
                return Ok(false);
            }
            c?;
        }
        Ok(true)
    }
}
