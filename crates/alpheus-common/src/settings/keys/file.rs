//! `File`, the user's file a key belongs to.

/// Whose words a key is in (what Show as TOML prints, what its checks say).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum File {
    Bar,
    Launcher,
    Theme,
}

impl File {
    pub fn name(self) -> &'static str {
        match self {
            File::Bar => "bar.toml",
            File::Launcher => "launcher.toml",
            File::Theme => "theme.toml",
        }
    }
}
