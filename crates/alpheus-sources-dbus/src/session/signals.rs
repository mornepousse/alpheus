//! What a session does with each signal: a poke, a wake, a detail signal, a domain's signal.

use crate::nm::wifi;
use crate::session::connected::Run;
use crate::session::publish_gate::spoke;
use crate::session::reads::{bt_into, read, vpn_into, wifi_into};
use crate::session::units::units_soft;
use crate::wire::domain::Domain;
use crate::wire::signal::Signal;
use crate::wire::signal::under;
use alpheus_paint::memory::release_memory;
use alpheus_sources::bluetooth::bt_scope::BtScope;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use std::io;

impl Run<'_, '_> {
    pub(super) fn on_signal(&mut self, signal: &Signal) -> io::Result<bool> {
        if signal.is_poke() {
            return self.poke();
        }
        if signal.is_wake() {
            return self.wake();
        }
        // A detail signal (its rules are on only while the detail is open): never a domain's
        // re-read, an access point's change reads that access point only.
        let change = signal.wifi_change();
        if change.is_some() || under(&signal.path, wifi::AP_ROOT) {
            if let Some(change) = change
                && self.reader.scope() == WifiScope::Detail
            {
                let r = wifi_into(self.reader.changed(self.bus, &change), &mut self.s);
                if !self.publish() {
                    return Ok(false);
                }
                r?;
            }
            return Ok(true);
        }
        self.domain_signal(signal)
    }

    /// A poke does not say which tap spoke: each is read only when its own scope or its opens moved
    /// since it was last read, so the failed-units word re-reads no panel.
    fn poke(&mut self) -> io::Result<bool> {
        let snap = self.wifi.snapshot();
        let r = if spoke(snap, &mut self.wifi_seen) { self.ask_wifi(snap) } else { Ok(()) };
        let snap = self.bt.snapshot();
        let b = if spoke(snap, &mut self.bt_seen) { self.ask_bt(snap) } else { Ok(()) };
        let snap = self.vpn.snapshot();
        let v = if spoke(snap, &mut self.vpn_seen) { self.ask_vpn(snap) } else { Ok(()) };
        // The loop's `failed-refresh`: the count again, now.
        let poked = self.domains.contains(&Domain::Units) && self.units.poked_since(&mut self.units_seen);
        let mut u = poked.then(|| self.reread_units());
        // An answer from the acting connection, or the panel's ask, comes as a poke.
        let c = self.charged();
        if !self.publish() {
            return Ok(false);
        }
        match u {
            Some(Ok(true)) => match self.units_done() {
                Ok(true) => {}
                Ok(false) => return Ok(false),
                Err(e) => u = Some(Err(e)),
            },
            // A failed or skipped system read: the user manager's count is its own link's, so
            // `--failed-refresh` still reads it (the loop's word, no D-Bus state touched).
            Some(_) if !(self.units_read)() => return Ok(false),
            _ => {}
        }
        // The panel closed: what this thread's arena held for it goes back, as at startup.
        if self.reader.scope() == WifiScope::Closed
            && self.bt_reader.scope() == BtScope::Closed
            && self.vpn_reader.scope() == VpnScope::Closed
        {
            release_memory();
        }
        c?;
        r?;
        b?;
        v?;
        u.transpose()?;
        Ok(true)
    }

    /// The machine just resumed: anything may have changed while it slept (a VPN reconnected, a
    /// Bluetooth device, the battery) — re-read every shown domain, not just the one a match rule
    /// would otherwise point to.
    fn wake(&mut self) -> io::Result<bool> {
        let (mut failed, units_ok) = self.read_wanted();
        if let Err(e) = wifi_into(self.reader.reread(self.bus), &mut self.s) {
            failed = Some(e);
        }
        if let Err(e) = bt_into(self.bt_reader.reread(self.bus), &mut self.s) {
            failed = Some(e);
        }
        if let Err(e) = vpn_into(self.vpn_reader.reread(self.bus), &mut self.s) {
            failed = Some(e);
        }
        // Unplugged while asleep: the limit comes back now.
        if let Err(e) = self.charged() {
            failed = Some(e);
        }
        if !self.publish() {
            return Ok(false);
        }
        if units_ok && !self.told(&mut failed) {
            return Ok(false);
        }
        failed.map_or(Ok(true), Err)
    }

    /// A signal of a domain's (or only of the Bluetooth panel's): that domain read again, then the
    /// readings that ride with it, the publication, and the failures in their order.
    fn domain_signal(&mut self, signal: &Signal) -> io::Result<bool> {
        // A Bluetooth panel signal: never `continue`d (Connected matters to the bar as well).
        let change = signal.bt_change();
        let b = match &change {
            // `Ok(None)`: nothing read (the row, a device outside the detail): `s.bt` is left as it is.
            Some(c) => match self.bt_reader.changed(self.bus, c) {
                Ok(None) => Ok(()),
                r => bt_into(r, &mut self.s),
            },
            None => Ok(()),
        };
        let Some(d) = signal.domain().filter(|d| self.domains.contains(d)) else {
            if !self.publish() {
                return Ok(false);
            }
            b?;
            return Ok(true);
        };
        // A new owner of systemd1 (a `daemon-reexec`, a restart) has no subscriber yet.
        if d == Domain::Units && signal.member == "NameOwnerChanged" {
            self.link.new_owner();
        }
        let mut units_read_ok = false;
        let r = read(self.bus, d, &mut self.s, self.log_state);
        let r = if d == Domain::Units { units_soft(r, &mut self.link, self.bus.now()).map(|ok| units_read_ok = ok) } else { r };
        // An unplug is a battery re-read: the keeper sees it before the publication.
        let c = if d == Domain::Battery { self.charged() } else { Ok(()) };
        // The count rides another domain's wake-up when it was last read `opts.piggyback` ago or
        // more: no timer, no wake-up of its own. Not when subscribed: systemd then pushes it.
        let piggyback =
            d != Domain::Units && self.domains.contains(&Domain::Units) && !self.link.subscribed() && self.link.due(self.bus.now());
        let p = piggyback.then(|| self.reread_units());
        let w = if d == Domain::Network { wifi_into(self.reader.reread(self.bus), &mut self.s) } else { Ok(()) };
        // The same re-read for an open VPN reading (the actives, not the list at the row).
        let v = if d == Domain::Network { vpn_into(self.vpn_reader.reread(self.bus), &mut self.s) } else { Ok(()) };
        // BlueZ itself changed (its owner, the adapter's or a battery's properties): the panel's
        // view is read again on the owner now there.
        let b = if d == Domain::Bluetooth && change.is_none() { bt_into(self.bt_reader.reread(self.bus), &mut self.s).and(b) } else { b };
        if !self.publish() {
            return Ok(false);
        }
        let mut units_err = None;
        if (units_read_ok || matches!(p, Some(Ok(true)))) && !self.told(&mut units_err) {
            return Ok(false);
        }
        // The Wi-Fi read fails only with the bus itself gone: that outage wins over the domain's.
        w?;
        v?;
        b?;
        c?;
        r?;
        p.transpose()?;
        units_err.map_or(Ok(true), Err)
    }
}
