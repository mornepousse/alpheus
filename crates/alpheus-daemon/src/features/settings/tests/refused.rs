//! A settings file that was refused at start stays as the user left it.

use crate::features::settings::SettingsApp;
use crate::features::settings::app::answer;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::temp_path::TempPath;
use alpheus_config::bar::bar_config::BarConfig;

#[test]
fn a_refused_file_is_never_written_over() {
    let big = format!("height = 30\n# {}\n", "x".repeat(17 * 1024));
    let refused = Reply::Error("settings file unreadable: fix it, then reload the bar".into());
    for (name, text, linked) in
        [("refused-broken", "height = \n", false), ("refused-big", &big, false), ("refused-link", "height = 30\n", true)]
    {
        let dir = TempPath::new(name);
        let path = dir.join("settings.toml");
        alpheus_base::files::state_file::write_private(&dir, "settings.toml", text.as_bytes()).unwrap();
        if linked {
            std::fs::rename(&path, dir.join("elsewhere.toml")).unwrap();
            std::os::unix::fs::symlink(dir.join("elsewhere.toml"), &path).unwrap();
        }
        let (mut s, mut c) = SettingsApp::at_start_with(BarConfig::default(), &dir, &mut |_| {});
        s.config_dir = dir.join("config");
        let verbs = [
            SettingsVerb::Set { key: "height".into(), value: "31".into() },
            SettingsVerb::Reset("height".into()),
            SettingsVerb::ResetPage(Page::Bar),
        ];
        for verb in verbs {
            assert_eq!(answer(&mut s, &mut c, &verb).0, refused, "{name} {verb:?}");
        }
        assert_eq!((std::fs::read_to_string(&path).unwrap().as_str(), c, s.saved.is_empty()), (text, BarConfig::default(), true), "{name}");
        assert_eq!(path.is_symlink(), linked, "{name}");
    }
}
