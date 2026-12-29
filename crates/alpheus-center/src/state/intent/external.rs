//! `External`, a tool opened in the control center's window.

use crate::state::tab::Tab;

/// External TUI tool opened in the same window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum External {
    Mixer,
    Network,
    Bluetooth,
    /// `nmtui-edit`, by default: the connection profiles, the VPN ones among them.
    Connections,
}

impl External {
    /// The button's label, and the palette entry's.
    pub fn label(self) -> &'static str {
        match self {
            External::Mixer => "Per-app mixer",
            External::Network => "Choose a network",
            External::Bluetooth => "Pair a device",
            External::Connections => "Edit connections",
        }
    }

    /// The word of `--tool <name>` and of the `center` request's `tool=`.
    pub fn slug(self) -> &'static str {
        match self {
            External::Mixer => "mixer",
            External::Network => "network",
            External::Bluetooth => "bluetooth",
            External::Connections => "connections",
        }
    }

    /// Every tool `--tool` names.
    pub const ALL: [External; 4] = [External::Mixer, External::Network, External::Bluetooth, External::Connections];

    /// The tool named `name` (its `slug`), case ignored.
    pub fn from_slug(name: &str) -> Option<External> {
        External::ALL.into_iter().find(|e| e.slug().eq_ignore_ascii_case(name.trim()))
    }

    /// The command that opens the tool: `[commands]` in config.toml, or its default.
    pub fn argv(self, c: &alpheus_common::config::center::commands::CommandsConfig) -> Vec<String> {
        match self {
            External::Mixer => c.mixer.as_slice().to_vec(),
            External::Network => c.network.as_slice().to_vec(),
            External::Bluetooth => c.bluetooth.as_slice().to_vec(),
            External::Connections => c.connections.as_slice().to_vec(),
        }
    }

    /// The tab the tool belongs to: where the control center stands while it runs.
    pub fn tab(self) -> Tab {
        match self {
            External::Mixer => Tab::Sound,
            External::Network | External::Connections => Tab::Network,
            External::Bluetooth => Tab::Bluetooth,
        }
    }
}
