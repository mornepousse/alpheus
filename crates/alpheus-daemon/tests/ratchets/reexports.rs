//! The daemon re-exports nothing of a workspace crate: a caller names the owning crate
//! (`alpheus_timer::focus::timer::Timer`), never an old path kept alive by a `pub use` in the daemon.
//! Counted: the `pub use` and `pub(crate) use` statements of the daemon's `src/` whose path begins
//! with an `alpheus_*` crate, or with a name the same file bound to one (`use alpheus_timer::focus::timer;`
//! then `pub use timer::Timer;`). The two that are left are front doors: `App` holds the object of a
//! feature whose whole code is its leaf under `crate::features::<name>::` (`config_errors`, `failed`).
//! They stay (looked at again on 2026-12-23): a field of `App` is a feature's object only when its
//! type is written `crate::features::..`, so naming the crate there would turn two objects into two
//! plain fields and raise `APP_FIELDS`; and a wrapper type or a `type` alias in the glue would be the
//! same re-export under a spelling this counter does not read. They go when `ConfigErrorsApp` and
//! `Notice` gain glue of their own in the daemon, or when the field rule reads the crates' paths.

/// Only falls.
const REEXPORTS: usize = 2;

/// The path of each `use` statement of `text` with its visibility: (`pub` or `pub(...)`, path).
fn uses(text: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("use ") {
        let line_start = rest[..at].rfind('\n').map_or(0, |i| i + 1);
        let before = rest[line_start..at].trim();
        let end = rest[at..].find(';').map_or(rest.len(), |i| at + i);
        if before.is_empty() || before == "pub" || (before.starts_with("pub(") && before.ends_with(')')) {
            out.push((!before.is_empty(), rest[at + 4..end].split_whitespace().collect::<Vec<_>>().join(" ")));
        }
        rest = &rest[end..];
    }
    out
}

fn is_crate(head: &str) -> bool {
    head.starts_with("alpheus_") && head != "alpheus_daemon"
}

/// The re-exports of a workspace crate's items in one file's text.
pub fn reexports(text: &str) -> usize {
    let all = uses(text);
    let head = |path: &str| path.split("::").next().unwrap_or("").trim().to_string();
    let bound: Vec<String> = all
        .iter()
        .filter(|(_, path)| is_crate(&head(path)) && !path.contains('{'))
        .map(|(_, path)| path.rsplit([':', ' ']).next().unwrap_or("").to_string())
        .collect();
    all.iter().filter(|(public, path)| *public && (is_crate(&head(path)) || bound.contains(&head(path)))).count()
}

#[test]
fn the_daemon_re_exports_no_crate() {
    let files = super::files::files_under(&super::daemon().join("src"));
    assert!(files.len() > 100, "the daemon's sources were not read");
    let found: usize = files.iter().map(|(_, text)| reexports(text)).sum();
    super::check("re-exports of a workspace crate", found, REEXPORTS, "name the owning crate at the call site");
}

#[test]
fn a_re_export_is_seen_plain_scoped_grouped_and_through_a_bound_name() {
    assert_eq!(reexports("pub use alpheus_base::log;\n"), 1);
    assert_eq!(reexports("    pub(crate) use alpheus_vocab::vocab::{\n        Anchor, Placement,\n    };\n"), 1);
    assert_eq!(reexports("use alpheus_timer::model;\npub use model::{Timer, steps};\n"), 1, "through the module's name");
    assert_eq!(reexports("use alpheus_notify::dnd as model;\npub(crate) use model::Dnd;\n"), 1, "through an alias");
    assert_eq!(
        reexports("use alpheus_base::log;\nuse alpheus_timer::model::Timer;\npub use app::TimerApp;\n"),
        0,
        "a private use, the glue's own item"
    );
    assert_eq!(reexports("pub use alpheus_daemon::startup;\n"), 0, "the daemon itself");
}
