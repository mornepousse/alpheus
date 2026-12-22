//! The popup host (`shell/popup/popups/`): the rules its object keeps, read in the source.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};

fn popups(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shell/popup/popups").join(file);
    production_code_without_comments(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// The bar a closing popup gives its keyboard back on is found by the parent's surface identity, never by a name (a
/// name can change after the fact, or be shared by two bars), and only when `popup_open` made it `Exclusive`.
#[test]
fn a_closing_popup_finds_its_bar_by_identity_and_only_resets_what_it_set() {
    let code = popups("mod.rs");
    let body = function_body(&code, "fn release_bar(");
    assert!(body.contains("position_by(surfaces, |s| s.layer.wl_surface(), parent)"), "{body}");
    assert!(!body.contains(".name =="), "release_bar must not find its bar by name: {body}");
    assert!(body.contains("self.exclusive_during_grab || keyed"), "only what popup_open set: {body}");
}

/// A close is the owner's flush, the drop of the surface, then the owner's `closed` (I4): `closed` never sees a
/// popup still shown, `flush` never a popup already taken.
#[test]
fn a_popup_close_is_flush_then_drop_then_closed() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shell/popup/mod.rs");
    let code = production_code_without_comments(&std::fs::read_to_string(&path).unwrap());
    let body = function_body(&code, "fn popup_close(");
    let at = |needle: &str| body.find(needle).unwrap_or_else(|| panic!("popup_close lost `{needle}`: {body}"));
    let order =
        [at("Some(ModulePopup::Quick) => self.quick_flush()"), at("self.popup.take()"), at("drop(open)"), at("self.module_closed(p)")];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "flush, take, drop, closed must come in that order: {order:?}");
}
