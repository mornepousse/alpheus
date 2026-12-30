//! The managed control-center window's guardrails: its files log fixed words only (the ten
//! below), never a command, tool, tab, path or token, and signal nothing but the terminal the
//! daemon started, through its handle. Separate from `guardrails.rs`, which sits at its ceiling.

use alpheus_bar::input::button::Button;
use alpheus_ipc::backends::sound::volume::Volume;
use std::path::Path;

#[path = "support/files.rs"]
mod files;
use files::files_under;
#[path = "support/code.rs"]
mod code;
use code::production_code;

/// Every line `src/features/center/` may write.
const WORDS: [&str; 11] = [
    "center: opened",
    "center: focused",
    "center: focus failed",
    "center: closed",
    "center: ended",
    "center: busy",
    "center: switch not delivered",
    "center: terminal not started",
    "center: terminal not found",
    "center: not watched",
    "center: starting",
];

/// The production code of every file of `src/features/center/` and of the pure half that left it,
/// `alpheus-settings/src/center/` (its tests dropped, comment lines blanked), with the file's name.
fn center_code() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features/center");
    let moved = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-settings/src/center");
    let (glue, pure) = (files_under(&dir), files_under(&moved));
    assert!(glue.len() >= 3 && !pure.is_empty(), "the center's files were found: {} {}", glue.len(), pure.len());
    glue.into_iter()
        .chain(pure)
        .filter(|(p, _)| !files::is_test_file(p))
        .map(|(p, t)| {
            let prod = production_code(&t);
            let code: Vec<&str> = prod.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            (p.file_name().unwrap().to_string_lossy().into_owned(), code.join("\n"))
        })
        .collect()
}

/// The text between the parentheses of each `log(` call, balanced.
fn log_args(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices("log(") {
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let (mut depth, mut end) = (0u32, code.len());
        for (i, c) in code[at + 3..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = at + 3 + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(code[at + 4..end].trim().to_string());
    }
    out
}

#[test]
fn center_logs_only_fixed_words() {
    let mut seen = Vec::new();
    for (name, code) in center_code() {
        for arg in log_args(&code) {
            let word = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"'));
            assert!(word.is_some_and(|w| WORDS.contains(&w)), "a log call in {name} that is not one of the fixed words: log({arg})");
            seen.push(arg);
        }
        for p in ["eprintln!(", "println!(", "dbg!(", "log::write(", ".unwrap()", ".expect(", "panic!("] {
            assert!(!code.contains(p), "{p} in features/center/{name}");
        }
    }
    for w in WORDS {
        assert!(seen.iter().any(|a| a.trim_matches('"') == w), "the word {w:?} is never logged: drop it from the list");
    }
}

/// The window is ended by its handle only: SIGTERM to the child's own group through
/// `Watched::terminate`, in `run.rs`; no signal call, pattern or `/proc` read of its own.
#[test]
fn center_signals_only_the_terminal_it_started() {
    let mut terminates = Vec::new();
    for (name, code) in center_code() {
        for p in [
            "kill(",
            "killpg",
            "SIGTERM",
            "SIGKILL",
            "SIGINT",
            "libc::",
            "pkill",
            "killall",
            "pgrep",
            "pidof",
            "/proc",
            "Command::new",
            ".interrupt()",
        ] {
            assert!(!code.contains(p), "{p} in features/center/{name}");
        }
        for _ in code.matches(".terminate()") {
            terminates.push(name.clone());
        }
    }
    assert_eq!(terminates, ["run.rs"], "one close, on our own child's handle");
}

/// A full bar, as `guardrails.rs`'s: every module shown, with the data that draws its zones.
fn full_bar() -> alpheus_bar::state::bar::Bar {
    use alpheus_bar::state::{bar::Bar, msg::Msg};
    use alpheus_compositor::state::{compositor_state::CompositorState, window::Window, workspace::Workspace};
    use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
    use alpheus_sources::bluetooth::bt_device::BtDevice;
    use alpheus_sources::bluetooth::bt_state::BtState;
    use alpheus_sources::network::link::Link;
    use alpheus_sources::network::net_state::NetState;
    use alpheus_sources::network::reach::Reach;
    use alpheus_sources::resources::sample::Sample;
    use alpheus_sources::sound::sound_state::SoundState;
    use alpheus_vocab::power::{battery::Battery, charge::Charge, power_state::PowerState};
    use alpheus_vocab::privacy::{capture::Capture, indicator::Indicator};
    let ws = |name: &str, output: &str, windows: u16, visible: bool| Workspace {
        name: name.into(),
        reference: name.into(),
        output: output.into(),
        windows,
        urgent: false,
        visible,
        focused: visible,
    };
    let mut b = Bar::new(BarConfig { modules: ModuleId::ALL.to_vec(), ..BarConfig::default() });
    b.apply(Msg::Compositor(Some(CompositorState {
        workspaces: vec![ws("1", "eDP-1", 1, true), ws("2", "eDP-1", 0, false), ws("3", "HDMI-A-1", 2, true)],
        window: Some(Window { class: "firefox".into(), title: "t".into() }),
        toplevels: vec![],
        layout: Some("English (US)".into()),
        mode: Some("resize".into()),
        ..CompositorState::default()
    })));
    b.apply(Msg::Sound(Some(SoundState { sink: Some(Volume { percent: 50, muted: false }), ..SoundState::default() })));
    b.apply(Msg::Network(Some(NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Full, connectivity: 0 })));
    b.apply(Msg::Bluetooth(Some(BtState::On { devices: vec![BtDevice { name: "CasqueBT".into(), battery: Some(72) }] })));
    b.apply(Msg::Battery(Some(PowerState { laptop: Some(Battery { percent: 60, charge: Charge::Discharging }), ..Default::default() })));
    b.apply(Msg::Resources(Sample { cpu: Some(12), memory: Some(61), temperature: Some(60), ..Sample::default() }));
    let mic = Capture { mic: Indicator { names: vec!["firefox".into()], unnamed: false }, ..Capture::default() };
    b.privacy = alpheus_bar::state::capture_view::CaptureView::new(mic, false);
    b
}

/// Every zone of a full bar with the DEFAULT `[actions] open_tab`, every button, with the quick panel
/// and without it: the tab clicks ask the managed window for one of the control center's tabs (never a
/// preset or a tool), and every command is on the allowlist, none of them `alpheus` in any form (bar the
/// shipped `alpheus-wm` workspace command, whose arguments are checked too) (a
/// `foot -e alpheus --tab …` would be a regression).
#[test]
fn a_default_bar_click_only_asks_the_window_for_a_tab() {
    use alpheus_bar::input::actions::{ClickAction, action};
    use alpheus_config::bar::module_id::ModuleId;
    let mut without_quick = full_bar();
    without_quick.config.modules.retain(|m| *m != ModuleId::Quick);
    let allowed = [
        "foot -e btop",
        "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+",
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%-",
        "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle",
    ];
    let mut asked = 0;
    for b in [full_bar(), without_quick] {
        assert!(b.config.actions.open_tab.is_none(), "the default");
        for output in ["eDP-1", "HDMI-A-1"] {
            let g = b.grid(output, 240);
            for z in g.zones() {
                for bt in [Button::Left, Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
                    match action(&b, output, &z.target, bt) {
                        Some(ClickAction::Center(ask)) => {
                            match ask.tab.as_deref() {
                                Some(tab) => assert!(["power", "sound", "network", "bluetooth", "diagnostics"].contains(&tab), "{tab}"),
                                // No tab only from the quick button's right click: the window as it opens.
                                None => assert!(
                                    z.target == alpheus_bar::layout::target::Target::Module(ModuleId::Quick) && bt == Button::Right,
                                    "a bar click without a tab: {:?} {bt:?}",
                                    z.target
                                ),
                            }
                            assert_eq!(ask.then, None, "no preset or tool from a bar click");
                            asked += 1;
                        }
                        Some(ClickAction::Run(argv)) => {
                            let line = argv.as_slice().join(" ");
                            // The shipped workspace command is the one program named alpheus-*; nothing else
                            // on the line, and no other program, may mention alpheus.
                            let rest = if argv.program() == "alpheus-wm" { argv.args() } else { argv.as_slice() };
                            assert!(!rest.join(" ").contains("alpheus"), "{line}");
                            assert!(!line.to_lowercase().contains("dpms"), "{line}");
                            assert!(
                                line.starts_with("alpheus-wm workspace ") || allowed.contains(&line.as_str()),
                                "outside the allowlist: {line}"
                            );
                        }
                        None => {}
                    }
                }
            }
        }
    }
    assert!(asked >= 4, "the tab clicks were reached: {asked}");
}
