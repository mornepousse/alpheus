//! The usage text.

use crate::args::usage::USAGE;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;

#[test]
fn usage_lists_popup() {
    assert!(USAGE.contains("--popup <module>"));
    for v in PopupVerb::ALL {
        assert!(USAGE.contains(v.word()), "{v:?}");
    }
}
