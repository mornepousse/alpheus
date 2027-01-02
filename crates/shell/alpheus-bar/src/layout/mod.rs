//! From the state to a screen's grid: segments, blocks, and what a narrow bar drops.
//!
//! Each module produces a segment; the segments are laid out left to right in the configured order,
//! separated by a dim `·` under `flat`, and by two blank cells inside a zone and three between
//! zones under `calm` (`spacing.rs`). The window module is elastic: it takes the
//! free space. With no active window it has no segment at all (no empty `· ·`), but the free space
//! still goes where the module sits in the order — just before the segment that follows it — so the
//! right-hand modules stay right-aligned instead of collapsing left; only with the window module
//! absent from the configuration entirely does the free space fall back to preceding the last
//! module. On a narrow screen the modules disappear in `REMOVAL`'s order (the resources, the tray,
//! the peripheral batteries, media, the title, the keyboard layout, then Bluetooth, the VPN count, the network, the volume, the battery, the quick button, the launcher button, the
//! timer chip, the failed-units count, the Shield glyph, the privacy indicators, and last the power
//! button); the workspaces, the clock and the bell always stay. `calm` runs through that order
//! twice: its fixed block waits for the second pass (`spacing.rs`).
//!
//! Blocks: consecutive modules of one kind (`ModuleSpec::group`) make one block, never across the
//! free space. The block styles put one blank pad cell inside each end of a block, one blank cell
//! between blocks (powerline's arrow cell) and two blank cells between the modules of one block.
//! The grid records the blocks (`Grid::groups`) for every style but `flat` and `calm`, which have
//! none: their grids are cells, nothing else.
//!
//! Never:
//! - drop a module a narrow bar must keep: the workspaces, the clock and the bell are not in
//!   `REMOVAL`, and each page says where its module sits in it (docs/features/bar.md);
//! - read the state or the system: the segments come in built, and the style and the width with
//!   them.
//!
//! See: docs/features/bar.md ("On a narrow screen"), docs/features/themes.md (the six styles and
//! their blocks), docs/ARCHITECTURE.md ("The core").

pub mod bar;
pub mod battery;
pub mod grid;
pub mod icons;
pub mod piece;
pub mod placement;
pub mod segment;
pub mod segments;
pub mod spacing;
pub mod target;
pub mod zone;

#[cfg(test)]
mod tests;
