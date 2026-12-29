//! Tests of `ShieldConfig::configured`: `flag`, `on` and `off`, all three.

use crate::commands::shield_config::ShieldConfig;
use alpheus_common::exec::argv::Argv;

#[test]
fn the_shield_is_configured_only_with_its_flag_and_both_commands() {
    let command = Some(Argv::fixed(&["example-shield"]));
    let full = ShieldConfig { flag: "/run/example".into(), on: command.clone(), off: command, ..ShieldConfig::default() };
    assert!(full.configured());
    assert!(!ShieldConfig { flag: String::new(), ..full.clone() }.configured());
    assert!(!ShieldConfig { on: None, ..full.clone() }.configured());
    assert!(!ShieldConfig { off: None, ..full }.configured());
}
