use crate::launcher::launcher_config::LauncherConfig;
use crate::tools::category_config::CategoryConfig;
use crate::tools::entry_config::EntryConfig;
use crate::tools::limits::{BUILTIN_CATEGORIES, CHOICE_MAX, TOOL_NAME_MAX};
use crate::tools::tools_config::ToolsConfig;
use crate::tools::validate::{bounded, validate};
use alpheus_common::exec::argv::{Argv, words};
use std::fmt::Write as _;

fn parse(text: &str) -> Result<LauncherConfig, String> {
    LauncherConfig::from_text(text)
}

/// A `[[tools.entry]]` named "Zeta" running `x`, plus `body` (more keys of the same table).
fn entry(body: &str) -> String {
    format!("[[tools.entry]]\nname = \"Zeta\"\nrun = [\"x\"]\n{body}")
}

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// An entry with nothing but what a `[[tools.entry]]` must have.
fn blank_entry() -> EntryConfig {
    EntryConfig {
        name: String::new(),
        category: None,
        icon: None,
        order: None,
        run: Argv::fixed(&["x"]),
        terminal: false,
        hold: false,
        confirm: false,
        state: None,
        choices: Vec::new(),
        choices_cmd: None,
        ask: None,
        key: None,
        description: None,
        position: 0,
    }
}

#[test]
fn the_usb_reset_command_is_configurable_and_empty_hides_it() {
    let d = ToolsConfig::default();
    assert_eq!(words(d.builtin.usb_reset.as_ref()), v(&["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"]));
    let mine = parse("[tools.builtin]\nusb_reset = [\"my-reset\", \"--now\"]\n").unwrap().tools;
    assert_eq!(words(mine.builtin.usb_reset.as_ref()), v(&["my-reset", "--now"]));
    assert!(parse("[tools.builtin]\nusb_reset = []\n").unwrap().tools.builtin.usb_reset.is_none(), "[] is valid: it hides the entry");
    let e = parse("[tools.builtin]\nusb_reset = [\" \"]\n").unwrap_err();
    assert!(e.contains("a command's program is blank"), "{e}");
    assert!(parse("[tools.builtin]\nnope = 1\n").is_err(), "an unknown key is refused");
}

#[test]
fn defaults_are_builtins_on_and_nothing_else() {
    let d = ToolsConfig::default();
    assert!(d.builtins);
    assert!(d.hide.is_empty() && d.root.is_empty() && d.reload.is_none());
    assert!(d.categories.is_empty() && d.entries.is_empty());
    let c = parse("").unwrap();
    assert_eq!(c.tools, d);
    assert!(c.notes.is_empty());
    assert_eq!(parse("[tools]\n").unwrap().tools, d, "an empty [tools] is the default");
    assert_eq!(parse("[tools]\n").unwrap(), parse("").unwrap());
}

#[test]
fn a_full_entry_parses() {
    let text = r#"
[tools]
builtins = false
hide = ["tab.power", "nope"]
root = ["keep_awake"]
reload = ["my-ctl", "reload-bar"]

[[tools.category]]
name = "Nix"
icon = "󰏖"
order = 40

[[tools.entry]]
name = "Update"
category = "Nix"
icon = "󰚰"
order = 7
run = ["atya", "update"]
terminal = false
hold = true
confirm = true

[[tools.entry]]
name = "Profile"
category = "Nix"
run = ["pp", "{choice}"]
choices = ["a b", "c"]

[[tools.entry]]
name = "Kill"
run = ["kill-it", "{choice}"]
choices_cmd = ["ps-list"]

[[tools.entry]]
name = "Game"
run = ["game"]
terminal = true
state = ["is-game"]
"#;
    let t = parse(text).unwrap().tools;
    assert!(!t.builtins);
    assert_eq!(
        (t.hide, t.root, words(t.reload.as_ref()).to_vec()),
        (v(&["tab.power", "nope"]), v(&["keep_awake"]), v(&["my-ctl", "reload-bar"]))
    );
    assert_eq!(t.categories, [CategoryConfig { name: "Nix".into(), icon: Some("󰏖".into()), order: Some(40) }]);
    let e = &t.entries;
    assert_eq!(e.len(), 4);
    assert_eq!(
        e[0],
        EntryConfig {
            name: "Update".into(),
            category: Some("Nix".into()),
            icon: Some("󰚰".into()),
            order: Some(7),
            run: Argv::fixed(&["atya", "update"]),
            hold: true,
            confirm: true,
            position: 1,
            ..blank_entry()
        }
    );
    assert_eq!((e[1].choices.clone(), e[1].run.as_slice().to_vec()), (v(&["a b", "c"]), v(&["pp", "{choice}"])));
    assert_eq!(words(e[2].choices_cmd.as_ref()), v(&["ps-list"]));
    assert!(e[3].terminal && e[3].category.is_none());
    assert_eq!(words(e[3].state.as_ref()), v(&["is-game"]));
}

#[test]
fn positions_are_one_based_in_file_order() {
    let text: String = (0..5).fold(String::new(), |mut out, i| {
        let _ = write!(out, "[[tools.entry]]\nname = \"e{i}\"\nrun = [\"x\"]\n");
        out
    });
    let t = parse(&text).unwrap().tools;
    assert_eq!(t.entries.iter().map(|e| e.position).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
}

#[test]
fn invalid_rules_make_the_file_invalid() {
    let cat = |name: &str| format!("[[tools.category]]\nname = {name:?}\n");
    let cases: Vec<(String, &str, &str)> = vec![
        // (text, the position named in the message, the rule's words)
        ("[[tools.entry]]\nname = \"\"\nrun = [\"x\"]\n".into(), "tools.entry 1", "name must be 1 to 48 characters"),
        (
            format!("[[tools.entry]]\nname = \"Zeta{}\"\nrun = [\"x\"]\n", "z".repeat(45)),
            "tools.entry 1",
            "name must be 1 to 48 characters",
        ),
        ("[[tools.entry]]\nname = \"  \"\nrun = [\"x\"]\n".into(), "tools.entry 1", "name must not be blank"),
        (format!("{}{}", entry(""), entry("")), "tools.entry 2", "used twice"),
        ("[[tools.entry]]\nname = \"Zeta\\t\"\nrun = [\"x\"]\n".into(), "tools.entry 1", "control character or U+FFFD"),
        ("[[tools.entry]]\nname = \"Zeta\\uFFFD\"\nrun = [\"x\"]\n".into(), "tools.entry 1", "control character or U+FFFD"),
        (entry("category = \"Nowhere\"\n"), "tools.entry 1", "category names no category"),
        (entry("terminal = true\nhold = true\n"), "tools.entry 1", "terminal and hold"),
        (
            entry("choices = [\"a\"]\nchoices_cmd = [\"l\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "choices and choices_cmd",
        ),
        (
            entry("state = [\"s\"]\nchoices = [\"a\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "state with choices",
        ),
        (
            entry("state = [\"s\"]\nchoices_cmd = [\"l\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "state with choices",
        ),
        (entry("choices = [\"a\"]\n"), "tools.entry 1", "exactly once, as a whole argument"),
        (entry("choices_cmd = [\"l\"]\n"), "tools.entry 1", "exactly once, as a whole argument"),
        (
            entry("choices = [\"a\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\", \"{choice}\"]"),
            "tools.entry 1",
            "exactly once, as a whole argument",
        ),
        (
            entry("choices = [\"a\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"x{choice}\"]"),
            "tools.entry 1",
            "exactly once, as a whole argument",
        ),
        (
            entry("choices = [\"a\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\", \"--n={choice}\"]"),
            "tools.entry 1",
            "exactly once, as a whole argument",
        ),
        (entry("choices = [\"a\"]\n").replace("run = [\"x\"]", "run = [\"{choice}\"]"), "tools.entry 1", "run's program"),
        (entry("").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"), "tools.entry 1", "no choices"),
        (entry("").replace("run = [\"x\"]", "run = [\"x\", \"a{choice}\"]"), "tools.entry 1", "no choices"),
        (entry("icon = \"ab\"\n"), "tools.entry 1", "icon must be one character"),
        (entry("icon = \"\"\n"), "tools.entry 1", "icon must be one character"),
        (entry("order = 1001\n"), "tools.entry 1", "order 1001 past 1000"),
        (
            entry("choices = [\"\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "choice 1 must be 1 to 64 characters",
        ),
        (
            entry(&format!("choices = [\"a\", \"{}\"]\n", "c".repeat(65))).replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "choice 2 must be 1 to 64 characters",
        ),
        (
            entry("choices = [\"a\\u0007\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "control character or U+FFFD",
        ),
        // `ask` and `{text}` go together, `{text}` whole and once, as `{choice}` is.
        (entry("ask = \"Target\"\n"), "tools.entry 1", "ask needs run to hold \"{text}\" exactly once"),
        (entry("").replace("run = [\"x\"]", "run = [\"x\", \"{text}\"]"), "tools.entry 1", "no ask"),
        (entry("").replace("run = [\"x\"]", "run = [\"x\", \"a{text}\"]"), "tools.entry 1", "no ask"),
        (entry("ask = \"T\"\n").replace("run = [\"x\"]", "run = [\"x\", \"a{text}\"]"), "tools.entry 1", "exactly once, as a whole"),
        (
            entry("ask = \"T\"\n").replace("run = [\"x\"]", "run = [\"x\", \"{text}\", \"{text}\"]"),
            "tools.entry 1",
            "exactly once, as a whole",
        ),
        (entry("ask = \"T\"\n").replace("run = [\"x\"]", "run = [\"{text}\"]"), "tools.entry 1", "run's program"),
        (entry("ask = \"T\"\nconfirm = true\n").replace("run = [\"x\"]", "run = [\"x\", \"{text}\"]"), "tools.entry 1", "ask and confirm"),
        (entry("ask = \" \"\n").replace("run = [\"x\"]", "run = [\"x\", \"{text}\"]"), "tools.entry 1", "ask must not be blank"),
        (entry("ask = \"\"\n").replace("run = [\"x\"]", "run = [\"x\", \"{text}\"]"), "tools.entry 1", "ask must be 1 to 48 characters"),
        // Only `run` may hold `{text}`: a read runs before anything is typed.
        (entry("state = [\"x\", \"{text}\"]\n"), "tools.entry 1", "state must not hold \"{text}\""),
        (entry("state = [\"x\", \"a{text}\"]\n"), "tools.entry 1", "state must not hold \"{text}\""),
        (
            entry("choices_cmd = [\"x\", \"{text}\"]\n").replace("run = [\"x\"]", "run = [\"x\", \"{choice}\"]"),
            "tools.entry 1",
            "choices_cmd must not hold \"{text}\"",
        ),
        (cat(""), "tools.category 1", "name must be 1 to 48 characters"),
        (cat("Ze/ta"), "tools.category 1", "name must not hold \"/\""),
        ("[[tools.entry]]\nname = \"Ze/ta\"\nrun = [\"x\"]\n".into(), "tools.entry 1", "name must not hold \"/\""),
        (cat("Zeta\t"), "tools.category 1", "control character or U+FFFD"),
        (format!("{}{}", cat("Zeta"), cat("Zeta")), "tools.category 2", "used twice"),
        ("[[tools.category]]\nname = \"Zeta\"\nicon = \"ab\"\n".into(), "tools.category 1", "icon must be one character"),
        ("[[tools.category]]\nname = \"Zeta\"\norder = 1001\n".into(), "tools.category 1", "order 1001 past 1000"),
    ];
    for (text, at, rule) in cases {
        let e = parse(&text).unwrap_err();
        assert!(e.contains(at) && e.contains(rule), "{text:?}: {e}");
        assert!(!e.contains("Zeta"), "the message must not name the entry or category: {e}");
    }
    for (text, needle) in [
        ("[tools]\nbuiltinz = true\n", "unknown field"),
        ("[[tools.entry]]\nname = \"Zeta\"\nrun = [\"x\"]\nicons = \"a\"\n", "unknown field"),
        ("[[tools.category]]\nname = \"Zeta\"\nrun = [\"x\"]\n", "unknown field"),
    ] {
        let e = parse(text).unwrap_err();
        assert!(e.contains(needle), "{text:?}: {e}");
    }
}

#[test]
fn an_entry_may_name_a_builtin_category() {
    let c = parse(&entry("category = \"Session\"\n")).unwrap();
    assert_eq!(c.tools.entries[0].category.as_deref(), Some("Session"));
    for name in BUILTIN_CATEGORIES {
        assert!(parse(&entry(&format!("category = {name:?}\n"))).is_ok(), "{name}");
    }
    // A user category of the same name restyles it: valid too.
    assert!(parse("[[tools.category]]\nname = \"Session\"\nicon = \"x\"\n").is_ok());
}

#[test]
fn the_same_name_in_two_categories_is_fine() {
    let text = format!("{}{}", entry("category = \"Session\"\n"), entry("category = \"Utilities\"\n"));
    assert!(parse(&text).is_ok());
    assert!(parse(&format!("{}{}", entry("category = \"Session\"\n"), entry(""))).is_ok(), "root and a category");
}

#[test]
fn the_limits_themselves_are_accepted() {
    let long = "é".repeat(TOOL_NAME_MAX); // 48 characters, 96 bytes: characters, not bytes
    let text = format!("[[tools.entry]]\nname = {long:?}\nrun = [\"x\", \"{{choice}}\"]\nchoices = [{:?}]\n", "é".repeat(CHOICE_MAX));
    assert!(parse(&text).is_ok());
    assert!(parse(&entry("order = 1000\n")).is_ok());
    assert!(parse(&entry("order = 0\nicon = \"󰚰\"\n")).is_ok());
}

#[test]
fn bounds_cut_and_note_once() {
    let mut text = String::new();
    for i in 0..17 {
        let _ = write!(text, "[[tools.category]]\nname = \"c{i}\"\n");
    }
    for i in 0..130 {
        let _ = write!(text, "[[tools.entry]]\nname = \"e{i}\"\n");
        match i {
            // 40 choices: entry 1's alone.
            0 => {
                let many: Vec<String> = (0..40).map(|k| format!("{:?}", format!("ch{k}"))).collect();
                let _ = write!(text, "run = [\"x\", \"{{choice}}\"]\nchoices = [{}]\n", many.join(", "));
            }
            // 18 entries with a state: positions 11 to 28.
            10..=27 => text.push_str("run = [\"x\"]\nstate = [\"s\"]\n"),
            _ => text.push_str("run = [\"x\"]\n"),
        }
    }
    let c = parse(&text).unwrap();
    assert_eq!(
        c.notes,
        [
            "tools: 17 categories in launcher.toml, the first 16 kept",
            "tools: 130 entries in launcher.toml, the first 128 kept",
            "tools: 1 entries past 32 choices, the first 32 kept",
            "tools: 18 entries with a state, the first 16 read",
        ]
    );
    let t = c.tools;
    assert_eq!((t.categories.len(), t.entries.len(), t.entries[0].choices.len()), (16, 128, 32));
    assert_eq!(t.entries[0].choices[31], "ch31", "the first ones are kept");
    assert_eq!(t.categories[15].name, "c15");
    assert_eq!(t.entries[127].name, "e127");
    let with_state: Vec<usize> = t.entries.iter().filter(|e| e.state.is_some()).map(|e| e.position).collect();
    assert_eq!(with_state, (11..=26).collect::<Vec<_>>(), "the first 16 by file order keep their state");
    assert!(t.entries[26].state.is_none() && t.entries[27].state.is_none(), "past the 16th the entry shows with no state");
    // The notes are counts only: no name.
    assert!(c.notes.iter().all(|n| !n.contains("ch3") && !n.contains("e1") && !n.contains("c1")), "{:?}", c.notes);
}

#[test]
fn at_the_bounds_nothing_is_noted() {
    let mut text = String::new();
    for i in 0..16 {
        let _ = write!(text, "[[tools.category]]\nname = \"c{i}\"\n");
    }
    for i in 0..128 {
        let _ = write!(text, "[[tools.entry]]\nname = \"e{i}\"\nrun = [\"x\"]\n");
        if i < 16 {
            text.push_str("state = [\"s\"]\n");
        }
    }
    let c = parse(&text).unwrap();
    assert!(c.notes.is_empty(), "{:?}", c.notes);
    assert_eq!((c.tools.categories.len(), c.tools.entries.len()), (16, 128));
}

#[test]
fn a_cut_entry_leaves_the_later_positions_alone() {
    let entries = (1..=3)
        .map(|i| EntryConfig {
            name: format!("e{i}"),
            run: Argv::fixed(&["x", "{choice}"]),
            choices: vec!["a".into(); 40],
            position: i,
            ..blank_entry()
        })
        .collect();
    let cfg = ToolsConfig { entries, ..ToolsConfig::default() };
    let mut notes = Vec::new();
    let out = bounded(cfg, &mut |n| notes.push(n.to_string()));
    assert_eq!(notes, ["tools: 3 entries past 32 choices, the first 32 kept"]);
    assert!(out.entries.iter().all(|e| e.choices.len() == 32));
}

#[test]
fn unknown_hide_and_root_ids_are_valid() {
    let c = parse("[tools]\nhide = [\"quick.nothing\", \"\", \"a b\"]\nroot = [\"from.the.future\"]\n").unwrap();
    assert_eq!(c.tools.hide.len(), 3);
    assert_eq!(c.tools.root, ["from.the.future"]);
    assert!(c.notes.is_empty(), "the catalog notes unknown ids, not the parser");
}

#[test]
fn the_three_prefixes() {
    let d = LauncherConfig::default();
    assert_eq!((d.prefixes.commands.as_str(), d.prefixes.windows.as_str(), d.prefixes.tools.as_str()), (">", "w ", "/"));
    assert_eq!(parse("").unwrap().prefixes.tools, "/");
    assert_eq!(parse("[prefixes]\ntools = \"\"\n").unwrap().prefixes.tools, "", "off");
    // commands and windows are still refused empty.
    for text in ["[prefixes]\ncommands = \"\"", "[prefixes]\nwindows = \"\""] {
        assert!(parse(text).is_err(), "{text}");
    }
    for (text, needle) in [
        ("[prefixes]\ntools = \">\"\ncommands = \">\"", "both"),
        ("[prefixes]\ntools = \">\"", "both"), // the default commands prefix
        ("[prefixes]\ntools = \"w\"\nwindows = \"w \"", "both"),
        ("[prefixes]\ntools = \"w \"", "both"),
        ("[prefixes]\ntools = \">>\"", "both"),
        ("[prefixes]\ntools = \" /\"", "prefixes.tools starts with a space"),
    ] {
        let e = parse(text).unwrap_err();
        assert!(e.contains(needle), "{text:?}: {e}");
    }
    // An empty one is exempt from the pair rules: `commands = "/"` is then fine.
    assert!(parse("[prefixes]\ntools = \"\"\ncommands = \"/\"").is_ok());
    assert!(parse("[prefixes]\ntools = \"t \"\ncommands = \"!\"\nwindows = \"w \"").is_ok());
}

#[test]
fn an_entry_of_a_category_cut_by_the_bound_is_dropped_and_counted() {
    let mut text = String::new();
    for i in 0..18 {
        let _ = write!(text, "[[tools.category]]\nname = \"c{i}\"\n");
    }
    // Two entries in the cut categories, one in a kept one, one at the root, one in a built-in category.
    for cat in ["category = \"c16\"\n", "category = \"c17\"\n", "category = \"c15\"\n", "", "category = \"Session\"\n"] {
        let _ = write!(text, "[[tools.entry]]\nname = \"e{}\"\nrun = [\"x\"]\n{cat}", text.len());
    }
    let c = parse(&text).unwrap();
    assert_eq!(c.notes, ["tools: 18 categories in launcher.toml, the first 16 kept, 2 entries of the others dropped"]);
    let kept: Vec<Option<&str>> = c.tools.entries.iter().map(|e| e.category.as_deref()).collect();
    assert_eq!(kept, [Some("c15"), None, Some("Session")], "not moved to the root");
    // No entry of a cut category and no bound crossed: nothing to note.
    assert!(parse(&entry("category = \"Session\"\n")).unwrap().notes.is_empty());
}

#[test]
fn an_unknown_category_still_fails_when_categories_were_cut() {
    let mut text = String::new();
    for i in 0..17 {
        let _ = write!(text, "[[tools.category]]\nname = \"c{i}\"\n");
    }
    text.push_str(&entry("category = \"Nowhere\"\n"));
    assert!(parse(&text).unwrap_err().contains("category names no category"));
}

#[test]
fn an_invalid_entry_or_category_past_a_bound_is_still_refused() {
    let base = |extra_category: &str, extra_entry: &str| {
        let mut text = String::new();
        for i in 0..16 {
            let _ = write!(text, "[[tools.category]]\nname = \"c{i}\"\n");
        }
        text.push_str(extra_category);
        for i in 0..128 {
            let _ = write!(text, "[[tools.entry]]\nname = \"e{i}\"\nrun = [\"x\"]\n");
        }
        text.push_str(extra_entry);
        text
    };
    // The 17th category and the 129th entry would be cut, but the file is wrong all the same.
    let err = parse(&base("[[tools.category]]\nname = \" \"\n", "")).unwrap_err();
    assert!(err.starts_with("tools.category 17:"), "{err}");
    let err = parse(&base("", "[[tools.entry]]\nname = \"e\"\nrun = []\n")).unwrap_err();
    assert!(err.starts_with("a command is empty"), "{err}");
    assert!(parse(&base("", "")).is_ok());
}

#[test]
fn the_entries_note_counts_what_the_file_holds() {
    let mut text = String::new();
    for i in 0..17 {
        let _ = write!(text, "[[tools.category]]\nname = \"c{i}\"\n");
    }
    // 130 entries, two in the cut 17th category: 128 are left, and the file holds 130.
    for i in 0..130 {
        let cat = if i < 2 { "category = \"c16\"\n" } else { "" };
        let _ = write!(text, "[[tools.entry]]\nname = \"e{i}\"\nrun = [\"x\"]\n{cat}");
    }
    let c = parse(&text).unwrap();
    assert_eq!(c.notes, ["tools: 17 categories in launcher.toml, the first 16 kept, 2 entries of the others dropped"]);
    assert_eq!(c.tools.entries.len(), 128);
    // 131 entries, two dropped with their category: 129 left, past the bound; the note says 131.
    let text = format!("{text}[[tools.entry]]\nname = \"last\"\nrun = [\"x\"]\n");
    let c = parse(&text).unwrap();
    assert_eq!(c.notes[1], "tools: 131 entries in launcher.toml, the first 128 kept");
}

#[test]
fn checked_numbers_validates_then_bounds() {
    let mut cfg = ToolsConfig::default();
    cfg.entries.push(EntryConfig { name: "ok".into(), run: Argv::fixed(&["x"]), ..blank_entry() });
    let ok = cfg.clone().checked(&mut |_| {}).unwrap();
    assert_eq!(ok.entries[0].position, 1, "numbered by its place in the file");
    cfg.entries.push(EntryConfig { name: " ".into(), run: Argv::fixed(&["x"]), ..blank_entry() });
    assert!(cfg.checked(&mut |_| {}).unwrap_err().starts_with("tools.entry 2:"));
}

#[test]
fn an_error_names_the_entry_by_its_place_in_the_file() {
    let mut cfg = ToolsConfig::default();
    cfg.entries.push(EntryConfig { name: "ok".into(), run: Argv::fixed(&["x"]), position: 1, ..blank_entry() });
    cfg.entries.push(EntryConfig { name: " ".into(), run: Argv::fixed(&["x"]), position: 9, ..blank_entry() });
    assert!(validate(&cfg).unwrap_err().starts_with("tools.entry 9:"), "its file position, not its index");
}

#[test]
fn a_toml_error_names_its_line_and_never_the_value() {
    let err = parse("# a comment\nrows = 5\nterminal = \"secret-value\"\n").unwrap_err();
    assert!(err.ends_with("line 3"), "{err}");
    assert!(!err.contains("secret-value"), "{err}");
    let err = parse("[[tools.entry]]\nname = \"x\"\nrun = \"hunter2 --flag\"\n").unwrap_err();
    assert!(err.ends_with("line 3"), "{err}");
    assert!(!err.contains("hunter2"), "{err}");
}

#[test]
fn an_ask_entry_parses_with_or_without_choices() {
    let text = r#"
[[tools.entry]]
name = "Scan"
run = ["nmap", "-sS", "{text}"]
ask = "Target"

[[tools.entry]]
name = "Pick"
run = ["probe", "{choice}", "--", "{text}"]
choices = ["a", "b"]
ask = "Value"
"#;
    let t = parse(text).unwrap().tools;
    assert_eq!(t.entries[0].ask.as_deref(), Some("Target"));
    assert_eq!(t.entries[1].ask.as_deref(), Some("Value"));
    assert_eq!(t.entries[1].choices, v(&["a", "b"]));
    assert_eq!(parse(&entry("")).unwrap().tools.entries[0].ask, None, "no ask by default");
}

#[test]
fn panel_defaults_on_and_parses_off() {
    assert!(parse("").unwrap().tools.panel, "on by default");
    assert!(ToolsConfig::default().panel);
    assert!(!parse("[tools]\npanel = false\n").unwrap().tools.panel);
}

/// The branch never shipped `overview`: no migration, an unknown key like any other.
#[test]
fn the_old_overview_key_is_refused() {
    assert!(parse("[tools]\noverview = false\n").is_err());
}

#[test]
fn an_entry_description_is_at_most_80_characters() {
    assert_eq!(parse(&entry("")).unwrap().tools.entries[0].description, None, "none by default");
    let ok = "é".repeat(80);
    assert_eq!(parse(&entry(&format!("description = \"{ok}\"\n"))).unwrap().tools.entries[0].description.as_deref(), Some(ok.as_str()));
    let e = parse(&entry(&format!("description = \"{}\"\n", "d".repeat(81)))).unwrap_err();
    assert!(e.contains("tools.entry 1: description"), "{e}");
    assert!(!e.contains("ddd"), "never the text: {e}");
    for bad in ["", " ", "a\\u0007b"] {
        assert!(parse(&entry(&format!("description = \"{bad}\"\n"))).is_err(), "{bad:?}");
    }
}

#[test]
fn keys_take_one_lowercase_ascii_letter() {
    let c = parse("[tools]\nkeys = { \"quick.wifi\" = \"w\", \"tab.power\" = \"z\" }\n").unwrap();
    assert_eq!(c.tools.keys.get("quick.wifi"), Some(&'w'));
    assert_eq!(c.tools.keys.get("tab.power"), Some(&'z'));
    assert!(parse("").unwrap().tools.keys.is_empty());
    for bad in ["W", "ww", "1", "é", "", "`", "{"] {
        assert!(parse(&format!("[tools]\nkeys = {{ \"quick.wifi\" = \"{bad}\" }}\n")).is_err(), "{bad:?}");
    }
}

#[test]
fn an_entry_key_is_one_lowercase_letter() {
    assert_eq!(parse(&entry("key = \"g\"\n")).unwrap().tools.entries[0].key, Some('g'));
    assert_eq!(parse(&entry("")).unwrap().tools.entries[0].key, None);
    for bad in ["G", "gg", "1", "é", "", "@", "["] {
        assert!(parse(&entry(&format!("key = \"{bad}\"\n"))).is_err(), "{bad:?}");
    }
}

#[test]
fn binds_files_holds_at_most_8_paths_none_blank() {
    assert!(ToolsConfig::default().binds_files.is_empty(), "none by default: the compositor's own config");
    let list = |n: usize| (1..=n).map(|i| format!("\"~/k{i}.conf\"")).collect::<Vec<_>>().join(", ");
    let eight = parse(&format!("[tools]\nbinds_files = [{}]\n", list(8))).unwrap().tools;
    assert_eq!(eight.binds_files.len(), 8);
    assert_eq!(eight.binds_files[0], "~/k1.conf");
    let e = parse(&format!("[tools]\nbinds_files = [{}]\n", list(9))).unwrap_err();
    assert!(e.contains("tools.binds_files") && e.contains('8'), "{e}");
    for bad in ["\"\"", "\"  \"", "\"a\\u0007b\""] {
        let e = parse(&format!("[tools]\nbinds_files = [{bad}]\n")).unwrap_err();
        assert!(e.contains("tools.binds_files"), "{bad}: {e}");
        assert!(!e.contains("a\u{7}b"), "the path is never quoted: {e}");
    }
    for relative in ["keys.conf", "./keys.conf", "~keys.conf", "mango/keys.conf"] {
        let e = parse(&format!("[tools]\nbinds_files = [\"{relative}\"]\n")).unwrap_err();
        assert!(e.contains("tools.binds_files") && !e.contains(relative), "{relative}: {e}");
    }
    assert!(parse("[tools]\nbinds_files = [\"/etc/keys.conf\", \"~/keys.conf\"]\n").is_ok(), "absolute or under ~/");
}
