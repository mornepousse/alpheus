//! Tests of `Tab` (`state/tab.rs`): titles, the wrap at both ends, the names on the command line.

use crate::state::tab::Tab;

#[test]
fn tab_titles_are_full_names() {
    assert_eq!(Tab::Diagnostics.title(), "Diagnostics");
    assert_eq!(Tab::Appearance.title(), "Appearance");
    assert_eq!(Tab::Bluetooth.title(), "Bluetooth");
}

#[test]
fn the_tabs_wrap_around_at_both_ends() {
    assert_eq!(Tab::Home.prev(), Tab::Settings);
    assert_eq!(Tab::Power.next(), Tab::Displays);
    assert_eq!(Tab::Displays.next(), Tab::Appearance);
    assert_eq!(Tab::Appearance.next(), Tab::Diagnostics);
    assert_eq!(Tab::Diagnostics.next(), Tab::Settings);
    assert_eq!(Tab::Settings.next(), Tab::Home);
    assert_eq!(Tab::Displays.title(), "Displays");
    assert_eq!(Tab::Network.index(), 2);
}

#[test]
fn tab_names_on_the_command_line() {
    let mut names: Vec<&str> = Tab::ALL.iter().map(|t| t.slug()).collect();
    names.sort();
    assert_eq!(names, ["appearance", "bluetooth", "diagnostics", "displays", "home", "network", "power", "settings", "sound"]);
    for t in Tab::ALL {
        assert_eq!(Tab::from_slug(t.slug()), Some(t));
    }
    assert_eq!(Tab::from_slug("Network"), Some(Tab::Network));
    assert_eq!(Tab::from_slug(" DISPLAYS "), Some(Tab::Displays));
    assert_eq!(Tab::from_slug("Appearance"), Some(Tab::Appearance));
    assert_eq!(Tab::from_slug("theme"), Some(Tab::Appearance));
    assert_eq!(Tab::from_slug("Bluetooth"), Some(Tab::Bluetooth));
    assert_eq!(Tab::from_slug("diag"), Some(Tab::Diagnostics));
    assert_eq!(Tab::from_slug("Diagnostics"), Some(Tab::Diagnostics));
    assert_eq!(Tab::from_slug("weather"), None);
    assert_eq!(Tab::from_slug(""), None);
}
