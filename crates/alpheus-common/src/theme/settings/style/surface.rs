//! `Surface`, the surface part of a style.

/// How the band is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Solid,
    Ghost,
    Gradient,
    Stripe,
    Halo,
    Fade,
    Raised,
}
