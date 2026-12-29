//! Enter on a dim row: the tab that turns it on, or its reason on the help line.

use super::tools_state::*;
use crate::state::Launcher;
use crate::state::activation::Activation;
use crate::state::outcome::Outcome;
use crate::tools::catalog::clip::Clip;
use crate::tools::catalog::context::Context;
use crate::tools::catalog::program::Program;
use crate::tools::nav::tool_action::ToolAction;
use crate::tools::nav::*;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::usage::history::History;
use alpheus_surface::keys::key::Key;

/// The Tools mode over the built-ins, under `c`.
fn tools_under(c: &Context<'static>) -> Launcher {
    let config = LauncherConfig::from_text("").unwrap();
    let catalog = Catalog::build(&config.tools, c, &mut |_| {});
    Launcher::for_tools(config, catalog, History::empty(200), 1_800_000_000)
}

fn trail_of(l: &Launcher, name: &str) -> Trail {
    l.tool_rows().iter().find(|r| r.text == name).unwrap_or_else(|| panic!("{name} not drawn")).trail.clone()
}

#[test]
fn enter_on_a_dim_row_with_a_place_runs_that_tab() {
    let mut l = apps("");
    typed(&mut l, "wallpaper");
    assert_eq!(
        l.key(Key::Enter),
        Outcome::Activate(Activation::Tool(ToolAction::Builtin { index: builtin_index("tab.settings"), choice: None, text: None })),
    );
}

#[test]
fn enter_on_a_dim_row_without_a_place_says_why_and_stays() {
    let c = Context { captures: true, ocr: Program::Missing("/usr/bin/tesseract"), clipboard: Clip::NoProtocol, ..context() };
    for (typed_text, words) in [("ocr", "needs tesseract"), ("clipboard", "no clipboard protocol")] {
        let mut l = tools_under(&c);
        typed(&mut l, typed_text);
        assert_eq!(l.key(Key::Enter), Outcome::Redraw, "{typed_text}: nothing runs");
        assert_eq!(l.message.as_deref(), Some(words));
    }
}

#[test]
fn a_dim_row_draws_its_reason_as_its_trail() {
    let mut l = tools_under(&context());
    typed(&mut l, "wallpaper");
    assert_eq!(trail_of(&l, "Wallpaper"), Trail::Category("set a folder · Settings".into()));
    let mut l = tools_under(&context());
    let utilities = l.tool_rows().iter().position(|r| r.text == "Utilities").expect("the category");
    l.key(Key::Home);
    for _ in 0..utilities {
        l.key(Key::Down);
    }
    l.key(Key::Enter);
    assert_eq!(trail_of(&l, "Clipboard"), Trail::Category("off · Settings".into()), "in its category's level too");
}

#[test]
fn in_mod_space_a_dim_row_without_a_place_says_why() {
    let c = Context { captures: true, ocr: Program::Missing("tesseract"), ..context() };
    let config = LauncherConfig::from_text("").unwrap();
    let catalog = Catalog::build(&config.tools, &c, &mut |_| {});
    let mut l = Launcher::for_apps(config, Vec::new(), History::empty(200), 1_800_000_000);
    l.set_tools(catalog);
    typed(&mut l, "ocr");
    assert_eq!(l.key(Key::Enter), Outcome::Redraw, "nothing runs");
    assert_eq!(l.message.as_deref(), Some("needs tesseract"));
}
