//! `HelperPaths`, where polkit's authentication helper may be found, and the probe that fills it.

use std::path::{Path, PathBuf};

pub const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
pub const SETUID_CANDIDATES: [&str; 4] = [
    "/run/wrappers/bin/polkit-agent-helper-1",
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HelperPaths {
    pub socket: Option<PathBuf>,
    pub setuid: Option<PathBuf>,
}

/// Polkit's helper on this machine: the socket if present, and the first setuid candidate present.
pub fn probe_helper(exists: impl Fn(&Path) -> bool) -> HelperPaths {
    let socket = exists(Path::new(HELPER_SOCKET)).then(|| PathBuf::from(HELPER_SOCKET));
    let setuid = SETUID_CANDIDATES.iter().find(|p| exists(Path::new(p))).map(PathBuf::from);
    HelperPaths { socket, setuid }
}
