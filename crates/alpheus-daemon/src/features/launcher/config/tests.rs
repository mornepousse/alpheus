use super::*;
use crate::features::launcher::testing::TempDir;
use alpheus_common::temp_path::TempPath;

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
        assert!(e.contains("invalid type"), "the error kind stays: {e}");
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
    assert_eq!(c.terminal, ["foot", "-e"]);
    assert_eq!(c.terminal_hold, ["foot", "--hold", "-e"]);
    assert_eq!((c.rows, c.history), (10, 200));
    assert_eq!((c.prefixes.commands.as_str(), c.prefixes.windows.as_str()), (">", "w "));
    assert_eq!(c.focus, ["alpheus-wm", "focus-window", "{window}"]);
    assert!(c.sources.is_empty(), "no source by default");
}

#[test]
fn settings_are_read() {
    let text = "terminal = [\"foot\"]\nterminal_hold = [\"foot\", \"--hold\"]\nrows = 6\nhistory = 0\nfocus = [\"my-wm\", \"focus\", \"--window={window}\"]\n[prefixes]\ncommands = \"!\"\nwindows = \"win:\"\n";
    let (_dir, p) = file("ok", text);
    let (c, w) = LauncherConfig::load(&p);
    assert_eq!(w, None);
    let expected = LauncherConfig {
        terminal: vec!["foot".into()],
        terminal_hold: vec!["foot".into(), "--hold".into()],
        copy: vec!["wl-copy".into()],
        search: "https://duckduckgo.com/?q={query}".into(),
        open: vec!["xdg-open".into()],
        rows: 6,
        proc_dir: PathBuf::from("/proc"),
        history: 0,
        prefixes: Prefixes { commands: "!".into(), windows: "win:".into(), tools: "/".into(), files: "~".into() },
        files: FilesConfig::default(),
        focus: vec!["my-wm".into(), "focus".into(), "--window={window}".into()],
        type_argv: vec![],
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
        ("terminal = []", "terminal empty"),
        ("terminal = [\" \", \"-e\"]", "terminal empty"),
        ("terminal_hold = []", "terminal_hold empty"),
        ("terminal_hold = [\" \", \"-e\"]", "terminal_hold empty"),
        ("focus = []", "focus empty"),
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
    let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        c.sources,
        [
            SourceConfig { name: "Outils".into(), list: v(&["my-menu", "--list"]), run: v(&["my-menu", "{line}"]) },
            SourceConfig { name: "Réseau".into(), list: v(&["my-menu", "--list"]), run: v(&["net-menu", "--run", "{line}", "--quiet"]) },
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
        (source("Outils", r#"[]"#), "sources[0].run empty"),
        (source("Outils", r#"[" ", "{line}"]"#), "sources[0].run empty"),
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
        ("[[sources]]\nname = \"Outils\"\nlist = []\nrun = [\"x\", \"{line}\"]\n".to_string(), "sources[0].list empty"),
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
    assert_eq!(LauncherConfig::default().copy, ["wl-copy"]);
    assert_eq!(LauncherConfig::from_text("").unwrap().copy, ["wl-copy"]);
    assert!(LauncherConfig::from_text("copy = []").unwrap().copy.is_empty());
    assert_eq!(LauncherConfig::from_text("copy = [\"xclip\", \"-sel\", \"c\"]").unwrap().copy, ["xclip", "-sel", "c"]);
    for text in ["copy = [\"\"]", "copy = [\" \", \"x\"]"] {
        let e = LauncherConfig::from_text(text).unwrap_err();
        assert!(e.contains("copy"), "{text}: {e}");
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
    assert_eq!((d.search.as_str(), d.open.as_slice()), ("https://duckduckgo.com/?q={query}", ["xdg-open".to_string()].as_slice()));
    assert!(d.search_enabled());
    assert!(!LauncherConfig::from_text("search = \"\"").unwrap().search_enabled());
    assert!(!LauncherConfig::from_text("open = []").unwrap().search_enabled());
    let c = LauncherConfig::from_text("search = \"https://x/?q={query}&a={query}\"\nopen = [\"firefox\", \"--new-tab\"]").unwrap();
    assert_eq!(
        (c.search.as_str(), c.open.as_slice()),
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
        assert!(e.contains("open"), "{text}: {e}");
    }
}

#[test]
fn type_defaults_to_nothing_and_takes_an_argv() {
    assert!(LauncherConfig::default().type_argv.is_empty());
    assert!(LauncherConfig::from_text("").unwrap().type_argv.is_empty());
    assert_eq!(LauncherConfig::from_text("type = [\"wtype\", \"-\"]").unwrap().type_argv, ["wtype", "-"]);
    let e = LauncherConfig::from_text("type = [\"\"]").unwrap_err();
    assert_eq!(e, "type: empty program (expected: [\"program\", \"argument\", …], or [] to type nothing)");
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
    use crate::features::launcher::config::LauncherConfig;
    use alpheus_common::config::terminals::launcher_terminals;
    let launcher_texts =
        ["", "terminal = [\"kitty\"]\nterminal_hold = [\"kitty\", \"--hold\"]\n", "terminal = [\"alacritty\", \"-e\"]\nrows = 6\n"];
    for launcher in launcher_texts {
        let lp = TempPath::dir("launcher-parity").below("launcher.toml");
        std::fs::write(&lp, launcher).unwrap();
        let daemon = LauncherConfig::from_text(launcher).unwrap();
        let (common, warning) = launcher_terminals(&lp);
        assert_eq!(warning, None);
        assert_eq!((daemon.terminal, daemon.terminal_hold), (common.terminal, common.terminal_hold), "{launcher}");
    }
}
