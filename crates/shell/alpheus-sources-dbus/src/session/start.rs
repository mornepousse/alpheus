//! The system D-Bus thread, READ ONLY: one connection that starts every reader.
//!
//! It serves NetworkManager, UPower, BlueZ, power-profiles-daemon and
//! systemd's failed-units count (`units`: `Get` of one property, and `Subscribe` so that systemd
//! sends its change; the one call of this connection that asks a service to do something, and
//! it changes nothing on the machine).
//! One connection on one thread, blocked on the bus while nothing changes; each
//! signal re-reads the domain it concerns. `Bus` only has reads (checked by
//! tests/guardrails.rs), and a service is only ever called through the
//! unique name of the process that owns it: never through its well-known
//! name, which D-Bus activation would use to start it. One narrow exception
//! (docs/decisions.md, "UPower is the one service the daemon may start"): UPower is D-Bus-activated only on some systems
//! (NixOS), so nothing may have started it when the daemon comes up, and the battery
//! would stay missing. When the battery is wanted and UPower has no owner at a
//! session's start, the session sends one `StartServiceByName("org.freedesktop.UPower", 0)`
//! to the bus driver (never retried; a reconnection asks once more), after the session's first successful publish;
//! the name appearing then brings the battery in through `NameOwnerChanged`. No other
//! service is ever activated: `dbusrs_bus::message` refuses any other name.
//!
//! Never:
//! - call a method that changes anything on the machine: `d_bus_is_confined_to_sources_and_read_only`
//!   allows the `dbus` crate in six files and no acting method in the readers, and
//!   `no_acting_systemd1_method_in_the_daemon` keeps systemd's own out;
//! - start a service: every call has auto-start off, with one exception, UPower, asked for once per
//!   session start when the battery is wanted (docs/decisions.md, "UPower is the one service the
//!   daemon may start");
//! - poll: the thread blocks on the bus, so a quiet session costs no wake-up.
//!
//! See: docs/ARCHITECTURE.md ("Sources: what feeds the loop", "Threads"), docs/features/bar.md
//! ("What the bar reads, and what it writes"), docs/features/failed.md (the one acting call that
//! changes nothing).

use crate::battery::charge::Keeper;
use crate::battery::charge::act::DbusChargeAct;
use crate::battery::charge::act::charge_act::ChargeAct;
use crate::battery::charge::charging::Charging;
use crate::bluetooth::bt_tap::BtTap;
use crate::nm::vpn::vpn_tap::VpnTap;
use crate::nm::wifi::wifi_tap::WifiTap;
use crate::session::connected::session;
use crate::session::run::run_supervised;
use crate::session::session_options::SessionOptions;
use crate::session::system_state::SystemState;
use crate::session::taps::charge_tap::ChargeTap;
use crate::session::taps::units_tap::UnitsTap;
use crate::wire::dbusrs_bus;
use crate::wire::domain::Domain;
use crate::wire::domain_log::DomainLog;

use alpheus_base::log::write as log;
use alpheus_sources::supervise::source::{SourceGuard, prefixed};
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Instant;

/// An unused module costs nothing: with no domain shown,
/// `start` neither connects nor spawns a thread.
pub(super) fn wanted(domains: &[Domain]) -> bool {
    !domains.is_empty()
}

/// Starts the D-Bus source in its thread (`D-Bus`) for the `domains` of
/// the shown modules: one connection to the system bus per session, made
/// again with a growing delay if lost or if a domain's read fails. A
/// domain's own outage shows "–" for it alone, the others keep their last
/// value during the delay; the bus itself going away blanks
/// all three. `wifi`, `bt`, `vpn`: the quick panel's taps, polled beside the
/// bus; None: a tap nothing ever sets. `units`: the loop's word to read the failed-units count
/// now, `opts` how that count is followed and (`[auto] shield`) the uplink read with the network domain, `units_read` called after each successful read of it.
/// `charge_limit`: `[battery] charge_limit`; with it (and the battery domain) the thread keeps
/// UPower's limit through one acting connection, polled beside the bus while a call is in flight,
/// and `charge_tap` is the panel's word to it. Unset: no connection, no source of wake-up, nothing.
#[expect(clippy::too_many_arguments, reason = "each domain's tap and callback, each optional on its own")]
pub fn start(
    domains: Vec<Domain>,
    wifi: Option<Arc<WifiTap>>,
    bt: Option<Arc<BtTap>>,
    vpn: Option<Arc<VpnTap>>,
    units: Option<Arc<UnitsTap>>,
    opts: SessionOptions,
    charge_limit: Option<bool>,
    charge_tap: Option<Arc<ChargeTap>>,
    send: impl Fn(Option<SystemState>) -> bool + Send + 'static,
    units_read: impl Fn() -> bool + Send + 'static,
) {
    if !wanted(&domains) {
        return;
    }
    let result = std::thread::Builder::new().name("D-Bus".into()).spawn(move || {
        let _guard = SourceGuard { name: "D-Bus", send: &send, value: PhantomData };
        // Owned here, across every `run_supervised` round:
        // a domain stuck down must log once, not once per round.
        let mut log_state = DomainLog::default();
        let tap = wifi.unwrap_or_default();
        let bt_tap = bt.unwrap_or_default();
        let vpn_tap = vpn.unwrap_or_default();
        let units_tap = units.unwrap_or_default();
        let charge_tap = charge_tap.unwrap_or_default();
        // One acting connection per start, closed between calls: only made with the key set.
        let act = charge_limit.filter(|_| domains.contains(&Domain::Battery)).map(|key| (key, Arc::new(DbusChargeAct::new())));
        let run = move |p: &mut dyn FnMut(SystemState) -> bool| {
            let mut bus = dbusrs_bus::DbusRsBus::system(&domains)?
                .waking(tap.clone())
                .waking(bt_tap.clone())
                .waking(vpn_tap.clone())
                .waking(units_tap.clone());
            let Some((key, act)) = &act else {
                return session(
                    &mut bus,
                    &domains,
                    &mut log_state,
                    &tap,
                    &bt_tap,
                    &vpn_tap,
                    &units_tap,
                    opts.clone(),
                    p,
                    &mut || units_read(),
                    None,
                );
            };
            bus = bus.waking(charge_tap.clone()).waking_later(act.clone());
            // A new session asks the start rule again, and forgets asks made while there was none.
            let mut handle = act.clone();
            let mut charging =
                Charging { keeper: Keeper::new(Some(*key)), act: &mut handle, tap: &charge_tap, seen: charge_tap.asks(), log };
            let r = session(
                &mut bus,
                &domains,
                &mut log_state,
                &tap,
                &bt_tap,
                &vpn_tap,
                &units_tap,
                opts.clone(),
                p,
                &mut || units_read(),
                Some(&mut charging),
            );
            drop(charging);
            handle.close();
            r
        };
        run_supervised(run, &send, std::thread::sleep, Instant::now, |m| log(&prefixed("D-Bus", m)));
    });
    if let Err(e) = result {
        log(&format!("D-Bus thread: {word}", word = alpheus_base::log::error_word(&e)));
    }
}
