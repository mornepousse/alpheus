//! Finding one item among many by its identity: a bar among the surfaces.

use smithay_client_toolkit::reexports::client::protocol::wl_surface;
use smithay_client_toolkit::shell::WaylandSurface;

use crate::wayland::app::surface::Surface;

/// Position of the first of `items` whose `key` projection equals `target` — generic over any
/// `PartialEq` identity so every lookup that must go by surface IDENTITY (never a bar's `name`,
/// which `update_output` can change after the fact, or which two bars could briefly share) is
/// unit-testable without a live Wayland connection: a `wl_surface::WlSurface`, like
/// `wl_output::WlOutput`, cannot be built outside one (see `should_restore`'s own comment) — tests
/// stand in with plain integers instead, same idiom. Shared by `bar_index`, `popup_close`'s and
/// `hover_fire`'s own parent lookups (shell/popup/mod.rs).
pub(crate) fn position_by<T, U: PartialEq>(items: &[T], key: impl Fn(&T) -> &U, target: &U) -> Option<usize> {
    items.iter().position(|i| key(i) == target)
}

/// The bar among `surfaces` that holds `surface`, by identity.
pub(crate) fn bar_index(surfaces: &[Surface], surface: &wl_surface::WlSurface) -> Option<usize> {
    position_by(surfaces, |s| s.layer.wl_surface(), surface)
}
