//! Where each feature's pure half lives since the split: the leaf and family crates, and the
//! feature each of their root modules belongs to. The ratchets on deep paths, pairs and public
//! submodules read a path into such a crate (`alpheus_notify::notify::bubbles::X`) as the path
//! into the feature it was before the move (`crate::features::notify::bubbles::X`): the glue of
//! one feature naming another's crate is an edge, and naming a module below its root is a deep
//! path. The table is derived: every crate of `MOVED` (tests/support/files.rs) that the judge's
//! `FOUNDATION` (alpheus-arch, tests/it/guards.rs) does not name is a feature's crate, so a new
//! crate is read without being listed here, and one whose feature cannot be told fails.

use std::path::PathBuf;

use super::feature_paths::top_mods;

/// The crates whose root modules belong to another feature than the one the crate is named for:
/// the launcher's sources, cut from it so that the launcher's crate stays small.
const SERVES: &[(&str, &str)] = &[("alpheus-launcher-kit", "launcher")];

/// One root module of a feature's crate (`alpheus_notify::dnd`, `alpheus_timer::focus`).
pub struct Root {
    /// The crate as a path names it (`alpheus_notify`).
    pub krate: String,
    pub name: String,
    pub feature: String,
    /// The modules below it.
    pub modules: Vec<String>,
}

/// The crate names of the judge's `FOUNDATION`: the daemon's lower layers, no feature's.
fn foundation() -> Vec<String> {
    let text = std::fs::read_to_string(super::daemon().join("../alpheus-arch/tests/it/guards.rs")).unwrap();
    let from = text.find("const FOUNDATION:").expect("the judge's FOUNDATION");
    let block = &text[from..from + text[from..].find("\n];").expect("the end of FOUNDATION")];
    let found: Vec<String> = block
        .split('(')
        .filter_map(|s| s.trim_start().strip_prefix("\"alpheus-"))
        .map(|s| format!("alpheus-{}", s.split('"').next().unwrap_or("")))
        .collect();
    assert!(found.len() >= 5, "FOUNDATION was not read: {found:?}");
    found
}

/// The feature a root module of `krate` belongs to: the feature of its own name (`alpheus_notify::dnd`,
/// `alpheus_launcher::tools`), else the one the crate is named for, else the one `SERVES` gives.
fn feature_for(krate: &str, root: &str) -> String {
    let is_feature = |name: &str| super::daemon().join("src/features").join(name).is_dir();
    let short = krate.trim_start_matches("alpheus-");
    let served = SERVES.iter().find(|(k, _)| *k == krate).map(|(_, f)| *f);
    [root, short].into_iter().chain(served).find(|name| is_feature(name)).map(str::to_string).unwrap_or_else(|| {
        panic!("{krate}::{root} belongs to no feature of features/: name the crate in the judge's FOUNDATION, or its feature in SERVES")
    })
}

fn read_roots() -> Vec<Root> {
    let lower = foundation();
    let mut out = Vec::new();
    for krate in super::files::MOVED.iter().filter(|k| !lower.iter().any(|l| l == *k)) {
        let src = super::daemon().join("..").join(krate).join("src");
        let lib = std::fs::read_to_string(src.join("lib.rs")).unwrap_or_else(|_| panic!("{krate} has no lib.rs"));
        for (_, name) in top_mods(&lib).into_iter().filter(|(public, name)| *public && name != "testing") {
            let dir: PathBuf = src.join(&name);
            let file = [dir.join("mod.rs"), dir.with_extension("rs")].into_iter().find(|f| f.is_file()).expect("a root module's file");
            let text = std::fs::read_to_string(file).unwrap();
            let modules = super::modules_below(&dir, &text);
            out.push(Root { krate: krate.replace('-', "_"), feature: feature_for(krate, &name), name, modules });
        }
    }
    assert!(out.len() >= 20, "the features' crates were not read: {}", out.len());
    out
}

/// Every root module of every feature's crate, read once.
pub fn roots() -> &'static [Root] {
    static ROOTS: std::sync::OnceLock<Vec<Root>> = std::sync::OnceLock::new();
    ROOTS.get_or_init(read_roots)
}

/// The name a module below a root goes by in the ratchets (`alpheus_notify::notify::bubbles`): no
/// submodule of the daemon's glue can carry it.
fn module_name(root: &Root, module: &str) -> String {
    format!("{}::{}::{module}", root.krate, root.name)
}

/// A path into a feature's crate (`["alpheus_notify", "notify", "bubbles", "X"]`) as the path into
/// its feature: the feature, then what is named below the root under its full name
/// (`["notify", "alpheus_notify::notify::bubbles", "X"]`). `None` for another crate, and for an
/// item at the crate's root.
pub fn feature_path(roots: &[Root], path: &[String]) -> Option<Vec<String>> {
    let root = roots.iter().find(|r| path.len() >= 2 && r.krate == path[0] && r.name == path[1])?;
    let mut out = vec![root.feature.clone()];
    if let Some(below) = path.get(2) {
        out.push(module_name(root, below));
        out.extend(path[3..].iter().cloned());
    }
    Some(out)
}

/// The modules a glob of `path` brings in: the root modules of a feature's crate (`alpheus_notify`),
/// the modules below one of its roots (`alpheus_notify::notify`); nothing deeper or elsewhere.
pub fn modules_below(roots: &[Root], path: &[String]) -> Vec<String> {
    match path {
        [krate] => roots.iter().filter(|r| r.krate == *krate).map(|r| r.name.clone()).collect(),
        [krate, name] => roots.iter().find(|r| r.krate == *krate && r.name == *name).map(|r| r.modules.clone()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Each feature's submodules in its crate, under the names `feature_path` gives them.
pub fn submodules(roots: &[Root]) -> Vec<(String, Vec<String>)> {
    roots.iter().map(|r| (r.feature.clone(), r.modules.iter().map(|m| module_name(r, m)).collect())).collect()
}

#[cfg(test)]
fn root(krate: &str, name: &str, feature: &str, modules: &[&str]) -> Root {
    Root { krate: krate.into(), name: name.into(), feature: feature.into(), modules: modules.iter().map(|s| s.to_string()).collect() }
}

#[test]
fn a_path_into_a_feature_s_crate_is_a_path_into_the_feature() {
    let roots = [root("alpheus_notify", "notify", "notify", &["bubbles", "rules"]), root("alpheus_kit", "scan", "launcher", &[])];
    let path = |p: &str| feature_path(&roots, &p.split("::").map(str::to_string).collect::<Vec<_>>()).map(|p| p.join(" "));
    assert_eq!(path("alpheus_notify::notify::bubbles::X").as_deref(), Some("notify alpheus_notify::notify::bubbles X"));
    assert_eq!(path("alpheus_notify::notify::Center").as_deref(), Some("notify alpheus_notify::notify::Center"));
    assert_eq!(path("alpheus_notify::notify").as_deref(), Some("notify"));
    assert_eq!(path("alpheus_kit::scan::Catalog").as_deref(), Some("launcher alpheus_kit::scan::Catalog"));
    assert_eq!(path("alpheus_notify::Item"), None, "an item at the crate's root");
    assert_eq!(path("alpheus_base::log::write"), None, "a lower crate");
    assert_eq!(submodules(&roots)[0].1, ["alpheus_notify::notify::bubbles", "alpheus_notify::notify::rules"]);
}

#[test]
fn every_moved_crate_is_a_lower_layer_or_a_feature_s() {
    let found = roots();
    let feature = |krate: &str, name: &str| found.iter().find(|r| r.krate == krate && r.name == name).map(|r| r.feature.as_str());
    assert_eq!(feature("alpheus_notify", "dnd"), Some("dnd"));
    assert_eq!(feature("alpheus_timer", "focus"), Some("timer"));
    assert_eq!(feature("alpheus_launcher", "tools"), Some("tools"));
    assert_eq!(feature("alpheus_launcher", "state"), Some("launcher"));
    assert_eq!(feature("alpheus_launcher_kit", "clipboard"), Some("clipboard"));
    assert_eq!(feature("alpheus_launcher_kit", "scan"), Some("launcher"));
    assert_eq!(feature("alpheus_base", "log"), None, "a crate of FOUNDATION is no feature's");
    for (krate, _) in SERVES {
        assert!(super::files::MOVED.contains(krate), "SERVES names {krate}, which MOVED does not");
    }
}

#[test]
fn a_planted_path_below_another_feature_s_root_is_deep_and_its_own_is_not() {
    let known = super::submodules();
    let is_submodule = |f: &str, m: &str| known.iter().any(|(name, mods)| name == f && mods.iter().any(|x| x == m));
    let deep = |feature: &str, text: &str| {
        let rel = format!("crates/alpheus-daemon/src/features/{feature}/app.rs");
        super::deep_paths(&rel, text, Some(feature), &is_submodule).len()
    };
    let planted = "use alpheus_notify::notify::bubbles::Rows;\nuse alpheus_notify::notify as model;\nfn f() { model::bubbles::rows(); }\n";
    assert_eq!(deep("osd", planted), 2, "written in full and through the name a use gave the root");
    let dodges = "use alpheus_notify::notify::*;\nuse alpheus_notify::notify::bubbles as B;\nfn f() {\n    ::alpheus_notify::notify::bubbles::rows();\n    bubbles::rows();\n    B::rows();\n}\n";
    assert_eq!(deep("osd", dodges), 4, "a leading `::`, a glob's module, a capital alias and its use");
    assert_eq!(deep("notify", planted), 0, "a feature's glue names its own crate as deep as it likes");
    assert_eq!(deep("osd", "use alpheus_notify::notify::Center;\nuse alpheus_base::log::write;\n"), 0, "the front door, a lower crate");
    assert_eq!(deep("clipboard", "use alpheus_launcher_kit::scan::walk::Walk;\n"), 0, "`walk` is no module of the kit's scan");
}

#[test]
fn two_features_that_name_each_other_s_crate_are_a_pair() {
    let file = |feature: &str, text: &str| (format!("crates/alpheus-daemon/src/features/{feature}/app.rs"), text.to_string());
    let is_feature = |name: &str| super::daemon().join("src/features").join(name).is_dir();
    let pairs = |files: &[(String, String)]| super::feature_pairs::pairs(&super::feature_pairs::edges(files, &is_feature));
    let one_way = [file("osd", "use alpheus_notify::dnd::Dnd;\n"), file("dnd", "use alpheus_notify::dnd::Dnd;\n")];
    assert!(pairs(&one_way).is_empty());
    let mutual = [file("osd", "use alpheus_notify::dnd::Dnd;\n"), file("dnd", "fn f() { alpheus_status::osd::rows(); }\n")];
    assert_eq!(pairs(&mutual), [("dnd".to_string(), "osd".to_string())]);
    let mixed = [file("osd", "use crate::features::dnd::DndApp;\n"), file("dnd", "use alpheus_status::osd::Osd;\n")];
    assert_eq!(pairs(&mixed), [("dnd".to_string(), "osd".to_string())], "one way through the glue, the other through the crate");
}
