//! The pure tests of Open folder's items and of the file's URI (the glue's are the daemon's
//! `launcher::show`).

use crate::files::show::{ShowItems, path_uri, show_items};
use crate::testing::file;
use alpheus_common::exec::scope::{SYSTEMD_RUN, Spawner};
use alpheus_config::launcher::launcher_config::LauncherConfig;

fn config() -> LauncherConfig {
    LauncherConfig::from_text("open = [\"xdg-open\"]").unwrap()
}

fn items(path: &str, spawner: Spawner) -> ShowItems {
    show_items(&file(path, false), &config(), spawner)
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
    assert_eq!(i.fallback, Some(vec!["xdg-open".to_string(), "/home/user/it's a #1 100%".to_string()]));
}

#[test]
fn the_fallback_is_wrapped_in_a_scope_and_absent_without_open() {
    let i = items("/home/user/Documents/report.pdf", Spawner::SystemdScope);
    let want: Vec<String> = SYSTEMD_RUN.iter().map(|s| s.to_string()).chain(["xdg-open".into(), "/home/user/Documents".into()]).collect();
    assert_eq!(i.fallback, Some(want));
    let none = LauncherConfig::from_text("open = []").unwrap();
    assert_eq!(show_items(&file("/home/user/a.txt", false), &none, Spawner::Detached).fallback, None);
}

#[test]
fn a_folder_row_shows_itself_and_falls_back_on_its_parent() {
    let i = show_items(&file("/home/user/Projects", true), &config(), Spawner::Detached);
    assert_eq!(i.gdbus.get(9).map(String::as_str), Some("['file:///home/user/Projects']"));
    assert_eq!(i.fallback, Some(vec!["xdg-open".to_string(), "/home/user".to_string()]));
}
