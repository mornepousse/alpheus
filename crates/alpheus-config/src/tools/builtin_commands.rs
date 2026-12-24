//! `BuiltinCommands`, the commands of the built-in entries.

use serde::Deserialize;

/// `[tools.builtin]`: the commands of built-ins that run a command of the machine's, not the daemon's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BuiltinCommands {
    /// "Reset USB (xHCI)": run in the held terminal, so `sudo` can ask there; empty hides the entry.
    pub usb_reset: Vec<String>,
}

impl Default for BuiltinCommands {
    fn default() -> Self {
        BuiltinCommands { usb_reset: ["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"].map(String::from).to_vec() }
    }
}
