//! `Page`, where a key is drawn, with its slug on the socket and its title.

/// Where a key is drawn: the four pages of the Settings tab, and Appearance's own rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Bar,
    Launcher,
    Notifications,
    Automations,
    Appearance,
}

impl Page {
    /// The pages the Settings tab lists, in its rail's order.
    pub const LISTED: [Page; 4] = [Page::Bar, Page::Launcher, Page::Notifications, Page::Automations];

    pub fn slug(self) -> &'static str {
        match self {
            Page::Bar => "bar",
            Page::Launcher => "launcher",
            Page::Notifications => "notifications",
            Page::Automations => "automations",
            Page::Appearance => "appearance",
        }
    }

    pub fn from_slug(s: &str) -> Option<Page> {
        Page::LISTED.into_iter().chain([Page::Appearance]).find(|p| p.slug() == s)
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Bar => "Bar",
            Page::Launcher => "Launcher",
            Page::Notifications => "Notifications",
            Page::Automations => "Automations",
            Page::Appearance => "Appearance",
        }
    }
}
