use crate::tray::prop::Prop;
use crate::tray::prop_set::PropSet;
use alpheus_sources::session::tray::status::Status;

#[test]
fn prop_sets_hold_each_property_once() {
    let mut s = PropSet::default();
    assert!(s.is_empty());
    s.insert(Prop::ToolTip);
    s.insert(Prop::Id);
    s.insert(Prop::ToolTip);
    assert_eq!(s.iter().collect::<Vec<_>>(), [Prop::Id, Prop::ToolTip], "Prop::ALL order");
    s.remove(Prop::Id);
    assert!(!s.contains(Prop::Id) && s.contains(Prop::ToolTip));
    assert_eq!(PropSet::ALL.iter().collect::<Vec<_>>(), Prop::ALL);
    assert_eq!(Status::parse("NeedsAttention"), Status::NeedsAttention);
    assert_eq!(Status::parse("Passive"), Status::Passive);
    assert_eq!(Status::parse("passive"), Status::Active, "anything else");
}
