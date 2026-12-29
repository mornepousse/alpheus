//! An output's transform, as the frame's maths name it.

use alpheus_captures::pixels::transform::Transform;
use smithay_client_toolkit::reexports::client::protocol::wl_output;

/// The protocol's transform as the frame's maths name it; a value this build does not know is read
/// as no turn.
pub(crate) fn transform_of(transform: wl_output::Transform) -> Transform {
    match transform {
        wl_output::Transform::_90 => Transform::_90,
        wl_output::Transform::_180 => Transform::_180,
        wl_output::Transform::_270 => Transform::_270,
        wl_output::Transform::Flipped => Transform::Flipped,
        wl_output::Transform::Flipped90 => Transform::Flipped90,
        wl_output::Transform::Flipped180 => Transform::Flipped180,
        wl_output::Transform::Flipped270 => Transform::Flipped270,
        _ => Transform::Normal,
    }
}
