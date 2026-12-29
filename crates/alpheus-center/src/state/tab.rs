//! `Tab`, one of the nine tabs.

use crate::run::worker::domain::Domain;
use crate::state::tab_spec::TABS;
use crate::state::tab_spec::TabSpec;
use alpheus_common::backends::power::session_commands::SessionCommands;
use std::time::Duration;

/// One of the nine tabs, in tab order (the order of `TABS` in `tab_spec.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Home,
    Sound,
    Network,
    Bluetooth,
    Power,
    Displays,
    Appearance,
    Diagnostics,
    Settings,
}

impl Tab {
    /// Every tab, in tab order (derived from `TABS`).
    pub const ALL: [Tab; TABS.len()] = {
        let mut all = [Tab::Home; TABS.len()];
        let mut i = 0;
        while i < TABS.len() {
            all[i] = TABS[i].tab;
            i += 1;
        }
        all
    };

    /// The tab's row in `TABS`.
    pub fn spec(self) -> &'static TabSpec {
        &TABS[self.index()]
    }

    /// The tab's label.
    pub fn title(self) -> &'static str {
        self.spec().title
    }

    /// The tab's label for a bar too narrow for the full titles (the classic layout's tab bar).
    pub fn short_title(self) -> &'static str {
        match self {
            Tab::Network => "Net",
            Tab::Bluetooth => "BT",
            Tab::Appearance => "Theme",
            Tab::Diagnostics => "Diag",
            Tab::Settings => "Prefs",
            t => t.title(),
        }
    }

    /// The tab's position, from 0, in tab order.
    pub fn index(self) -> usize {
        // The enum is `repr`-ordered like `TABS` (checked by a test).
        self as usize
    }

    /// The tab to the right; the last one wraps to the first.
    pub fn next(self) -> Tab {
        Tab::ALL[(self.index() + 1) % Tab::ALL.len()]
    }

    /// The tab to the left; the first one wraps to the last.
    pub fn prev(self) -> Tab {
        Tab::ALL[(self.index() + Tab::ALL.len() - 1) % Tab::ALL.len()]
    }

    /// Tabs whose list is filtered with "/".
    pub fn searchable(self) -> bool {
        self.spec().searchable
    }

    /// Tab name on the command line (`alpheus --tab <name>`).
    pub fn slug(self) -> &'static str {
        self.spec().slug
    }

    /// Refresh period while the tab is visible.
    pub fn refresh(self) -> Option<Duration> {
        self.spec().refresh
    }

    /// A period of its own for one domain of the tab, when it is not the tab's. Only Home has
    /// them: it shows nine domains at once, and the ones that cost a process (the interpreter of
    /// `powerprofilesctl`, two `nmcli`, `bluetoothctl`) or that only change when someone acts
    /// (the action reads them at once) are read much less often than the volume, which keys and
    /// other programs move all the time. Each number is the staleness the owner may see for a
    /// change made outside the center.
    pub fn domain_period(self, d: Domain) -> Option<Duration> {
        if self != Tab::Home {
            return None;
        }
        let secs = match d {
            Domain::Brightness | Domain::Dnd => 2,
            Domain::KeepAwake | Domain::Network | Domain::Bluetooth => 5,
            Domain::Profiles | Domain::KbdBacklight | Domain::NightQuick => 10,
            // The volume keeps the tab's 1 s (a `wpctl` run, moved by keys and media); the rest has no period of its own.
            _ => return None,
        };
        Some(Duration::from_secs(secs))
    }

    /// Domains the tab shows.
    pub fn domains(self) -> &'static [Domain] {
        self.spec().domains
    }

    /// The domains to read now: Keep awake's is left out while bar.toml gives it no toggle (its tile
    /// is hidden, and its `NotConfigured` error would mark the domain failed and be retried).
    pub fn read_domains(self, session: &SessionCommands) -> Vec<Domain> {
        let shown = |d: Domain| match d {
            Domain::KeepAwake => session.keep_awake.is_some(),
            Domain::KbdBacklight => session.kbd_backlight,
            Domain::NightQuick => session.night_light.is_some(),
            _ => true,
        };
        self.domains().iter().copied().filter(|d| shown(*d)).collect()
    }

    /// Tab named `name`, case- and accent-insensitive.
    pub fn from_slug(name: &str) -> Option<Tab> {
        let n = crate::fuzzy::fold_str(name.trim());
        TABS.iter().find(|s| s.slug == n || s.aliases.contains(&n.as_str())).map(|s| s.tab)
    }
}
