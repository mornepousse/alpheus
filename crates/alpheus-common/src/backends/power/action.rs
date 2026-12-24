//! `PowerAction`, the four session actions, their labels and the questions two of them ask.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    Lock,
    Logout,
    Reboot,
    Poweroff,
}

impl PowerAction {
    pub const ALL: [PowerAction; 4] = [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff];

    pub fn label(self) -> &'static str {
        match self {
            PowerAction::Lock => "Lock",
            PowerAction::Logout => "Log out",
            PowerAction::Reboot => "Reboot",
            PowerAction::Poweroff => "Power off",
        }
    }

    /// The question asked before the action, in its own words: only Reboot and Power off ask
    /// (the bar's menu and the quick panel ask the same); Lock and Log out run at once.
    pub fn question(self) -> Option<&'static str> {
        match self {
            PowerAction::Reboot => Some("Reboot?"),
            PowerAction::Poweroff => Some("Power off?"),
            _ => None,
        }
    }

    /// Confirmation required: what takes the machine down.
    pub fn needs_confirm(self) -> bool {
        self.question().is_some()
    }
}
