//! `shell/` is what the features share, so it never names the launcher and reaches any other feature
//! through its front door only: `crate::features::<name>::<item>`, never into one of its submodules.
//!
//! See: docs/ARCHITECTURE.md ("The target layout").

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// The production files of `src/shell/`, with their path relative to `src/`.
fn shell_files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found: Vec<(PathBuf, String)> = files_under(&src.join("shell"));
    assert!(found.len() >= 6, "the walk finds shell/'s files");
    found
        .into_iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !n.to_string_lossy().ends_with("_tests.rs")))
        .map(|(p, text)| (p.strip_prefix(&src).expect("inside src/").to_string_lossy().into_owned(), text))
        .collect()
}

/// The paths of `code` that start `features::`, each as its segments up to the first character that
/// is not part of a path. A brace group (`features::{a, b}`) is returned as one segment `{`.
fn feature_paths(code: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices("features::") {
        let rest = &code[at + "features::".len()..];
        if rest.starts_with('{') {
            out.push(vec!["{".to_string()]);
            continue;
        }
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).unwrap_or(rest.len());
        out.push(rest[..end].split("::").filter(|s| !s.is_empty()).map(str::to_string).collect());
    }
    out
}

/// What is wrong with a path `features::<segments>`, if anything.
fn fault(segments: &[String]) -> Option<String> {
    let name = segments.first()?;
    if name == "{" {
        return Some("a brace group hides the path: spell each `crate::features::<name>::<item>` in full".into());
    }
    if name == "launcher" {
        return Some("shell/ never names the launcher (the launcher uses it, not the other way)".into());
    }
    let module = segments.get(1).is_some_and(|s| s.starts_with(|c: char| c.is_lowercase())) && segments.len() > 2;
    module.then(|| format!("`{}` enters a submodule of `{name}`: re-export the item from `features/{name}/mod.rs`", segments.join("::")))
}

#[test]
fn shell_never_names_the_launcher_and_enters_a_feature_by_its_front_door() {
    let mut faults = Vec::new();
    for (name, text) in shell_files() {
        for path in feature_paths(&production_code_without_comments(&text)) {
            faults.extend(fault(&path).map(|f| format!("{name}: {f}")));
        }
    }
    assert!(faults.is_empty(), "shell/ reaches the features wrongly:\n{}", faults.join("\n"));
}

#[test]
fn the_check_tells_a_front_door_from_a_submodule_and_the_launcher() {
    let faults = |code: &str| feature_paths(code).iter().filter_map(|p| fault(p)).count();
    assert_eq!(faults("crate::features::timer::request(state, &r)"), 0, "an item of the front door");
    assert_eq!(faults("crate::features::dnd::Dnd::default()"), 0, "a type's associated function");
    assert_eq!(faults("crate::features::settings::app::request(state, verb)"), 1, "a submodule");
    assert_eq!(faults("use crate::features::launcher::ScanEnv;"), 1, "the launcher");
    assert_eq!(faults("use crate::features::{timer, wifi};"), 1, "a brace group");
}

/// Kept here beside the shell's guards, the root's pass having no file of its own: the App's pass hands a bar message to `on_message` with the wall clock, never straight to
/// `Bar::apply`: `dispatch_msg` is what applies `Msg::Clock(now)` after a compositor or a resources
/// message (the suspend fix, whose arithmetic `a_compositor_event_or_a_resources_tick_resets_the_clock`
/// holds on a bare `Bar`). This is the bar's clock only: the timed do-not-disturb and the focus
/// timer are re-checked by the clock tick and their own deadlines, as before the split (R-13).
#[test]
fn the_apps_pass_applies_the_bars_clock_with_a_compositor_message() {
    let read = |f: &str| production_code_without_comments(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap());
    let route = read("src/startup/route/mod.rs");
    let arm = route.lines().find(|l| l.contains("(Feeder::Bar, _) =>")).expect("the bar's feeder");
    assert!(arm.contains("on_message(self, m, || LocalTime::now().0)"), "the bar's feeder goes through on_message with the wall clock");
    assert!(!route.contains("bar.apply("), "the pass never applies a message to the bar itself");
    let feed = read("src/startup/feed.rs");
    let body = function_body(&feed, "pub fn dispatch_msg(");
    assert!(body.contains("matches!(m, Msg::Compositor(_) | Msg::Resources(_))") && body.contains("bar.apply(Msg::Clock(now()))"));
}
