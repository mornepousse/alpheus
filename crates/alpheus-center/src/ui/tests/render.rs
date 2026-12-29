//! Tests of the drawing (`render.rs`, `row.rs`, `overlays.rs`): each tab and overlay drawn on a
//! `TestBackend` at fixed sizes, in both layouts, with the clickable regions it records and the
//! snapshots of the whole screens. Nothing here runs a tool; the data is the hand-written values
//! `ready_app` holds (plus a parsed profiles constant), not a recording.

use crate::app::center::App;
use crate::app::center::testing::{app, node, ready_app};
use crate::input::keymap::Keymap;
use crate::run::worker::op::Op;
use crate::run::worker::update::Update;
use crate::state::tab::Tab;
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::render::{Chrome, MIN_H, MIN_W, render, shortcut_pairs};
use crate::ui::testing::draw;
use crate::ui::{row, testing};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

#[test]
fn the_selected_tab_sits_on_selection_and_the_title_stays_accent() {
    let a = ready_app();
    let tab = draw(&a, 80, 24).1.find(Target::Tab(a.tab)).unwrap();
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    t.draw(|f| {
        render(f, &a);
    })
    .unwrap();
    let cell = &t.backend().buffer()[(tab.x + 1, tab.y)];
    assert_eq!((cell.fg, cell.bg), (a.theme.fg, a.theme.selection), "a selected tab is on selection");
    assert_ne!(a.theme.selection, a.theme.accent, "the test bites only if the two differ");
}
use crate::config::keys::KeysConfig;
use crate::state::item::slider_id::SliderId;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use crate::state::overlay::palette::Palette;
use alpheus_common::backends::power::action::PowerAction;
use std::collections::BTreeMap;
use std::time::Instant;

#[test]
fn home_frame() {
    let (rows, _) = draw(&ready_app(), 80, 24);
    assert!(rows[0].contains(" 1 Home ") && rows[0].contains(" 5 Power "));
    assert!(
        rows[0].contains(" 7 Theme ") && rows[0].contains(" 8 Diag ") && rows[0].contains(" 9 Prefs") && rows[0].contains(" 4 BT "),
        "nine tabs in 80 columns: {:?}",
        rows[0]
    );
    assert!(!rows[0].contains("alpheus"), "the brand gives way to the ninth tab at 80 columns: {:?}", rows[0]);
    assert!(rows[2].starts_with(" ▶ Volume"), "{:?}", rows[2]);
    assert!(rows[2].contains("  62 %"));
    assert!(rows[4].contains("Brightness") && rows[4].contains("  20 %"));
    assert!(rows[6].contains("Wi-Fi") && rows[6].contains("[■] on"));
    assert!(rows[10].contains("Do not disturb") && rows[10].contains("[ ] off"));
    assert!(rows[14].contains("Power profile") && rows[14].contains("Balanced"));
    assert!(rows[22].contains("Home · ready"));
    assert!(rows[23].contains("q Quit  F1 Help  Ctrl+P Palette  Esc Back"), "{:?}", rows[23]);
    assert!(rows[23].contains("Space Toggle"));
}

#[test]
fn proportional_slider_bar() {
    let (rows, _) = draw(&ready_app(), 80, 24);
    // 62 % of 24 cells = 15 full.
    assert!(rows[2].contains(&format!("{}{}", "█".repeat(15), "░".repeat(9))), "{:?}", rows[2]);
}

#[test]
fn clickable_regions() {
    let (_, hits) = draw(&ready_app(), 80, 24);
    let sound = hits.find(Target::Tab(Tab::Sound)).unwrap();
    assert_eq!((sound.y, sound.width), (0, 9), "the short titles of the 80-column bar keep their trailing space");
    let full = draw(&ready_app(), 100, 24).1.find(Target::Tab(Tab::Sound)).unwrap();
    assert_eq!(full.width, 8, "the nine full titles of a 100-column bar lose it");
    let wide = draw(&ready_app(), 120, 24).1.find(Target::Tab(Tab::Sound)).unwrap();
    assert_eq!(wide.width, 9, "with room they keep it");
    assert_eq!(hits.find(Target::Slider { item: 0 }), Some(Rect::new(23, 2, 24, 1)));
    assert_eq!(hits.at(30, 2).map(|h| h.1), Some(Target::Slider { item: 0 }));
    assert_eq!(hits.at(5, 6).map(|h| h.1), Some(Target::Item(2)));
    assert!(hits.find(Target::ProfileOption(2)).is_some());
}

#[test]
fn loading_and_failure() {
    let (rows, _) = draw(&app(), 80, 24);
    assert!(rows[2].contains('…'));
    let mut a = ready_app();
    a.data.brightness = Loadable::Failed("brightnessctl not found".into());
    let (rows, hits) = draw(&a, 80, 24);
    assert!(rows[4].contains("✗ brightnessctl not found"));
    assert!(hits.find(Target::Slider { item: 1 }).is_none());
}

#[test]
fn the_sound_tab_shows_both_lists_the_mixer_button_and_its_hints() {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    let (rows, hits) = draw(&a, 80, 24);
    let all = rows.join("\n");
    for expected in ["Outputs", "● CasqueBT", "Dock D6000 Dell", "Inputs", "● Stereo Microphone", "[ Per-app mixer ]"] {
        assert!(all.contains(expected), "{expected} missing:\n{all}");
    }
    assert!(hits.find(Target::Slider { item: 2 }).is_some());
    assert!(hits.find(Target::Item(3)).is_some(), "clickable button");
    assert!(rows[23].contains("Enter Default"));
}

#[test]
fn network_bluetooth_power_tabs() {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(all.contains("Active connections") && all.contains("MON_WIFI_1") && all.contains("[ More… ]"));
    a.go_tab(Tab::Bluetooth, Instant::now());
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(
        all.contains("Paired devices") && all.contains("CasqueBT") && all.contains("Example Mouse") && all.contains("[ Pair a device ]")
    );
    a.go_tab(Tab::Power, Instant::now());
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(all.contains("[ Lock ]") && all.contains("[ Power off ]"));
}

#[test]
fn search_row() {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    a.search.editing = true;
    a.search.text = "casq".into();
    let (rows, _) = draw(&a, 80, 24);
    assert!(rows[2].contains("Search: casq▏"));
    assert!(!rows.join("\n").contains("Dock D6000 Dell"));
    assert!(rows[23].contains("Enter Confirm") && rows[23].contains("Esc Clear"));
}

#[test]
fn error_in_the_status_line() {
    let mut a = ready_app();
    a.warn("invalid config.toml: x".into());
    assert!(draw(&a, 80, 24).0[22].contains("✗ invalid config.toml: x"));
    // A successful action does not clear the startup warning.
    a.on_update(Update::Done(Op::SetWifi(false), Ok(())), Instant::now());
    assert!(draw(&a, 80, 24).0[22].contains("✗ invalid config.toml: x"), "{:?}", draw(&a, 80, 24).0[22]);
    a.status.error = Some("Wi-Fi: boom".into());
    let line = &draw(&a, 100, 24).0[22];
    assert!(line.contains("✗ Wi-Fi: boom") && line.contains("✗ invalid config.toml: x"), "{line:?}");
}

#[test]
fn reconfigured_key_shown() {
    let mut b = BTreeMap::new();
    b.insert("palette".to_string(), vec!["ctrl+k".to_string()]);
    let mut a = ready_app();
    a.keymap = Keymap::from_config(&KeysConfig { dvorak_nav: true, bindings: b }).unwrap();
    assert!(draw(&a, 80, 24).0[23].contains("Ctrl+K Palette"));
}

#[test]
fn shortcut_bar_never_cut_mid_word() {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    let (rows, _) = draw(&a, 80, 24);
    let bar = &rows[23];
    // "Open" must never appear truncated as "Ope".
    assert!(!bar.contains("Enter Ope ") || bar.contains("Enter Open"), "{bar:?}");
}

#[test]
fn small_sizes_never_panic() {
    let a = ready_app();
    for (w, h) in [(1, 1), (10, 3), (29, 24), (80, 7), (30, 8), (31, 9), (200, 60)] {
        let (rows, _) = draw(&a, w, h);
        if w < MIN_W || h < MIN_H {
            assert!("alpheus: window too small".starts_with(rows[0].trim_end()), "{:?}", rows[0]);
        }
    }
    let (rows, _) = draw(&a, 10, 3);
    assert_eq!(rows[0], "alpheus: w");
}

#[test]
fn scrolling_keeps_the_focus_visible() {
    let mut a = ready_app();
    if let Loadable::Ready(st) = &mut a.data.audio {
        st.sinks = (0..30).map(|i| node(i, &format!("Output {i}"), 50, i == 0)).collect();
    }
    a.go_tab(Tab::Sound, Instant::now());
    a.focus = 29;
    let (rows, hits) = draw(&a, 80, 12);
    let all = rows.join("\n");
    assert!(all.contains("Output 29"), "{all}");
    assert!(!all.contains("Output 0 "), "the top of the list has scrolled away");
    assert!(hits.find(Target::Slider { item: 29 }).is_some());
    assert_eq!(a.items()[29], crate::state::item::Item::Slider(SliderId::Node(29)));
}

// ── Displays tab ─────────────────────────────────────────────────

use crate::app::center::tabs::displays::SaveDialog;

fn displays_tab() -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Displays, Instant::now());
    a.take_requests();
    a
}

#[test]
fn displays_tab_rendering() {
    let mut a = displays_tab();
    a.focus = 2; // Alpha
    let (rows, hits) = draw(&a, 100, 28);
    let all = rows.join("\n");
    for expected in [
        "Profiles",
        " Laptop seul ",
        " Bureau ",
        " + Save current ",
        "MAP",
        "DISPLAYS",
        "1 Laptop",
        "2 Alpha",
        "DVI-I-1 ⚠",
        "3 Bravo",
        "1920×1080@240",
        "position 0, 1080",
        "origin",
        "right of Alpha",
    ] {
        assert!(all.contains(expected), "{expected} missing:\n{all}");
    }
    assert!(all.contains('●'), "the map marks the focused screen:\n{all}");
    assert!(hits.find(Target::DisplayProfile(2)).is_some());
    assert!(hits.find(Target::OutputToggle(3)).is_some());
    assert!(rows[27].contains("Space  Toggle"), "{:?}", rows[27]);
    assert!(draw(&a, 120, 28).0[27].contains("Enter  Adjust"));
    assert!(!all.contains("scale 1.0"), "the scale gives way to the placement at 100 columns:\n{all}");
    assert!(draw(&a, 120, 28).0.join("\n").contains("scale 1.0"), "and comes back when the body has room");
    a.focus = 0;
    // The hint row, not the layout: at 100 columns the keycaps stop before "Enter  Apply".
    assert!(draw(&a, 120, 28).0[27].contains("Enter  Apply"));
}

/// An 87 by 26 window: a 67-column body beside the rail. Every output's placement is whole.
#[test]
fn displays_fit_an_87_by_26_window() {
    let mut a = displays_tab();
    a.focus = 2;
    let (rows, _) = draw(&a, 87, 26);
    for (row, place) in [("1 Laptop", "position 0, 1080"), ("2 Alpha", "origin"), ("3 Bravo", "right of Alpha")] {
        let line =
            rows.iter().find(|r| r.contains(row) && r.contains("[■]")).unwrap_or_else(|| panic!("{row} missing:\n{}", rows.join("\n")));
        assert!(line.contains(place), "{place:?} in {line:?}");
        assert!(!line.contains('…'), "{line:?}");
    }
}

#[test]
fn last_screen_greyed_out() {
    let mut a = displays_tab();
    a.data.displays = Loadable::Ready(vec![alpheus_ipc::displays::testing::machine()[0].clone()]);
    assert!(draw(&a, 100, 28).0.join("\n").contains("[■] only on"));
}

/// Under any compositor the tab shows what the daemon says, as it says it: its absence, a daemon
/// too old, its status; the profiles stay visible.
#[test]
fn daemon_absent_shows_its_message() {
    use crate::app::center::testing::FakeDisplays;
    use crate::run::worker::domain::Domain;
    use crate::run::worker::fetch::fetch;
    use alpheus_ipc::displays::wire::Snapshot;
    use alpheus_ipc::displays::wire::status::Status;
    use alpheus_ipc::displays::wire::trial_state::TrialState;
    use std::sync::Arc;
    let dir = alpheus_common::temp_path::TempPath::new("ui-daemon-absent");
    let mut b = crate::backends::set::Backends::system_isolated(Arc::new(crate::exec::fake::FakeExecutor::new()), dir.to_path_buf());
    let fake = Arc::new(FakeDisplays::default());
    b.displays = fake.clone();
    let off = |status| Ok(Snapshot { status, outputs: Vec::new(), trial: TrialState::None });
    for (answer, shown) in [
        (Err("the alpheus daemon is not running".to_string()), "✗ the alpheus daemon is not running"),
        (off(Status::Off), "✗ displays are off in bar.toml"),
        (off(Status::NoManager), "✗ the compositor has no output management"),
    ] {
        *fake.snapshot.lock().unwrap() = answer;
        let mut a = displays_tab();
        a.on_update(fetch(&b, Domain::Displays), Instant::now());
        let all = draw(&a, 100, 24).0.join("\n");
        assert!(all.contains(shown), "{shown}:\n{all}");
        assert!(all.contains(" Bureau "), "the profiles stay visible");
        assert!(!all.contains("1 Laptop"), "no output listed");
    }
    let mut a = displays_tab();
    a.data.displays = Loadable::Loading;
    assert!(draw(&a, 80, 24).0.join("\n").contains('…'));
}

#[test]
fn scaled_map() {
    use crate::views::displays::map::{MAP_ROWS, map_canvas};
    use alpheus_ipc::displays::testing::{ALPHA, BRAVO, machine, on};
    let text = |g: &Vec<Vec<Option<(char, bool)>>>| -> Vec<String> {
        g.iter().map(|r| r.iter().map(|c| c.map_or(' ', |(ch, _)| ch)).collect()).collect()
    };
    let g = map_canvas(&machine(), Some("HDMI-A-1"), 76);
    let lines = text(&g);
    assert!(lines.len() <= usize::from(MAP_ROWS));
    let all = lines.join("\n");
    assert!(all.contains("Alpha") && all.contains("Bravo") && all.contains("Laptop"), "{all}");
    for n in ["1", "2", "3"] {
        assert!(all.contains(n), "number {n}:\n{all}");
    }
    assert!(g.iter().flatten().flatten().any(|(ch, foc)| *ch == '●' && *foc), "● on Bravo");
    let g = map_canvas(&[on("DP-1", ALPHA, 1920, 1080, 0, 0), on("DP-2", BRAVO, 1920, 1080, 1920, 0)], None, 20);
    assert!(!g.is_empty() && g.iter().all(|r| r.len() <= 20), "bounded by the width");
    assert!(map_canvas(&[], None, 76).is_empty());
    assert!(map_canvas(&machine(), None, 2).is_empty(), "too narrow: nothing");
}

#[test]
fn keep_these_settings_dialog() {
    let mut a = displays_tab();
    a.toggle_output("DVI-I-1", Instant::now());
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(all.contains("Keep these settings?") && all.contains("Alpha disabled") && all.contains("Alpha: off"), "{all}");
    assert!(all.contains("⚠ DisplayLink output: known freeze risk on this machine"), "{all}");
    assert!(all.contains("Applying…") && all.contains("[ Cancel ]") && all.contains("[ Keep ]"), "{all}");
    let r = a.take_requests();
    let Some(crate::run::worker::request::Request::Do(op)) = r.into_iter().next() else { panic!() };
    a.on_update(Update::Done(op, Ok(())), Instant::now());
    assert!(draw(&a, 80, 24).0.join("\n").contains("Automatic rollback in 15 s"));
    let (_, hits) = draw(&a, 80, 24);
    let (no, yes) = (hits.find(Target::ConfirmNo).unwrap(), hits.find(Target::ConfirmYes).unwrap());
    assert!(no.x < yes.x && no.y == yes.y, "Cancel on the left");
}

#[test]
fn keep_dialog_in_short_windows_keeps_the_countdown() {
    let mut a = displays_tab();
    a.apply_display_profile("Bureau", Instant::now());
    let r = a.take_requests();
    let Some(crate::run::worker::request::Request::Do(op)) = r.into_iter().next() else { panic!() };
    a.on_update(Update::Done(op, Ok(())), Instant::now());
    for h in [MIN_H, MIN_H + 1, 10] {
        let all = draw(&a, 80, h).0.join("\n");
        assert!(all.contains("Automatic rollback in 15 s"), "h={h}\n{all}");
        assert!(all.contains("⚠ DisplayLink output"), "h={h}\n{all}");
        assert!(all.contains("[ Cancel ]"), "h={h}\n{all}");
    }
}

#[test]
fn settings_panel() {
    let mut a = displays_tab();
    a.open_panel("HDMI-A-1", Instant::now());
    let (rows, hits) = draw(&a, 80, 24);
    let all = rows.join("\n");
    for expected in [
        "Settings — Bravo (HDMI-A-1)",
        "Mode",
        "1920×1080@240  2/2",
        "Scale",
        "Rotation",
        "0°",
        "Placement",
        "right of",
        "Reference",
        "Alpha",
        "Alignment",
        "top",
        "✗ no change",
        "[ Cancel ]",
        "[ Apply ]",
    ] {
        assert!(all.contains(expected), "{expected} missing:\n{all}");
    }
    assert!(hits.find(Target::PanelStep { field: crate::app::center::tabs::displays::PanelField::Align, dir: -1 }).is_some());
    // Origin: no more reference or alignment.
    if let Overlay::Panel(p) = &mut a.overlay {
        p.place = crate::app::center::tabs::displays::PlaceChoice::Origin;
    }
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(!all.contains("Reference") && all.contains("origin"), "{all}");
}

#[test]
fn profile_name_entry() {
    let mut a = displays_tab();
    a.overlay = Overlay::SaveProfile(SaveDialog { name: "Maison".into(), ..SaveDialog::default() });
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(all.contains("Save current") && all.contains("> Maison▏"), "{all}");
    a.overlay = Overlay::SaveProfile(SaveDialog { name: "Bureau".into(), replace: true, yes_focused: false });
    let all = draw(&a, 80, 24).0.join("\n");
    assert!(all.contains("Replace profile \"Bureau\"?") && all.contains("[ Replace ]"), "{all}");
}

#[test]
fn displays_never_panic_in_a_small_window() {
    let mut a = displays_tab();
    a.open_panel("eDP-1", Instant::now());
    let panel = a.overlay.clone();
    a.overlay = Overlay::None;
    a.toggle_output("DVI-I-1", Instant::now());
    let keep = a.overlay.clone();
    for o in [Overlay::None, panel, keep, Overlay::SaveProfile(SaveDialog::default())] {
        a.overlay = o;
        for (w, h) in [(30, 8), (31, 9), (40, 10), (50, 12), (200, 60)] {
            draw(&a, w, h);
        }
    }
}

#[test]
fn displays_snapshots() {
    let mut a = displays_tab();
    a.focus = 2;
    insta::assert_snapshot!("displays_list", draw(&a, 100, 28).0.join("\n"));
    a.open_panel("HDMI-A-1", Instant::now());
    insta::assert_snapshot!("displays_panel", draw(&a, 80, 24).0.join("\n"));
    a.overlay = Overlay::None;
    a.apply_display_profile("Bureau", Instant::now());
    insta::assert_snapshot!("displays_keep", draw(&a, 80, 24).0.join("\n"));
}

#[test]
fn help_screen() {
    let mut a = ready_app();
    a.overlay = Overlay::Help;
    let (rows, hits) = draw(&a, 80, 30);
    let all = rows.join("\n");
    assert!(all.contains("Command palette") && all.contains("Ctrl+P"));
    assert!(all.contains("Help — Esc to close"));
    assert_eq!(hits.at(40, 15).map(|h| h.1), Some(Target::Overlay));
}

#[test]
fn full_help_fits_in_80x26() {
    let mut a = ready_app();
    a.overlay = Overlay::Help;
    let (rows, _) = draw(&a, 80, 26);
    let all = rows.join("\n");
    assert!(all.contains("Help — Esc to close"), "{all}");
    assert!(all.contains("Mouse") && all.contains("click, drag, scroll"), "last row cut off:\n{all}");
    assert!(all.contains("Tabs 1 to 9") && all.contains("1, 2, 3, 4, 5, 6, 7, 8, 9"), "{all}");
    assert!(!all.contains("Tab Sound"), "the nine tabs fit on one line");
}

/// With every tab key unbound the help names no tab line at all, not an empty one.
#[test]
fn help_has_no_tab_line_when_every_tab_key_is_unbound() {
    let mut bindings = BTreeMap::new();
    for n in 1..=9 {
        bindings.insert(format!("tab_{n}"), Vec::new());
    }
    let mut a = ready_app();
    a.keymap = Keymap::from_config(&KeysConfig { dvorak_nav: true, bindings }).unwrap();
    a.overlay = Overlay::Help;
    let all = draw(&a, 80, 26).0.join("\n");
    assert!(all.contains("Help — Esc to close") && all.contains("Mouse"), "{all}");
    assert!(!all.contains("Tabs 1 to") && !all.contains("Tab Sound"), "{all}");
}

/// A focus past the last item (a list that just got shorter) leaves the rows on top instead of
/// scrolling them away.
#[test]
fn a_focus_with_no_row_leaves_the_rows_unscrolled() {
    let mut a = ready_app();
    a.focus = 99;
    let (rows, _) = draw(&a, 80, 24);
    assert!(rows[2].contains("Volume"), "{:?}", rows[2]);
}

#[test]
fn palette_screen() {
    let mut a = ready_app();
    a.overlay = Overlay::Palette(Palette { query: "wifi".into(), selected: 0 });
    let (rows, hits) = draw(&a, 80, 24);
    let all = rows.join("\n");
    assert!(all.contains("> wifi▏") && all.contains("Wi-Fi"));
    assert!(hits.find(Target::PaletteEntry(0)).is_some());
    a.overlay = Overlay::Palette(Palette { query: "zzz".into(), selected: 0 });
    assert!(draw(&a, 80, 24).0.join("\n").contains("no command"));
}

#[test]
fn palette_scrolls_to_the_selection() {
    let mut a = ready_app();
    let n = a.palette_matches().len();
    a.overlay = Overlay::Palette(Palette { query: String::new(), selected: n - 1 });
    let (rows, hits) = draw(&a, 80, 24);
    assert!(rows.join("\n").contains("Power off"), "last entry visible");
    assert!(hits.find(Target::PaletteEntry(n - 1)).is_some());
    assert!(hits.find(Target::PaletteEntry(0)).is_none());
}

#[test]
fn confirmation_screen() {
    let mut a = ready_app();
    a.overlay = Overlay::Confirm(Confirm { action: Asked::Session(PowerAction::Poweroff), yes_focused: false });
    let (rows, hits) = draw(&a, 80, 24);
    let all = rows.join("\n");
    assert!(all.contains("Power off?") && all.contains("[ Cancel ]") && all.contains("[ Confirm ]"));
    let no = hits.find(Target::ConfirmNo).unwrap();
    let yes = hits.find(Target::ConfirmYes).unwrap();
    assert!(no.x < yes.x && no.y == yes.y);
}

#[test]
fn corner_messages() {
    let mut a = ready_app();
    a.on_update(Update::Done(Op::SetWifi(false), Ok(())), Instant::now());
    let rows = draw(&a, 80, 24).0;
    assert!(rows[1].trim_end().ends_with("✓ Wi-Fi: off"), "{:?}", rows[1]);
}

#[test]
fn apply_greyed_out_if_refused() {
    let mut a = ready_app();
    a.go_tab(Tab::Displays, Instant::now());
    a.open_panel("HDMI-A-1", Instant::now());
    // Text color of "[ Apply ]" after rendering.
    let fg = |a: &App| {
        let r = draw(a, 80, 24).1.find(Target::PanelApply).unwrap();
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        t.draw(|f| {
            render(f, a);
        })
        .unwrap();
        t.backend().buffer()[(r.x + 2, r.y)].fg
    };
    assert_eq!(fg(&a), a.theme.muted, "no change: greyed out");
    if let Overlay::Panel(p) = &mut a.overlay {
        p.scale = alpheus_ipc::displays::scale::Scale(1250);
    }
    assert_ne!(fg(&a), a.theme.muted, "valid setting: active");
}

#[test]
fn overlays_never_panic_in_a_small_window() {
    let mut a = ready_app();
    for o in [
        Overlay::Help,
        Overlay::Palette(Palette::default()),
        Overlay::Confirm(Confirm { action: Asked::Session(PowerAction::Reboot), yes_focused: true }),
    ] {
        a.overlay = o;
        for (w, h) in [(30, 8), (31, 9), (40, 10)] {
            draw(&a, w, h);
        }
    }
}

// ── The rail's controls ──────────────────────────────────────────

fn buffer(a: &App, w: u16, h: u16) -> Buffer {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|f| {
        render(f, a);
    })
    .unwrap();
    t.backend().buffer().clone()
}

/// The tab's body alone, drawn with the rail chrome on a w×h area (a body below 64×20 keeps Home's rows).
fn rail_draw(a: &App, w: u16, h: u16) -> (Buffer, HitMap) {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    let mut hits = HitMap::default();
    row::render(&mut buf, area, a, &mut hits, Chrome::Rail, Some(testing::T));
    (buf, hits)
}

fn rail_buffer(a: &App, w: u16, h: u16) -> Buffer {
    rail_draw(a, w, h).0
}

fn rail_rows(a: &App, w: u16, h: u16) -> (Vec<String>, HitMap) {
    let (buf, hits) = rail_draw(a, w, h);
    ((0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect()).collect(), hits)
}

fn tab_app(t: Tab) -> App {
    let mut a = if t == Tab::Displays { displays_tab() } else { ready_app() };
    a.go_tab(t, Instant::now());
    a.take_requests();
    a
}

fn row_of(rows: &[String], needle: &str) -> usize {
    rows.iter().position(|r| r.contains(needle)).unwrap_or_else(|| panic!("{needle:?} missing:\n{}", rows.join("\n")))
}

#[test]
fn the_focused_row_is_a_band() {
    let mut a = tab_app(Tab::Sound);
    a.focus = 0;
    let (rows, hits) = draw(&a, 120, 36);
    assert!(!rows.join("\n").contains('▶'), "the rail has no arrow");
    let y = hits.find(Target::Item(0)).unwrap().y;
    let b = buffer(&a, 120, 36);
    let row = hits.find(Target::Item(0)).unwrap();
    for x in row.x..row.right() {
        assert_eq!(b[(x, y)].bg, a.theme.selection, "cell {x}");
    }
    assert_eq!((b[(row.x, y)].symbol(), b[(row.x, y)].fg), ("▌", a.theme.blue));
    // The row after it is not.
    let other = hits.find(Target::Item(1)).unwrap();
    assert_ne!(b[(other.x + 3, other.y)].bg, a.theme.selection);
}

#[test]
fn headings_take_the_tab_hue() {
    let a = tab_app(Tab::Network);
    let (rows, _) = draw(&a, 120, 36);
    let y = row_of(&rows, "ACTIVE CONNECTIONS");
    let b = buffer(&a, 120, 36);
    let x = rows[y].chars().position(|c| c == 'A').unwrap() as u16;
    assert_eq!(b[(x, y as u16)].fg, a.theme.cyan);
    assert!(rows[y].contains("ACTIVE CONNECTIONS ─"), "{:?}", rows[y]);
    let rule = rows[y].chars().position(|c| c == '─').unwrap() as u16;
    assert_eq!(b[(rule, y as u16)].fg, a.theme.raised);
}

#[test]
fn power_buttons_with_glyphs() {
    let mut a = tab_app(Tab::Power);
    a.focus = 1;
    let (rows, hits) = draw(&a, 120, 36);
    assert!(rows[row_of(&rows, "  󰌾  Lock")].trim_end().ends_with('󰁔'));
    for (glyph, label) in [("󰍃", "Log out"), ("󰜉", "Reboot"), ("󰐥", "Power off")] {
        let y = row_of(&rows, &format!("  {glyph}  {label}"));
        assert!(rows[y].trim_end().ends_with('󰁔'), "{:?}", rows[y]);
    }
    let b = buffer(&a, 120, 36);
    let r = hits.find(Target::Item(1)).unwrap();
    let drawn = (r.x + 2..).take_while(|&x| b[(x, r.y)].bg == a.theme.red).count() as u16;
    assert!(drawn >= 26, "the focused button is filled with red ({drawn})");
    assert_eq!(r.width, drawn + 2);
    let other = hits.find(Target::Item(0)).unwrap();
    assert_ne!(b[(other.x + 4, other.y)].bg, a.theme.red);
}

#[test]
fn power_tab_row_reads_power_profile() {
    let a = ready_app();
    let (rows, _) = rail_rows(&a, 80, 19);
    assert!(rows.iter().any(|r| r.contains("Power profile")) && !rows.iter().any(|r| r.contains("Energy profile")));
}

#[test]
fn profile_chips_take_the_shape() {
    let mut a = ready_app();
    a.theme.shape = crate::look::shape::Shape::Round;
    // Beside the rail Home is the dashboard; its rows (and their chips) show in a body below 64×20.
    let (rows, _) = rail_rows(&a, 80, 19);
    let line = &rows[row_of(&rows, "Power profile")];
    assert!(line.contains("\u{e0b6} Balanced \u{e0b4}"), "{line:?}");
    // The active chip's caps are the hue (Home: accent); a resting one's are `raised`.
    let b = rail_buffer(&a, 80, 19);
    let y = row_of(&rows, "Power profile") as u16;
    let col = |needle: &str| line[..line.find(needle).unwrap()].chars().count() as u16;
    assert_eq!(b[(col(" Balanced ") - 1, y)].fg, a.theme.accent);
    assert_eq!(b[(col(" Performance ") - 1, y)].fg, a.theme.raised);
}

#[test]
fn rail_tab_snapshots() {
    for (t, name) in [
        (Tab::Sound, "rail_sound"),
        (Tab::Network, "rail_network"),
        (Tab::Bluetooth, "rail_bluetooth"),
        (Tab::Power, "rail_power"),
        (Tab::Displays, "rail_displays"),
        (Tab::Appearance, "rail_theme"),
    ] {
        insta::assert_snapshot!(name, draw(&tab_app(t), 120, 36).0.join("\n"));
    }
}

/// An 87 by 26 window (a 67×20 body; the rail's 84×26 was set after measuring a real 87×26 window): nothing the classic layout showed whole is cut, the
/// controls are whole, and what is clickable is what is drawn.
#[test]
fn rail_controls_fit_an_87_by_26_window() {
    let cut = |rows: &[String]| assert!(!rows.join("\n").contains('…'), "a cut row:\n{}", rows.join("\n"));
    // Home's rows: sliders (gauge + tail), switches, profile chips. Beside the rail they show in a body
    // below 64×20 (else the dashboard, see `home::tests::an_87_by_26_window_shows_the_whole_dashboard`).
    let a = tab_app(Tab::Home);
    let (rows, hits) = rail_rows(&a, 67, 19);
    cut(&rows);
    let bar = hits.find(Target::Slider { item: 0 }).unwrap();
    let line = &rows[usize::from(bar.y)];
    let drawn: String = line.chars().skip(usize::from(bar.x)).take(usize::from(bar.width)).collect();
    assert!(drawn.contains('●') && drawn.chars().all(|c| "━●─".contains(c)), "{drawn:?}");
    assert!(line.contains("62%"), "{line:?}");
    assert!(rows[row_of(&rows, "Wi-Fi")].contains(" ON   ● "));
    assert!(rows[row_of(&rows, "Do not disturb")].contains(" ○  off "));
    let chips = &rows[row_of(&rows, "Power profile")];
    for name in ["Performance", "Balanced", "Power saver"] {
        assert!(chips.contains(name), "{chips:?}");
        assert!(
            hits.find(Target::ProfileOption(["Performance", "Balanced", "Power saver"].iter().position(|n| *n == name).unwrap())).is_some()
        );
    }
    // Sound: the lists whole, the button whole.
    let a = tab_app(Tab::Sound);
    let (rows, hits) = draw(&a, 87, 26);
    cut(&rows);
    for s in ["OUTPUTS", "Dock D6000 Dell", "CasqueBT", "INPUTS", "Stereo Microphone", "  󰝚  Per-app mixer"] {
        assert!(rows.join("\n").contains(s), "{s}");
    }
    assert!(hits.find(Target::Slider { item: 2 }).is_some());
    for (name, tail) in [("Dock D6000 Dell", "75%"), ("CasqueBT", "62%"), ("Stereo Microphone", "100%")] {
        let line = rows.iter().find(|r| r.contains(name) && r.contains('●')).unwrap_or_else(|| panic!("{name}"));
        assert!(line.trim_end().ends_with(tail), "{line:?}");
    }
    // Network and Bluetooth: the list rows whole, the button whole.
    let a = tab_app(Tab::Network);
    let (rows, _) = draw(&a, 87, 26);
    // `More…` is the one label that ends in the ellipsis by name.
    cut(&rows.iter().map(|r| r.replace("More…", "More")).collect::<Vec<_>>());
    for s in ["󰖩  MON_WIFI_1", "wlp0s1f01", "󰈀  Wired connection 1", "enp0s0u1u2i10", "[ More… ]"] {
        assert!(rows.join("\n").contains(s), "{s}");
    }
    let a = tab_app(Tab::Bluetooth);
    let (rows, _) = draw(&a, 87, 26);
    cut(&rows);
    for s in ["󰂱  CasqueBT", "AA:BB:CC:DD:EE:01", "  󰂯  Pair a device"] {
        assert!(rows.join("\n").contains(s), "{s}");
    }
    // Power: four buttons whole, each hit region the drawn width + 2.
    let a = tab_app(Tab::Power);
    let (rows, hits) = draw(&a, 87, 26);
    cut(&rows);
    for (i, label) in ["Lock", "Log out", "Reboot", "Power off"].iter().enumerate() {
        let r = hits.find(Target::Item(i)).unwrap();
        let line = &rows[usize::from(r.y)];
        assert!(line.contains(label) && line.trim_end().ends_with('󰁔'), "{line:?}");
        let end = line.trim_end().chars().count() as u16;
        assert_eq!(r.right(), end + 2, "hit = drawn + 2");
    }
    // Displays and Theme keep the rows T3's fit fixed; the headings are the rail's.
    let a = tab_app(Tab::Displays);
    let (rows, _) = draw(&a, 87, 26);
    assert!(rows.join("\n").contains("MAP") && rows.join("\n").contains("DISPLAYS"));
    let a = tab_app(Tab::Appearance);
    assert!(!draw(&a, 87, 26).0.join("\n").contains("…"));
}

/// The chosen profile chip stands out from the focus band and from the resting chips, and follows ←/→.
#[test]
fn the_chosen_profile_chip_is_filled_in_the_rail() {
    for (w, h) in [(87, 26), (120, 36)] {
        let mut a = displays_tab();
        a.focus = 0;
        a.displays.profile_sel = 0;
        for want in 0..3 {
            a.displays.profile_sel = want;
            let (_, hits) = draw(&a, w, h);
            let b = buffer(&a, w, h);
            let bg = |j: usize| {
                let r = hits.find(Target::DisplayProfile(j)).unwrap();
                b[(r.x + 1, r.y)].bg
            };
            assert_eq!(bg(want), a.theme.green, "{w}x{h}: the chosen chip is the hue");
            for j in (0..3).filter(|j| *j != want) {
                assert_eq!(bg(j), a.theme.raised, "{w}x{h}: a resting chip");
            }
            assert_ne!(bg(want), a.theme.selection);
        }
        // Hit regions are what is drawn: no overlap, each as wide as its label + 2.
        let (rows, hits) = draw(&a, w, h);
        for (j, name) in ["Laptop seul", "Bureau", "+ Save current"].iter().enumerate() {
            let r = hits.find(Target::DisplayProfile(j)).unwrap();
            let drawn: String = rows[usize::from(r.y)].chars().skip(usize::from(r.x)).take(usize::from(r.width)).collect();
            assert_eq!(drawn, format!(" {name} "));
        }
        // ←/→ move the choice.
        a.displays.profile_sel = 0;
        a.profile_bar_move(1);
        let b = buffer(&a, w, h);
        let r = draw(&a, w, h).1.find(Target::DisplayProfile(1)).unwrap();
        assert_eq!(b[(r.x + 1, r.y)].bg, a.theme.green);
    }
}

#[test]
fn bands_under_round_and_line_at_the_tab_level() {
    let mut a = tab_app(Tab::Sound);
    a.focus = 0;
    a.theme.shape = crate::look::shape::Shape::Round;
    let (_, hits) = draw(&a, 120, 36);
    let r = hits.find(Target::Item(0)).unwrap();
    let b = buffer(&a, 120, 36);
    assert_eq!(b[(r.x, r.y)].symbol(), "\u{e0b6}");
    assert_eq!(b[(r.right() - 1, r.y)].symbol(), "\u{e0b4}");
    assert_eq!(b[(r.x + 3, r.y)].bg, a.theme.selection);
    a.theme.shape = crate::look::shape::Shape::Line;
    let b = buffer(&a, 120, 36);
    assert_eq!((b[(r.x, r.y)].symbol(), b[(r.x, r.y)].fg), ("▎", a.theme.blue));
    assert_ne!(b[(r.x + 3, r.y)].bg, a.theme.selection, "no fill under the line style");
    let label = (r.x..r.right()).find(|&x| b[(x, r.y)].symbol() == "D").unwrap();
    let m = b[(label, r.y)].modifier;
    assert!(m.contains(Modifier::BOLD) && m.contains(Modifier::UNDERLINED));
}

/// Review Fix 2: the keys that act on the focused item come first, so a narrow window drops the
/// generic ones (Back, Palette, Help) before them.
#[test]
fn keycaps_keep_the_focused_items_keys_at_87x26() {
    let mut a = tab_app(Tab::Home);
    a.focus = 0;
    let (rows, _) = draw(&a, 87, 26);
    assert!(rows[25].contains("Adjust"), "{:?}", rows[25]);
    assert!(rows[25].contains("Toggle"), "{:?}", rows[25]);
    // A narrower bar drops Back, then Palette, then Help, before any of the item's keys.
    let names: Vec<&str> = shortcut_pairs(&a).iter().map(|p| p.1).collect();
    let at = |n: &str| names.iter().position(|x| *x == n).unwrap();
    assert!(at("Adjust") < at("Help") && at("Toggle") < at("Help"), "{names:?}");
    assert!(at("Help") < at("Palette") && at("Palette") < at("Back"), "{names:?}");
}
