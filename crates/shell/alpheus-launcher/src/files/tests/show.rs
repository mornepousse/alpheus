//! The pure tests of Open folder's items and of the file's URI (the glue's are the daemon's
//! `launcher::show`).

use crate::files::show::{ShowItems, path_uri, show_items};
use crate::testing::file;
use alpheus_common::exec::scope::Spawner;
use alpheus_config::launcher::launcher_config::LauncherConfig;

fn config() -> LauncherConfig {
    LauncherConfig::from_text("open = [\"xdg-open\"]").unwrap()
}

fn shown(path: &str, folder: bool, config: &LauncherConfig, spawner: Spawner) -> ShowItems {
    let f = file(path, folder);
    show_items(&f.path, f.parent(), config, spawner)
}

fn items(path: &str, spawner: Spawner) -> ShowItems {
    shown(path, false, &config(), spawner)
}

#[test]
fn the_uri_is_reencoded_and_holds_no_quote() {
    assert_eq!(path_uri("/home/user/it's a #1 100%/Été.txt"), "file:///home/user/it%27s%20a%20%231%20100%25/%C3%89t%C3%A9.txt");
    assert_eq!(path_uri("/home/user/a-b_c.d~e/f"), "file:///home/user/a-b_c.d~e/f", "the unreserved set stays");
}

#[test]
fn show_items_uri_is_reencoded_and_holds_no_quote() {
    let i = items("/home/user/it's a #1 100%/Été.txt", Spawner::Detached);
    assert_eq!(i.gdbus.get(9).map(String::as_str), Some("['file:///home/user/it%27s%20a%20%231%20100%25/%C3%89t%C3%A9.txt']"));
    assert_eq!(
        i.fallback,
        Some((
            Spawner::Detached,
            alpheus_common::exec::argv::Argv::new(vec!["xdg-open".to_string(), "/home/user/it's a #1 100%".to_string()]).unwrap()
        ))
    );
}

#[test]
fn the_fallback_carries_its_scope_unwrapped_and_is_absent_without_open() {
    let i = items("/home/user/Documents/report.pdf", Spawner::SystemdScope);
    assert_eq!(i.fallback, Some((Spawner::SystemdScope, alpheus_common::exec::argv::Argv::fixed(&["xdg-open", "/home/user/Documents"]))));
    let none = LauncherConfig::from_text("open = []").unwrap();
    assert_eq!(shown("/home/user/a.txt", false, &none, Spawner::Detached).fallback, None);
}

#[test]
fn a_folder_row_shows_itself_and_falls_back_on_its_parent() {
    let i = shown("/home/user/Projects", true, &config(), Spawner::Detached);
    assert_eq!(i.gdbus.get(9).map(String::as_str), Some("['file:///home/user/Projects']"));
    assert_eq!(i.fallback, Some((Spawner::Detached, alpheus_common::exec::argv::Argv::fixed(&["xdg-open", "/home/user"]))));
}
