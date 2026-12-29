//! `SessionOptions`, what a session is told besides its domains.

use crate::machine::units_options::UnitsOptions;
use crate::nm::uplink::trusted::Trusted;

/// What a session is told besides its domains: how the failed-units count is followed, and the
/// trusted SSIDs of `[auto] shield` (`SystemState::trusted`).
#[derive(Debug, Clone, Default)]
pub struct SessionOptions {
    pub units: UnitsOptions,
    pub trusted: Option<Trusted>,
}

impl SessionOptions {
    /// `[failed] subscribe`, and `[auto] shield`'s trusted list when the key is set.
    pub fn of(config: &alpheus_config::bar::bar_config::BarConfig) -> SessionOptions {
        let trusted = config.auto.shield.as_ref().map(|s| Trusted::new(&s.trusted_wifi));
        SessionOptions { units: UnitsOptions { subscribe: config.failed.subscribe, ..Default::default() }, trusted }
    }
}
