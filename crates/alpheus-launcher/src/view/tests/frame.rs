//! The launcher's painted frame: the surface sized as the host sizes it, painted, and the
//! frame's margins measured to shapes.

use super::panel::render_checked;
use super::render::{PINNED, TOOLS_CFG, every_builtin, launcher, panel_box, typed};
use crate::matching::mode::Mode;
use crate::state::launcher::Launcher;
use crate::view::box_layout::{BoxLayout, launcher_layout};
use crate::view::render::render;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::widgets::boxed::Edge;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_paint::border::frame_ink::FrameInk;

/// `l` drawn in `b` and painted at `scale` with `roles`, in a surface sized as the host
/// sizes it (`view::box_frame`, `view::layout_size`): the pixels (r, g, b), the width, the
/// height and the frame as painted.
pub(in crate::view) fn painted(
    fonts: &mut alpheus_paint::fonts::Fonts,
    l: &Launcher,
    b: &BoxLayout,
    scale: i32,
    roles: &Roles,
) -> (Vec<Rgb>, u32, u32, alpheus_paint::border::frame::Frame) {
    painted_with(fonts, l, b, scale, roles, true)
}

/// `painted`, the text of its rows left out when `text` is false: the shapes alone (a letter's
/// anti-aliasing leaves faint pixels a pixel outside its cell).
pub(in crate::view) fn painted_with(
    fonts: &mut alpheus_paint::fonts::Fonts,
    l: &Launcher,
    b: &BoxLayout,
    scale: i32,
    roles: &Roles,
    text: bool,
) -> (Vec<Rgb>, u32, u32, alpheus_paint::border::frame::Frame) {
    use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

    use crate::view::box_layout::layout_size;
    use crate::view::render::box_frame;
    use alpheus_surface::paint::grid_paint::GridPaint;
    let mut rows = render_checked(l, b);
    if !text {
        let blank = |r: &Grid| {
            let mut g = Grid::empty(r.width());
            g.set_nudge(r.nudge());
            g
        };
        rows.rows = rows.rows.iter().map(blank).collect();
        rows.overlay.clear();
    }
    let e = scale as u32;
    let rh = DEFAULT_HEIGHT * e;
    let advance = fonts.advance(scale);
    let frame = box_frame(fonts, scale, l);
    let (w, h) = layout_size(b, advance, rh, scale, &frame);
    let (w, h) = (w * e, h * e);
    let mut px = vec![0u8; (w * h * 4) as usize];
    fonts.paint_boxed(&rows, roles, &mut px, w, h, rh, scale, FrameInk::Border);
    let frame = frame.fitted(rows.cells(), advance, rh, (w, h));
    (px.chunks(4).map(|p| Rgb(p[2], p[1], p[0])).collect(), w, h, frame)
}

/// The panel's outermost content (the search field's chip at the top, the footer's capsules at
/// the bottom, the chips and the band one cell in at the sides) is as far from the frame on all
/// four sides, within a pixel, at both scales: the frame's margins are measured to shapes there,
/// not to letters (the project's rule: the same visual margin on every side).
#[test]
fn the_panel_s_content_is_as_far_from_the_frame_on_every_side() {
    use alpheus_config::bar::bar_config::{DEFAULT_HEIGHT, FontConfig};
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let roles = Roles::default();
    let (bg, line) = (roles.popup_bg, roles.border_over(roles.popup_bg));
    for scale in [1, 2] {
        let (l, b) = panel_box(PINNED);
        let (px, w, h, frame) = painted_with(&mut fonts, &l, &b, scale, &roles, false);
        // Neither the surface nor a line (the frame's stroke, the separators run up to it).
        let content = |x: u32, y: u32| ![bg, line].contains(&px[(y * w + x) as usize]);
        let (st, r) = (frame.stroke, frame.radius);
        // The search field's cursor included: it stays inside the field's chip.
        let xs: Vec<u32> = (st + r..w - st - r).collect();
        let ys = st + r..h - st - r;
        let left = ys.clone().filter_map(|y| (st..w).find(|&x| content(x, y))).min().unwrap() - st;
        let right = (w - st - 1) - ys.filter_map(|y| (0..w - st).rev().find(|&x| content(x, y))).max().unwrap();
        let top = xs.iter().filter_map(|&x| (st..h).find(|&y| content(x, y))).min().unwrap() - st;
        let bottom = (h - st - 1) - xs.iter().filter_map(|&x| (0..h - st).rev().find(|&y| content(x, y))).max().unwrap();
        let margins = [left, right, top, bottom];
        let (lo, hi) = (margins.iter().min().unwrap(), margins.iter().max().unwrap());
        assert!(hi - lo <= 1, "scale {scale}: left {left}, right {right}, top {top}, bottom {bottom} px");
        assert!(*lo > 4 * scale as u32, "scale {scale}: a real margin, not the stroke ({lo} px)");
    }
}

/// Every launcher box measures its frame to shapes, Mod+Space's Tools jump (drawn as a list) too:
/// the frame the box was sized with is the one it is painted and hit with after `/`.
#[test]
fn every_launcher_box_measures_its_frame_to_shapes() {
    use alpheus_config::bar::bar_config::{DEFAULT_HEIGHT, FontConfig};

    use crate::view::render::box_frame;
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let mut apps = launcher();
    let config = LauncherConfig::from_text(TOOLS_CFG).unwrap();
    apps.set_tools(crate::tools::catalog::Catalog::build(&config.tools, &every_builtin(), &mut |_| {}));
    typed(&mut apps, "/");
    assert_eq!(apps.mode, Mode::Tools, "the `/` jump");
    for scale in [1, 2] {
        assert_eq!(box_frame(&mut fonts, scale, &launcher()), box_frame(&mut fonts, scale, &panel_box("").0), "scale {scale}");
        assert_eq!(box_frame(&mut fonts, scale, &apps), box_frame(&mut fonts, scale, &launcher()), "scale {scale}: the `/` jump");
    }
    assert_eq!(
        render(&launcher(), &launcher_layout(100, 40, true)).edge,
        Edge::Shapes,
        "the launcher's box is the panel's, drawn in shapes"
    );
    let (l, b) = panel_box("");
    assert_eq!(render(&l, &b).edge, Edge::Shapes);
}
