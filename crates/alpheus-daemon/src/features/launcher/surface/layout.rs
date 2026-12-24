//! The box's layout: its cells and the refit inside an imposed size.
//!
//! See: docs/features/launcher.md

use super::*;

/// The box's layout, decided once per open (2026-10-05): the panel's size for every mode
/// (`view::box_layout::launcher_layout`, `rows` caps the results listed, not the box), so the box never
/// changes size as the selection moves; a menu with one mode (dmenu, the switcher, the
/// calculator...) has no tab row and is a line shorter. Driven by the model's kind alone, never by
/// the selection. An opened Tools panel sizes the box to its own cells instead
/// (`view::box_layout::tools_layout`), at every level of the open, so search and levels draw inside it.
pub(crate) fn open_layout(output_columns: u16, output_rows: u16, model: &Launcher) -> BoxLayout {
    match model.panel_size() {
        Some(wanted) => view::box_layout::tools_layout(output_columns, output_rows, wanted),
        None => view::box_layout::launcher_layout(output_columns, output_rows, model.has_modes() || model.mode == Mode::Tools),
    }
}

/// Opens the Super+X panel at open, in the room the box's cap leaves on this output
/// (`view::box_layout::panel_room`): an `alpheus-launch --tools` open only. A Mod+Space box reaching the
/// Tools mode (the `/` prefix, a Tools hit) keeps today's root list and size; `[tools] panel =
/// false` is `Launcher::open_panel`'s own no-op. Before `open_layout`, which sizes the box to it.
pub(crate) fn open_panel_for_open(output_columns: u16, output_rows: u16, model: &mut Launcher) {
    if model.origin != Origin::Tools {
        return;
    }
    let (columns, rows) = view::box_layout::panel_room(output_columns, output_rows);
    model.open_panel(columns, rows);
}

/// The open layout refitted inside a size the compositor imposed (logical px): its cells are the
/// room the pixel `frame` leaves, `view::layout`'s 1-cell ring added back to the numbers it counts.
/// The room left over (less than a cell each way) is shared by the painter's frame, evenly.
pub(crate) fn layout_within(
    size: (u32, u32),
    model: &Launcher,
    advance_phys: f32,
    row_height: u32,
    scale: i32,
    frame: &Frame,
) -> BoxLayout {
    let e = scale.max(1) as u32;
    let (extra_w, extra_h) = frame.extra();
    let columns = alpheus_paint::overlay::cells::columns((size.0 * e).saturating_sub(extra_w), advance_phys);
    let rows = ((size.1 * e).saturating_sub(extra_h)).checked_div(row_height).map_or(0, |r| r.min(u32::from(u16::MAX)) as u16);
    match model.panel_size() {
        // The output's cap was applied when the box was asked: only the imposed cells bound it here.
        Some(wanted) => view::box_layout::tools_box(columns.saturating_add(2), rows.saturating_add(2), wanted),
        None => view::box_layout::launcher_box(
            columns.saturating_add(2),
            rows.saturating_add(2),
            model.has_modes() || model.mode == Mode::Tools,
        ),
    }
}

/// What a scale change recomputes the box's layout within: the
/// compositor's own last-imposed size (`plan_configure`), if there is one —
/// it is a logical size, unaffected by scale, so it must survive a scale
/// change untouched rather than be recomputed from the whole output again —
/// otherwise the open layout refitted to the whole output, same math
/// `OpenLauncher::resize` always used before this size was tracked. Returns the
/// recomputed layout and the logical size it should be shown at.
pub(crate) fn resized_layout(
    imposed: Option<(u32, u32)>,
    output_size: (u32, u32),
    model: &Launcher,
    advance_phys: f32,
    row_height: u32,
    scale: i32,
    frame: &Frame,
) -> (BoxLayout, (u32, u32)) {
    if let Some(size) = imposed {
        (layout_within(size, model, advance_phys, row_height, scale, frame), size)
    } else {
        let (columns, rows) = output_cells(output_size.0, output_size.1, advance_phys, row_height, scale);
        let layout = open_layout(columns, rows, model);
        let size = layout_size(&layout, advance_phys, row_height, scale, frame);
        (layout, size)
    }
}
