//! A backdrop as the scheduler sees it, and the sizes a set of them still lacks.

use crate::features::wallpaper::decode::size::Size;
use crate::features::wallpaper::job::purpose::Purpose;

/// One backdrop as the scheduler sees it: its configured physical size (None until the compositor
/// has configured it) and what it shows (the physical size drawn and the name).
pub struct View<'a> {
    pub size: Option<Size>,
    pub shown: Option<(Size, &'a str)>,
}

/// The distinct physical sizes of configured backdrops not already showing `name` at their size,
/// in the order of `backdrops`.
pub fn missing_sizes(backdrops: &[View], name: &str) -> Vec<Size> {
    let mut sizes = Vec::new();
    for view in backdrops {
        let Some(size) = view.size else { continue };
        if view.shown == Some((size, name)) || sizes.contains(&size) {
            continue;
        }
        sizes.push(size);
    }
    sizes
}

/// The sizes `purpose` asks for: a Set every configured size (the file may have changed under
/// the name already shown), a Refresh only the sizes that lack `name`.
pub fn sizes_to_paint(purpose: Purpose, backdrops: &[View], name: &str) -> Vec<Size> {
    match purpose {
        Purpose::Set { .. } => missing_sizes(backdrops, ""),
        Purpose::Refresh => missing_sizes(backdrops, name),
    }
}

/// Whether a configured backdrop calls for a Refresh. With a name shown: some size lacks it. With
/// none yet: while a decode runs or waits (a Refresh queued behind it reads the name at its start
/// and ends at once when nothing is missing), so an output configured during the first set of a
/// session is not left on the colour.
pub fn refresh_wanted(last: Option<&str>, backdrops: &[View], busy: bool) -> bool {
    match last {
        Some(name) => !missing_sizes(backdrops, name).is_empty(),
        None => busy && backdrops.iter().any(|v| v.size.is_some()),
    }
}

/// The backdrops (by index) to put back on the colour after a current Set was refused with no
/// name ever chosen: a superseded Set may have painted some of them, and `repair` has no name to
/// paint again.
pub fn stranded(purpose: Purpose, ok: bool, last: Option<&str>, backdrops: &[View]) -> Vec<usize> {
    match (purpose, ok, last) {
        (Purpose::Set { .. }, false, None) => backdrops.iter().enumerate().filter(|(_, v)| v.shown.is_some()).map(|(i, _)| i).collect(),
        _ => Vec::new(),
    }
}
