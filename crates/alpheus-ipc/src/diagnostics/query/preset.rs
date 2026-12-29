//! `Preset`, the tools menu's named journal filters.

/// The tools menu's eight filters, named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    ErrorsThisBoot,
    Usb,
    SuspendResume,
    OutOfMemory,
    Thermal,
    NetworkManager,
    Live,
    ServiceLogs,
}

impl Preset {
    pub const ALL: [Preset; 8] = [
        Preset::ErrorsThisBoot,
        Preset::Usb,
        Preset::SuspendResume,
        Preset::OutOfMemory,
        Preset::Thermal,
        Preset::NetworkManager,
        Preset::Live,
        Preset::ServiceLogs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::ErrorsThisBoot => "Errors this boot",
            Preset::Usb => "USB",
            Preset::SuspendResume => "Suspend and resume",
            Preset::OutOfMemory => "Out of memory",
            Preset::Thermal => "Thermal and throttling",
            Preset::NetworkManager => "NetworkManager",
            Preset::Live => "Live journal",
            Preset::ServiceLogs => "Logs of a service…",
        }
    }

    /// The word `alpheus --preset` takes and a Tools built-in (`diag.preset.<slug>`) is named by.
    pub fn slug(self) -> &'static str {
        match self {
            Preset::ErrorsThisBoot => "errors",
            Preset::Usb => "usb",
            Preset::SuspendResume => "suspend",
            Preset::OutOfMemory => "oom",
            Preset::Thermal => "thermal",
            Preset::NetworkManager => "network",
            Preset::Live => "live",
            Preset::ServiceLogs => "service",
        }
    }

    /// The preset of `slug`, exactly as `slug` spells it.
    pub fn from_slug(slug: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.slug() == slug)
    }

    /// Follow starts on for these two.
    pub fn follows(self) -> bool {
        matches!(self, Preset::Live | Preset::Usb)
    }
}
