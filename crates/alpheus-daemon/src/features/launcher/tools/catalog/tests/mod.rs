use super::*;
use crate::features::launcher::config::LauncherConfig;
use alpheus_common::launcher_ipc::{CaptureVerb, DictateVerb, PopupVerb, ReadVerb, Request};

fn tools(text: &str) -> ToolsConfig {
    LauncherConfig::from_text(text).unwrap().tools
}

/// Everything shown.
fn all() -> Context<'static> {
    Context {
        quick: true,
        notifications: true,
        timer: true,
        keep_awake: true,
        night_light: true,
        wifi_qr: true,
        lock: true,
        session: true,
        shield: true,
        clipboard: Clip::Ready,
        diagnostics: true,
        nmap: true,
        usb_reset: true,
        shutdown: true,
        shutdown_left: None,
        captures: true,
        recording: true,
        annotate: Program::Ready,
        ocr: Program::Ready,
        record: Program::Ready,
        wallpaper: true,
        binds: true,
        tts: true,
        stt: true,
    }
}

fn build(text: &str, c: &Context) -> (Catalog, Vec<String>) {
    let mut notes = Vec::new();
    let cat = Catalog::build(&tools(text), c, &mut |n| notes.push(n.to_string()));
    (cat, notes)
}

fn ids_shown(c: &Context) -> Vec<&'static str> {
    BUILTINS.iter().filter(|b| shown(b, c)).map(|b| b.id).collect()
}

fn names(cat: &Catalog, rows: &[usize]) -> Vec<String> {
    rows.iter().map(|&i| cat.entries[i].name.clone()).collect()
}

fn category_names(cat: &Catalog, items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|i| match *i {
            Item::Category(c) => format!("[{}]", cat.categories[c].name),
            Item::Entry(e) => cat.entries[e].name.clone(),
        })
        .collect()
}

/// Descriptions and actions: one plain line each, at most 40 characters, no trailing period.
#[test]
fn every_builtin_has_a_short_description() {
    for b in &BUILTINS {
        let n = b.description.chars().count();
        assert!(n > 0 && n <= 40, "{}: {n} characters", b.id);
        assert!(!b.description.ends_with('.'), "{}: a trailing period", b.id);
        assert_eq!(b.description.trim(), b.description, "{}: blanks at an end", b.id);
    }
}

/// One style for every description: a verb phrase from the user's side ("Read NetworkManager's
/// journal", not "NetworkManager's journal"). The verbs the table uses; a new one is added here.
#[test]
fn every_description_starts_with_a_verb() {
    const VERBS: [&str; 21] = [
        "Set", "Pick", "Connect", "Open", "Turn", "Keep", "Jot", "Find", "Copy", "Select", "Record", "End", "Power", "Lock", "Run", "Scan",
        "Watch", "Restart", "Read", "Follow", "Show",
    ];
    for b in &BUILTINS {
        let first = b.description.split([' ', ',']).next().unwrap_or_default();
        assert!(VERBS.contains(&first), "{}: {:?} does not start with a verb", b.id, b.description);
    }
}

/// A built-in's entry carries its table text, a user entry its own `description` (none: None).
#[test]
fn an_entry_carries_its_description() {
    let text = "[[tools.entry]]\nname = \"Mine\"\nrun = [\"x\"]\ndescription = \"Do my thing\"\n\n[[tools.entry]]\nname = \"Bare\"\nrun = [\"x\"]\n";
    let (cat, _) = build(text, &all());
    let wifi = cat.entries.iter().find(|e| e.name == "Wi-Fi").unwrap();
    let table = BUILTINS.iter().find(|b| b.id == "quick.wifi").unwrap();
    assert_eq!(wifi.description.as_deref(), Some(table.description));
    let user = |name: &str| cat.entries.iter().find(|e| e.name == name).unwrap().description.clone();
    assert_eq!(user("Mine").as_deref(), Some("Do my thing"));
    assert_eq!(user("Bare"), None);
}

#[test]
fn the_table_is_the_specs() {
    let ids: Vec<&str> = BUILTINS.iter().map(|b| b.id).collect();
    assert_eq!(
        ids,
        [
            "quick",
            "quick.sound",
            "quick.wifi",
            "quick.bluetooth",
            "quick.vpn",
            "quick.shield",
            "dnd",
            "keep_awake",
            "night_light",
            "wifi.qr",
            "tab.home",
            "tab.power",
            "tab.displays",
            "tab.appearance",
            "tab.diagnostics",
            "tab.voice",
            "tab.settings",
            "notes",
            "timer",
            "clipboard",
            "emoji",
            "notifications",
            "voice.read",
            "voice.dictate",
            "wallpaper.pick",
            "capture.full",
            "capture.area",
            "capture.area_save",
            "capture.annotate",
            "capture.record",
            "capture.record_area",
            "capture.stop",
            "capture.pick",
            "capture.ocr",
            "shutdown",
            "process.kill",
            "tools.binds",
            "lock",
            "power",
            "reload",
            "diag.scan",
            "diag.usb_events",
            "diag.usb_reset",
            "diag.preset.errors",
            "diag.preset.usb",
            "diag.preset.suspend",
            "diag.preset.oom",
            "diag.preset.thermal",
            "diag.preset.network",
            "diag.preset.live",
            "diag.preset.service",
        ]
    );
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "ids are unique");
    let labels: Vec<&str> = BUILTINS.iter().map(|b| b.label).collect();
    assert_eq!(
        labels,
        [
            "Quick settings",
            "Sound",
            "Wi-Fi",
            "Bluetooth",
            "VPN",
            "Shield",
            "Do not disturb",
            "Keep awake",
            "Night light",
            "Wi-Fi QR code",
            "Home",
            "Power",
            "Displays",
            "Appearance",
            "Diagnostics",
            "Voice",
            "Settings",
            "Notes",
            "Timer",
            "Clipboard",
            "Emoji",
            "Notifications",
            "Read selection",
            "Dictate",
            "Wallpaper",
            "Screenshot",
            "Area",
            "Area (save)",
            "Annotate",
            "Record screen",
            "Record area",
            "Stop recording",
            "Colour picker",
            "Text from area (OCR)",
            "Schedule power off",
            "Kill a process",
            "Keybindings",
            "Lock",
            "Power menu",
            "Reload the bar",
            "Network scan",
            "USB events",
            "Reset USB (xHCI)",
            "Errors this boot",
            "USB",
            "Suspend and resume",
            "Out of memory",
            "Thermal and throttling",
            "NetworkManager",
            "Live journal",
            "Logs of a service…",
        ]
    );
    let categories: Vec<&str> = BUILTINS.iter().map(|b| b.category).collect();
    let [quick, control, utilities, captures, system, session, diagnostics] = BUILTIN_CATEGORIES;
    assert_eq!(captures, "Captures");
    let mut expected = vec![quick; 10];
    expected.extend([control; 7]);
    expected.extend([utilities; 8]);
    expected.extend([captures; 9]);
    expected.extend([system; 3]);
    expected.extend([session; 3]);
    expected.extend([diagnostics; 11]);
    assert_eq!(categories, expected);
    // System sits beside Session: 40 is the Captures category's.
    let orders: Vec<(&str, u16)> = BUILTIN_CATEGORIES.into_iter().zip(BUILTIN_ORDERS).collect();
    assert_eq!(orders, [(quick, 10), (control, 20), (utilities, 30), (captures, 40), (system, 80), (session, 90), (diagnostics, 70)]);
    let slugs: Vec<&str> = BUILTINS.iter().filter_map(|b| b.tab_slug()).collect();
    assert_eq!(slugs, ["home", "power", "displays", "appearance", "diagnostics", "voice", "settings"]);
    assert!(BUILTINS.iter().all(|b| b.glyph != ' ' && !b.glyph.is_ascii()), "every built-in has a Nerd Font glyph");
    // The verbs they replay.
    let action = |id: &str| BUILTINS.iter().find(|b| b.id == id).unwrap().action;
    assert_eq!(action("quick.wifi"), BuiltinAction::Quick(QuickVerb::Wifi));
    assert_eq!(action("quick.sound"), BuiltinAction::Quick(QuickVerb::Sound));
    assert_eq!(action("quick.bluetooth"), BuiltinAction::Quick(QuickVerb::Bluetooth));
    assert_eq!(action("quick.vpn"), BuiltinAction::Quick(QuickVerb::Vpn));
    assert_eq!(action("keep_awake"), BuiltinAction::Toggle(Toggle::KeepAwake));
    assert_eq!(action("night_light"), BuiltinAction::Toggle(Toggle::NightLight));
    assert_eq!(action("wifi.qr"), BuiltinAction::WifiQr);
    assert_eq!(action("tab.displays"), BuiltinAction::Tab);
    assert_eq!(action("quick.shield"), BuiltinAction::Quick(QuickVerb::Shield));
    assert_eq!(action("process.kill"), BuiltinAction::Kill);
    assert_eq!(action("wallpaper.pick"), BuiltinAction::Wallpaper);
    assert_eq!(action("tools.binds"), BuiltinAction::Binds);
    // Each capture entry replays the verb of its own name.
    for (id, verb) in [
        ("capture.full", CaptureVerb::Full),
        ("capture.area", CaptureVerb::Area),
        ("capture.area_save", CaptureVerb::AreaSave),
        ("capture.annotate", CaptureVerb::Annotate),
        ("capture.record", CaptureVerb::Record),
        ("capture.record_area", CaptureVerb::RecordArea),
        ("capture.stop", CaptureVerb::Stop),
        ("capture.pick", CaptureVerb::Pick),
        ("capture.ocr", CaptureVerb::Ocr),
    ] {
        assert_eq!(action(id), BuiltinAction::Capture(verb), "{id}");
    }
}

/// Keybindings shows only on a compositor whose key bindings `binds/` reads (`Context::binds`:
/// Mango, Sway), and lists under System with nothing to choose, ask or confirm.
#[test]
fn the_binds_builtin_shows_only_with_a_known_dialect() {
    let binds = BUILTINS.iter().find(|b| b.id == "tools.binds").unwrap();
    assert_eq!((binds.label, binds.category, binds.glyph, binds.key), ("Keybindings", "System", '\u{F030C}', None));
    assert_eq!(binds.description, "Show the compositor's key bindings");
    assert!(!shown(binds, &Context { binds: false, ..all() }), "an unknown compositor hides it");
    assert!(shown(binds, &Context { binds: true, ..Context::default() }));
    let (cat, _) = build("", &Context { binds: false, ..all() });
    assert!(!builtin_ids(&cat).contains(&"tools.binds"));
    let (cat, _) = build("", &all());
    let e = cat.entries.iter().find(|e| e.name == "Keybindings").unwrap();
    assert_eq!((&e.choices, e.confirm, e.ask.as_deref(), e.has_state), (&Choices::None, false, None, false));
}

#[test]
fn shown_follows_the_context() {
    let none = Context::default();
    assert_eq!(
        ids_shown(&none),
        [
            "tab.home",
            "tab.power",
            "tab.displays",
            "tab.appearance",
            "tab.voice",
            "tab.settings",
            "notes",
            "emoji",
            "process.kill",
            "reload",
            "diag.usb_events"
        ],
        "the six tabs (not diagnostics), notes, emoji, the kill list, Reload and the USB events"
    );
    type Flip = (fn(&mut Context), &'static [&'static str]);
    let flips: [Flip; 19] = [
        (|c| c.quick = true, &["quick", "quick.sound", "quick.wifi", "quick.bluetooth", "quick.vpn"]),
        (|c| c.notifications = true, &["dnd", "notifications"]),
        (|c| c.tts = true, &["voice.read"]),
        (|c| c.stt = true, &["voice.dictate"]),
        (|c| c.timer = true, &["timer"]),
        (|c| c.keep_awake = true, &["keep_awake"]),
        (|c| c.night_light = true, &["night_light"]),
        (|c| c.wifi_qr = true, &["wifi.qr"]),
        (|c| c.lock = true, &["lock"]),
        (|c| c.session = true, &["power"]),
        (|c| c.shield = true, &["quick.shield"]),
        (|c| c.clipboard = Clip::Ready, &["clipboard"]),
        (
            |c| c.diagnostics = true,
            &[
                "tab.diagnostics",
                "diag.preset.errors",
                "diag.preset.usb",
                "diag.preset.suspend",
                "diag.preset.oom",
                "diag.preset.thermal",
                "diag.preset.network",
                "diag.preset.live",
                "diag.preset.service",
            ],
        ),
        (|c| c.nmap = true, &["diag.scan"]),
        (|c| c.usb_reset = true, &["diag.usb_reset"]),
        (|c| c.shutdown = true, &["shutdown"]),
        (|c| c.wallpaper = true, &["wallpaper.pick"]),
        (|c| c.binds = true, &["tools.binds"]),
        (
            |c| {
                c.captures = true;
                c.annotate = Program::Ready;
                c.ocr = Program::Ready;
                c.recording = true;
            },
            &["capture.full", "capture.area", "capture.area_save", "capture.annotate", "capture.stop", "capture.pick", "capture.ocr"],
        ),
    ];
    for (flip, rows) in flips {
        let mut c = Context::default();
        flip(&mut c);
        let extra: Vec<&str> = ids_shown(&c).into_iter().filter(|i| !ids_shown(&none).contains(i)).collect();
        assert_eq!(extra, rows);
        let mut off = all();
        // The same flag off alone hides exactly those rows.
        let before = ids_shown(&off);
        flip_off(&mut off, rows);
        assert_eq!(before.len() - ids_shown(&off).len(), rows.len());
    }
    assert_eq!(ids_shown(&all()).len(), 49, "the table's 51, less the two Record rows hidden while recording");
}

/// `all()` with the flag behind `rows` turned off.
fn flip_off(c: &mut Context, rows: &[&str]) {
    match rows[0] {
        "quick" | "quick.sound" => c.quick = false,
        "dnd" => c.notifications = false,
        "timer" => c.timer = false,
        "keep_awake" => c.keep_awake = false,
        "night_light" => c.night_light = false,
        "wifi.qr" => c.wifi_qr = false,
        "lock" => c.lock = false,
        "power" => c.session = false,
        "quick.shield" => c.shield = false,
        "clipboard" => c.clipboard = Clip::Off,
        "tab.diagnostics" => c.diagnostics = false,
        "diag.scan" => c.nmap = false,
        "diag.usb_reset" => c.usb_reset = false,
        "shutdown" => c.shutdown = false,
        "wallpaper.pick" => c.wallpaper = false,
        "capture.full" => c.captures = false,
        "tools.binds" => c.binds = false,
        "voice.read" => c.tts = false,
        "voice.dictate" => c.stt = false,
        other => panic!("{other}"),
    }
}

fn builtin_ids(cat: &Catalog) -> Vec<&'static str> {
    cat.entries
        .iter()
        .filter_map(|e| match e.kind {
            EntryKind::Builtin(i) => BUILTINS.get(i).map(|b| b.id),
            EntryKind::User(_) => None,
        })
        .collect()
}

/// Sound, Network and Bluetooth have a quick-settings entry each and no control center tab entry
/// beside it: one entry per setting. Their quick entries keep their letters.
#[test]
fn the_tools_menu_has_one_entry_per_setting() {
    let ids: Vec<&str> = BUILTINS.iter().map(|b| b.id).collect();
    for gone in ["tab.sound", "tab.network", "tab.bluetooth"] {
        assert!(!ids.contains(&gone), "{gone}");
    }
    for kept in ["tab.home", "tab.power", "tab.displays", "tab.appearance", "tab.diagnostics"] {
        assert!(ids.contains(&kept), "{kept}");
    }
    let keys: Vec<(&str, Option<char>)> = BUILTINS.iter().filter(|b| b.id.starts_with("quick.")).map(|b| (b.id, b.key)).collect();
    assert_eq!(
        keys,
        [
            ("quick.sound", None),
            ("quick.wifi", Some('w')),
            ("quick.bluetooth", Some('b')),
            ("quick.vpn", Some('v')),
            ("quick.shield", Some('h'))
        ]
    );
}

#[test]
fn hide_and_builtins_false() {
    let (cat, notes) = build("", &all());
    assert_eq!(builtin_ids(&cat).len(), 49);
    assert!(notes.is_empty());
    let (cat, _) = build("[tools]\nhide = [\"tab.power\", \"notes\"]\n", &all());
    let ids = builtin_ids(&cat);
    assert_eq!(ids.len(), 47);
    assert!(!ids.contains(&"tab.power") && !ids.contains(&"notes"));
    let (cat, _) = build("[tools]\nbuiltins = false\nroot = [\"notes\"]\n[[tools.entry]]\nname = \"Mine\"\nrun = [\"x\"]\n", &all());
    assert!(builtin_ids(&cat).is_empty(), "no built-in, not even a root one");
    assert_eq!(names(&cat, &cat.root), Vec::<String>::new());
    assert_eq!(cat.entries.len(), 1, "user entries stay");
}

#[test]
fn unknown_ids_are_noted_once() {
    let (cat, notes) = build("[tools]\nhide = [\"nope\", \"also.nope\", \"notes\"]\nroot = [\"nope\", \"zip\"]\n", &all());
    assert_eq!(notes, ["tools: unknown built-in id in [tools] hide", "tools: unknown built-in id in [tools] root"]);
    assert!(!builtin_ids(&cat).contains(&"notes"), "the known one is still hidden");
    let (_, notes) = build("[tools]\nhide = [\"quick.shield\"]\nroot = [\"emoji\"]\n", &Context::default());
    assert!(notes.is_empty(), "a known id is fine even when not shown, and hide of a never-shown row too");
    assert!(notes.iter().all(|n| !n.contains("nope")), "ids are never quoted");
}

#[test]
fn root_rows_order() {
    let text = "
[tools]
root = [\"dnd\", \"keep_awake\", \"notes\"]
[[tools.category]]
name = \"Nix\"
order = 15
[[tools.category]]
name = \"Zed\"
order = 30
[[tools.entry]]
name = \"Alpha\"
order = 30
run = [\"x\"]
[[tools.entry]]
name = \"Beta\"
run = [\"x\"]
[[tools.entry]]
name = \"Inside\"
category = \"Nix\"
run = [\"x\"]
[[tools.entry]]
name = \"InZed\"
category = \"Zed\"
run = [\"x\"]
";
    let (cat, _) = build(text, &all());
    // The listed built-ins first, in the order given; then the categories and root entries by
    // order (10 Quick settings, 15 Nix, 20 Control center, 30 Alpha | Utilities | Zed by name,
    // 40 Captures, 50 Beta, 70 Diagnostics, 80 System, 90 Session), names breaking the tie.
    let rows = cat.root_rows();
    assert_eq!(
        category_names(&cat, &rows),
        [
            "Do not disturb",
            "Keep awake",
            "Notes",
            "[Quick settings]",
            "[Nix]",
            "[Control center]",
            "Alpha",
            "[Utilities]",
            "[Zed]",
            "[Captures]",
            "Beta",
            "[Diagnostics]",
            "[System]",
            "[Session]",
        ]
    );
}

#[test]
fn a_root_built_in_not_shown_is_skipped_and_one_listed_twice_once() {
    let (cat, _) = build("[tools]\nroot = [\"dnd\", \"notes\", \"notes\"]\n", &Context::default());
    assert_eq!(names(&cat, &cat.root), ["Notes"], "dnd needs notifications; notes only once");
}

#[test]
fn a_user_category_restyles_a_builtin_one() {
    let (cat, _) = build("[[tools.category]]\nname = \"Session\"\nicon = \"X\"\norder = 5\n", &all());
    let s = cat.categories.iter().find(|c| c.name == "Session").unwrap();
    assert_eq!((s.icon, s.order), ('X', 5));
    assert_eq!(cat.categories.iter().filter(|c| c.name == "Session").count(), 1, "restyled, not added");
    let first = cat.root_rows()[0];
    assert!(matches!(first, Item::Category(c) if cat.categories[c].name == "Session"), "order 5 now sorts first");
    // The others keep their glyph and order.
    let q = cat.categories.iter().find(|c| c.name == "Quick settings").unwrap();
    assert_eq!(q.order, 10);
}

#[test]
fn user_entries_join_a_builtin_category_after_its_builtins() {
    let text = "
[[tools.entry]]
name = \"Zzz first in file\"
category = \"Session\"
run = [\"x\"]
[[tools.entry]]
name = \"Aaa second in file\"
category = \"Session\"
run = [\"x\"]
";
    let (cat, _) = build(text, &all());
    let session = cat.categories.iter().position(|c| c.name == "Session").unwrap();
    assert_eq!(
        names(&cat, &cat.category_rows(session)),
        ["Lock", "Power menu", "Reload the bar", "Zzz first in file", "Aaa second in file"],
        "its built-ins in the table's order, then the user entries in the file's order"
    );
}

#[test]
fn an_empty_category_is_not_listed() {
    let (cat, _) = build(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Empty\"\n[[tools.entry]]\nname = \"E\"\ncategory = \"Utilities\"\nrun = [\"x\"]\n",
        &all(),
    );
    assert_eq!(category_names(&cat, &cat.root_rows()), ["[Utilities]"], "only the category with an entry");
    // A context that hides every Session row empties it; Reload, always there, hides by `hide`.
    let c = Context { lock: false, session: false, ..all() };
    let (cat, _) = build("", &c);
    assert!(category_names(&cat, &cat.root_rows()).contains(&"[Session]".to_string()), "Reload is always there");
    let (cat, _) = build("[tools]\nhide = [\"reload\"]\n", &c);
    assert!(!category_names(&cat, &cat.root_rows()).contains(&"[Session]".to_string()));
}

/// An entry of a category cut by the 16-category
/// bound is dropped, never moved to the root (the config counts it in its note).
#[test]
fn an_entry_naming_a_cut_category_is_dropped() {
    let mut text = String::new();
    for i in 0..17 {
        text.push_str(&format!("[[tools.category]]\nname = \"c{i}\"\n"));
    }
    text.push_str("[[tools.entry]]\nname = \"Lost\"\ncategory = \"c16\"\nrun = [\"x\"]\n");
    let (cat, _) = build(&text, &all());
    assert!(!cat.entries.iter().any(|e| e.name == "Lost"), "not at the root, not anywhere");
}

#[test]
fn flat_lists_entries_then_fixed_choices() {
    let text = "
[[tools.entry]]
name = \"Plain\"
run = [\"x\"]
[[tools.entry]]
name = \"Pick\"
run = [\"x\", \"{choice}\"]
choices = [\"a\", \"b\"]
[[tools.entry]]
name = \"Dyn\"
run = [\"x\", \"{choice}\"]
choices_cmd = [\"ls\"]
";
    let (cat, _) = build(text, &Context::default());
    let flat = cat.flat();
    let n = cat.entries.len();
    let pick = cat.entries.iter().position(|e| e.name == "Pick").unwrap();
    let dynamic = cat.entries.iter().position(|e| e.name == "Dyn").unwrap();
    assert_eq!(flat.len(), n + 2);
    assert_eq!(flat[..n].iter().map(|f| f.entry).collect::<Vec<_>>(), (0..n).collect::<Vec<_>>());
    assert!(flat[..n].iter().all(|f| f.choice.is_none()), "every entry first");
    assert_eq!(flat[n..], [Flat { entry: pick, choice: Some(0) }, Flat { entry: pick, choice: Some(1) }]);
    assert!(flat.iter().all(|f| f.choice.is_none() || f.entry != dynamic), "dynamic choices are never listed");
    assert!(matches!(cat.entries[dynamic].choices, Choices::Command));
    assert!(matches!(cat.entries[pick].choices, Choices::Fixed(ref c) if c == &["a", "b"]));
    assert!(matches!(cat.entries[0].choices, Choices::None));
}

#[test]
fn entries_carry_their_flags() {
    let text = "
[[tools.entry]]
name = \"Danger\"
icon = \"X\"
confirm = true
state = [\"s\"]
run = [\"x\"]
";
    let (cat, _) = build(text, &all());
    let e = cat.entries.last().unwrap();
    assert_eq!((e.name.as_str(), e.icon, e.confirm, e.has_state), ("Danger", Some('X'), true, true));
    assert_eq!(e.kind, EntryKind::User(0));
    let dnd = cat.entries.iter().find(|e| e.name == "Do not disturb").unwrap();
    assert!(dnd.has_state && !dnd.confirm);
    let notes = cat.entries.iter().find(|e| e.name == "Notes").unwrap();
    assert!(!notes.has_state);
}

#[test]
fn history_keys() {
    let (cat, _) = build("", &all());
    let key = |name: &str| cat.entries.iter().find(|e| e.name == name).unwrap().key.clone();
    assert_eq!(key("Notes"), "tool:builtin:notes");
    assert_eq!(key("Wi-Fi"), "tool:builtin:quick.wifi");
    let long_name = "😀".repeat(48);
    let long_category = "😀".repeat(48);
    let long_choice = "😀".repeat(64);
    let text = format!(
        "[[tools.category]]\nname = {long_category:?}\n\
         [[tools.entry]]\nname = \"Update\"\nrun = [\"x\"]\n\
         [[tools.entry]]\nname = \"Nix\"\ncategory = {long_category:?}\nrun = [\"x\", \"{{choice}}\"]\nchoices = [{long_choice:?}]\n\
         [[tools.entry]]\nname = {long_name:?}\ncategory = {long_category:?}\nrun = [\"x\"]\n\
         [[tools.entry]]\nname = \"Sub\"\ncategory = \"Utilities\"\nrun = [\"x\"]\n"
    );
    let (cat, _) = build(&text, &all());
    let user = |name: &str| cat.entries.iter().find(|e| e.name == name).unwrap();
    assert_eq!(user("Update").key, "tool:user:/Update", "an empty category for a root entry");
    assert_eq!(user("Sub").key, "tool:user:Utilities/Sub");
    assert_eq!(
        cat.choice_key(cat.entries.iter().position(|e| e.name == "Nix").unwrap(), &long_choice),
        format!("tool:user:{long_category}/Nix/{long_choice}")
    );
    for e in &cat.entries {
        assert!(e.key.len() <= crate::features::launcher::history::ID_MAX, "{}", e.key.len());
    }
    let nix = cat.entries.iter().position(|e| e.name == "Nix").unwrap();
    assert!(cat.choice_key(nix, &long_choice).len() <= crate::features::launcher::history::ID_MAX);
    assert!(cat.entries.iter().any(|e| e.name == long_name && e.key.len() <= crate::features::launcher::history::ID_MAX));
}

#[test]
fn nmap_missing_hides_the_scan_entry() {
    let ids = |c: &Context| ids_shown(c);
    assert!(ids(&all()).contains(&"diag.scan"));
    let none = Context { nmap: false, ..all() };
    assert!(!ids(&none).contains(&"diag.scan"), "no nmap on the $PATH: no scan entry");
}

#[test]
fn an_empty_usb_reset_hides_it() {
    let shown = |c: &Context| ids_shown(c).contains(&"diag.usb_reset");
    assert!(shown(&all()));
    assert!(!shown(&Context { usb_reset: false, ..all() }), "[tools.builtin] usb_reset = [] hides it");
}

#[test]
fn every_preset_has_a_builtin_and_a_slug_that_round_trips() {
    use alpheus_common::diagnostics::query::Preset;
    for p in Preset::ALL {
        assert_eq!(Preset::from_slug(p.slug()), Some(p));
        let id = format!("diag.preset.{}", p.slug());
        let b = BUILTINS.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("a built-in for {id}"));
        assert_eq!(b.action, BuiltinAction::Preset(p));
        assert_eq!(b.label, p.label(), "the built-in is named as the Diag tab's chip");
        assert_eq!(b.category, DIAGNOSTICS);
    }
    assert_eq!(BUILTINS.iter().filter(|b| matches!(b.action, BuiltinAction::Preset(_))).count(), Preset::ALL.len());
}

#[test]
fn the_scan_entry_lists_the_ten_scans_and_asks_except_for_the_sweep() {
    use crate::features::launcher::tools::diag::{PORTS_PROMPT, Scan, TARGET_PROMPT};
    let (cat, _) = build("", &all());
    let scan = cat.entries.iter().find(|e| e.name == "Network scan").unwrap();
    let labels: Vec<String> = Scan::ALL.iter().map(|s| s.label().to_string()).collect();
    assert_eq!(scan.choices, Choices::Fixed(labels));
    assert_eq!(scan.category.map(|c| cat.categories[c].name.as_str()), Some("Diagnostics"));
    assert_eq!(scan.ask_for(Some(Scan::Quick.label())), Some(TARGET_PROMPT));
    assert_eq!(scan.ask_for(Some(Scan::Udp.label())), Some(TARGET_PROMPT));
    assert_eq!(scan.ask_for(Some(Scan::Ports.label())), Some(PORTS_PROMPT));
    assert_eq!(scan.ask_for(Some(Scan::HostDiscovery.label())), None, "the sweep runs without a prompt");
    let reset = cat.entries.iter().find(|e| e.name == "Reset USB (xHCI)").unwrap();
    assert!(reset.confirm, "the reset asks for a second Enter");
    let events = cat.entries.iter().find(|e| e.name == "USB events").unwrap();
    assert!(!events.confirm && events.ask_for(None).is_none());
    assert_eq!(scan.key, "tool:builtin:diag.scan");
    assert_eq!(
        cat.choice_key(cat.entries.iter().position(|e| e.name == "Network scan").unwrap(), Scan::Full.label()),
        "tool:builtin:diag.scan/Full scan (all ports)"
    );
}

/// The shutdown built-in's choices: the five durations, and a first one that cancels (with the time
/// left) only while a shutdown is pending.
#[test]
fn the_shutdown_choices_follow_the_pending_state() {
    let choices = |left: Option<u64>| {
        let (cat, _) = build("", &Context { shutdown_left: left, ..all() });
        let e = cat.entries.iter().find(|e| e.name == "Schedule power off").expect("the shutdown entry");
        (e.choices.clone(), e.key.clone())
    };
    let (none, key) = choices(None);
    assert_eq!(none, Choices::Fixed(["30 min", "1 h", "1 h 30", "2 h", "3 h"].map(String::from).to_vec()));
    assert_eq!(key, "tool:builtin:shutdown");
    let (pending, _) = choices(Some(80 * 60_000));
    let Choices::Fixed(list) = pending else { panic!("fixed choices") };
    assert_eq!(list[0], "Cancel shutdown (in 1h20)");
    assert_eq!(list.len(), 6);
    // It is in the System category, and its choices are in the flat search.
    let (cat, _) = build("", &all());
    let at = cat.entries.iter().position(|e| e.name == "Schedule power off").unwrap();
    assert_eq!(cat.categories[cat.entries[at].category.unwrap()].name, "System");
    assert_eq!(cat.flat().iter().filter(|f| f.entry == at && f.choice.is_some()).count(), 5);
}

/// A compositor without screencopy hides the Captures entries, and with them their category.
#[test]
fn no_screencopy_hides_the_captures() {
    let c = Context { captures: false, ..all() };
    assert!(ids_shown(&c).iter().all(|id| !id.starts_with("capture.")), "{:?}", ids_shown(&c));
    let (cat, _) = build("", &c);
    assert!(!category_names(&cat, &cat.root_rows()).contains(&"[Captures]".to_string()), "no empty category");
    let (cat, _) = build("", &all());
    let at = cat.categories.iter().position(|k| k.name == "Captures").unwrap();
    assert_eq!(
        names(&cat, &cat.category_rows(at)),
        ["Screenshot", "Area", "Area (save)", "Annotate", "Stop recording", "Colour picker", "Text from area (OCR)"]
    );
    // The category comes after Utilities (30) and before Session (90): at 40 it is right after
    // Utilities, ahead of Diagnostics (70) and System (80), which this check does not look at.
    let root = category_names(&cat, &cat.root_rows());
    let place = |n: &str| root.iter().position(|r| r == n).unwrap();
    assert!(place("[Utilities]") < place("[Captures]") && place("[Captures]") < place("[Session]"), "{root:?}");
}

/// Every capture verb is built. A row shows when its external tool is set and found on the `$PATH`
/// (`annotate`, `ocr`, `record`), the two Record rows only while nothing records (one recording at a
/// time), and "Stop recording" only while a recording runs: `Context::recording`, which the glue
/// fills from the daemon's own recording (`tools_context`).
#[test]
fn the_capture_rows_follow_their_tool_and_stop_shows_only_while_recording() {
    let base = Context { captures: true, ..Context::default() };
    let captures = |c: &Context| ids_shown(c).into_iter().filter(|i| i.starts_with("capture.")).collect::<Vec<_>>();
    assert_eq!(captures(&base), ["capture.full", "capture.area", "capture.area_save", "capture.pick"], "no tool: the native ones");
    assert_eq!(captures(&Context { annotate: Program::Ready, ..base })[3], "capture.annotate");
    assert_eq!(captures(&Context { ocr: Program::Ready, ..base })[4], "capture.ocr");
    assert_eq!(captures(&Context { record: Program::Ready, ..base })[3..5], ["capture.record", "capture.record_area"]);
    let idle = Context { annotate: Program::Ready, ocr: Program::Ready, record: Program::Ready, recording: false, ..base };
    assert_eq!(
        captures(&idle),
        [
            "capture.full",
            "capture.area",
            "capture.area_save",
            "capture.annotate",
            "capture.record",
            "capture.record_area",
            "capture.pick",
            "capture.ocr"
        ],
        "nothing records: no Stop"
    );
    let recording = Context { recording: true, ..idle };
    assert_eq!(
        captures(&recording),
        ["capture.full", "capture.area", "capture.area_save", "capture.annotate", "capture.stop", "capture.pick", "capture.ocr"],
        "while it records: Stop, and no second recording"
    );
    assert!(
        captures(&Context { record: Program::Unset, ..recording }).contains(&"capture.stop"),
        "a running recording can always be stopped"
    );
    assert!(captures(&Context { captures: false, ..recording }).is_empty(), "without screencopy nothing shows");
}

/// The capture rows each have a glyph of their own, the two recordings included.
#[test]
fn every_capture_row_has_its_own_glyph() {
    let glyphs: Vec<char> = BUILTINS.iter().filter(|b| b.id.starts_with("capture.")).map(|b| b.glyph).collect();
    let mut unique = glyphs.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), glyphs.len(), "{glyphs:?}");
}

#[test]
fn a_key_for_an_unknown_builtin_is_noted_once_and_never_quoted() {
    let (_, notes) = build("[tools]\nkeys = { \"nope\" = \"a\", \"also.nope\" = \"b\", \"notes\" = \"n\" }\n", &all());
    assert_eq!(notes, ["tools: unknown built-in id in [tools] keys"]);
    let (_, notes) = build("[tools]\nkeys = { \"notes\" = \"n\", \"quick.shield\" = \"s\" }\n", &Context::default());
    assert!(notes.is_empty(), "known ids are fine, shown or not");
}

/// The letter each shown entry claimed, by built-in id or user entry name.
fn letter_of(cat: &Catalog, id: &str) -> Option<char> {
    cat.entries
        .iter()
        .find(|e| match e.kind {
            EntryKind::Builtin(b) => BUILTINS[b].id == id,
            EntryKind::User(_) => e.name == id,
        })
        .unwrap_or_else(|| panic!("{id} not shown"))
        .letter
}

#[test]
fn default_letters_are_the_table_s() {
    let c = Context { recording: false, ..all() };
    let (cat, _) = build("", &c);
    let table = [
        ("capture.area", 'a'),
        ("capture.full", 'f'),
        ("capture.annotate", 'e'),
        ("capture.record", 'r'),
        ("capture.pick", 'p'),
        ("capture.ocr", 'o'),
        ("quick.wifi", 'w'),
        ("quick.bluetooth", 'b'),
        ("quick.vpn", 'v'),
        ("quick.shield", 'h'),
        ("dnd", 'd'),
        ("keep_awake", 'z'),
        ("night_light", 'i'),
        ("shutdown", 's'),
        ("process.kill", 'k'),
        ("lock", 'l'),
        ("power", 'q'),
        ("notes", 'n'),
        ("timer", 't'),
        ("clipboard", 'c'),
        ("emoji", 'm'),
        ("diag.usb_events", 'u'),
        ("diag.usb_reset", 'x'),
        ("diag.preset.errors", 'j'),
    ];
    assert_eq!(cat.entries.len(), BUILTINS.len() - 1, "every built-in but Stop");
    for e in &cat.entries {
        let EntryKind::Builtin(b) = e.kind else { panic!("a user entry") };
        let id = BUILTINS[b].id;
        let want = table.iter().find(|(t, _)| *t == id).map(|(_, l)| *l);
        assert_eq!(e.letter, want, "{id}");
    }
}

#[test]
fn stop_takes_record_s_letter_while_recording() {
    let (cat, _) = build("", &all());
    assert_eq!(letter_of(&cat, "capture.stop"), Some('r'));
}

#[test]
fn a_taken_letter_leaves_the_later_claimant_without_one() {
    // Utilities (order 30) comes after Quick settings (10).
    let (cat, _) = build("[[tools.entry]]\nname = \"Mine\"\ncategory = \"Utilities\"\nrun = [\"true\"]\nkey = \"w\"\n", &all());
    assert_eq!(letter_of(&cat, "Mine"), None);
    assert_eq!(letter_of(&cat, "quick.wifi"), Some('w'));
    // At the root, the entry is in the Pinned section, which claims first.
    let (cat, _) = build("[[tools.entry]]\nname = \"Mine\"\nrun = [\"true\"]\nkey = \"w\"\n", &all());
    assert_eq!(letter_of(&cat, "Mine"), Some('w'));
    assert_eq!(letter_of(&cat, "quick.wifi"), None);
    // `[tools] keys` overrides a built-in's default and frees it.
    let (cat, _) = build("[tools]\nkeys = { \"quick.vpn\" = \"w\" }\n", &all());
    assert_eq!(letter_of(&cat, "quick.vpn"), None, "Wi-Fi comes first in Quick settings");
    let (cat, _) = build("[tools]\nkeys = { \"quick.wifi\" = \"y\" }\n", &all());
    assert_eq!(letter_of(&cat, "quick.wifi"), Some('y'));
    // A pinned built-in claims before its category's rows.
    let (cat, _) = build("[tools]\nroot = [\"quick.vpn\"]\nkeys = { \"quick.vpn\" = \"w\" }\n", &all());
    assert_eq!(letter_of(&cat, "quick.vpn"), Some('w'));
    assert_eq!(letter_of(&cat, "quick.wifi"), None);
}

#[test]
fn hidden_tools_free_their_letters() {
    let (cat, _) = build(
        "[tools]\nhide = [\"quick.wifi\"]\n[[tools.entry]]\nname = \"Mine\"\ncategory = \"Utilities\"\nrun = [\"true\"]\nkey = \"w\"\n",
        &all(),
    );
    assert_eq!(letter_of(&cat, "Mine"), Some('w'));
}

#[test]
fn builtin_categories_have_their_hues() {
    use crate::grid::Hue;
    let text = (0..9).map(|i| format!("[[tools.category]]\nname = \"U{i}\"\n")).collect::<String>()
        + "[[tools.category]]\nname = \"System\"\norder = 5\n";
    let (cat, _) = build(&text, &all());
    let hue = |name: &str| cat.categories.iter().find(|k| k.name == name).unwrap().hue;
    for (name, h) in [
        ("Quick settings", Hue::Blue),
        ("Control center", Hue::Purple),
        ("Utilities", Hue::Cyan),
        ("Captures", Hue::Orange),
        ("System", Hue::Yellow),
        ("Session", Hue::Red),
        ("Diagnostics", Hue::Green),
    ] {
        assert_eq!(hue(name), Some(h), "{name}");
    }
    let cycle = [Hue::Blue, Hue::Cyan, Hue::Green, Hue::Yellow, Hue::Orange, Hue::Red, Hue::Purple];
    for i in 0..9 {
        assert_eq!(hue(&format!("U{i}")), Some(cycle[i % 7]), "U{i}");
    }
}

#[test]
fn lost_letters_counts_the_claimants_left_without_theirs() {
    let (cat, _) = build("", &all());
    assert_eq!(cat.lost_letters(&tools("")), 0, "the table's letters never collide");
    let text = "[[tools.entry]]\nname = \"Mine\"\ncategory = \"Utilities\"\nrun = [\"true\"]\nkey = \"w\"\n\
                [[tools.entry]]\nname = \"Also\"\ncategory = \"Utilities\"\nrun = [\"true\"]\nkey = \"b\"\n\
                [[tools.entry]]\nname = \"Free\"\ncategory = \"Utilities\"\nrun = [\"true\"]\nkey = \"y\"\n";
    let (cat, _) = build(text, &all());
    assert_eq!(cat.lost_letters(&tools(text)), 2, "Mine and Also lost theirs; Free kept its own");
}

/// The Wallpaper entry runs only with `[wallpaper]` set (dim without, see `tests/dim.rs`); it
/// sits in Utilities with no default letter, and its names are read at drill-in like a `choices_cmd`.
#[test]
fn the_wallpaper_entry_is_dim_without_a_dir() {
    let (cat, _) = build("", &Context::default());
    let off = cat.entries.iter().find(|e| e.key == "tool:builtin:wallpaper.pick").expect("the dim entry");
    assert_eq!(off.blocked, Some(Blocked::Folder), "off: dim, never a level to open");
    let (cat, _) = build("", &Context { wallpaper: true, ..Context::default() });
    let e = cat.entries.iter().find(|e| e.key == "tool:builtin:wallpaper.pick").expect("the entry");
    assert_eq!(e.name, "Wallpaper");
    assert_eq!(e.category.map(|k| cat.categories[k].name.as_str()), Some("Utilities"));
    assert_eq!(e.choices, Choices::Command);
    assert_eq!(e.letter, None, "no default letter: [tools] keys gives one");
    assert!(!e.confirm && e.ask.is_none());
}

/// A file name is never a row of the flat search: the entry is, its names never.
#[test]
fn a_wallpaper_name_is_never_in_the_flat_search() {
    let (cat, _) = build("", &Context { wallpaper: true, ..Context::default() });
    let at = cat.entries.iter().position(|e| e.key == "tool:builtin:wallpaper.pick").unwrap();
    let rows: Vec<Flat> = cat.flat().into_iter().filter(|f| f.entry == at).collect();
    assert_eq!(rows, [Flat { entry: at, choice: None }]);
}

#[test]
fn quick_settings_entry_comes_first_and_opens_the_top() {
    let b = &BUILTINS[0];
    assert_eq!((b.id, b.label, b.description), ("quick", "Quick settings", "Open the quick settings panel"));
    assert_eq!(b.action, BuiltinAction::Quick(QuickVerb::Top));
    assert!(shown(b, &Context { quick: true, ..Context::default() }) && !shown(b, &Context::default()), "with the quick module only");
}

#[test]
fn tools_shield_goes_through_the_quick_verb() {
    let b = BUILTINS.iter().find(|b| b.id == "quick.shield").unwrap();
    assert_eq!(b.action, BuiltinAction::Quick(QuickVerb::Shield));
    assert!(shown(b, &Context { shield: true, ..Context::default() }), "with Shield");
    assert!(!shown(b, &Context { quick: true, ..Context::default() }), "the quick module alone is not enough");
}

#[test]
fn quick_sound_description_says_volume() {
    let b = BUILTINS.iter().find(|b| b.id == "quick.sound").unwrap();
    assert_eq!(b.description, "Set the volume in quick settings");
}

// The rows that reach what a key reaches: the notification history, the Voice tab, read and dictate.

fn builtin(id: &str) -> &'static Builtin {
    BUILTINS.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("no built-in {id}"))
}

fn shows(id: &str, c: &Context) -> bool {
    shown(builtin(id), c)
}

#[test]
fn notifications_entry_follows_the_module() {
    let b = builtin("notifications");
    assert_eq!((b.label, b.description), ("Notifications", "Open the notification history"));
    assert_eq!(b.action, BuiltinAction::Popup(PopupVerb::Notifications));
    assert_eq!(b.action.request(), Some(Request::Popup(PopupVerb::Notifications)));
    assert!(!shows("notifications", &Context::default()));
    assert!(shows("notifications", &Context { notifications: true, ..Context::default() }));
}

#[test]
fn voice_tab_entry_is_always_shown() {
    let b = builtin("tab.voice");
    assert_eq!((b.label, b.description), ("Voice", "Open the control center's Voice tab"));
    assert_eq!(b.tab_slug(), Some("voice"));
    for (tts, stt) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(shows("tab.voice", &Context { tts, stt, ..Context::default() }), "{tts} {stt}");
    }
}

#[test]
fn read_and_dictate_follow_tts_and_stt() {
    for (tts, stt) in [(false, false), (true, false), (false, true), (true, true)] {
        let c = Context { tts, stt, ..Context::default() };
        assert_eq!(shows("voice.read", &c), tts, "read with tts {tts}, stt {stt}");
        assert_eq!(shows("voice.dictate", &c), stt, "dictate with tts {tts}, stt {stt}");
    }
    assert_eq!((builtin("voice.read").label, builtin("voice.read").description), ("Read selection", "Read the selected text aloud"));
    assert_eq!((builtin("voice.dictate").label, builtin("voice.dictate").description), ("Dictate", "Turn your speech into text"));
}

#[test]
fn voice_entries_replay_their_verbs() {
    assert_eq!(builtin("voice.read").action.request(), Some(Request::Read(ReadVerb::Selection)));
    assert_eq!(builtin("voice.dictate").action.request(), Some(Request::Dictate(DictateVerb::Toggle)));
    // The other built-ins replay no wire request from here.
    assert_eq!(builtin("notes").action.request(), None);
    assert_eq!(builtin("tab.home").action.request(), None);
}

#[test]
fn tab_entries_use_full_tab_names() {
    let appearance = builtin("tab.appearance");
    assert_eq!((appearance.label, appearance.description), ("Appearance", "Open the control center's Appearance tab"));
    let diagnostics = builtin("tab.diagnostics");
    assert_eq!(diagnostics.label, "Diagnostics");
    assert!(
        diagnostics.description.contains("Diagnostics") && !diagnostics.description.contains("Diag tab"),
        "{}",
        diagnostics.description
    );
}

#[test]
fn schedule_power_off_label() {
    let b = builtin("shutdown");
    assert_eq!(b.label, "Schedule power off");
    assert_eq!(b.action, BuiltinAction::Shutdown, "the id and the action stay");
}

mod dim;

/// "Reload the bar" asks for a second Enter: it restarts the daemon (the notification and clipboard
/// histories go), and once used it sits in Recent, under a reflex Enter.
#[test]
fn reload_asks_for_a_second_enter() {
    let (cat, _) = build("", &Context::default());
    let reload = cat.entries.iter().find(|e| e.name == "Reload the bar").unwrap();
    assert!(reload.confirm && !reload.has_state && reload.letter.is_none());
}
