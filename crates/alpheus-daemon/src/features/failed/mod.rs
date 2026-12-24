//! The failed-units module: the notice's rule (`model/`) and where the user manager's count starts.

#[cfg(test)]
mod tests;

/// The feature's object, held by `App` under this path: its front door.
pub use alpheus_notify::failed::notice::Notice;

/// Where the user manager's count starts, from what the session bus host says: true when its client
/// is to be started on the bus (opened or joined); a missing bus is said once in a fixed word.
pub(crate) fn start_plan(host: alpheus_session_bus::session_bus::hosting::Host) -> bool {
    use alpheus_session_bus::session_bus::hosting::Host;
    match host {
        Host::Nothing => false,
        Host::NoBus => {
            alpheus_base::log::write("failed: no session bus");
            false
        }
        Host::OnBus | Host::OwnBus => true,
    }
}
