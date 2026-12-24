//! One session on one connection: the initial reads, the publish, then each signal.
//!
//! Never:
//! - read a domain no module asked for: the session reads what `Needs` says and nothing else;
//! - leave an answer waiting: what a settle round drained is routed from one idle read
//!   (`answers_left_by_the_settle_rounds_are_routed_from_an_idle`);
//! - reconnect by itself: the supervisor (`run.rs`) starts the next session, with a growing delay.
//!
//! See: docs/ARCHITECTURE.md ("Sources: what feeds the loop", "Threads"), docs/features/bar.md.

use crate::battery::charge::charging::Charging;
use crate::bluetooth::bt::BtReader;
use crate::bluetooth::bt_tap::BtTap;
use crate::machine::units_link::UnitsLink;
use crate::nm::vpn::VpnReader;
use crate::nm::vpn::vpn_tap::VpnTap;
use crate::nm::wifi::WifiReader;
use crate::nm::wifi::wifi_tap::WifiTap;
use crate::session::session_options::SessionOptions;
use crate::session::system_state::SystemState;
use crate::session::taps::units_tap::UnitsTap;
use crate::wire::bus::Bus;
use crate::wire::domain::Domain;
use crate::wire::domain_log::DomainLog;
use alpheus_paint::memory::release_memory;
use alpheus_sources::panel_scope::PanelScope;
use std::io;

/// What one session carries from its first read to its last signal. The methods (`initial.rs`,
/// `signals.rs`) return whether the session goes on: false is the publication's or the loop's
/// "gone", Err the outage the supervisor retries after.
pub(super) struct Run<'a, 'c> {
    pub(super) bus: &'a mut dyn Bus,
    pub(super) domains: &'a [Domain],
    pub(super) log_state: &'a mut DomainLog,
    pub(super) wifi: &'a WifiTap,
    pub(super) bt: &'a BtTap,
    pub(super) vpn: &'a VpnTap,
    pub(super) units: &'a UnitsTap,
    pub(super) publish: &'a mut dyn FnMut(SystemState) -> bool,
    pub(super) units_read: &'a mut dyn FnMut() -> bool,
    pub(super) charge: Option<&'a mut Charging<'c>>,
    pub(super) s: SystemState,
    pub(super) link: UnitsLink,
    pub(super) units_seen: u64,
    pub(super) reader: WifiReader,
    pub(super) bt_reader: BtReader,
    pub(super) vpn_reader: VpnReader,
    pub(super) wifi_seen: (PanelScope, u64),
    pub(super) bt_seen: (PanelScope, u64),
    pub(super) vpn_seen: (PanelScope, u64),
    pub(super) last: Option<SystemState>,
}

/// Reads the wanted domains, publishes, then waits for signals: each signal of a wanted domain
/// re-reads it and publishes the whole state. Returns Err when the bus goes away or a domain's read
/// fails (after publishing it as "–"): the supervisor shows "–" and retries with a growing delay.
///
/// `log_state` rate-limits each domain's own failure log line; it must outlive this one call to do
/// that, so it is the caller's (`start`'s closure persists across every backoff round, while this
/// function's own locals, like `s`, do not).
///
/// `wifi`, `bt`: what the open quick panel asks: read when the session starts,
/// again on each of its pokes and with every network re-read; Closed reads nothing. `units`: the
/// loop's word "read the failed-units count now"; `opts`: whether to `Subscribe` to systemd and
/// how long another domain's wake-up waits before it reads the count too; `units_read`: told
/// after each successful read of the count (never part of the published state). `charge`: the charge
/// limit's keeper, only with `[battery] charge_limit` set (None: nothing of it runs); its `turn` runs
/// after a battery read, on every poke and on a resume, before the publication.
#[allow(clippy::too_many_arguments)]
pub fn session(
    bus: &mut dyn Bus,
    domains: &[Domain],
    log_state: &mut DomainLog,
    wifi: &WifiTap,
    bt: &BtTap,
    vpn: &VpnTap,
    units: &UnitsTap,
    opts: SessionOptions,
    publish: &mut dyn FnMut(SystemState) -> bool,
    units_read: &mut dyn FnMut() -> bool,
    charge: Option<&mut Charging<'_>>,
) -> io::Result<()> {
    let mut run = Run {
        s: SystemState { trusted: opts.trusted, ..SystemState::default() },
        link: UnitsLink::new(opts.units),
        units_seen: units.pokes(),
        reader: WifiReader::default(),
        bt_reader: BtReader::default(),
        vpn_reader: VpnReader::default(),
        wifi_seen: wifi.snapshot(),
        bt_seen: bt.snapshot(),
        vpn_seen: vpn.snapshot(),
        last: None,
        bus,
        domains,
        log_state,
        wifi,
        bt,
        vpn,
        units,
        publish,
        units_read,
        charge,
    };
    if !run.start()? {
        return Ok(());
    }
    // A second, equally cheap call once the first signal's own read off the
    // socket (inside `next_signal`) has had its chance to grow a buffer of
    // its own — kept alongside the one above rather than instead of it.
    let mut drained = false;
    loop {
        let signal = run.bus.next_signal()?;
        if !drained {
            release_memory();
            drained = true;
        }
        if !run.on_signal(&signal)? {
            return Ok(());
        }
    }
}
