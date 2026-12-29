//! The reads: one domain, or one Diag read, read through the backends.

use crate::app::center::tabs::diagnostics::health_read::health;
use crate::backends::set::Backends;
use crate::diagnostics::query::scope::Scope;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::diag_result::DiagResult;
use crate::run::worker::domain::Domain;
use crate::run::worker::update::Update;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::result::BResult;
use std::ffi::OsString;

/// What reading `d` gives: one update, two for the failed units (one per manager).
pub fn fetch_all(b: &Backends, d: Domain, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<Update> {
    match d {
        Domain::Wifi => vec![fetch_with(b, d, var), Update::Portal(b.network.portal())],
        Domain::Failed => [Scope::System, Scope::User].into_iter().map(|s| Update::Failed(s, b.diagnostics.failed(s))).collect(),
        d => vec![fetch_with(b, d, var)],
    }
}

/// `fetch_with` over an empty environment.
pub fn fetch(b: &Backends, d: Domain) -> Update {
    fetch_with(b, d, &|_| None)
}

/// One update for a domain that gives one (the failed units' first manager for `Failed`; the
/// worker uses `fetch_all`); `var` is the environment of the health checks.
pub fn fetch_with(b: &Backends, d: Domain, var: &dyn Fn(&str) -> Option<OsString>) -> Update {
    match d {
        Domain::Volume => Update::Volume(b.sound.volume()),
        Domain::Brightness => Update::Brightness(b.brightness.get()),
        Domain::Dnd => Update::Dnd(b.notifications.dnd_state()),
        // A state that cannot be told (no `state` configured) is `None`: the tile shows `·`, never off;
        // the toggle still runs.
        Domain::KeepAwake => Update::KeepAwake(b.energy.keep_awake()),
        Domain::KbdBacklight => Update::Kbd(b.kbd.read()),
        Domain::NightQuick => Update::NightQuick(b.energy.night_light()),
        Domain::Profiles => Update::Profiles(b.energy.profiles()),
        Domain::Network => Update::Network(b.network.status()),
        Domain::Bluetooth => Update::Bluetooth(b.bluetooth.status()),
        Domain::Paired => Update::Paired(b.bluetooth.paired()),
        Domain::Audio => Update::Audio(b.sound.status()),
        Domain::Displays => Update::Displays(b.displays.snapshot().map_err(BackendError::Daemon)),
        Domain::Battery => Update::Battery(b.battery.read().map_err(BackendError::Daemon)),
        Domain::Shield => Update::Shield(b.shield.devices().map_err(BackendError::Daemon)),
        Domain::NightAuto => Update::NightAuto(b.night_light.read().map_err(BackendError::Daemon)),
        Domain::Airplane => Update::Airplane(b.airplane.read()),
        Domain::Vpn => Update::Vpn(b.network.vpn_profiles()),
        Domain::Wifi => Update::Wifi(b.network.wifi_list()),
        Domain::Settings => Update::Settings(b.settings.list().map_err(|e| e.to_string())),
        Domain::Failed => Update::Failed(Scope::System, b.diagnostics.failed(Scope::System)),
        Domain::Health => Update::Health(health(b, var)),
    }
}

/// A manager's unit names, each tagged with that manager.
fn scoped(scope: Scope, names: BResult<Vec<String>>) -> BResult<Vec<(Scope, String)>> {
    match names {
        Ok(names) => Ok(names.into_iter().map(|name| (scope, name)).collect()),
        Err(e) => Err(e),
    }
}

/// A Diag read, done.
pub fn diag_fetch(b: &Backends, read: &DiagRead) -> DiagResult {
    let d = &*b.diagnostics;
    match read {
        DiagRead::Restarts(t) => DiagResult::Restarts { system: d.restarts(Scope::System, *t), user: d.restarts(Scope::User, *t) },
        DiagRead::Crashes => DiagResult::Crashes(d.crashes()),
        DiagRead::BootTime => DiagResult::BootTime(d.boot_time()),
        DiagRead::Checks(checks) => DiagResult::Checks(checks.iter().map(|c| d.check(c)).collect()),
        DiagRead::ServiceUnits => {
            let system = scoped(Scope::System, d.service_units(Scope::System));
            let user = scoped(Scope::User, d.service_units(Scope::User));
            // One manager failing is not an error while the other answers; both failing gives the
            // system manager's error.
            DiagResult::ServiceUnits(match (system, user) {
                (Ok(mut a), Ok(b)) => {
                    a.extend(b);
                    Ok(a)
                }
                (Ok(a), Err(_)) | (Err(_), Ok(a)) => Ok(a),
                (Err(e), Err(_)) => Err(e),
            })
        }
        DiagRead::Journal(q) => DiagResult::Journal(d.journal(q)),
        DiagRead::JournalReadable => DiagResult::JournalReadable(d.journal_readable()),
        DiagRead::BootReport => DiagResult::BootReport { blame: d.blame(15), chain: d.critical_chain(60) },
        DiagRead::Report { compositor, restart_loop } => DiagResult::Report(d.report(compositor, *restart_loop)),
    }
}
