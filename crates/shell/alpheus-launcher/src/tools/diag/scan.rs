//! `Scan`, a network scan of the Diagnostics category.

/// The text of the prompt of a scan that asks for a target alone.
pub const TARGET_PROMPT: &str = "Target (IP or host)";
/// The text of the "Specific ports" prompt: one answer, the target then the ports.
pub const PORTS_PROMPT: &str = "Target, then ports (host 22,80,443)";

/// The ten nmap scans, in the order of the menu (docs/decisions.md, "The diagnostics tools run in the
/// held terminal, and the scan's target is typed").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    HostDiscovery,
    Quick,
    Full,
    Services,
    Scripts,
    Ports,
    Udp,
    Vuln,
    Os,
    Aggressive,
}

impl Scan {
    pub const ALL: [Scan; 10] = [
        Scan::HostDiscovery,
        Scan::Quick,
        Scan::Full,
        Scan::Services,
        Scan::Scripts,
        Scan::Ports,
        Scan::Udp,
        Scan::Vuln,
        Scan::Os,
        Scan::Aggressive,
    ];

    /// The choice's text, as listed in the box and kept in the history key.
    pub fn label(self) -> &'static str {
        match self {
            Scan::HostDiscovery => "Host discovery (ping sweep)",
            Scan::Quick => "Quick scan (common ports)",
            Scan::Full => "Full scan (all ports)",
            Scan::Services => "Services and versions",
            Scan::Scripts => "Default scripts and versions",
            Scan::Ports => "Specific ports",
            Scan::Udp => "UDP scan (top 20, sudo)",
            Scan::Vuln => "Vulnerabilities (--script vuln)",
            Scan::Os => "OS detection (sudo)",
            Scan::Aggressive => "Aggressive scan -A (sudo)",
        }
    }

    pub fn from_label(label: &str) -> Option<Scan> {
        Scan::ALL.into_iter().find(|s| s.label() == label)
    }
}
