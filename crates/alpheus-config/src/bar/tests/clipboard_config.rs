//! What a whole `bar.toml` gives for `clipboard_config.rs`.

use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;

#[test]
fn clipboard_is_off_by_default() {
    let d = BarConfig::default();
    assert!(!d.clipboard.enabled);
    assert!(!BarConfig::from_text("").unwrap().clipboard.enabled);
    assert!(!BarConfig::from_text("[clipboard]\n").unwrap().clipboard.enabled);
    assert_eq!(d.modules, ModuleId::defaults());
    assert!(BarConfig::from_text("[clipboard]\nenabled = true\n").unwrap().clipboard.enabled);
    let e = BarConfig::from_text("[clipboard]\nenabeld = true\n").unwrap_err();
    assert!(e.contains("enabeld"), "{e}");
}
