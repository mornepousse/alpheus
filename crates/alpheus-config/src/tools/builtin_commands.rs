//! `BuiltinCommands`, the commands of the built-in entries.

use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

/// `[tools.builtin]`: the commands of built-ins that run a command of the machine's, not the daemon's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BuiltinCommands {
    /// "Reset USB (xHCI)": run in the held terminal, so `sudo` can ask there; None (`[]`) hides the entry.
    #[serde(deserialize_with = "optional")]
    pub usb_reset: Option<Argv>,
}

impl Default for BuiltinCommands {
    fn default() -> Self {
        BuiltinCommands { usb_reset: Some(Argv::fixed(&["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"])) }
    }
}
