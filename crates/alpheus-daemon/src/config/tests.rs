use super::*;
use alpheus_common::temp_path::TempPath;

fn file(name: &str, content: &str) -> TempPath {
    let p = TempPath::dir(&format!("bar-{name}")).below("bar.toml");
    std::fs::write(&p, content).unwrap();
    p
}

#[test]
fn absent_defaults_without_message() {
    let (c, w) = BarConfig::load(Path::new("/nonexistent/bar.toml"));
    assert_eq!((c, w), (BarConfig::default(), None));
    let d = BarConfig::default();
    assert_eq!((d.modules.first(), d.modules.last()), (Some(&ModuleId::Launcher), Some(&ModuleId::Power)));
    assert_eq!((d.height, d.font.size, d.font.fallback.as_slice()), (22, 14.0, ["DejaVu Sans Mono".to_string()].as_slice()));
    assert_eq!(d.workspaces.command, ["wm-set", "workspace", "{workspace}", "{output}"]);
}

#[test]
fn launcher_module_first_by_default_and_removable() {
    assert_eq!(ModuleId::ALL[0], ModuleId::Launcher);
    assert_eq!(ModuleId::Launcher.name(), "launcher");
    let c = BarConfig::from_text("modules = [\"clock\", \"launcher\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Clock, ModuleId::Launcher], "named \"launcher\" in bar.toml, placed anywhere");
    let c = BarConfig::from_text("modules = [\"workspaces\", \"clock\"]").unwrap();
    assert!(!c.modules.contains(&ModuleId::Launcher), "removable");
    for m in ModuleId::ALL {
        let parsed = BarConfig::from_text(&format!("modules = [\"{}\"]", m.name())).unwrap();
        assert_eq!(parsed.modules, vec![m], "name() is the bar.toml name of {m:?}");
    }
}

/// `power` parses, is the last of `ALL`, and the default order ends with the
/// clock then the power button.
#[test]
fn the_power_module_parses_and_ends_the_default_order() {
    assert_eq!(ModuleId::Power.name(), "power");
    assert_eq!(ModuleId::ALL.last(), Some(&ModuleId::Power));
    let c = BarConfig::from_text("modules = [\"clock\", \"power\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Clock, ModuleId::Power]);
    let d = BarConfig::default();
    assert_eq!(d.modules[d.modules.len() - 2..], [ModuleId::Clock, ModuleId::Power]);
}

#[test]
fn every_setting_of_the_file_is_read() {
    let text = "modules = [\"clock\", \"workspaces\"]\nheight = 28\n[font]\nfamily = \"Fira Code\"\nfallback = [\"Noto Color Emoji\"]\n[clock]\nformat = \"%H:%M:%S\"\n[workspaces]\ncommand = [\"my-tool\", \"{workspace}\"]\n";
    let (c, w) = BarConfig::load(&file("ok", text));
    assert_eq!(w, None);
    assert_eq!(c.modules, vec![ModuleId::Clock, ModuleId::Workspaces]);
    assert_eq!((c.height, c.font.family.as_str(), c.font.size), (28, "Fira Code", 14.0));
    assert_eq!((c.clock.format.as_str(), c.clock.date.as_str()), ("%H:%M:%S", "%a %e %b"));
    assert_eq!(c.font.fallback, ["Noto Color Emoji"]);
    assert_eq!(c.workspaces.command, ["my-tool", "{workspace}"]);
}

#[test]
fn unknown_module_defaults_and_message() {
    let (c, w) = BarConfig::load(&file("unknown", "modules = [\"workspaces\", \"weather\"]\n"));
    assert_eq!(c, BarConfig::default());
    let w = w.unwrap();
    assert!(w.contains("bar.toml invalid") && w.contains("weather"), "{w}");
}

#[test]
fn a_refused_value_says_which_key_and_why() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("modules = [\"clock\", \"clock\"]").contains("duplicate"));
    assert!(err("[clock]\nformat = \"%Q\"").contains("clock.format"));
    assert!(err("[clock]\ndate = \"%\"").contains("clock.date"));
    assert!(err("[clock]\nformat = \"\"").contains("empty"));
    assert!(err("height = 4").contains("height"));
    assert!(err("[font]\nsize = 200.0").contains("font.size"));
    assert!(err("[font]\nfamily = \" \"").contains("font.family"));
    assert!(err("[workspaces]\ncommand = []").contains("workspaces.command"));
    assert!(BarConfig::from_text("size = 3").is_err(), "unknown key refused");
    assert_eq!(BarConfig::from_text("modules = []").unwrap().modules, vec![]);
}

#[test]
fn open_tab_defaults_to_alpheus_with_the_tab() {
    assert_eq!(BarConfig::default().actions.open_tab, ["alpheus", "--tab", "{tab}"]);
}

#[test]
fn actions_and_resources_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(d.actions.open_tab, ["alpheus", "--tab", "{tab}"]);
    assert_eq!(d.actions.resources, ["foot", "-e", "btop"]);
    assert_eq!((d.resources.interval, d.resources.graph, d.resources.sensor.as_str()), (2, 20, ""));
    let text = "[actions]\nopen_tab = [\"my-panel\", \"--tab\", \"{tab}\"]\nresources = [\"foot\", \"htop\"]\n[resources]\ninterval = 5\ngraph = 0\nsensor = \"k10temp\"\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!(c.actions.open_tab, ["my-panel", "--tab", "{tab}"]);
    assert_eq!(c.actions.resources, ["foot", "htop"]);
    assert_eq!((c.resources.interval, c.resources.graph, c.resources.sensor.as_str()), (5, 0, "k10temp"));
}

#[test]
fn net_interface_defaults_empty_and_parses() {
    assert_eq!(BarConfig::default().resources.net_interface, "");
    let c = BarConfig::from_text("[resources]\nnet_interface = \"wlan0\"\n").unwrap();
    assert_eq!(c.resources.net_interface, "wlan0");
    let longest = "a".repeat(NET_INTERFACE_MAX);
    let c = BarConfig::from_text(&format!("[resources]\nnet_interface = \"{longest}\"\n")).unwrap();
    assert_eq!(c.resources.net_interface, longest, "15 bytes accepted");
}

#[test]
fn net_interface_rejects_a_bad_name_without_naming_it() {
    for bad in ["a".repeat(NET_INTERFACE_MAX + 1), "a/b".into(), "a:b".into(), "a b".into()] {
        let e = BarConfig::from_text(&format!("[resources]\nnet_interface = \"{bad}\"\n")).unwrap_err();
        assert!(e.contains("resources.net_interface"), "{e}");
        assert!(!e.contains(&bad), "the value stays out of the message: {e}");
    }
}

#[test]
fn gpu_metric_parses_its_four_words() {
    assert_eq!(BarConfig::default().resources.gpu_metric, GpuMetric::Auto);
    for (word, want) in [("auto", GpuMetric::Auto), ("usage", GpuMetric::Usage), ("temp", GpuMetric::Temp), ("both", GpuMetric::Both)] {
        let c = BarConfig::from_text(&format!("[resources]\ngpu_metric = \"{word}\"\n")).unwrap();
        assert_eq!(c.resources.gpu_metric, want, "{word}");
    }
    assert!(BarConfig::from_text("[resources]\ngpu_metric = \"load\"\n").is_err());
}

#[test]
fn disk_keys_default_and_parse() {
    let d = BarConfig::default().resources;
    assert_eq!((d.disk_mounts.len(), d.disk_interval), (0, 15));
    let c = BarConfig::from_text("[resources]\ndisk_mounts = [\"/\", \"/fictional/data\"]\ndisk_interval = 60\n").unwrap();
    assert_eq!(c.resources.disk_mounts, [PathBuf::from("/"), PathBuf::from("/fictional/data")]);
    assert_eq!(c.resources.disk_interval, 60);
    let c = BarConfig::from_text("[resources]\ndisk_interval = 1\n").unwrap();
    assert_eq!(c.resources.disk_interval, 1, "the lower bound is accepted");
    let c = BarConfig::from_text("[resources]\ndisk_interval = 300\n").unwrap();
    assert_eq!(c.resources.disk_interval, 300, "the upper bound is accepted");
    let four = "disk_mounts = [\"/fictional/a\", \"/fictional/b\", \"/fictional/c\", \"/fictional/d\"]";
    assert_eq!(BarConfig::from_text(&format!("[resources]\n{four}\n")).unwrap().resources.disk_mounts.len(), DISKS);
}

#[test]
fn disk_mounts_rejects_bad_entries_without_naming_them() {
    let five = "[\"/fictional/a\", \"/fictional/b\", \"/fictional/c\", \"/fictional/d\", \"/fictional/e\"]";
    let e = BarConfig::from_text(&format!("[resources]\ndisk_mounts = {five}\n")).unwrap_err();
    assert!(e.contains("resources.disk_mounts"), "{e}");
    assert!(!e.contains("/fictional"), "no path in the message: {e}");
    let e = BarConfig::from_text("[resources]\ndisk_mounts = [\"/fictional/a\", \"fictional\"]\n").unwrap_err();
    assert!(e.contains("resources.disk_mounts") && e.contains("entry 2"), "{e}");
    assert!(!e.contains("fictional"), "no path in the message: {e}");
    let e = BarConfig::from_text("[resources]\ndisk_mounts = [\"/fictional/a\", \"/fictional/b\", \"/fictional/a\"]\n").unwrap_err();
    assert!(e.contains("resources.disk_mounts") && e.contains("entry 3"), "{e}");
    assert!(!e.contains("fictional"), "no path in the message: {e}");
    // A `..` would let a path escape the mount point it is matched against without being resolved.
    let e = BarConfig::from_text("[resources]\ndisk_mounts = [\"/fictional/data/../nfs\"]\n").unwrap_err();
    assert!(e.contains("resources.disk_mounts") && e.contains("entry 1") && e.contains(".."), "{e}");
    assert!(!e.contains("fictional"), "no path in the message: {e}");
    for bad in [0, 301] {
        let e = BarConfig::from_text(&format!("[resources]\ndisk_interval = {bad}\n")).unwrap_err();
        assert!(e.contains("resources.disk_interval"), "{e}");
    }
}

#[test]
fn resources_show_defaults_and_validation() {
    use crate::config::ResourceItem::*;
    let d = BarConfig::default();
    assert_eq!(d.resources.show, [Cpu, Memory, Temperature]);
    assert_eq!(d.resources.gpu_sensor, "");
    assert_eq!(BarConfig::from_text("[resources]\nshow = [\"gpu\", \"net\"]\n").unwrap().resources.show, [Gpu, Net]);
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[resources]\nshow = [\"cpu\", \"cpu\"]").contains("resources.show: duplicate \"cpu\""));
    assert!(err("[resources]\nshow = [\"fan\"]").contains("unknown variant"));
    let e = err("[resources]\nshow = []");
    assert!(e.contains("resources.show empty") && e.contains("remove \"resources\" from modules instead"), "{e}");
}

#[test]
fn actions_and_resources_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[resources]\ninterval = 0").contains("resources.interval"));
    assert!(err("[resources]\ninterval = 61").contains("resources.interval"));
    assert!(err("[resources]\ngraph = 61").contains("resources.graph"));
    assert!(err("[actions]\nopen_tab = []").contains("actions.open_tab"));
    assert!(err("[actions]\nresources = [\" \"]").contains("actions.resources"));
    assert!(err("[resources]\nperiod = 2").contains("period"), "unknown key refused");
    let c = BarConfig::from_text("[resources]\ninterval = 60\ngraph = 60").unwrap();
    assert_eq!((c.resources.interval, c.resources.graph), (60, GRAPH_MAX), "bounds included");
}

#[test]
fn battery_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!((d.battery.peripherals, d.battery.coarse), (BatteryVisibility::Always, BatteryVisibility::Low));
    let text = "[battery]\nperipherals = \"low\"\ncoarse = \"never\"\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!((c.battery.peripherals, c.battery.coarse), (BatteryVisibility::Low, BatteryVisibility::Never));
    let text = "[battery]\nperipherals = \"never\"\ncoarse = \"always\"\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!((c.battery.peripherals, c.battery.coarse), (BatteryVisibility::Never, BatteryVisibility::Always));
}

#[test]
fn battery_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[battery]\nperipherals = \"sometimes\"").contains("sometimes"));
    assert!(err("[battery]\ncoarse = \"soon\"").contains("soon"));
    assert!(err("[battery]\nshown = true").contains("shown"), "unknown key refused");
}

#[test]
fn tray_and_clock_keys_parse_with_defaults() {
    let d = BarConfig::default();
    assert_eq!(d.tray, TrayConfig { passive: Passive::Dim, tooltips: true, icons: BTreeMap::new() });
    assert_eq!((d.clock.calendar, d.clock.week_numbers), (true, false), "the calendar on, week numbers off");
    assert_eq!(BarConfig::from_text("height = 22").unwrap().tray, TrayConfig::default(), "absent: defaults");
    let text = "[tray]\npassive = \"hide\"\ntooltips = false\n[tray.icons]\nkeepassxc = \"\u{f030b}\"\n\
                    [clock]\ncalendar = false\nweek_numbers = true\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!((c.tray.passive, c.tray.tooltips), (Passive::Hide, false));
    assert_eq!(c.tray.icons.get("keepassxc").map(String::as_str), Some("\u{f030b}"));
    assert_eq!((c.clock.calendar, c.clock.week_numbers), (false, true));
    assert_eq!((c.clock.format.as_str(), c.clock.date.as_str()), ("%H:%M", "%a %e %b"), "the other clock keys keep their defaults");
    assert_eq!(BarConfig::from_text("[tray]\npassive = \"show\"").unwrap().tray.passive, Passive::Show);
    assert_eq!(BarConfig::from_text("[tray]\npassive = \"dim\"").unwrap().tray.passive, Passive::Dim);
}

#[test]
fn tray_icons_keys_are_lowercased() {
    let c = BarConfig::from_text("[tray.icons]\nDiscord = \"\u{f066f}\"\n\"KeePassXC\" = \"\u{f030b}\"\n").unwrap();
    let keys: Vec<&str> = c.tray.icons.keys().map(String::as_str).collect();
    assert_eq!(keys, ["discord", "keepassxc"]);
}

#[test]
fn invalid_passive_mode_is_an_error() {
    let e = BarConfig::from_text("[tray]\npassive = \"blink\"").unwrap_err();
    assert!(e.contains("blink"), "{e}");
    let (c, w) = BarConfig::load(&file("passive", "[tray]\npassive = \"blink\"\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid")));
}

#[test]
fn an_icon_wider_than_two_cells_or_empty_is_an_error() {
    let err = |t: &str| BarConfig::from_text(&format!("[tray.icons]\n{t}\n")).unwrap_err();
    // The key is escaped ({key:?}, not {key}): "tray.icons.\"foo\"", not "tray.icons.foo".
    assert!(err("foo = \"abc\"").contains("tray.icons.\"foo\""), "three cells");
    assert!(err("foo = \"日a\"").contains("tray.icons.\"foo\""), "a wide character and one more: three cells");
    assert!(err("foo = \"\"").contains("tray.icons.\"foo\""), "empty");
    assert!(err("foo = \"\u{301}\"").contains("tray.icons.\"foo\""), "a lone combining mark: no cell");
    assert!(err("foo = \"a\\u0007\"").contains("tray.icons.\"foo\""), "a control character");
    assert!(err("\"\" = \"x\"").contains("empty key"), "an empty key");
    assert!(err("\" \" = \"x\"").contains("empty key"), "a blank key");
    assert!(err("\" discord\" = \"x\"").contains("blanks around the key"), "a key with blanks around it");
    assert!(err("\"discord \" = \"x\"").contains("blanks around the key"), "trailing blanks too");
    for ok in ["foo = \"x\"", "foo = \"ab\"", "foo = \"日\"", "foo = \"\u{f066f}\""] {
        assert!(BarConfig::from_text(&format!("[tray.icons]\n{ok}\n")).is_ok(), "{ok}: one or two cells");
    }
}

#[test]
fn unknown_tray_key_is_an_error() {
    let e = BarConfig::from_text("[tray]\ncolour = \"red\"").unwrap_err();
    assert!(e.contains("colour"), "{e}");
    assert!(BarConfig::from_text("[tray.icons]\nanything = \"x\"").is_ok(), "[tray.icons] takes any key");
}

#[test]
fn too_many_icons_is_an_error() {
    let icons = |n: usize| format!("[tray.icons]\n{}", (0..n).map(|i| format!("app{i} = \"x\"\n")).collect::<String>());
    assert_eq!(BarConfig::from_text(&icons(TRAY_ICONS_MAX)).unwrap().tray.icons.len(), TRAY_ICONS_MAX);
    let e = BarConfig::from_text(&icons(TRAY_ICONS_MAX + 1)).unwrap_err();
    assert!(e.contains("tray.icons") && e.contains("128"), "{e}");
}

#[test]
fn tray_icon_keys_differing_only_by_case_are_an_error() {
    let e = BarConfig::from_text("[tray.icons]\nDiscord = \"x\"\ndiscord = \"y\"\n").unwrap_err();
    assert!(e.contains("tray.icons.") && e.contains("another key differs from it only by case"), "{e}");
    let (c, w) = BarConfig::load(&file("icon-case", "[tray.icons]\nSteam = \"x\"\nSTEAM = \"y\"\n"));
    assert_eq!(c, BarConfig::default(), "defaults, never one of the two glyphs picked silently");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid")));
    assert!(BarConfig::from_text("[tray.icons]\ndiscord = \"x\"\nsteam = \"y\"\n").is_ok(), "distinct keys");
}

#[test]
fn tray_icons_error_messages_escape_the_key() {
    // A literal quote stands in for a TOML-escaped control character
    // (ESC, a newline…): `{key:?}` must escape it, `{key}` would print
    // it raw and could inject the character straight into the log line.
    let glyph_err = BarConfig::from_text("[tray.icons]\n'fo\"o' = \"abc\"\n").unwrap_err();
    assert!(glyph_err.contains("fo\\\"o"), "{glyph_err}");
    let case_err = BarConfig::from_text("[tray.icons]\n'Fo\"o' = \"x\"\n'fo\"o' = \"y\"\n").unwrap_err();
    assert!(case_err.contains("fo\\\"o"), "{case_err}");
}

#[test]
fn media_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(d.media, MediaConfig { title_max: 30, ignore: vec!["kdeconnect".to_string()] });
    assert!(d.modules.contains(&ModuleId::Media), "on by default");
    assert_eq!(BarConfig::from_text("height = 22").unwrap().media, MediaConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[media]\ntitle_max = 50\nignore = [\"firefox\", \"chromium\"]\n").unwrap();
    assert_eq!((c.media.title_max, c.media.ignore), (50, vec!["firefox".to_string(), "chromium".to_string()]));
    let c = BarConfig::from_text("[media]\nignore = []\n").unwrap();
    assert_eq!((c.media.title_max, c.media.ignore), (30, Vec::<String>::new()), "[] ignores only playerctld; title_max kept");
    for bound in [TITLE_MAX_MIN, TITLE_MAX_MAX] {
        let c = BarConfig::from_text(&format!("[media]\ntitle_max = {bound}\n")).unwrap();
        assert_eq!(c.media.title_max, bound, "bounds included");
    }
}

#[test]
fn media_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[media]\ntitle_max = 7").contains("media.title_max 7 out of range 8 to 80"), "{}", err("[media]\ntitle_max = 7"));
    assert!(err("[media]\ntitle_max = 81").contains("media.title_max 81"));
    assert!(BarConfig::from_text("[media]\ntitle_max = -1").is_err(), "not a u16");
    assert!(BarConfig::from_text("[media]\ntitle_max = 70000").is_err(), "not a u16");
    assert!(BarConfig::from_text("[media]\nignore = \"kdeconnect\"").is_err(), "a list, not a string");
    assert!(err("[media]\nscroll = true").contains("scroll"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("media", "[media]\ntitle_max = 5\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("media.title_max")));
}

#[test]
fn the_privacy_module_sits_after_media_and_parses() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(ModuleId::ALL.len(), 21);
    assert_eq!(at(ModuleId::Privacy), at(ModuleId::Media) + 1, "right after media");
    assert_eq!(ModuleId::Privacy.name(), "privacy");
    assert!(BarConfig::default().modules.contains(&ModuleId::Privacy), "on by default");
    let c = BarConfig::from_text("modules = [\"privacy\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Privacy, ModuleId::Clock]);
}

#[test]
fn shield_sits_right_after_privacy_and_is_on_by_default() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Shield), at(ModuleId::Privacy) + 1, "right after privacy");
    assert_eq!(ModuleId::Shield.name(), "shield");
    assert!(BarConfig::default().modules.contains(&ModuleId::Shield), "on by default");
    let c = BarConfig::from_text("modules = [\"shield\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Shield, ModuleId::Clock]);
}

#[test]
fn the_failed_module_sits_after_shield_and_is_on_by_default() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Failed), at(ModuleId::Shield) + 1, "right after shield");
    assert_eq!(ModuleId::Failed.name(), "failed");
    assert!(BarConfig::default().modules.contains(&ModuleId::Failed));
    let c = BarConfig::from_text("modules = [\"failed\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Failed, ModuleId::Clock]);
}

#[test]
fn privacy_defaults_and_settings() {
    assert_eq!(BarConfig::default().privacy, PrivacyConfig::default());
    assert_eq!(BarConfig::default().privacy.dev_dir, PathBuf::from("/dev"));
    assert_eq!(BarConfig::default().privacy.proc_dir, PathBuf::from("/proc"));
    assert_eq!(BarConfig::from_text("height = 22").unwrap().privacy, PrivacyConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[privacy]\nignore = [\"obs\"]\n").unwrap();
    assert_eq!(c.privacy.ignore, vec!["obs".to_string()]);
}

#[test]
fn privacy_roots_default_and_parse() {
    let c = BarConfig::from_text("[privacy]\ndev_dir = \"/tmp/x\"\nproc_dir = \"/tmp/y\"\n").unwrap();
    assert_eq!(c.privacy.dev_dir, PathBuf::from("/tmp/x"));
    assert_eq!(c.privacy.proc_dir, PathBuf::from("/tmp/y"));
    let c = BarConfig::from_text("[privacy]\nignore = [\"obs\"]\n").unwrap();
    assert_eq!((c.privacy.dev_dir, c.privacy.proc_dir), (PathBuf::from("/dev"), PathBuf::from("/proc")));
}

#[test]
fn privacy_roots_must_be_absolute() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[privacy]\ndev_dir = \"dev\"").contains("privacy.dev_dir must be an absolute path"));
    assert!(err("[privacy]\nproc_dir = \"proc\"").contains("privacy.proc_dir must be an absolute path"));
}

#[test]
fn privacy_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[privacy]\nother = 1").contains("other"), "unknown key refused");
    assert!(BarConfig::from_text("[privacy]\nignore = \"obs\"").is_err(), "a list, not a string");
    let (c, w) = BarConfig::load(&file("privacy", "[privacy]\nother = 1\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("other")));
}

#[test]
fn notifications_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(
        d.notifications,
        NotificationsConfig {
            timeout: 5,
            timeout_min: 2,
            timeout_max: 20,
            max_visible: 4,
            width: 40,
            history: 50,
            dnd_while_sharing: false,
            rules: Vec::new()
        }
    );
    assert!(d.modules.contains(&ModuleId::Notifications), "on by default");
    assert_eq!(BarConfig::from_text("height = 22").unwrap().notifications, NotificationsConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[notifications]\ntimeout = 8\ntimeout_max = 30\nmax_visible = 2\nwidth = 60\nhistory = 0\n").unwrap();
    assert_eq!(
        c.notifications,
        NotificationsConfig {
            timeout: 8,
            timeout_min: 2,
            timeout_max: 30,
            max_visible: 2,
            width: 60,
            history: 0,
            dnd_while_sharing: false,
            rules: Vec::new()
        }
    );
    for t in [
        "[notifications]\ntimeout_min = 1\ntimeout = 1\ntimeout_max = 1",
        "[notifications]\ntimeout_max = 600",
        "[notifications]\nmax_visible = 1",
        "[notifications]\nmax_visible = 8",
        "[notifications]\nwidth = 24",
        "[notifications]\nwidth = 80",
        "[notifications]\nhistory = 200",
    ] {
        assert!(BarConfig::from_text(t).is_ok(), "{t}: bounds included");
    }
}

#[test]
fn notifications_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    let order = "notifications: need 1 ≤ timeout_min ≤ timeout ≤ timeout_max ≤ 600 s";
    for (t, got) in [
        ("[notifications]\ntimeout_min = 0", "(got 0, 5, 20)"),
        ("[notifications]\ntimeout = 1", "(got 2, 1, 20)"),
        ("[notifications]\ntimeout = 30", "(got 2, 30, 20)"),
        ("[notifications]\ntimeout_max = 601", "(got 2, 5, 601)"),
    ] {
        let e = err(t);
        assert!(e.contains(order) && e.contains(got), "{t}: {e}");
    }
    for (t, want) in [
        ("[notifications]\nmax_visible = 0", "notifications.max_visible 0 out of range 1 to 8"),
        ("[notifications]\nmax_visible = 9", "notifications.max_visible 9"),
        ("[notifications]\nwidth = 23", "notifications.width 23 out of range 24 to 80 cells"),
        ("[notifications]\nwidth = 81", "notifications.width 81"),
        ("[notifications]\nhistory = 201", "notifications.history 201 out of range 0 to 200"),
    ] {
        let e = err(t);
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[notifications]\nhistory = -1").is_err(), "not a u16");
    assert!(BarConfig::from_text("[notifications]\nmax_visible = 256").is_err(), "not a u8");
    assert!(err("[notifications]\nsound = true").contains("sound"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("notifications", "[notifications]\nwidth = 5\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("notifications.width")));
}

#[test]
fn tray_icon_key_with_a_control_character_is_an_error() {
    let e = BarConfig::from_text("[tray.icons]\n\"a\\u0007b\" = \"x\"\n").unwrap_err();
    assert!(e.contains("tray.icons.") && e.contains("control character"), "{e}");
    assert!(BarConfig::from_text("[tray.icons]\ndiscord = \"x\"\n").is_ok(), "an ordinary key still passes");
}

#[test]
fn osd_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(
        d.osd,
        OsdConfig {
            timeout_ms: 1300,
            width: 32,
            margin: 48,
            backlight: String::new(),
            backlight_dir: PathBuf::from("/sys/class/backlight"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    );
    assert!(d.modules.contains(&ModuleId::Osd), "on by default");
    assert_eq!(d.modules[d.modules.len() - 2..], [ModuleId::Clock, ModuleId::Power], "the clock, then the power button, last");
    assert_eq!(ModuleId::Osd.name(), "osd");
    let c = BarConfig::from_text(
        "[osd]\ntimeout_ms = 2000\nwidth = 40\nmargin = 0\nbacklight = \"intel_backlight\"\nbacklight_dir = \"/tmp/fake\"\n",
    )
    .unwrap();
    assert_eq!(
        c.osd,
        OsdConfig {
            timeout_ms: 2000,
            width: 40,
            margin: 0,
            backlight: "intel_backlight".into(),
            backlight_dir: PathBuf::from("/tmp/fake"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    );
    for t in ["[osd]\ntimeout_ms = 600", "[osd]\ntimeout_ms = 5000", "[osd]\nwidth = 24", "[osd]\nwidth = 60", "[osd]\nmargin = 400"] {
        assert!(BarConfig::from_text(t).is_ok(), "{t}: bounds included");
    }
}

#[test]
fn osd_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for (t, want) in [
        ("[osd]\ntimeout_ms = 599", "osd.timeout_ms 599 out of range 600 to 5000 ms"),
        ("[osd]\ntimeout_ms = 5001", "osd.timeout_ms 5001"),
        ("[osd]\nwidth = 23", "osd.width 23 out of range 24 to 60 cells"),
        ("[osd]\nwidth = 61", "osd.width 61"),
        ("[osd]\nmargin = 401", "osd.margin 401 out of range 0 to 400 px"),
        ("[osd]\nbacklight = \"../intel_backlight\"", "osd.backlight"),
        ("[osd]\nbacklight = \"..\"", "osd.backlight"),
        ("[osd]\nbacklight = \"a\\u0007b\"", "osd.backlight"),
        ("[osd]\nbacklight_dir = \"sys/class/backlight\"", "osd.backlight_dir must be an absolute path"),
    ] {
        let e = err(t);
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(err("[osd]\nfade = true").contains("fade"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("osd", "[osd]\nwidth = 5\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("osd.width")));
}

/// `wifi_more` as given; absent, resolved at load time from the launcher's
/// terminal; an explicit empty list hides `More…` and is never replaced.
#[test]
fn wifi_more_is_read_checked_and_resolved() {
    assert_eq!(QuickConfig::default().wifi_more, None, "absent: resolved at load time");
    let c = BarConfig::from_text("[quick]\nwifi_more = [\"foot\", \"-e\", \"nmtui\"]\n").unwrap();
    assert_eq!(c.quick.wifi_more, Some(vec!["foot".to_string(), "-e".into(), "nmtui".into()]));
    let hidden = BarConfig::from_text("[quick]\nwifi_more = []\n").unwrap();
    assert_eq!(hidden.quick.wifi_more, Some(vec![]), "an explicit empty list");
    let mut q = QuickConfig::default();
    resolve_wifi_more(&mut q, &["alacritty".to_string(), "-e".into()]);
    assert_eq!(q.wifi_more, Some(vec!["alacritty".to_string(), "-e".into(), "nmtui".into()]));
    let mut kept = hidden.quick.clone();
    resolve_wifi_more(&mut kept, &["foot".to_string()]);
    assert_eq!(kept.wifi_more, Some(vec![]), "given: never replaced");
    for (t, want) in [
        ("[quick]\nwifi_more = [\" \"]", "quick.wifi_more: the program is blank"),
        ("[quick]\nwifi_more = [\"foot\", \"a\\u0000b\"]", "quick.wifi_more: an argument holds a NUL"),
    ] {
        let e = BarConfig::from_text(t).unwrap_err();
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[quick]\nwifi_mor = []").unwrap_err().contains("wifi_mor"), "unknown key refused");
}

/// `vpn_more` is read as `wifi_more` is, its default the launcher's terminal then
/// `nmtui-edit`.
#[test]
fn vpn_more_is_read_checked_and_resolved() {
    assert_eq!(QuickConfig::default().vpn_more, None, "absent: resolved at load time");
    let c = BarConfig::from_text("[quick]\nvpn_more = [\"foot\", \"-e\", \"nmtui-edit\"]\n").unwrap();
    assert_eq!(c.quick.vpn_more, Some(vec!["foot".to_string(), "-e".into(), "nmtui-edit".into()]));
    let hidden = BarConfig::from_text("[quick]\nvpn_more = []\n").unwrap();
    assert_eq!(hidden.quick.vpn_more, Some(vec![]), "an explicit empty list");
    let mut q = QuickConfig::default();
    resolve_vpn_more(&mut q, &["alacritty".to_string(), "-e".into()]);
    assert_eq!(q.vpn_more, Some(vec!["alacritty".to_string(), "-e".into(), "nmtui-edit".into()]));
    assert_eq!(q.wifi_more, None, "the other default is its own");
    let mut kept = hidden.quick.clone();
    resolve_vpn_more(&mut kept, &["foot".to_string()]);
    assert_eq!(kept.vpn_more, Some(vec![]), "given: never replaced");
    for (t, want) in [
        ("[quick]\nvpn_more = [\" \"]", "quick.vpn_more: the program is blank"),
        ("[quick]\nvpn_more = [\"foot\", \"a\\u0000b\"]", "quick.vpn_more: an argument holds a NUL"),
    ] {
        let e = BarConfig::from_text(t).unwrap_err();
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[quick]\nvpn_mor = []").unwrap_err().contains("vpn_mor"), "unknown key refused");
}

/// `mixer` is read as `wifi_more` is: as given, absent resolved at load time from the launcher's
/// terminal then wiremix, `[]` hides the row and is never replaced.
#[test]
fn mixer_is_read_checked_and_resolved() {
    assert_eq!(QuickConfig::default().mixer, None, "absent: resolved at load time");
    let c = BarConfig::from_text("[quick]\nmixer = [\"foot\", \"-e\", \"wiremix\"]\n").unwrap();
    assert_eq!(c.quick.mixer, Some(vec!["foot".to_string(), "-e".into(), "wiremix".into()]));
    let hidden = BarConfig::from_text("[quick]\nmixer = []\n").unwrap();
    assert_eq!(hidden.quick.mixer, Some(vec![]));
    let mut q = QuickConfig::default();
    resolve_mixer(&mut q, &["alacritty".to_string(), "-e".into()]);
    assert_eq!(q.mixer, Some(vec!["alacritty".to_string(), "-e".into(), "wiremix".into()]));
    assert_eq!(q.wifi_more, None, "the other default is its own");
    let mut kept = hidden.quick.clone();
    resolve_mixer(&mut kept, &["foot".to_string()]);
    assert_eq!(kept.mixer, Some(vec![]), "given: never replaced");
    for (t, want) in [
        ("[quick]\nmixer = [\" \"]", "quick.mixer: the program is blank"),
        ("[quick]\nmixer = [\"foot\", \"a\\u0000b\"]", "quick.mixer: an argument holds a NUL"),
    ] {
        let e = BarConfig::from_text(t).unwrap_err();
        assert!(e.contains(want), "{t}: {e}");
    }
}

#[test]
fn quick_defaults_and_settings() {
    let d = BarConfig::default();
    assert!(d.modules.contains(&ModuleId::Quick), "on by default");
    assert_eq!(d.modules[d.modules.len() - 2..], [ModuleId::Clock, ModuleId::Power], "the clock, then the power button, last");
    assert_eq!(ModuleId::Quick.name(), "quick");
    let q = &d.quick;
    assert_eq!(q.step, 5);
    assert_eq!((&q.keep_awake, &q.night_light), (&ToggleConfig::default(), &ToggleConfig::default()), "no toggle: rows hidden");
    assert_eq!(q.lock, ["loginctl", "lock-session"]);
    assert!(q.logout.is_empty(), "no neutral logout: the button is hidden");
    assert_eq!(q.reboot, ["systemctl", "reboot"]);
    assert_eq!(q.poweroff, ["systemctl", "poweroff"]);
    assert_eq!(BarConfig::from_text("height = 22").unwrap().quick, QuickConfig::default(), "absent: defaults");
    let c = BarConfig::from_text(
        "[quick]\nstep = 10\n\
             keep_awake = { toggle = [\"tools-menu\", \"Système · Garder éveillé\"], state = \"file:$XDG_RUNTIME_DIR/garder-eveille\" }\n\
             night_light = { toggle = [\"fake-night\"], state = \"process:hyprsunset\" }\n\
             logout = [\"wm-set\", \"exit\"]\nlock = []\n",
    )
    .unwrap();
    assert_eq!(c.quick.step, 10);
    assert_eq!(c.quick.keep_awake.toggle, ["tools-menu", "Système · Garder éveillé"]);
    assert_eq!(c.quick.keep_awake.state, "file:$XDG_RUNTIME_DIR/garder-eveille");
    assert_eq!(
        (c.quick.night_light.toggle.as_slice(), c.quick.night_light.state.as_str()),
        (["fake-night".to_string()].as_slice(), "process:hyprsunset")
    );
    assert_eq!(c.quick.logout, ["wm-set", "exit"]);
    assert!(c.quick.lock.is_empty(), "an empty command hides its button");
    assert_eq!(c.quick.reboot, ["systemctl", "reboot"], "the others keep their defaults");
    for t in ["[quick]\nstep = 1", "[quick]\nstep = 25"] {
        assert!(BarConfig::from_text(t).is_ok(), "{t}: bounds included");
    }
}

#[test]
fn quick_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for (t, want) in [
        ("[quick]\nstep = 0", "quick.step 0 out of range 1 to 25"),
        ("[quick]\nstep = 26", "quick.step 26"),
        ("[quick]\nlock = [\" \"]", "quick.lock: the program is blank"),
        ("[quick]\nkeep_awake = { toggle = [\"\"] }", "quick.keep_awake.toggle: the program is blank"),
        ("[quick]\nkeep_awake = { state = \"file:/run/x\" }", "quick.keep_awake.state without a toggle"),
        (
            "[quick]\nnight_light = { toggle = [\"x\"], state = \"pid:12\" }",
            "quick.night_light.state: expected \"\", \"file:<path>\" or \"process:<name>\"",
        ),
        (
            "[quick]\nnight_light = { toggle = [\"x\"], state = \"file:relative/x\" }",
            "quick.night_light.state: the file must be an absolute path",
        ),
        ("[quick]\nnight_light = { toggle = [\"x\"], state = \"file:\" }", "the file must be an absolute path"),
        ("[quick]\nnight_light = { toggle = [\"x\"], state = \"process:\" }", "quick.night_light.state: a process name is 1 to 15 bytes"),
        ("[quick]\nnight_light = { toggle = [\"x\"], state = \"process:a/b\" }", "quick.night_light.state: a process name has no '/'"),
        (
            "[quick]\nnight_light = { toggle = [\"x\"], state = \"file:/run/a\\nb\" }",
            "quick.night_light.state: the file path holds a control character: \"/run/a\\nb\"",
        ),
        ("[quick]\nlogout = [\"fake-logout\", \"a\\u0000b\"]", "quick.logout: an argument holds a NUL"),
        ("[quick]\nkeep_awake = { toggle = [\"x\\u0000\"] }", "quick.keep_awake.toggle: an argument holds a NUL"),
    ] {
        let e = err(t);
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[quick]\nstep = 300").is_err(), "not a u8");
    assert!(err("[quick]\nsuspend = []").contains("suspend"), "unknown key refused: nothing sleeps from here");
    assert!(err("[quick]\nkeep_awake = { toggle = [\"x\"], every = 2 }").contains("every"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("quick", "[quick]\nstep = 0\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("quick.step")));
}

/// The kernel keeps 15 bytes of a process name (`/proc/<pid>/comm`):
/// "gammastep-indicator" reads "gammastep-indic" there, so a longer name could never match.
#[test]
fn a_process_state_longer_than_comm_is_refused() {
    let state = |name: &str| format!("[quick]\nnight_light = {{ toggle = [\"x\"], state = \"process:{name}\" }}\n");
    let e = BarConfig::from_text(&state("gammastep-indicator")).unwrap_err();
    assert!(e.contains("1 to 15 bytes") && e.contains("gammastep-indicator"), "{e}");
    assert!(BarConfig::from_text(&state("abcdefghijklmnop")).is_err(), "16 bytes");
    assert!(BarConfig::from_text(&state("gammastep-indic")).is_ok(), "15 bytes");
}

#[test]
fn state_forms_are_read() {
    assert_eq!(state_form(""), Ok(StateForm::Unknown));
    assert_eq!(state_form("file:/run/user/1000/flag"), Ok(StateForm::File("/run/user/1000/flag".into())));
    assert_eq!(state_form("file:~/.cache/flag"), Ok(StateForm::File("~/.cache/flag".into())));
    assert_eq!(state_form("file:$XDG_RUNTIME_DIR/garder-eveille"), Ok(StateForm::File("$XDG_RUNTIME_DIR/garder-eveille".into())));
    assert_eq!(state_form("process:hyprsunset"), Ok(StateForm::Process("hyprsunset".into())));
    assert!(state_form("file:$HOME/x").is_err(), "only $XDG_RUNTIME_DIR and ~ are expanded");
    assert!(state_form("File:/x").is_err(), "the prefixes are exact");
    assert!(state_form("process:a\u{7}").is_err(), "no control character");
}

/// `displays` is a module with no segment, on by default; `[displays]` turns
/// the hotplug profiles off and says where the DRM connectors are listed (absolute).
#[test]
fn config_displays_defaults_and_absolute_drm_dir() {
    let d = BarConfig::default();
    assert!(d.modules.contains(&ModuleId::Displays), "on by default");
    assert_eq!(ModuleId::Displays.name(), "displays");
    assert_eq!(d.displays, DisplaysConfig { auto: true, drm_dir: PathBuf::from("/sys/class/drm") });
    assert_eq!(BarConfig::from_text("height = 22").unwrap().displays, DisplaysConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[displays]\nauto = false\ndrm_dir = \"/tmp/drm\"\n").unwrap();
    assert_eq!(c.displays, DisplaysConfig { auto: false, drm_dir: PathBuf::from("/tmp/drm") });
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for t in ["[displays]\ndrm_dir = \"sys/class/drm\"", "[displays]\ndrm_dir = \"\""] {
        assert!(err(t).contains("displays.drm_dir must be an absolute path"), "{t}");
    }
    assert!(err("[displays]\npower = true").contains("power"), "unknown key refused");
    assert_eq!(BarConfig::from_text("modules = [\"displays\"]").unwrap().modules, [ModuleId::Displays]);
}

#[test]
fn resources_graph_is_accepted_and_ignored() {
    let c = BarConfig::from_text("[resources]\ngraph = 20\n").unwrap();
    assert_eq!(c.resources.graph, 20, "still parsed");
    assert!(BarConfig::from_text("[resources]\ngraph = 61").unwrap_err().contains("resources.graph"), "still refused out of range");
}

#[test]
fn dnd_while_sharing_defaults_off_and_reads_true() {
    assert!(!BarConfig::default().notifications.dnd_while_sharing);
    let c = BarConfig::from_text("[notifications]\ndnd_while_sharing = true\n").unwrap();
    assert!(c.notifications.dnd_while_sharing);
    assert_eq!(c.notifications.history, 50, "the rest stays default");
}

#[test]
fn the_notification_rules_parse_with_their_bounds() {
    let c = BarConfig::from_text(
        "[[notifications.rules]]\napp = \"Chatty\"\naction = \"mute\"\n\
         [[notifications.rules]]\napp = \"Pager\"\nurgency = \"critical\"\n\
         [[notifications.rules]]\napp = \"Slow\"\naction = \"mute\"\nurgency = \"low\"\n",
    )
    .unwrap();
    let rule = |app: &str, action, urgency| NotifyRule { app: app.into(), action, urgency };
    assert_eq!(
        c.notifications.rules,
        vec![
            rule("Chatty", Some(RuleAction::Mute), None),
            rule("Pager", None, Some(RuleUrgency::Critical)),
            rule("Slow", Some(RuleAction::Mute), Some(RuleUrgency::Low)),
        ]
    );
    assert!(BarConfig::default().notifications.rules.is_empty());
}

#[test]
fn notification_rules_are_validated() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[[notifications.rules]]\napp = \"\"\naction = \"mute\"\n").contains("notifications.rules[1]: app empty"));
    assert!(
        err("[[notifications.rules]]\napp = \"A\"\naction = \"mute\"\n[[notifications.rules]]\napp = \"B\"\n")
            .contains("notifications.rules[2]: needs action or urgency")
    );
    assert!(
        err("[[notifications.rules]]\napp = \"A\"\naction = \"drop\"\nurgency = \"low\"\n")
            .contains("notifications.rules[1]: drop takes no urgency")
    );
    assert!(BarConfig::from_text("[[notifications.rules]]\napp = \"A\"\naction = \"silence\"\n").is_err());
    assert!(BarConfig::from_text("[[notifications.rules]]\nname = \"A\"\naction = \"mute\"\n").is_err());
    let many = |n: usize| "[[notifications.rules]]\napp = \"A\"\naction = \"mute\"\n".repeat(n);
    assert_eq!(BarConfig::from_text(&many(32)).unwrap().notifications.rules.len(), 32);
    assert!(err(&many(33)).contains("notifications.rules: at most 32 (got 33)"));
}

#[test]
fn notification_rule_apps_are_trimmed_and_bounded() {
    let rule = |app: &str| format!("[[notifications.rules]]\napp = \"{app}\"\naction = \"mute\"\n");
    assert_eq!(BarConfig::from_text(&rule("  Chatty ")).unwrap().notifications.rules[0].app, "Chatty");
    assert!(BarConfig::from_text(&rule("   ")).unwrap_err().contains("rules[1]: app empty"));
    assert!(BarConfig::from_text(&rule(&"a".repeat(64))).is_ok());
    assert!(BarConfig::from_text(&rule(&"a".repeat(65))).unwrap_err().contains("rules[1]: app too long"));
    assert!(BarConfig::from_text(&rule("a\\u0007b")).unwrap_err().contains("control characters"));
}

#[test]
fn battery_warn_defaults_dedups_and_sorts() {
    assert_eq!(BarConfig::default().battery.warn, [20, 10, 5]);
    assert_eq!(BarConfig::from_text("").unwrap().battery.warn, [20, 10, 5]);
    assert!(BarConfig::from_text("[battery]\nwarn = []").unwrap().battery.warn.is_empty());
    assert_eq!(BarConfig::from_text("[battery]\nwarn = [5, 20, 10, 20]").unwrap().battery.warn, [20, 10, 5]);
    for bad in [0, 100] {
        assert_eq!(
            BarConfig::from_text(&format!("[battery]\nwarn = [{bad}]")).unwrap_err(),
            format!("battery.warn: {bad} out of range 1 to 99")
        );
    }
}

#[test]
fn the_quick_panels_until_time_is_read_and_checked() {
    assert_eq!(QuickConfig::default().dnd_until_hm(), (8, 0));
    let unchecked = QuickConfig { dnd_until: "nonsense".into(), ..QuickConfig::default() };
    assert_eq!(unchecked.dnd_until_hm(), (8, 0), "a text the check would refuse falls back to 8:00");
    let other = QuickConfig { dnd_until: "21:15".into(), ..QuickConfig::default() };
    assert_eq!(other.dnd_until_hm(), (21, 15));
    let c = BarConfig::from_text("[quick]\ndnd_until = \"7:30\"\n").unwrap();
    assert_eq!(c.quick.dnd_until_hm(), (7, 30));
    for bad in ["24:00", "8h", ""] {
        let e = BarConfig::from_text(&format!("[quick]\ndnd_until = \"{bad}\"\n")).unwrap_err();
        assert!(e.contains("quick.dnd_until"), "{bad:?}: {e}");
    }
}

#[test]
fn hooks_default_to_none() {
    let d = BarConfig::default();
    assert!(d.hooks.is_empty());
    assert_eq!(d.hooks, HooksConfig::default());
    assert!(BarConfig::from_text("").unwrap().hooks.is_empty());
}

#[test]
fn hooks_are_read_in_order() {
    let keys = [
        "started",
        "theme_mode",
        "dnd",
        "battery_charge",
        "battery_level",
        "power_profile",
        "network",
        "vpn",
        "bluetooth",
        "privacy",
        "displays",
        "shield",
        "failed_units",
    ];
    let text = format!("[hooks]\n{}", keys.iter().map(|k| format!("{k} = [\"hook-{k}\"]\n")).collect::<String>());
    let c = BarConfig::from_text(&text).unwrap();
    assert!(!c.hooks.is_empty());
    let got: Vec<(&str, Vec<String>)> = c.hooks.commands().iter().map(|(k, v)| (*k, v.to_vec())).collect();
    let want: Vec<(&str, Vec<String>)> = keys.iter().map(|k| (*k, vec![format!("hook-{k}")])).collect();
    assert_eq!(got, want);
    assert!(BarConfig::from_text("[hooks]\n").unwrap().hooks.is_empty());
}

#[test]
fn hooks_check_their_commands() {
    let e = BarConfig::from_text("[hooks]\ndnd = [\" \"]").unwrap_err();
    assert!(e.contains("hooks.dnd: the program is blank"), "{e}");
    let e = BarConfig::from_text("[hooks]\nvpn = [\"x\", \"a\\u0000b\"]").unwrap_err();
    assert!(e.contains("hooks.vpn: an argument holds a NUL"), "{e}");
    assert!(BarConfig::from_text("[hooks]\nwifi = [\"x\"]").is_err(), "unknown field");
    assert!(BarConfig::from_text("[hooks]\ndnd = []").is_ok());
}

#[test]
fn the_hooks_table_accepts_the_shield_event() {
    let c = BarConfig::from_text("[hooks]\nshield = [\"notify-send\", \"shield\"]\n").unwrap();
    assert_eq!(c.hooks.shield, ["notify-send", "shield"]);
    assert!(!c.hooks.is_empty());
    let e = BarConfig::from_text("[hooks]\nshield = [\" \"]").unwrap_err();
    assert!(e.contains("hooks.shield"), "{e}");
}

#[test]
fn timer_defaults_and_bounds() {
    let d = BarConfig::default().timer;
    assert_eq!((d.countdown, d.work, d.short_break, d.long_break, d.rounds), (10, 25, 5, 15, 4));
    assert!(d.sound.is_empty());
    assert_eq!(d.idle, TimerIdle::Glyph);
    assert_eq!(d.proc_dir, PathBuf::from("/proc"));
    let c = BarConfig::from_text("[timer]\nproc_dir = \"/tmp/y\"\n").unwrap();
    assert_eq!(c.timer.proc_dir, PathBuf::from("/tmp/y"));
    let c = BarConfig::from_text("[timer]\nwork = 50\nidle = \"hidden\"\n").unwrap();
    assert_eq!((c.timer.work, c.timer.idle), (50, TimerIdle::Hidden));
    assert_eq!(c.timer.countdown, 10, "the rest keeps its default");
    let ok = BarConfig::from_text("[timer]\ncountdown = 1\nwork = 180\nshort_break = 1\nlong_break = 180\nrounds = 12\n");
    assert!(ok.is_ok(), "bounds included: {ok:?}");
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for (text, key) in [
        ("[timer]\ncountdown = 0", "timer.countdown"),
        ("[timer]\nwork = 181", "timer.work"),
        ("[timer]\nshort_break = 0", "timer.short_break"),
        ("[timer]\nlong_break = 0", "timer.long_break"),
        ("[timer]\nrounds = 13", "timer.rounds"),
        ("[timer]\nrounds = 0", "timer.rounds"),
        ("[timer]\nsound = [\"\"]", "timer.sound"),
        ("[timer]\nsound = [\"a\\u0000b\"]", "timer.sound"),
    ] {
        assert!(err(text).contains(key), "{text}: {}", err(text));
    }
    assert!(err("[timer]\nproc_dir = \"proc\"").contains("timer.proc_dir must be an absolute path"));
    assert!(err("[timer]\nidle = \"dim\"").contains("unknown variant"));
    assert!(err("[timer]\nbeep = true").contains("beep"), "unknown key refused");
}

#[test]
fn the_timer_module_sits_just_before_the_clock() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Timer) + 1, at(ModuleId::Clock));
    assert_eq!(ModuleId::Timer.name(), "timer");
    assert!(BarConfig::default().modules.contains(&ModuleId::Timer));
}

#[test]
fn failed_defaults_and_settings() {
    let d = FailedConfig::default();
    assert_eq!((d.user_units, d.subscribe, d.notify), (true, true, false), "subscribe is on by default (an instant icon); no notice");
    assert_eq!(BarConfig::default().failed, d);
    assert_eq!(
        crate::sources::dbus::units::UnitsOptions::default().subscribe,
        d.subscribe,
        "the source's own default follows the config's"
    );
    assert_eq!(BarConfig::from_text("height = 22").unwrap().failed, d, "absent: defaults");
    let c = BarConfig::from_text("[failed]\nsubscribe = false\nnotify = true\n").unwrap();
    assert_eq!((c.failed.user_units, c.failed.subscribe, c.failed.notify), (true, false, true), "subscribe = false is still honoured");
    assert!(BarConfig::from_text("[failed]\nunits = 3\n").is_err(), "unknown keys are still rejected");
}

#[test]
fn clipboard_is_off_by_default() {
    let d = BarConfig::default();
    assert!(!d.clipboard.enabled);
    assert!(!BarConfig::from_text("").unwrap().clipboard.enabled);
    assert!(!BarConfig::from_text("[clipboard]\n").unwrap().clipboard.enabled);
    assert_eq!(d.modules, ModuleId::defaults());
    assert!(BarConfig::from_text("[clipboard]\nenabled = true\n").unwrap().clipboard.enabled);
    let e = BarConfig::from_text("[clipboard]\nenabeld = true\n").unwrap_err();
    assert!(e.contains("enabeld"), "{e}");
}

fn shield_text() -> &'static str {
    r#"
[shield]
flag = "/var/lib/test-shield/on"
on = ["pkexec", "/x/helper", "on"]
off = ["pkexec", "/x/helper", "off"]
allow = ["pkexec", "/x/helper", "allow", "{id}"]
"#
}

#[test]
fn shield_is_empty_by_default() {
    let d = BarConfig::default();
    assert_eq!(d.shield, ShieldConfig::default());
    assert!(!d.shield.configured());
    assert!(!BarConfig::from_text("").unwrap().shield.configured());
}

#[test]
fn the_shield_table_is_read_as_configured_only_when_it_is_whole() {
    let c = BarConfig::from_text(shield_text()).unwrap();
    assert!(c.shield.configured());
    assert_eq!(c.shield.flag, "/var/lib/test-shield/on");
    assert_eq!(c.shield.blocked_argv(), ["usbguard", "list-devices", "--blocked"]);
    assert_eq!(c.shield.on_body(), "Protections for public networks are on.");
    assert_eq!(c.shield.off_body(), "Back to the usual settings.");
    let c = BarConfig::from_text(&format!("{}blocked = []\non_text = \"Up\"\n", shield_text())).unwrap();
    assert!(c.shield.blocked_argv().is_empty());
    assert_eq!(c.shield.on_body(), "Up");
    // Only some of the three: not configured (startup warns).
    let c = BarConfig::from_text("[shield]\nflag = \"/a/b\"\n").unwrap();
    assert!(!c.shield.configured());
    assert!(BarConfig::from_text("[shield]\nbogus = 1\n").is_err(), "unknown keys refused");
}

#[test]
fn shield_hard_checks_refuse_the_file() {
    let with = |extra: &str| format!("{}{extra}", shield_text().replace("allow = [\"pkexec\", \"/x/helper\", \"allow\", \"{id}\"]\n", ""));
    let err = |t: String| BarConfig::from_text(&t).unwrap_err();
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "relative/flag")).contains("shield.flag"));
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "/")).contains("shield.flag"), "no file name");
    // A trailing slash names a directory (`Path::file_name` ignores it).
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "/var/lib/test-shield/on/")).contains("shield.flag"));
    assert!(err(shield_text().replace("/var/lib/test-shield/on", "/var/lib/test-shield//")).contains("shield.flag"));
    assert!(err(with("allow = [\"x\", \"--id={id}\"]\n")).contains("shield.allow"), "allow_with_a_partial_placeholder_is_refused");
    assert!(err(with("allow = [\"x\", \"{id}\", \"{id}\"]\n")).contains("shield.allow"));
    assert!(err(with("allow = [\"x\"]\n")).contains("shield.allow"), "absent {{id}}");
    assert!(BarConfig::from_text(&with("allow = []\n")).is_ok(), "no allow: list only");
    assert!(err(with(&format!("on_text = \"{}\"\n", "a".repeat(300)))).contains("shield.on_text"));
    assert!(err(with("off_text = \"a\\nb\"\n")).contains("shield.off_text"));
    // Every control character, not only the line breaks (the text is shown in a bubble).
    // and the format characters that reorder or hide text (bidi controls, zero width, soft hyphen, BOM).
    for c in ["\\t", "\\u001b", "\\u007f", "\\u0085", "\\u202e", "\\u2066", "\\u200b", "\\u00ad", "\\ufeff", "\\u2060"] {
        assert!(err(with(&format!("on_text = \"a{c}b\"\n"))).contains("shield.on_text"), "{c}");
        assert!(err(with(&format!("off_text = \"a{c}b\"\n"))).contains("shield.off_text"), "{c}");
    }
    assert!(
        err(shield_text().replace("\"/x/helper\", \"on\"", "\"\", \"on\"").replace("\"pkexec\", \"\"", "\" \", \"\""))
            .contains("shield.on")
    );
    assert!(err(shield_text().replace("\"off\"]", "\"o\\u0000ff\"]")).contains("shield.off"), "NUL");
}

// ---- [captures] ----

#[test]
fn captures_default_to_the_external_tools_and_no_folder() {
    let c = BarConfig::from_text("").unwrap().captures;
    assert_eq!(c, CapturesConfig::default());
    assert_eq!(c.dir, "", "empty: $XDG_PICTURES_DIR/screenshots");
    // satty 0.20: `--early-exit` ends it at the first copy or save; `--copy-command "cat >/dev/null"`
    // and `--save-after-copy` turn its own copy into a save to `{out}` (alpheus copies that file), and
    // `--disable-notifications` leaves the notice to alpheus.
    assert_eq!(
        c.annotate,
        [
            "satty",
            "--filename",
            "{file}",
            "--output-filename",
            "{out}",
            "--early-exit",
            "--copy-command",
            "cat >/dev/null",
            "--save-after-copy",
            "--disable-notifications"
        ]
    );
    assert_eq!(c.ocr, ["tesseract", "{file}", "-", "-l", "eng"]);
    assert_eq!(c.record, ["wf-recorder", "-g", "{geometry}", "-f", "{out}"]);
    assert_eq!(c.pick_format, "{hex}");
}

/// satty writes the whole PNG to `sh -c <copy-command>` and saves to `{out}` only if that write and
/// the command succeeded: the default command must read all its standard input, or an image past the
/// pipe's 64 KiB breaks the pipe, nothing is saved and the annotation is lost as a silent cancel.
/// Here a writer stands in for satty, a megabyte into the default command, and the writer's own
/// exit is the answer (`sh` only, never satty).
#[test]
fn the_default_annotate_copy_command_reads_a_whole_large_image() {
    let annotate = CapturesConfig::default().annotate;
    let at = annotate.iter().position(|a| a == "--copy-command").expect("the default sets satty's copy command");
    let copy_command = annotate.get(at + 1).expect("its value");
    // fd 3 carries the writer's exit out of the pipe; fd 4 is the script's own standard output.
    let script = "exec 4>&1; s=$( { { head -c 1048576 /dev/zero; echo $? >&3; } | sh -c \"$1\" >&4; } 3>&1 ); exit \"$s\"";
    let exec = alpheus_common::exec::SystemExecutor::new(std::time::Duration::from_secs(10));
    let ended = alpheus_common::exec::Executor::run_silent(&exec, "sh", &["-c", script, "sh", copy_command]);
    assert_eq!(ended, Ok(Some(0)), "the writer of a 1 MB image never meets a broken pipe");
}

#[test]
fn the_captures_table_is_read_and_checked() {
    let c =
        BarConfig::from_text("[captures]\ndir = \"~/Shots\"\nocr = [\"tesseract\", \"{file}\", \"-\"]\npick_format = \"{r} {g} {b}\"\n")
            .unwrap()
            .captures;
    assert_eq!((c.dir.as_str(), c.pick_format.as_str()), ("~/Shots", "{r} {g} {b}"));
    assert_eq!(c.ocr, ["tesseract", "{file}", "-"]);
    assert_eq!(c.record, CapturesConfig::default().record, "a key left out keeps its default");
    for (text, key) in [
        ("[captures]\ndir = \"relative/shots\"", "captures.dir"),
        ("[captures]\ndir = \"/a\\u0000b\"", "captures.dir"),
        ("[captures]\nannotate = [\" \"]", "captures.annotate"),
        ("[captures]\nocr = [\"tesseract\", \"a\\u0000\"]", "captures.ocr"),
        ("[captures]\nrecord = [\"\"]", "captures.record"),
        ("[captures]\nbogus = 1", "bogus"),
    ] {
        let e = BarConfig::from_text(text).unwrap_err();
        assert!(e.contains(key), "{text}: {e}");
    }
    assert!(BarConfig::from_text("[captures]\nannotate = []").unwrap().captures.annotate.is_empty(), "[] turns the tool off");
}

/// `pick_format` is the colour picker's text: one line of at most 256 bytes, with at least one of
/// `{r}`, `{g}`, `{b}`, `{hex}`, and no other `{…}` (a mistyped placeholder would be copied as is).
#[test]
fn pick_format_is_checked() {
    for good in ["{hex}", "rgb({r}, {g}, {b})", "{r} {g} {b} {hex}", "#{hex} }"] {
        assert_eq!(BarConfig::from_text(&format!("[captures]\npick_format = \"{good}\"")).unwrap().captures.pick_format, good);
    }
    let long = format!("{{hex}}{}", "x".repeat(252));
    for bad in ["", "colour", "{red}", "{hex", "{hex} {x}", "{hex}\\n", "{hex}\\u0000", long.as_str()] {
        let e = BarConfig::from_text(&format!("[captures]\npick_format = \"{bad}\"")).unwrap_err();
        assert!(e.contains("captures.pick_format"), "{bad}: {e}");
    }
}

/// `{file}`, `{out}` and `{geometry}` are whole arguments, each where its tool needs it: the
/// annotation tool both `{file}` and `{out}` once, the recognizer `{file}` once, the recorder `{out}`
/// once and `{geometry}` at most once; never inside a longer argument, never as the program, never a
/// placeholder another tool's.
#[test]
fn the_tool_placeholders_are_whole_arguments_where_each_tool_needs_them() {
    let read = |key: &str, argv: &str| BarConfig::from_text(&format!("[captures]\n{key} = {argv}"));
    for (key, argv) in [
        ("annotate", r#"["swappy", "-f", "{file}", "-o", "{out}"]"#),
        ("ocr", r#"["tesseract", "{file}", "stdout"]"#),
        ("record", r#"["wf-recorder", "-g", "{geometry}", "-f", "{out}"]"#),
        ("record", r#"["gpu-screen-recorder", "-o", "{out}"]"#),
        ("annotate", "[]"),
        ("ocr", "[]"),
        ("record", "[]"),
    ] {
        assert!(read(key, argv).is_ok(), "{key} = {argv}: {:?}", read(key, argv));
    }
    for (key, argv) in [
        ("annotate", r#"["satty", "--filename", "{file}"]"#),
        ("annotate", r#"["satty", "--output-filename", "{out}"]"#),
        ("annotate", r#"["satty", "{file}", "{file}", "{out}"]"#),
        ("annotate", r#"["satty", "--filename={file}", "{file}", "{out}"]"#),
        ("annotate", r#"["satty", "{file}", "{out}", "{geometry}"]"#),
        ("annotate", r#"["{file}", "{out}"]"#),
        ("ocr", r#"["tesseract", "-"]"#),
        ("ocr", r#"["tesseract", "{file}", "{out}"]"#),
        ("ocr", r#"["tesseract", "in={file}"]"#),
        ("ocr", r#"["tesseract", "{file}", "{file}"]"#),
        ("record", r#"["wf-recorder", "-g", "{geometry}"]"#),
        ("record", r#"["wf-recorder", "-f", "{out}", "-f", "{out}"]"#),
        ("record", r#"["wf-recorder", "-g", "{geometry}", "-g", "{geometry}", "-f", "{out}"]"#),
        ("record", r#"["wf-recorder", "--file={out}"]"#),
        ("record", r#"["wf-recorder", "-g", "x{geometry}", "-f", "{out}"]"#),
        ("record", r#"["wf-recorder", "{file}", "-f", "{out}"]"#),
        ("record", r#"["{out}", "-f", "{out}"]"#),
    ] {
        let e = read(key, argv).unwrap_err();
        assert!(e.contains(&format!("captures.{key}")), "{key} = {argv}: {e}");
        assert!(!e.contains("satty") && !e.contains("tesseract") && !e.contains("wf-recorder"), "no command in the message: {e}");
    }
}

#[test]
fn kbd_backlight_keys_default_and_parse() {
    let d = QuickConfig::default();
    assert!(d.kbd_backlight, "on by default (still hidden without a device)");
    assert_eq!(d.kbd_backlight_dir, PathBuf::from("/sys/class/leds"));
    let c = BarConfig::from_text("[quick]\nkbd_backlight = false\nkbd_backlight_dir = \"/tmp/leds\"\n").unwrap();
    assert!(!c.quick.kbd_backlight);
    assert_eq!(c.quick.kbd_backlight_dir, PathBuf::from("/tmp/leds"));
}

#[test]
fn a_relative_kbd_backlight_dir_is_refused() {
    let err = BarConfig::from_text("[quick]\nkbd_backlight_dir = \"leds\"\n").unwrap_err();
    assert!(err.contains("quick.kbd_backlight_dir must be an absolute path"), "{err}");
}

#[test]
fn airplane_keys_default_and_parse() {
    let d = QuickConfig::default();
    assert!(d.airplane, "on by default (still hidden without a radio)");
    assert_eq!(d.rfkill_dir, PathBuf::from("/sys/class/rfkill"));
    let c = BarConfig::from_text("[quick]\nairplane = false\nrfkill_dir = \"/tmp/rfkill\"\n").unwrap();
    assert!(!c.quick.airplane);
    assert_eq!(c.quick.rfkill_dir, PathBuf::from("/tmp/rfkill"));
}

#[test]
fn a_relative_rfkill_dir_is_refused() {
    let err = BarConfig::from_text("[quick]\nrfkill_dir = \"rfkill\"\n").unwrap_err();
    assert!(err.contains("quick.rfkill_dir must be an absolute path"), "{err}");
}

#[test]
fn keyboard_defaults() {
    let d = KeyboardConfig::default();
    assert_eq!((d.short, d.show_mode), (true, true));
    assert_eq!(BarConfig::default().keyboard, d);
    assert_eq!(BarConfig::from_text("height = 22").unwrap().keyboard, d, "absent: defaults");
    let c = BarConfig::from_text("[keyboard]\nshort = false\nshow_mode = false\n").unwrap();
    assert_eq!((c.keyboard.short, c.keyboard.show_mode), (false, false));
}

#[test]
fn keyboard_unknown_key_is_invalid() {
    let e = BarConfig::from_text("[keyboard]\nshow_locks = true\n").unwrap_err();
    assert!(e.contains("show_locks"), "{e}");
}

/// The keyboard module is opt-in: a `bar.toml` without `modules` does not get it (it would read
/// the layout on every snapshot for a bar that never asked), but it parses and sits after the title.
#[test]
fn keyboard_is_not_a_default_module() {
    assert!(!BarConfig::default().modules.contains(&ModuleId::Keyboard));
    assert!(!BarConfig::from_text("").unwrap().modules.contains(&ModuleId::Keyboard));
    let others: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Keyboard).collect();
    assert_eq!(BarConfig::default().modules, others, "every other module, in ALL's order");
    assert_eq!(ModuleId::Keyboard.name(), "keyboard");
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Keyboard), at(ModuleId::Window) + 1, "right after the title");
    let c = BarConfig::from_text("modules = [\"keyboard\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Keyboard, ModuleId::Clock]);
}

#[test]
fn osd_kinds_default_is_the_three_levels() {
    assert_eq!(OsdConfig::default().kinds, [OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness]);
    let c = BarConfig::from_text("[osd]\nwidth = 40\n").unwrap();
    assert_eq!(c.osd.kinds, [OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness], "absent: the three levels");
}

#[test]
fn osd_kinds_parses_every_name() {
    let c = BarConfig::from_text(
        "[osd]\nkinds = [\"volume\", \"mic\", \"brightness\", \"bluetooth\", \"dnd\", \"profile\", \"layout\", \"track\"]\n",
    )
    .unwrap();
    assert_eq!(
        c.osd.kinds,
        [
            OsdKind::Volume,
            OsdKind::Mic,
            OsdKind::Brightness,
            OsdKind::Bluetooth,
            OsdKind::Dnd,
            OsdKind::Profile,
            OsdKind::Layout,
            OsdKind::Track
        ]
    );
    assert_eq!(BarConfig::from_text("[osd]\nkinds = []\n").unwrap().osd.kinds, [], "no pill at all");
    assert_eq!(BarConfig::from_text("[osd]\nkinds = [\"bluetooth\"]\n").unwrap().osd.kinds, [OsdKind::Bluetooth]);
}

#[test]
fn osd_kinds_unknown_name_is_invalid() {
    let e = BarConfig::from_text("[osd]\nkinds = [\"wifi\"]\n").unwrap_err();
    assert!(e.contains("wifi"), "{e}");
    let e = BarConfig::from_text("[osd]\nkinds = [\"Volume\"]\n").unwrap_err();
    assert!(e.contains("Volume"), "lower case only: {e}");
    let e = BarConfig::from_text("[osd]\nkinds = [\"mic\", \"mic\"]\n").unwrap_err();
    assert!(e.contains("osd.kinds: duplicate \"mic\""), "{e}");
    let (c, w) = BarConfig::load(&file("osd-kinds", "[osd]\nkinds = [\"wifi\"]\n"));
    assert_eq!(c, BarConfig::default());
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid")));
}

#[test]
fn osd_dnd_kind_needs_the_notifications_module() {
    let e = BarConfig::from_text("modules = [\"osd\", \"clock\"]\n[osd]\nkinds = [\"dnd\"]\n").unwrap_err();
    assert!(e.contains("osd.kinds: \"dnd\" needs \"notifications\" in modules"), "{e}");
    let c = BarConfig::from_text("modules = [\"osd\", \"notifications\"]\n[osd]\nkinds = [\"dnd\"]\n").unwrap();
    assert_eq!(c.osd.kinds, [OsdKind::Dnd]);
    assert!(BarConfig::from_text("[osd]\nkinds = [\"dnd\"]\n").is_ok(), "the default modules hold notifications");
    assert!(
        BarConfig::from_text("modules = [\"osd\", \"clock\"]\n[osd]\nkinds = [\"bluetooth\", \"profile\"]\n").is_ok(),
        "no other kind needs a module"
    );
}

#[test]
fn each_osd_kind_needs_its_source() {
    assert_eq!(OsdKind::Volume.needs(), Needs::SOUND.or(Needs::OSD_SCOPE));
    assert_eq!(OsdKind::Mic.needs(), Needs::SOUND.or(Needs::OSD_SCOPE));
    assert_eq!(OsdKind::Brightness.needs(), Needs::NONE);
    assert_eq!(OsdKind::Bluetooth.needs(), Needs::BLUETOOTH);
    assert_eq!(OsdKind::Dnd.needs(), Needs::NONE);
    assert_eq!(OsdKind::Profile.needs(), Needs::POWER_PROFILE);
    assert_eq!(OsdKind::Layout.needs(), Needs::KEYBOARD);
    assert_eq!(OsdKind::Track.needs(), Needs::MEDIA);
}

#[test]
fn bindings_default_empty_and_tooltips_on() {
    let d = BarConfig::default();
    assert!(d.bindings.is_empty());
    assert!(d.tooltips);
    let c = BarConfig::from_text("").unwrap();
    assert!(c.bindings.is_empty() && c.tooltips, "an empty file is the defaults");
}

#[test]
fn a_binding_parses_as_argv_or_verb() {
    let c = BarConfig::from_text("[bindings.volume]\nright = [\"pavucontrol\"]\nwheel_up = \"none\"\nleft = \"open_tab\"").unwrap();
    let b = &c.bindings[&ModuleId::Volume];
    assert_eq!(b.right, Some(Binding::Command(vec!["pavucontrol".into()])));
    assert_eq!(b.wheel_up, Some(Binding::Verb(Verb::None)));
    assert_eq!(b.left, Some(Binding::Verb(Verb::OpenTab)));
    assert_eq!((&b.middle, &b.wheel_down), (&None, &None), "a button left out keeps today's behaviour");
    assert_eq!(c.bindings.len(), 1);
}

fn binding_err(text: &str) -> String {
    BarConfig::from_text(text).expect_err(text)
}

#[test]
fn bindings_reject_blank_programs_unknown_modules_and_unknown_verbs() {
    for (text, named) in [
        ("[bindings.volume]\nright = []", "bindings.volume.right"),
        ("[bindings.volume]\nright = [\" \"]", "bindings.volume.right"),
        ("[bindings.clock]\nwheel_down = [\"\"]", "bindings.clock.wheel_down"),
        ("[bindings.nowhere]\nright = [\"x\"]", "nowhere"),
        ("[bindings.volume]\nright = \"explode\"", "verb"),
        ("[bindings.volume]\nscroll = [\"x\"]", "scroll"),
    ] {
        let e = binding_err(text);
        assert!(e.contains(named), "{text:?}: {e:?} names {named:?}");
    }
    assert!(binding_err("[bindings.volume]\nright = []").contains("none"), "[] points to the verb \"none\"");
    assert!(binding_err("[bindings.volume]\nright = \"explode\"").contains("open_tab"), "an unknown verb names the accepted list");
    assert!(BarConfig::from_text("[bindings.volume]\nright = 3").is_err(), "neither a string nor a list");
}

#[test]
fn bindings_reject_unbindable_modules() {
    for m in ["tray", "workspaces", "osd", "quick", "displays"] {
        let e = binding_err(&format!("[bindings.{m}]\nright = [\"x\"]"));
        assert!(e.contains(&format!("bindings.{m}")), "{m}: {e:?}");
    }
    for m in ModuleId::ALL {
        let unbindable = matches!(m, ModuleId::Workspaces | ModuleId::Tray | ModuleId::Osd | ModuleId::Quick | ModuleId::Displays);
        assert_eq!(m.bindable(), !unbindable, "{m:?}");
        if m.bindable() {
            BarConfig::from_text(&format!("[bindings.{}]\nright = [\"x\"]", m.name())).unwrap();
        }
    }
}

#[test]
fn binding_argv_bounds_and_placeholders() {
    let argv = |items: &[&str]| -> String {
        let quoted: Vec<String> = items.iter().map(|a| format!("{a:?}")).collect();
        format!("[{}]", quoted.join(", "))
    };
    let on = |module: &str, items: &[&str]| BarConfig::from_text(&format!("[bindings.{module}]\nright = {}", argv(items)));
    let sixteen = vec!["x"; BINDING_ARGV_MAX];
    assert!(on("volume", &sixteen).is_ok(), "16 items");
    let seventeen = vec!["x"; BINDING_ARGV_MAX + 1];
    assert!(on("volume", &seventeen).unwrap_err().contains("bindings.volume.right"), "17 items");
    let nul = BarConfig::from_text("[bindings.volume]\nright = [\"x\", \"a\\u0000b\"]").unwrap_err();
    assert!(nul.contains("bindings.volume.right") && nul.contains("NUL"), "{nul:?}");
    assert!(on("clock", &["x", "{tab}"]).unwrap_err().contains("bindings.clock.right"), "the clock has no tab");
    assert!(on("volume", &["x", "{tab}"]).is_ok(), "the volume has the sound tab");
    assert!(on("volume", &["x", "{tab}", "{tab}"]).is_err(), "twice");
    assert!(on("volume", &["x", "x{tab}"]).is_err(), "inside an argument");
    assert!(on("volume", &["{tab}"]).is_err(), "as the program");
    assert!(on("clock", &["x", "{output}"]).is_ok(), "{{output}} once");
    assert!(on("clock", &["x", "{output}", "{output}"]).is_err(), "{{output}} twice");
    assert!(on("clock", &["{output}"]).is_err(), "{{output}} as the program");
}

#[test]
fn binding_verbs_need_what_they_act_on() {
    let with = |modules: &str, module: &str, verb: &str| {
        BarConfig::from_text(&format!("modules = [{modules}]\n[bindings.{module}]\nmiddle = \"{verb}\""))
    };
    let all = "\"volume\", \"battery\", \"clock\", \"quick\", \"notifications\"";
    let no_quick = "\"volume\", \"battery\", \"clock\", \"notifications\"";
    assert!(with(all, "battery", "popup").unwrap_err().contains("bindings.battery.middle"), "the battery has no popup");
    assert!(with(no_quick, "volume", "popup").unwrap_err().contains("bindings.volume.middle"), "the volume's popup is the quick panel");
    assert!(with(all, "volume", "popup").is_ok());
    assert!(with(no_quick, "clock", "popup").is_ok(), "the calendar needs no quick panel");
    assert!(with(no_quick, "clock", "quick").unwrap_err().contains("bindings.clock.middle"));
    assert!(with(all, "clock", "quick").is_ok());
    assert!(with(all, "clock", "open_tab").unwrap_err().contains("bindings.clock.middle"), "the clock has no tab");
    assert!(with(all, "battery", "open_tab").is_ok());
    assert!(with("\"clock\"", "clock", "dnd").unwrap_err().contains("bindings.clock.middle"));
    assert!(with(all, "clock", "dnd").is_ok());
    for verb in ["none", "launcher", "mute"] {
        assert!(with("\"clock\"", "clock", verb).is_ok(), "{verb} needs nothing");
    }
}

#[test]
fn a_binding_for_an_absent_module_is_accepted() {
    let c = BarConfig::from_text("modules = [\"clock\"]\n[bindings.volume]\nright = [\"pavucontrol\"]").unwrap();
    assert!(c.bindings.contains_key(&ModuleId::Volume));
}

#[test]
fn binding_errors_never_quote_the_command() {
    let e = binding_err("[bindings.volume]\nright = [\"secret-tool\", \"\\u0000\"]");
    assert!(!e.contains("secret-tool"), "{e:?}");
    let e = binding_err("[bindings.clock]\nright = [\"secret-tool\", \"{tab}\"]");
    assert!(!e.contains("secret-tool"), "{e:?}");
    assert!(e.contains("not accepted"), "{{tab}} on a tab-less module reads plainly: {e:?}");
    // A command written as a string is an unknown verb: serde would echo it whole.
    let e = binding_err("[bindings.volume]\nright = \"secret-tool --token\"");
    assert!(!e.contains("secret-tool") && e.contains("open_tab"), "{e:?}");
    let e = binding_err("[bindings.volume]\nright = [\"secret-tool\", 3]");
    assert!(!e.contains("secret-tool") && !e.contains('3') && e.contains("string"), "{e:?}");
}

/// A binding never sleeps the machine: a suspend froze the DisplayLink dock, so `suspend`,
/// `hibernate`, `hybrid-sleep`, `rtcwake` and `zzz` are refused as a whole word anywhere in the
/// argv, whatever the case (a lowercase letter then a capital splits words: `HybridSleep`), and so
/// is `systemctl` or `loginctl` then `sleep`, an option's value skipped; `systemd-inhibit`'s own
/// `--what`, `--who` and `--why` only describe the lock it takes (keep-awake), so they are not read;
/// the error names the key, never the command.
#[test]
fn bindings_refuse_the_sleep_words() {
    for argv in [
        "[\"systemctl\", \"suspend\"]",
        "[\"systemctl\", \"HIBERNATE\"]",
        "[\"loginctl\", \"Hybrid-Sleep\"]",
        "[\"/usr/bin/suspend\"]",
        "[\"systemctl\", \"suspend-then-hibernate\"]",
        "[\"sh-wrapper\", \"--then=suspend\"]",
        "[\"busctl\", \"SuspendThenHibernate\"]",
        "[\"busctl\", \"HybridSleep\"]",
        "[\"x\", \"hybridsleep\"]",
        "[\"systemctl\", \"sleep\"]",
        "[\"/run/current-system/sw/bin/loginctl\", \"--no-ask-password\", \"Sleep\"]",
        "[\"sh\", \"-c\", \"systemctl sleep\"]",
        "[\"rtcwake\", \"-m\", \"mem\", \"-s\", \"60\"]",
        "[\"/usr/bin/zzz\"]",
        "[\"sh\", \"-c\", \"ZZZ -z\"]",
        "[\"systemctl\", \"--check-inhibitors\", \"yes\", \"sleep\"]",
        "[\"sh\", \"-c\", \"loginctl -H host sleep\"]",
        "[\"systemd-inhibit\", \"--what=idle\", \"systemctl\", \"suspend\"]",
        "[\"systemd-inhibit\", \"--what=sleep\", \"systemctl\", \"--no-wall\", \"sleep\"]",
    ] {
        let e = binding_err(&format!("[bindings.clock]\nright = {argv}"));
        assert!(e.contains("bindings.clock.right"), "{argv}: {e:?}");
        assert!(!e.contains("systemctl") && !e.contains("loginctl") && !e.contains("wrapper"), "{argv}: the key only: {e:?}");
        assert!(!e.to_lowercase().contains("suspend") && !e.to_lowercase().contains("hibernate"), "{argv}: nothing of the argv: {e:?}");
    }
    for argv in [
        "[\"suspended-jobs\"]",
        "[\"my_suspend\"]",
        "[\"notify-send\", \"unsuspendable\"]",
        "[\"hibernates\"]",
        "[\"echo\", \"hibernated\"]",
        "[\"sleep\", \"5\"]",
        "[\"systemctl\", \"status\"]",
        "[\"busctl\", \"mySuspended\"]",
        "[\"systemctl\", \"--user\", \"status\"]",
        "[\"systemctl\", \"--user\", \"restart\", \"sleep-watch\"]",
        "[\"systemd-inhibit\", \"--what=handle-suspend-key\", \"sleep\", \"infinity\"]",
        "[\"/run/current-system/sw/bin/systemd-inhibit\", \"--what\", \"handle-suspend-key:handle-hibernate-key\", \"--why=No suspend now\", \"--who=keep-awake\", \"cat\"]",
        "[\"echo\", \"zzzz\"]",
    ] {
        assert!(BarConfig::from_text(&format!("[bindings.clock]\nright = {argv}")).is_ok(), "{argv}: not the whole word");
    }
}

#[test]
fn tray_tooltips_false_turns_every_tooltip_off() {
    assert!(!BarConfig::from_text("tooltips = false").unwrap().tooltips);
    assert!(!BarConfig::from_text("[tray]\ntooltips = false").unwrap().tooltips, "the old spelling still turns them off");
    assert!(!BarConfig::from_text("tooltips = true\n[tray]\ntooltips = false").unwrap().tooltips, "false anywhere wins");
    assert!(BarConfig::from_text("").unwrap().tooltips);
}

/// No `[power]`: no countdown, the four fixed rows, no row of the user's.
#[test]
fn power_defaults_change_nothing_in_the_config() {
    let c = BarConfig::from_text("").unwrap();
    assert_eq!(c.power, PowerConfig { countdown: 0, builtins: true, entry: Vec::new() });
    assert_eq!(BarConfig::default().power, c.power);
}

/// `[power]` and its rows parse; each bound is refused with its reason, naming the row by its
/// position, never its name or command.
#[test]
fn power_entries_parse_and_bounds() {
    let c = BarConfig::from_text(
        "[power]\ncountdown = 5\nbuiltins = false\n[[power.entry]]\nname = \"Quit\"\nrun = [\"fake-quit\", \"--now\"]\n\
         [[power.entry]]\nname = \"Lock it\"\nicon = \"x\"\nrun = [\"fake-lock\"]\nconfirm = true\ncountdown = 30\n",
    )
    .unwrap();
    assert_eq!((c.power.countdown, c.power.builtins), (5, false));
    assert_eq!(
        c.power.entry,
        [
            PowerEntryConfig {
                name: "Quit".into(),
                icon: None,
                run: vec!["fake-quit".into(), "--now".into()],
                confirm: false,
                countdown: None
            },
            PowerEntryConfig {
                name: "Lock it".into(),
                icon: Some("x".into()),
                run: vec!["fake-lock".into()],
                confirm: true,
                countdown: Some(30)
            },
        ]
    );
    let entry = |body: &str| format!("[[power.entry]]\n{body}\n");
    let ok = "name = \"N\"\nrun = [\"fake\"]";
    let nine: String = (0..9).map(|_| entry(ok)).collect();
    let secret = "someone-private";
    for (text, why) in [
        (nine, "power.entry: at most 8 (got 9)".to_string()),
        (entry(&format!("name = \"{}\"\nrun = [\"fake\"]", "n".repeat(25))), "power.entry 1: name must be 1 to 24 characters".into()),
        (entry("name = \"\"\nrun = [\"fake\"]"), "power.entry 1: name must be 1 to 24 characters".into()),
        (entry("name = \"  \"\nrun = [\"fake\"]"), "power.entry 1: name must be 1 to 24 characters".into()),
        (entry("name = \"a\\u0007\"\nrun = [\"fake\"]"), "power.entry 1: name holds a control character".into()),
        ("[power]\ncountdown = 31\n".to_string(), "power.countdown 31 out of range 0 to 30 s".into()),
        (entry(&format!("{ok}\ncountdown = 31")), "power.entry 1: countdown out of range 0 to 30 s".into()),
        (entry("name = \"N\"\nrun = []"), "power.entry 1: run empty (expected: [\"program\", \"argument\", …])".into()),
        (
            entry(&format!("{ok}\n[[power.entry]]\nname = \"{secret}\"\nrun = [\" \", \"{secret}\"]")),
            "power.entry 2: the program is blank".into(),
        ),
        (entry(&format!("name = \"N\"\nrun = [\"{secret}\", \"a\\u0000b\"]")), "power.entry 1: an argument holds a NUL".into()),
        (entry(&format!("{ok}\nicon = \"ab\"")), "power.entry 1: icon must be one character".into()),
        (entry(&format!("{ok}\nicon = \"\"")), "power.entry 1: icon must be one character".into()),
    ] {
        let got = BarConfig::from_text(&text).expect_err(&text);
        assert_eq!(got, why, "{text}");
        assert!(!got.contains(secret), "never the row's name or command: {got}");
    }
    assert!(BarConfig::from_text(&entry("run = [\"fake\"]")).is_err(), "a row needs its name");
    assert!(BarConfig::from_text(&entry("name = \"N\"")).is_err(), "a row needs its run");
    assert!(BarConfig::from_text(&entry(&format!("{ok}\nshell = true"))).is_err(), "an unknown key is refused");
}

/// A user row whose command names a sleep word, anywhere in any argument and in any case, makes
/// bar.toml invalid: alpheus never sleeps. The message names the word found (the screens' power
/// stem as `dpm`, so a path holding it is understood), never the argument.
#[test]
fn a_power_entry_naming_sleep_makes_bar_toml_invalid() {
    for (run, word) in [
        ("[\"systemctl\", \"Suspend\"]", "suspend"),
        ("[\"sh\", \"-c\", \"sleep 1 && systemctl hibernate\"]", "hibernate"),
        ("[\"systemctl\", \"hybrid-sleep\"]", "hybrid-sleep"),
        ("[\"fake-wm\", \"set-DPM\", \"off\"]", "dpm"),
        ("[\"fake-run\", \"/home/u/dpm-notes/quit\"]", "dpm"),
        ("[\"loginctl\", \"suspend-then-hibernate\"]", "suspend"),
        ("[\"/usr/bin/suspend\"]", "suspend"),
        ("[\"niri\", \"msg\", \"action\", \"power-off-monitors\"]", "power-off-monitors"),
        ("[\"fake-wm\", \"Power-Off-Monitors\"]", "power-off-monitors"),
        ("[\"wlopm\", \"--off\", \"*\"]", "wlopm"),
        ("[\"/usr/bin/WLOPM\", \"--off\", \"DP-1\"]", "wlopm"),
    ] {
        let text = format!("[[power.entry]]\nname = \"N\"\nrun = {run}\n");
        let err = BarConfig::from_text(&text).unwrap_err();
        assert_eq!(
            err,
            format!("power.entry 1: an argument of run contains \"{word}\" (a row never sleeps nor powers the screens)"),
            "{run}"
        );
        assert!(!err.contains("fake") && !err.contains("/home"), "never the command: {err}");
    }
    assert!(BarConfig::from_text("[[power.entry]]\nname = \"Suspend\"\nrun = [\"fake-lock\"]\n").is_ok(), "the name is only a label");
    // Sway's output command is too generic to spot without refusing harmless rows: allowed.
    assert!(BarConfig::from_text("[[power.entry]]\nname = \"N\"\nrun = [\"fake-wm\", \"output\", \"*\", \"power\", \"off\"]\n").is_ok());
}

/// The control center's surface reads the font and the terminals through `alpheus-common`; the
/// daemon reads them through its own parsers. Three texts, both readers, the same answer.
#[test]
fn the_daemon_and_common_read_the_same_font_and_terminals() {
    use crate::launcher::config::LauncherConfig;
    use alpheus_common::config::{font::bar_font, terminals::launcher_terminals};
    let bar_texts = [
        "",
        "[font]\nfamily = \"Some Mono\"\nsize = 11.5\nfallback = []\n",
        "height = 28\n[font]\nsize = 16.0\nfallback = [\"A\", \"B\"]\n",
    ];
    let launcher_texts =
        ["", "terminal = [\"kitty\"]\nterminal_hold = [\"kitty\", \"--hold\"]\n", "terminal = [\"alacritty\", \"-e\"]\nrows = 6\n"];
    for (bar, launcher) in bar_texts.into_iter().zip(launcher_texts) {
        let path = file("parity", bar);
        assert_eq!((BarConfig::from_text(bar).unwrap().font, None), bar_font(&path), "{bar}");
        let lp = TempPath::dir("launcher-parity").below("launcher.toml");
        std::fs::write(&lp, launcher).unwrap();
        let daemon = LauncherConfig::from_text(launcher).unwrap();
        let (common, warning) = launcher_terminals(&lp);
        assert_eq!(warning, None);
        assert_eq!((daemon.terminal, daemon.terminal_hold), (common.terminal, common.terminal_hold), "{launcher}");
    }
}
