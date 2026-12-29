//! What a whole `bar.toml` gives for `displays_config.rs`.

use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::panels::displays_config::DisplaysConfig;
use std::path::PathBuf;

/// `displays` is a module with no segment, on by default; `[displays]` turns
/// the hotplug profiles off and says where the DRM connectors are listed (absolute).
#[test]
fn config_displays_defaults_and_absolute_drm_dir() {
    let d = BarConfig::default();
    assert!(d.modules.contains(&ModuleId::Displays), "on by default");
    assert_eq!(ModuleId::Displays.name(), "displays");
    assert_eq!(d.displays, DisplaysConfig { auto: true, drm_dir: PathBuf::from("/sys/class/drm") });
    assert_eq!(BarConfig::from_text("height = 22").unwrap().displays, DisplaysConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[displays]\nauto = false\ndrm_dir = \"/tmp/drm\"\n").unwrap();
    assert_eq!(c.displays, DisplaysConfig { auto: false, drm_dir: PathBuf::from("/tmp/drm") });
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for t in ["[displays]\ndrm_dir = \"sys/class/drm\"", "[displays]\ndrm_dir = \"\""] {
        assert!(err(t).contains("displays.drm_dir must be an absolute path"), "{t}");
    }
    assert!(err("[displays]\npower = true").contains("power"), "unknown key refused");
    assert_eq!(BarConfig::from_text("modules = [\"displays\"]").unwrap().modules, [ModuleId::Displays]);
}
