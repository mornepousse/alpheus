//! The Tools mode's own list (`[tools] panel = false`, a level below the panel, Mod+Space's `/`
//! jump), the one list the launcher's box still draws outside the command panel.

use super::frame::painted;
use super::panel::draw_in;
use super::render::tools_box;
use super::render::*;
use crate::matching::mode::Mode;
use crate::view::box_layout::{launcher_layout, tools_layout};
use crate::view::render::{box_frame, edge, render};
use alpheus_config::bar::bar_config::{DEFAULT_HEIGHT, FontConfig};
use alpheus_config::launcher::launcher_config::LauncherConfig;

#[test]
fn a_choice_under_its_entry_leaves_its_glyph_cell_blank() {
    let cfg = "[tools]\nbuiltins = false\npanel = false\n[[tools.entry]]\nname = \"Generation\"\nicon = \"G\"\nrun = [\"x\", \"{choice}\"]\nchoices = [\"list\"]\n";
    let mut l = tools_box(cfg);
    typed(&mut l, "Generation");
    let text = tool_text(&draw_in(&l, &tools_layout(100, 40, (80, 20))));
    let at = |name: &str| text.iter().find(|r| r.contains(name)).unwrap().chars().skip(2).collect::<String>();
    assert!(at("Generation ").starts_with("G "), "the entry keeps its glyph: {text:#?}");
    assert!(at("· list").starts_with("  "), "its choice leaves the cell blank: {text:#?}");
}

/// Mod+Space's `/` jump is drawn as a list in the frame its box was sized with: painted, sized and
/// hit (`view::box_frame`) with the edge the box had before the jump.
#[test]
fn the_slash_jump_is_painted_in_the_frame_the_box_was_sized_with() {
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let config = LauncherConfig::from_text(TOOLS_CFG).unwrap();
    let mut l = launcher();
    l.set_tools(crate::tools::catalog::Catalog::build(&config.tools, &every_builtin(), &mut |_| {}));
    let b = launcher_layout(232, 49, true);
    assert_eq!(render(&l, &b).edge, edge(&l));
    typed(&mut l, "/");
    assert_eq!(l.mode, Mode::Tools, "the `/` jump");
    assert_eq!(render(&l, &b).edge, edge(&l), "painted with the edge it is sized and hit with");
    assert_eq!(render(&l, &b).edge, render(&launcher(), &b).edge, "the same edge as before the jump");
    for scale in [1, 2] {
        let sized = box_frame(&mut fonts, scale, &l);
        let drawn = painted(&mut fonts, &l, &b, scale, &alpheus_common::theme::roles::Roles::default()).3;
        assert_eq!((drawn.stroke, drawn.radius), (sized.stroke, sized.radius), "scale {scale}");
    }
}
