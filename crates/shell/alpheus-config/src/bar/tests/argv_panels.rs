//! What `bar.toml` refuses of the panels' and modules' commands (`More…`, the mixer, the timer's
//! sound, the portal's opener), and what leaving one out or `[]` says.

use crate::bar::bar_config::BarConfig;
use alpheus_common::exec::argv::{Argv, Override};

const BLANK: &str = "a command's program is blank";
const NUL: &str = "an argument of a command holds a NUL";

const COMMANDS: [(&str, &str); 5] =
    [("quick", "wifi_more"), ("quick", "vpn_more"), ("quick", "mixer"), ("timer", "sound"), ("network", "portal")];

fn refusal(section: &str, key: &str, value: &str) -> String {
    BarConfig::from_text(&format!("[{section}]\n{key} = {value}\n")).unwrap_err()
}

#[test]
fn a_blank_nul_or_one_string_command_refuses_the_file_with_its_line() {
    for (section, key) in COMMANDS {
        assert_eq!(refusal(section, key, "[\" \"]"), format!("{BLANK}, line 2"), "{section}.{key}");
        assert_eq!(refusal(section, key, "[\"x\", \"a\\u0000\"]"), format!("{NUL}, line 2"), "{section}.{key}");
        let string = refusal(section, key, "\"secret --token\"");
        assert_eq!(string, "a command is a list of strings, such as [program, argument], line 2", "{section}.{key}");
    }
}

#[test]
fn a_more_command_is_left_out_turned_off_or_replaced() {
    let absent = BarConfig::from_text("").unwrap().quick;
    assert_eq!([absent.wifi_more, absent.vpn_more, absent.mixer], [Override::Default, Override::Default, Override::Default]);
    let off = BarConfig::from_text("[quick]\nwifi_more = []\nvpn_more = []\nmixer = []\n").unwrap().quick;
    assert_eq!([off.wifi_more, off.vpn_more, off.mixer], [Override::Off, Override::Off, Override::Off]);
    let set = BarConfig::from_text("[quick]\nmixer = [\"a\", \"b\"]\n").unwrap().quick;
    assert_eq!(set.mixer, Override::Run(Argv::fixed(&["a", "b"])));
}

#[test]
fn an_empty_list_turns_the_sound_and_the_opener_off() {
    let defaults = BarConfig::from_text("").unwrap();
    assert_eq!(defaults.network.portal, Some(Argv::fixed(&["xdg-open"])));
    assert_eq!(defaults.timer.sound, None);
    let off = BarConfig::from_text("[network]\nportal = []\n[timer]\nsound = []\n").unwrap();
    assert_eq!((off.network.portal, off.timer.sound), (None, None));
}
