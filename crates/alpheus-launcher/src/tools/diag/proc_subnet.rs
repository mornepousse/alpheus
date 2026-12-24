//! `ProcSubnet`, the subnet read from the kernel's route table.

use crate::tools::Subnet;
use crate::tools::diag::subnet::subnet_from_route;
use std::path::PathBuf;

/// The real subnet: `/proc/net/route`.
pub struct ProcSubnet {
    path: PathBuf,
}

impl ProcSubnet {
    pub fn new() -> ProcSubnet {
        ProcSubnet::at(PathBuf::from("/proc/net/route"))
    }

    pub fn at(path: PathBuf) -> ProcSubnet {
        ProcSubnet { path }
    }
}

impl Default for ProcSubnet {
    fn default() -> Self {
        ProcSubnet::new()
    }
}

impl Subnet for ProcSubnet {
    fn default_v4(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok().and_then(|t| subnet_from_route(&t))
    }
}
