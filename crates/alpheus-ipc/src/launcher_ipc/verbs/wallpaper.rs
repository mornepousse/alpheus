//! `WallpaperVerb`, `--wallpaper`'s verb.

/// `--wallpaper`'s word: the folder's next image, for an external timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperVerb {
    /// The image after the last one applied (remembered, or in memory with `remember = false`; the
    /// first when none), applied with `then`.
    Next,
}

impl WallpaperVerb {
    pub const ALL: [WallpaperVerb; 1] = [WallpaperVerb::Next];

    pub fn word(self) -> &'static str {
        match self {
            WallpaperVerb::Next => "next",
        }
    }

    pub fn parse(s: &str) -> Option<WallpaperVerb> {
        WallpaperVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}
