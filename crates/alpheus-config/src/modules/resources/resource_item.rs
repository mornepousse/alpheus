//! `ResourceItem`, one figure the resources module shows.

use serde::Deserialize;

/// One figure of the resources module, in the order `[resources] show` lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceItem {
    Cpu,
    Memory,
    Temperature,
    Net,
    Disk,
    Gpu,
}

impl ResourceItem {
    /// The word `bar.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            ResourceItem::Cpu => "cpu",
            ResourceItem::Memory => "memory",
            ResourceItem::Temperature => "temperature",
            ResourceItem::Net => "net",
            ResourceItem::Disk => "disk",
            ResourceItem::Gpu => "gpu",
        }
    }
}
