//! The sum of the modules' needs.

use super::super::modules::needs::NeedsOf as _;
use alpheus_config::bar::{module_id::ModuleId, needs::Needs};

#[test]
fn needs_combine_and_test_by_flag() {
    let n = Needs::SOUND.or(Needs::TRAY);
    assert!(n.contains(Needs::SOUND) && n.contains(Needs::TRAY) && !n.contains(Needs::MEDIA));
    assert!(n.contains(Needs::NONE));
    assert_eq!(Needs::of(&[]), Needs::NONE);
    assert_eq!(Needs::of(&[ModuleId::Timer]), Needs::NONE, "the timer reads no source");
    assert_eq!(Needs::of(&[ModuleId::Volume, ModuleId::Tray]), n);
}
