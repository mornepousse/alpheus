//! Tests of the left click's rule on a bubble.

use crate::notify::{
    activation::{BubbleClick, DEFAULT_ACTION, activation},
    tests::support::entry,
};
use alpheus_vocab::notify::action::Action;

#[test]
fn a_left_click_invokes_the_default_action_dismisses_or_is_stale() {
    let mut e = entry(3, "Mailer", "Report", "");
    assert_eq!(activation(Some(&e), 1), BubbleClick::Dismiss, "no default action: it only dismisses");
    assert!(!activation(Some(&e), 1).invokes() && !activation(Some(&e), 2).invokes(), "only an Invoke answers the application");
    assert!(!activation(None, 1).invokes());
    e.actions = vec![Action { key: "later".into(), label: "Later".into() }, Action { key: DEFAULT_ACTION.into(), label: "Open".into() }];
    assert_eq!(activation(Some(&e), 1), BubbleClick::Invoke { resident: false });
    assert!(activation(Some(&e), 1).invokes());
    e.resident = true;
    assert_eq!(activation(Some(&e), 1), BubbleClick::Invoke { resident: true });
    assert_eq!(activation(Some(&e), 2), BubbleClick::Stale, "replaced since it was drawn");
    e.live = false;
    assert_eq!(activation(Some(&e), 1), BubbleClick::Stale, "expired or closed meanwhile");
    assert_eq!(activation(None, 1), BubbleClick::Stale);
}
