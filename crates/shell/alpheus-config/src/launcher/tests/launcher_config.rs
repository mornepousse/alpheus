use crate::launcher::files_config::FilesConfig;
use crate::launcher::launcher_config::{LauncherConfig, SHORTCUTS_MAX, config_path, has_scheme, read_config};
use crate::launcher::prefixes::Prefixes;
use crate::launcher::skin_tone::SkinTone;
use crate::launcher::source_config::{NAME_MAX, SourceConfig};
use crate::tools::tools_config::ToolsConfig;
use crate::wallpaper::WallpaperConfig;
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::argv::{Argv, words};
use alpheus_common::temp_path::TempPath;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The configuration reference's `launcher.toml` block (the one holding the Tools menu's keys)
/// is valid as written: the test reads docs/configuration.md itself, so the example cannot drift.
#[test]
fn the_configuration_references_tools_example_parses() {
    let reference = include_str!("../../../../../../docs/configuration.md");
    let block = reference
        .split("```toml\n")
        .skip(1)
        .map(|b| b.split("```").next().unwrap_or(""))
        .find(|b| b.contains("[[tools.entry]]"))
        .expect("a toml block with [[tools.entry]] in docs/configuration.md");
    let c = LauncherConfig::from_text(block).unwrap();
    assert_eq!(c.prefixes.tools, "/");
    assert_eq!((c.tools.categories.len(), c.tools.entries.len()), (1, 3));
    assert!(c.notes.is_empty(), "{:?}", c.notes);
}

#[test]
fn proc_dir_defaults_to_proc_and_must_be_absolute() {
    assert_eq!(LauncherConfig::default().proc_dir, PathBuf::from("/proc"));
    assert_eq!(LauncherConfig::from_text("").unwrap().proc_dir, PathBuf::from("/proc"));
    assert_eq!(LauncherConfig::from_text("proc_dir = \"/run/test/proc\"\n").unwrap().proc_dir, PathBuf::from("/run/test/proc"));
    let e = LauncherConfig::from_text("proc_dir = \"proc\"\n").unwrap_err();
    assert!(e.contains("proc_dir") && e.contains("absolute"), "{e}");
    assert!(LauncherConfig::from_text("proc_dir = \"\"\n").is_err());
}

#[test]
fn a_default_tools_prefix_that_clashes_is_turned_off_with_a_note() {
    let c = LauncherConfig::from_text("[prefixes]\ncommands = \"/run \"\n").unwrap();
    assert_eq!(c.prefixes.tools, "", "the default `/` clashes with `/run `: the jump is off");
    let about: Vec<_> = c.notes.iter().filter(|n| n.contains("prefixes.tools")).collect();
    assert_eq!(about.len(), 1, "said once: {:?}", c.notes);
    assert!(about[0].contains("prefixes.tools = \"\""), "the note names the way to turn the jump off for good: {about:?}");
    assert_eq!(c.prefixes.commands, "/run ", "the user's own prefix is kept");
    let c = LauncherConfig::from_text("[prefixes]\nwindows = \"/\"\n").unwrap();
    assert_eq!(c.prefixes.tools, "");
}

#[test]
fn an_explicit_tools_prefix_that_clashes_is_still_refused() {
    let e = LauncherConfig::from_text("[prefixes]\ncommands = \"/run \"\ntools = \"/\"\n").unwrap_err();
    assert!(e.contains("ambiguous"), "{e}");
}

/// A launcher.toml in its own temporary dir (keep the TempDir alive while using the path).
fn file(name: &str, content: &str) -> (TempDir, PathBuf) {
    let d = TempDir::new(&format!("launcher-config-{name}"));
    let p = config_path(&d);
    std::fs::write(&p, content).unwrap();
    (d, p)
}

/// toml quotes the offending value in a type error: a `run` written as one string would put
/// a secret in the log.
#[test]
fn a_type_error_never_quotes_the_value() {
    for text in [
        "[[sources]]\nname = \"a\"\nlist = [\"x\"]\nrun = \"secret --token x\"\n",
        "[[tools.entry]]\nname = \"a\"\nrun = \"secret --token x\"\n",
        "[[tools.entry]]\nname = \"a\"\nrun = [\"x\"]\nstate = \"se\\\"cret --token x\"\n",
        "terminal = \"secret --token x\"\n",
    ] {
        let e = LauncherConfig::from_text(text).unwrap_err();
        assert!(!e.contains("secret") && !e.contains("token"), "{text:?}: {e}");
        assert!(e.contains("a command is a list of strings"), "the error kind stays: {e}");
    }
    let (_dir, path) = file("launcher.toml", "[[tools.entry]]\nname = \"a\"\nrun = \"secret --token x\"\n");
    let (_, message) = LauncherConfig::load(&path);
    assert!(!message.unwrap().contains("secret"));
}

#[test]
fn absent_gives_the_spec_defaults_without_message() {
    let (c, w) = LauncherConfig::load(Path::new("/nonexistent/launcher.toml"));
    assert_eq!(w, None);
    assert_eq!(c, LauncherConfig::default());
    assert_eq!(c.terminal.as_slice(), ["foot", "-e"]);
    assert_eq!(c.terminal_hold.as_slice(), ["foot", "--hold", "-e"]);
    assert_eq!((c.rows, c.history), (10, 200));
    assert_eq!((c.prefixes.commands.as_str(), c.prefixes.windows.as_str()), (">", "w "));
    assert_eq!(c.focus.as_slice(), ["alpheus-wm", "focus-window", "{window}"]);
    assert!(c.sources.is_empty(), "no source by default");
}

#[test]
fn settings_are_read() {
    let text = "terminal = [\"foot\"]\nterminal_hold = [\"foot\", \"--hold\"]\nrows = 6\nhistory = 0\nfocus = [\"my-wm\", \"focus\", \"--window={window}\"]\n[prefixes]\ncommands = \"!\"\nwindows = \"win:\"\n";
    let (_dir, p) = file("ok", text);
    let (c, w) = LauncherConfig::load(&p);
    assert_eq!(w, None);
    let expected = LauncherConfig {
        terminal: Argv::fixed(&["foot"]),
        terminal_hold: Argv::fixed(&["foot", "--hold"]),
        copy: Some(Argv::fixed(&["wl-copy"])),
        search: "https://duckduckgo.com/?q={query}".into(),
        search_shortcuts: BTreeMap::new(),
        open: Some(Argv::fixed(&["xdg-open"])),
        rows: 6,
        proc_dir: PathBuf::from("/proc"),
        history: 0,
        prefixes: Prefixes { commands: "!".into(), windows: "win:".into(), tools: "/".into(), files: "~".into() },
        files: FilesConfig::default(),
        focus: Argv::fixed(&["my-wm", "focus", "--window={window}"]),
        type_argv: None,
        skin_tone: SkinTone::None,
        sources: vec![],
        tools: ToolsConfig::default(),
        wallpaper: WallpaperConfig::default(),
        notes: vec![],
        ignored: None,
    };
    assert_eq!(c, expected);
}

#[test]
fn a_partial_file_keeps_the_other_defaults() {
    let c = LauncherConfig::from_text("rows = 5\n[prefixes]\ncommands = \"$\"\n").unwrap();
    assert_eq!((c.rows, c.history, c.prefixes.commands.as_str(), c.prefixes.windows.as_str()), (5, 200, "$", "w "));
    assert_eq!((c.terminal, c.focus), (LauncherConfig::default().terminal, LauncherConfig::default().focus));
    assert_eq!(c.terminal_hold, LauncherConfig::default().terminal_hold);
    assert_eq!(LauncherConfig::from_text("").unwrap(), LauncherConfig::default());
}

#[test]
fn each_rule_refuses_with_its_reason() {
    for (text, needle) in [
        ("terminal = []", "a command is empty"),
        ("terminal = [\" \", \"-e\"]", "a command's program is blank"),
        ("terminal_hold = []", "a command is empty"),
        ("terminal_hold = [\" \", \"-e\"]", "a command's program is blank"),
        ("focus = []", "a command is empty"),
        ("focus = [\"alpheus-wm\", \"focus-window\"]", "{window}"),
        ("focus = [\"{window}\"]", "focus[0]"),
        ("rows = 2", "rows 2 out of range"),
        ("rows = 31", "rows 31 out of range"),
        ("rows = -1", "expected u16"),
        ("history = 1001", "history 1001 out of range"),
        ("[prefixes]\ncommands = \"\"", "prefixes.commands empty"),
        ("[prefixes]\nwindows = \" w\"", "prefixes.windows starts with a space"),
        ("[prefixes]\ncommands = \"w \"", "both"),
        ("[prefixes]\nwindows = \">\"", "both"),
        // One a prefix of the other: "w x" would open both modes, so it is refused too.
        ("[prefixes]\ncommands = \"w\"", "both"),
        ("[prefixes]\nwindows = \">>\"", "both"),
    ] {
        let e = LauncherConfig::from_text(text).unwrap_err();
        assert!(e.contains(needle), "{text:?}: {e}");
    }
}

#[test]
fn the_limits_themselves_are_accepted() {
    for text in ["rows = 3", "rows = 30", "history = 0", "history = 1000", "[prefixes]\ncommands = \"w>\"\nwindows = \"w \""] {
        assert!(LauncherConfig::from_text(text).is_ok(), "{text}");
    }
}

#[test]
fn unknown_keys_are_refused() {
    for text in ["prefix = \">\"", "[prefixes]\ncalc = \"=\"", "[launcher]\nrows = 4"] {
        let e = LauncherConfig::from_text(text).unwrap_err();
        assert!(e.contains("unknown field"), "{text:?}: {e}");
    }
}

#[test]
fn invalid_or_unreadable_gives_defaults_and_one_message() {
    let (_bad, p) = file("bad", "rows = \"ten\"");
    let (c, w) = LauncherConfig::load(&p);
    assert_eq!(c, LauncherConfig::default());
    let w = w.unwrap();
    assert!(w.starts_with("launcher.toml invalid") && w.contains("u16"), "{w}");
    let d = TempDir::new("launcher-config-dir");
    std::fs::create_dir_all(config_path(&d)).unwrap(); // a directory where the file should be
    let (c, w) = LauncherConfig::load(&config_path(&d));
    assert_eq!(c, LauncherConfig::default());
    let w = w.unwrap();
    assert!(w.starts_with("launcher.toml unreadable"), "{w}");
}

/// A `[[sources]]` table, `list` of a menu script, `run` given as TOML.
fn source(name: &str, run: &str) -> String {
    format!("[[sources]]\nname = {name:?}\nlist = [\"my-menu\", \"--list\"]\nrun = {run}\n")
}

#[test]
fn sources_are_read_in_order() {
    let text =
        format!("{}{}", source("Outils", r#"["my-menu", "{line}"]"#), source("Réseau", r#"["net-menu", "--run", "{line}", "--quiet"]"#));
    let c = LauncherConfig::from_text(&text).unwrap();
    assert_eq!(
        c.sources,
        [
            SourceConfig { name: "Outils".into(), list: Argv::fixed(&["my-menu", "--list"]), run: Argv::fixed(&["my-menu", "{line}"]) },
            SourceConfig {
                name: "Réseau".into(),
                list: Argv::fixed(&["my-menu", "--list"]),
                run: Argv::fixed(&["net-menu", "--run", "{line}", "--quiet"])
            },
        ]
    );
    assert_eq!((c.rows, c.history), (10, 200), "the other keys keep their defaults");
}

#[test]
fn each_source_rule_refuses_with_its_reason() {
    let nine: String = (0..9).map(|i| source(&format!("s{i}"), r#"["x", "{line}"]"#)).collect();
    let cases = [
        (source("Outils", r#"["my-menu"]"#), "exactly once, as a whole argument"),
        (source("Outils", r#"["my-menu", "--line={line}"]"#), "exactly once, as a whole argument"),
        (source("Outils", r#"["my-menu", "{line}", "--line={line}"]"#), "exactly once, as a whole argument"),
        (source("Outils", r#"["my-menu", "{line}", "{line}"]"#), "exactly once, as a whole argument"),
        (source("Outils", r#"["{line}"]"#), "run[0] (the program)"),
        (source("Outils", r#"[]"#), "a command is empty"),
        (source("Outils", r#"[" ", "{line}"]"#), "a command's program is blank"),
        (source("", r#"["x", "{line}"]"#), "sources[0].name must be 1 to 32 characters"),
        (source("   ", r#"["x", "{line}"]"#), "must not be blank"),
        // Either would make every history key of the source invalid: frecency silently off.
        (source("Out\tils", r#"["x", "{line}"]"#), "sources[0].name must not hold a control character or U+FFFD"),
        (source("Out\nils", r#"["x", "{line}"]"#), "must not hold a control character"),
        (source("Out\u{FFFD}ils", r#"["x", "{line}"]"#), "must not hold a control character or U+FFFD"),
        (source(&"n".repeat(33), r#"["x", "{line}"]"#), "1 to 32 characters"),
        (
            format!("{}{}", source("Outils", r#"["x", "{line}"]"#), source("Outils", r#"["y", "{line}"]"#)),
            "sources[1].name \"Outils\" is used twice",
        ),
        (nine, "sources: 9 configured, at most 8"),
        ("[[sources]]\nname = \"Outils\"\nlist = []\nrun = [\"x\", \"{line}\"]\n".to_string(), "a command is empty"),
        ("[[sources]]\nname = \"Outils\"\nrun = [\"x\", \"{line}\"]\n".to_string(), "missing field `list`"),
        (format!("{}icon = \"x\"\n", source("Outils", r#"["x", "{line}"]"#)), "unknown field `icon`"),
    ];
    for (text, needle) in cases {
        let e = LauncherConfig::from_text(&text).unwrap_err();
        assert!(e.contains(needle), "{text:?}: {e}");
    }
}

#[test]
fn the_source_limits_themselves_are_accepted() {
    let eight: String = (0..8).map(|i| source(&format!("s{i}"), r#"["x", "{line}"]"#)).collect();
    assert_eq!(LauncherConfig::from_text(&eight).unwrap().sources.len(), 8);
    let long = "é".repeat(NAME_MAX); // 32 characters, 64 bytes: the rule counts characters
    assert!(LauncherConfig::from_text(&source(&long, r#"["x", "{line}"]"#)).is_ok());
    assert!(LauncherConfig::from_text(&source("a", r#"["x", "--", "{line}", "--then"]"#)).is_ok(), "{{line}} anywhere after the program");
}

#[test]
fn config_path_is_launcher_toml() {
    assert_eq!(config_path(Path::new("/c/alpheus")), Path::new("/c/alpheus/launcher.toml"));
}

#[test]
fn copy_defaults_to_wl_copy_and_accepts_empty() {
    assert_eq!(words(LauncherConfig::default().copy.as_ref()), ["wl-copy"]);
    assert_eq!(words(LauncherConfig::from_text("").unwrap().copy.as_ref()), ["wl-copy"]);
    assert!(LauncherConfig::from_text("copy = []").unwrap().copy.is_none());
    assert_eq!(words(LauncherConfig::from_text("copy = [\"xclip\", \"-sel\", \"c\"]").unwrap().copy.as_ref()), ["xclip", "-sel", "c"]);
    for text in ["copy = [\"\"]", "copy = [\" \", \"x\"]"] {
        let e = LauncherConfig::from_text(text).unwrap_err();
        assert!(e.contains("a command's program is blank"), "{text}: {e}");
    }
}

#[test]
fn a_scheme_is_a_letter_then_letters_digits_plus_minus_dot() {
    for yes in ["http://x", "a://", "a+b-c.d1://x"] {
        assert!(has_scheme(yes), "{yes}");
    }
    for no in ["", "http", "http:/x", "://x", "1a://x", "a b://x", "a_b://x", "/x://y"] {
        assert!(!has_scheme(no), "{no}");
    }
}

#[test]
fn search_and_open_defaults_and_validation() {
    let d = LauncherConfig::default();
    assert_eq!((d.search.as_str(), words(d.open.as_ref())), ("https://duckduckgo.com/?q={query}", ["xdg-open".to_string()].as_slice()));
    assert!(d.search_enabled());
    assert!(!LauncherConfig::from_text("search = \"\"").unwrap().search_enabled());
    assert!(!LauncherConfig::from_text("open = []").unwrap().search_enabled());
    let c = LauncherConfig::from_text("search = \"https://x/?q={query}&a={query}\"\nopen = [\"firefox\", \"--new-tab\"]").unwrap();
    assert_eq!(
        (c.search.as_str(), words(c.open.as_ref())),
        ("https://x/?q={query}&a={query}", ["firefox".to_string(), "--new-tab".to_string()].as_slice())
    );
    let e = LauncherConfig::from_text("search = \"https://x/\"").unwrap_err();
    assert!(e.contains("{query}"), "{e}");
    // A template that is not a URL would hand the typed text to `open` as an option or a path.
    for text in
        ["-x={query}", "{query}", "//x/?q={query}", "x/?q={query}", "1http://x/{query}", "ht tp://x/{query}", "://x/{query}", "{query}://x"]
    {
        let e = LauncherConfig::from_text(&format!("search = {text:?}")).unwrap_err();
        assert!(e.contains("search") && e.contains("://"), "{text}: {e}");
    }
    for text in ["http://x/{query}", "a+b-c.d1://x/{query}", "HTTPS://x/?q={query}"] {
        assert!(LauncherConfig::from_text(&format!("search = {text:?}")).is_ok(), "{text}");
    }
    for text in ["open = [\"\"]", "open = [\" \", \"x\"]"] {
        let e = LauncherConfig::from_text(text).unwrap_err();
        assert!(e.contains("a command's program is blank"), "{text}: {e}");
    }
}

#[test]
fn search_shortcuts_defaults_and_validation() {
    assert!(LauncherConfig::default().search_shortcuts.is_empty());

    let c = LauncherConfig::from_text(
        "[search_shortcuts]\ndocs = \"https://docs.example.org/?q={query}\"\npkg_1-a = \"https://pkg.example.org/s/{query}\"\n",
    )
    .unwrap();
    assert_eq!(c.search_shortcuts.len(), 2);
    assert_eq!(c.search_shortcuts.get("docs").map(String::as_str), Some("https://docs.example.org/?q={query}"));
    assert!(c.search_enabled());

    // Shortcuts alone still enable `?` when `open` is set; `open = []` disables it.
    let only = LauncherConfig::from_text("search = \"\"\n[search_shortcuts]\ndocs = \"https://docs.example.org/?q={query}\"\n").unwrap();
    assert!(only.search_enabled());
    let closed =
        LauncherConfig::from_text("search = \"\"\nopen = []\n[search_shortcuts]\ndocs = \"https://docs.example.org/?q={query}\"\n")
            .unwrap();
    assert!(!closed.search_enabled());

    for bad_key in ["\"\"", "DOCS", "\"a b\"", "\"a/b\"", &"k".repeat(25)] {
        let text = format!("[search_shortcuts]\n{bad_key} = \"https://example.org/?q={{query}}\"\n");
        let e = LauncherConfig::from_text(&text).unwrap_err();
        assert!(e.contains("search_shortcuts key"), "{bad_key}: {e}");
    }
    for (url, needle) in [("", "{query}"), ("https://example.org/", "{query}"), ("example.org/?q={query}", "://"), ("-flag={query}", "://")]
    {
        let text = format!("[search_shortcuts]\ndocs = {url:?}\n");
        let e = LauncherConfig::from_text(&text).unwrap_err();
        assert!(e.contains("search_shortcuts.docs") && e.contains(needle), "{url}: {e}");
    }

    let mut too_many = String::from("[search_shortcuts]\n");
    for i in 0..=SHORTCUTS_MAX {
        let _ = writeln!(too_many, "k{i} = \"https://example.org/{i}?q={{query}}\"");
    }
    let e = LauncherConfig::from_text(&too_many).unwrap_err();
    assert!(e.contains("at most 64"), "{e}");
}

#[test]
fn type_defaults_to_nothing_and_takes_an_argv() {
    assert!(LauncherConfig::default().type_argv.is_none());
    assert!(LauncherConfig::from_text("").unwrap().type_argv.is_none());
    assert_eq!(words(LauncherConfig::from_text("type = [\"wtype\", \"-\"]").unwrap().type_argv.as_ref()), ["wtype", "-"]);
    let e = LauncherConfig::from_text("type = [\"\"]").unwrap_err();
    assert_eq!(e, "a command's program is blank, line 1");
}

#[test]
fn skin_tone_reads_each_value() {
    assert_eq!(LauncherConfig::default().skin_tone, SkinTone::None);
    let all = [
        ("none", SkinTone::None, None),
        ("light", SkinTone::Light, Some('\u{1F3FB}')),
        ("medium-light", SkinTone::MediumLight, Some('\u{1F3FC}')),
        ("medium", SkinTone::Medium, Some('\u{1F3FD}')),
        ("medium-dark", SkinTone::MediumDark, Some('\u{1F3FE}')),
        ("dark", SkinTone::Dark, Some('\u{1F3FF}')),
    ];
    for (word, tone, modifier) in all {
        let c = LauncherConfig::from_text(&format!("skin_tone = \"{word}\"")).unwrap();
        assert_eq!((c.skin_tone, c.skin_tone.modifier()), (tone, modifier), "{word}");
    }
    let e = LauncherConfig::from_text("skin_tone = \"tan\"").unwrap_err();
    assert!(e.contains("skin_tone"), "{e}");
    assert!(!e.contains("tan"), "the bad value is not echoed: {e}");
}

/// `alpheus` reads the terminals through `alpheus-common`; the daemon reads them through its own
/// parser. Three texts, both readers, the same answer.
#[test]
fn the_daemon_and_common_read_the_same_terminals() {
    use crate::launcher::launcher_config::LauncherConfig;
    use alpheus_ipc::config::terminals::launcher_terminals;
    let launcher_texts =
        ["", "terminal = [\"kitty\"]\nterminal_hold = [\"kitty\", \"--hold\"]\n", "terminal = [\"alacritty\", \"-e\"]\nrows = 6\n"];
    for launcher in launcher_texts {
        let lp = TempPath::dir("launcher-parity").below("launcher.toml");
        std::fs::write(&lp, launcher).unwrap();
        let daemon = LauncherConfig::from_text(launcher).unwrap();
        let (common, warning) = launcher_terminals(&lp);
        assert_eq!(warning, None);
        assert_eq!(
            (daemon.terminal.as_slice(), daemon.terminal_hold.as_slice()),
            (common.terminal.as_slice(), common.terminal_hold.as_slice()),
            "{launcher}"
        );
    }
}

#[test]
fn launcher_toml_invalid_gives_defaults_and_one_log_line_per_open() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-config-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut lines = Vec::new();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |m| lines.push(m.to_string())), LauncherConfig::default());
    assert!(lines.is_empty(), "absent: defaults, no message");
    std::fs::write(dir.join("launcher.toml"), "rows = \"many\"\n").unwrap();
    for _ in 0..2 {
        let mut config = read_config(&dir, &toml::Table::new(), &mut |m| lines.push(m.to_string()));
        assert!(config.ignored.take().is_some(), "said on the help line too");
        assert_eq!(config, LauncherConfig::default());
    }
    assert_eq!(lines.len(), 2, "one line per open, read again each time: {lines:?}");
    assert!(lines.iter().all(|l| l.contains("launcher.toml")), "{lines:?}");
    std::fs::write(dir.join("launcher.toml"), "rows = 5\n").unwrap();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).rows, 5, "changes apply at the next open");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An invalid launcher.toml is also said on screen (`LauncherConfig::ignored`, the help line): the
/// file, that it is ignored, and the error with its line, without the list of every valid key.
#[test]
fn read_config_says_an_ignored_file() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-ignored-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).ignored, None, "absent");
    std::fs::write(dir.join("launcher.toml"), "rows = 5\n").unwrap();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).ignored, None, "valid");
    std::fs::write(dir.join("launcher.toml"), "\nrowz = 3\n").unwrap();
    let said = read_config(&dir, &toml::Table::new(), &mut |_| {}).ignored.expect("invalid");
    assert!(
        said.starts_with("launcher.toml ignored: unknown field `rowz`") && said.ends_with(", line 2") && !said.contains("expected"),
        "{said}"
    );
    // With values saved from the control center over the file, the file's error is still said.
    let over = read_config(&dir, &saved("rows = 4"), &mut |_| {}).ignored;
    assert_eq!(over.as_deref(), Some(said.as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_config_logs_the_notes() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-notes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = (0..17).fold(String::new(), |mut out, i| {
        let _ = write!(out, "[[tools.category]]\nname = \"c{i}\"\n");
        out
    });
    std::fs::write(dir.join("launcher.toml"), text).unwrap();
    for _ in 0..2 {
        let mut lines = Vec::new();
        let config = read_config(&dir, &toml::Table::new(), &mut |m| lines.push(m.to_string()));
        assert_eq!(config.tools.categories.len(), 16);
        assert_eq!(lines, ["tools: 17 categories in launcher.toml, the first 16 kept"], "once per open, counts only");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn saved(text: &str) -> toml::Table {
    text.parse().unwrap()
}

/// A launcher key set from the control center applies at the next open, over launcher.toml.
#[test]
fn saved_launcher_values_apply_at_the_next_open() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("launcher.toml"), "rows = 8\nhistory = 50\n").unwrap();
    let on_top = saved("rows = 12\n[wallpaper]\nremember = true\n");
    let c = read_config(&dir, &on_top, &mut |_| {});
    assert_eq!((c.rows, c.history, c.wallpaper.remember), (12, 50, true), "saved over the file over the default, key by key");
    std::fs::write(dir.join("launcher.toml"), "rows = 9\n").unwrap();
    assert_eq!(read_config(&dir, &on_top, &mut |_| {}).rows, 12, "a later hand edit does not unmask it");
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).rows, 9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A saved value that no longer passes is dropped for that open, alone, and named by its key.
#[test]
fn a_saved_launcher_value_that_no_longer_passes_is_dropped_for_that_open_and_reported_stale() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("launcher.toml"), "rows = 8\n").unwrap();
    let mut lines = Vec::new();
    let c = read_config(&dir, &saved("rows = 99\nhistory = 20\n"), &mut |m| lines.push(m.to_string()));
    assert_eq!((c.rows, c.history), (8, 20), "the bad one is dropped alone");
    assert_eq!(lines, ["settings: a saved setting was not applied: launcher.rows"], "a key name, never a value");
    let _ = std::fs::remove_dir_all(&dir);
}
