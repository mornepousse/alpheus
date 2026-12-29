//! A request the pane waits for never stays on its ellipsis.

use super::loaded::Loaded;
use super::loader::{adopt, sync};
use super::preview_content::PreviewContent;
use super::preview_env::PreviewEnv;
use super::started::Started;
use crate::state::launcher::Launcher;
use crate::testing::file;
use alpheus_surface::keys::key::Key;
use std::path::PathBuf;

/// The preview on, its first request out: the pane shows the ellipsis.
fn waiting() -> (Launcher, PreviewEnv) {
    let mut l = crate::files::tests::action_row::launcher("");
    l.set_recent(vec![file("/home/user/a.txt", false), file("/home/user/b.txt", false)]);
    l.key(Key::Char('~'));
    l.key(Key::CtrlSpace);
    let env = PreviewEnv { cache_home: PathBuf::from("/nowhere"), mountinfo: PathBuf::from("/nowhere") };
    sync(&mut l, &env, |_| Started::Yes);
    assert_eq!(l.preview(), Some(&PreviewContent::Loading));
    (l, env)
}

/// An answer of an earlier request: the loader is asked again for the one waited for.
fn stale() -> Loaded {
    Loaded { generation: 0, path: String::new(), content: PreviewContent::Nothing }
}

#[test]
fn a_waiting_request_whose_loader_cannot_start_shows_nothing() {
    let (mut l, env) = waiting();
    assert!(adopt(&mut l, &env, stale(), |_| Started::Failed), "the pane is drawn again");
    assert_eq!(l.preview(), Some(&PreviewContent::Nothing));
}

#[test]
fn a_waiting_file_that_left_the_list_shows_nothing() {
    let (mut l, env) = waiting();
    l.recent = Some(Vec::new());
    assert!(adopt(&mut l, &env, stale(), |_| panic!("no file to ask for")));
    assert_eq!(l.preview.as_ref().and_then(|p| p.loaded.as_ref()).map(|(_, c)| c), Some(&PreviewContent::Nothing));
}

#[test]
fn a_waiting_request_that_starts_or_finds_the_loader_busy_keeps_waiting() {
    for started in [Started::Yes, Started::Busy] {
        let (mut l, env) = waiting();
        assert!(!adopt(&mut l, &env, stale(), |_| started));
        assert_eq!(l.preview(), Some(&PreviewContent::Loading));
    }
}
