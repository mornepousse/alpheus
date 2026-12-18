//! The per-tab facts that are plain data: one `TabSpec` row per `Tab`, in tab order.
//!
//! To add a tab: add its `Tab` variant (`action.rs`) and one row here (a test checks there is
//! exactly one, in variant order), then its own files: `app/<tab>.rs` for its items and keys,
//! `ui/<tab>.rs` for its rows and shortcut hints. `App::items` (`app/mod.rs`), `ui/tabs.rs` and
//! `shortcut_pairs` (`ui/mod.rs`) only dispatch to them, one arm per tab.
//!
//! Never:
//! - read anything or draw anything: this file is constants and one function (`digit`);
//! - hold a tab's state: that is in `app/<tab>.rs`.
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center reads only the visible tab, and a failed domain waits").

use super::action::Tab;
use super::worker::Domain;
use std::time::Duration;

/// What is known about one tab without running anything; see `TABS`.
pub struct TabSpec {
    /// The tab this row describes; equals the row's index in `TABS`.
    pub tab: Tab,
    /// Label in the tab bar, the status line, the palette (the rail's entries and header use it
    /// too). The help does not list it: it shows one line, "Tabs 1 to 10", with the tab keys.
    pub title: &'static str,
    /// Name on the command line (`alpheus --tab <slug>`).
    pub slug: &'static str,
    /// Other names `--tab` accepts, folded (lowercase, no accent).
    pub aliases: &'static [&'static str],
    /// The list is filtered with "/".
    pub searchable: bool,
    /// Refresh period while the tab is visible; `None` when there is nothing to read.
    pub refresh: Option<Duration>,
    /// Domains the tab shows, read on a refresh (the slowest last).
    pub domains: &'static [Domain],
    /// Width of the label column, in cells.
    pub label_width: u16,
}

/// One row per tab, in tab order. The order is the order of the tab bar and of the keys 1 to 9,
/// so Displays comes before Theme and Diag, as in `Tab`.
pub const TABS: [TabSpec; 10] = [
    TabSpec {
        tab: Tab::Home,
        title: "Home",
        slug: "home",
        aliases: &[],
        searchable: false,
        refresh: Some(Duration::from_secs(1)),
        domains: &[
            Domain::Volume,
            Domain::Brightness,
            Domain::Dnd,
            Domain::KeepAwake,
            Domain::KbdBacklight,
            Domain::NightQuick,
            Domain::Profiles,
            Domain::Network,
            Domain::Bluetooth,
        ],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Sound,
        title: "Sound",
        slug: "sound",
        aliases: &[],
        searchable: true,
        refresh: Some(Duration::from_secs(2)),
        domains: &[Domain::Audio],
        label_width: 34,
    },
    TabSpec {
        tab: Tab::Network,
        title: "Network",
        slug: "network",
        aliases: &[],
        searchable: true,
        refresh: Some(Duration::from_secs(2)),
        // The Shield read goes last: it may wait up to `STATUS_TIMEOUT` for the daemon's listing.
        domains: &[Domain::Network, Domain::Airplane, Domain::Vpn, Domain::Wifi, Domain::Shield],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Bluetooth,
        title: "Bluetooth",
        slug: "bluetooth",
        aliases: &[],
        searchable: true,
        refresh: Some(Duration::from_secs(2)),
        domains: &[Domain::Bluetooth, Domain::Paired],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Power,
        title: "Power",
        slug: "power",
        aliases: &[],
        searchable: false,
        refresh: None,
        domains: &[Domain::Battery],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Displays,
        title: "Displays",
        slug: "displays",
        aliases: &[],
        searchable: false,
        refresh: Some(Duration::from_secs(2)),
        domains: &[Domain::Displays, Domain::NightAuto],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Appearance,
        title: "Appearance",
        slug: "appearance",
        // "theme" stays an alias of the tab, whose title is "Appearance".
        aliases: &["theme"],
        searchable: false,
        refresh: None,
        // The daemon's `settings` reply tags the rows (saved, theme.toml) and lists what Reset does.
        domains: &[Domain::Settings],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Diagnostics,
        title: "Diagnostics",
        slug: "diagnostics",
        aliases: &["diag"],
        searchable: false,
        refresh: Some(Duration::from_secs(5)),
        domains: &[Domain::Failed, Domain::Health],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Voice,
        title: "Voice",
        slug: "voice",
        aliases: &["read", "speech"],
        searchable: false,
        refresh: None,
        domains: &[Domain::Voice],
        label_width: 20,
    },
    TabSpec {
        tab: Tab::Settings,
        title: "Settings",
        slug: "settings",
        aliases: &["prefs", "preferences"],
        searchable: false,
        // Read when shown and after each change, never on a period.
        refresh: None,
        domains: &[Domain::Settings],
        label_width: 32,
    },
];

/// Key name bound to tab number `index + 1` by default: "1" to "9", then "0" for the tenth. An
/// eleventh tab and beyond get no default key (they stay reachable by Tab, the mouse and the
/// palette).
pub fn digit(index: usize) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    DIGITS.get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_row_per_tab_in_order() {
        for (i, spec) in TABS.iter().enumerate() {
            assert_eq!(spec.tab.index(), i, "{}", spec.title);
            assert_eq!(Tab::ALL[i], spec.tab);
        }
        assert_eq!(Tab::ALL.len(), TABS.len());
    }

    #[test]
    fn digits_one_to_nine_then_zero() {
        for i in 0..TABS.len() {
            assert_eq!(digit(i), Some(["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"][i]));
        }
        assert_eq!(digit(9), Some("0"));
        assert_eq!(digit(10), None);
        assert_eq!(digit(usize::MAX), None);
    }

    #[test]
    fn aliases_are_folded_and_do_not_shadow_a_slug() {
        for spec in &TABS {
            for a in spec.aliases {
                assert_eq!(crate::fuzzy::fold_str(a), *a);
                assert!(TABS.iter().all(|s| s.slug != *a));
            }
        }
    }
}
