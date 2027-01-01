//! `Surface`, the surface part of a style.

/// How the bar or band is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Solid,
    Ghost,
    /// Full-width borderless vertical fade from translucent `bar_bg` at the top edge to transparent.
    Scrim,
    /// Full-width borderless translucent veil of `bar_bg`.
    Veil,
    Gradient,
    Stripe,
    Halo,
    Fade,
    Raised,
}

impl Surface {
    /// Whether this surface reads `theme.toml`'s `opacity` key and leaves pixels translucent.
    pub fn uses_opacity(self) -> bool {
        matches!(self, Surface::Ghost | Surface::Scrim | Surface::Veil)
    }
}
