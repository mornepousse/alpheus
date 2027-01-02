//! The configuration the bar's tests of segments, layout and pixels are written on.

use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};

/// The order from before the calm default, the clock in its place: what those tests are about,
/// named here so the default can change without them. `vpn` and `peripherals` follow their
/// parents, as a hand-written list of that order gets them.
pub(crate) fn classic_config() -> BarConfig {
    use ModuleId as M;
    let mut config = BarConfig {
        modules: vec![
            M::Launcher,
            M::Workspaces,
            M::Window,
            M::Media,
            M::Privacy,
            M::Shield,
            M::Failed,
            M::Volume,
            M::Network,
            M::Vpn,
            M::Bluetooth,
            M::Battery,
            M::Peripherals,
            M::Resources,
            M::Tray,
            M::Notifications,
            M::Osd,
            M::Quick,
            M::Displays,
            M::Timer,
            M::Clock,
            M::Power,
        ],
        ..BarConfig::default()
    };
    config.clock.center = false;
    config
}
