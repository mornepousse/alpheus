//! Tests of the media popup's content (`popup.rs`): its rows, its selection, its keys and presses,
//! and its tick. No bus, no clock: each test passes the instant it wants.

use crate::media::popup::MediaPopup;
use crate::media::popup::SLACK;
use crate::media::popup::WIDTH;
use crate::media::popup::chosen::Chosen;
use crate::media::popup::hover;
use crate::media::popup::key;
use crate::media::popup::line::Line;
use crate::media::popup::lines;
use crate::media::popup::media_action::MediaAction;
use crate::media::popup::next_deadline;
use crate::media::popup::player_tick;
use crate::media::popup::press;
use crate::media::popup::rows;
use crate::media::popup::tick_due;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::layout::segments::glyphs::PAUSE;
use alpheus_bar::layout::segments::glyphs::PLAY;
use alpheus_bar::layout::segments::glyphs::SKIP_NEXT;
use alpheus_bar::layout::segments::glyphs::SKIP_PREVIOUS;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_sources::session::players::Players;
use alpheus_sources::session::players::position_sync::PositionSync;
use alpheus_sources::session::players::status::Status;
use alpheus_sources::session::value::Value;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::media::control::Control;
use std::time::Duration;
use std::time::Instant;

use crate::media::position as media;

const PREFIX: &str = "org.mpris.MediaPlayer2.";

const LEN: i64 = 245_000_000; // 4:05

/// What GetAll returns for a fictional track (fixtures are fictional: no real artist or title).
fn player_properties(status: &str, title: &str, artists: &[&str], length_us: Option<i64>) -> Vec<(String, Value)> {
    let mut meta = vec![
        ("mpris:trackid".to_string(), Value::Str(format!("/fake/track/{}", title.len()))),
        ("xesam:title".to_string(), Value::Str(title.to_string())),
        ("xesam:artist".to_string(), Value::StrList(artists.iter().map(|a| a.to_string()).collect())),
    ];
    if let Some(l) = length_us {
        meta.push(("mpris:length".to_string(), Value::Int(l)));
    }
    let can = |k: &str| (k.to_string(), Value::Bool(true));
    vec![
        ("PlaybackStatus".to_string(), Value::Str(status.to_string())),
        ("Metadata".to_string(), Value::Map(meta)),
        ("Rate".to_string(), Value::Float(1.0)),
        can("CanPlay"),
        can("CanPause"),
        can("CanGoNext"),
        can("CanGoPrevious"),
    ]
}

/// `p` with `key` set to `v` (the last entry of a key wins, so the old one is dropped first).
fn with_ability(mut p: Vec<(String, Value)>, key: &str, v: bool) -> Vec<(String, Value)> {
    p.retain(|(k, _)| k != key);
    p.push((key.to_string(), Value::Bool(v)));
    p
}

/// One more player, `:1.n` owning `org.mpris.MediaPlayer2.name`, filled as GetAll would.
fn add_player(players: &mut Players, name: &str, n: u32, p: Vec<(String, Value)>) -> String {
    let unique = format!(":1.{n}");
    assert!(players.add(format!("{PREFIX}{name}"), unique.clone()));
    let _ = players.apply(&unique, &p, &[]);
    unique
}

/// One player playing "Paper Lanterns" by "The Quiet Hours", 4:05 long, at 1:42 at `t0`.
fn one_playing_player(t0: Instant) -> Players {
    let mut players = Players::default();
    let u = add_player(&mut players, "lumen", 7, player_properties("Playing", "Paper Lanterns", &["The Quiet Hours"], Some(LEN)));
    players.set_identity(&u, "Lumen Player");
    players.set_position(&u, PositionSync { at: t0, us: 102_000_000 });
    players
}

/// The text of each row, without trailing spaces.
fn row_texts(b: &Boxed) -> Vec<String> {
    b.rows.iter().map(|g| g.text().trim_end().to_string()).collect()
}

#[test]
fn one_player_title_artist_time_and_buttons() {
    let t0 = Instant::now();
    let players = one_playing_player(t0);
    let popup = MediaPopup::new(&players);
    let b = rows(&players, &popup, t0, WIDTH);
    assert_eq!(b.cells(), (WIDTH + 2, 4), "padded: one blank cell each side; no separator nor players with one player");
    assert!(b.separators.is_empty());
    let t = row_texts(&b);
    assert_eq!(t[0], " Paper Lanterns");
    assert_eq!(t[1], " The Quiet Hours");
    // 20 cells of bar between "1:42 " and " 4:05": 102 / 245 of them filled, rounded down.
    assert_eq!(t[2], format!(" 1:42 {}{} 4:05", "━".repeat(8), "─".repeat(12)));
    assert_eq!(&b.rows[2].styles()[1..12], "mmmm.aaaaaa", "the clocks muted, the elapsed part in the accent");
    let cells = b.rows[3].cells();
    assert_eq!([cells[11].ch, cells[16].ch, cells[21].ch], [SKIP_PREVIOUS, PAUSE, SKIP_NEXT], "centred, ⏸ while playing");
    assert_eq!(&b.rows[3].styles()[10..23], ".....SSS.....", "the play/pause button selected at open");
    assert_eq!(&b.rows[0].styles()[1..2], "G", "the title in bold accent");
}

/// The selection is a player (by bus name) or the buttons, not a row number, so the
/// highlight never jumps to a neighbour when rows come or go above it.
#[test]
fn the_selection_follows_its_player_when_rows_or_players_change() {
    let t0 = Instant::now();
    let mut players = Players::default();
    let lumen = add_player(&mut players, "lumen", 7, player_properties("Playing", "Paper Lanterns", &[], Some(LEN)));
    let beta = add_player(&mut players, "beta", 8, player_properties("Paused", "Quiet Song", &["Nobody"], Some(LEN)));
    add_player(&mut players, "gamma", 9, player_properties("Paused", "Other Song", &[], None));
    let mut popup = MediaPopup::new(&players);
    // Title, time, buttons, separator, lumen, beta, gamma: down to gamma.
    for _ in 0..4 {
        key(&mut popup, &players, Key::Down);
    }
    let selected_row = |popup: &mut MediaPopup, players: &Players| {
        popup.fit(players);
        let b = rows(players, popup, t0, WIDTH);
        b.rows.iter().position(|g| g.styles().contains('S')).map(|i| b.rows[i].text().trim().to_string())
    };
    assert_eq!(selected_row(&mut popup, &players).as_deref(), Some("gamma"));
    // An artist row appears above: still gamma.
    let _ = players.apply(&lumen, &player_properties("Playing", "Paper Lanterns", &["The Quiet Hours"], Some(LEN)), &[]);
    assert_eq!(selected_row(&mut popup, &players).as_deref(), Some("gamma"), "a row added above");
    // beta, listed before gamma, leaves: still gamma.
    assert!(players.remove_unique(&beta));
    assert_eq!(selected_row(&mut popup, &players).as_deref(), Some("gamma"), "a player gone above");
    // The buttons follow their row too.
    key(&mut popup, &players, Key::Up);
    key(&mut popup, &players, Key::Up);
    let _ = players.apply(&lumen, &player_properties("Playing", "Paper Lanterns", &[], Some(LEN)), &[]);
    popup.fit(&players);
    assert_eq!(lines(&players).get(popup.selected), Some(&Line::Buttons), "the artist row gone: still the buttons");
    // gamma itself gone: back to the buttons, never its neighbour.
    key(&mut popup, &players, Key::Down);
    key(&mut popup, &players, Key::Down);
    assert_eq!(selected_row(&mut popup, &players).as_deref(), Some("gamma"));
    assert!(players.remove_unique(":1.9"));
    popup.fit(&players);
    assert_eq!(lines(&players).get(popup.selected), Some(&Line::Buttons), "its player gone: the buttons");
}

#[test]
fn three_players_add_a_separator_and_the_list_with_the_active_marked() {
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    add_player(&mut players, "beta", 8, player_properties("Paused", "Quiet Song", &["Nobody"], Some(LEN)));
    add_player(&mut players, "gamma", 9, player_properties("Paused", "Other Song", &[], None));
    let b = rows(&players, &MediaPopup::new(&players), t0, WIDTH);
    assert_eq!(b.cells().1, 8, "title, artist, time, buttons, separator, three players");
    assert_eq!(b.separators, vec![4]);
    assert_eq!(b.rows[4].text().trim(), "", "the separator row stays blank: the painter draws its line");
    let t = row_texts(&b);
    let mut listed: Vec<&str> = t[5..].iter().map(|r| r.trim_start_matches(' ').trim_start_matches('●').trim()).collect();
    listed.sort_unstable();
    assert_eq!(listed, ["Lumen Player", "beta", "gamma"], "Identity, else the bus name suffix");
    let marked: Vec<&String> = t[5..].iter().filter(|r| r.contains('●')).collect();
    assert_eq!(marked, [&" ● Lumen Player".to_string()], "only the active player carries ●");
}

#[test]
fn an_unknown_length_hides_the_time_row() {
    let t0 = Instant::now();
    for length in [None, Some(0)] {
        let mut players = Players::default();
        add_player(&mut players, "radio", 3, player_properties("Playing", "Live Stream", &["Somewhere FM"], length));
        assert_eq!(lines(&players), [Line::Title, Line::Artist, Line::Buttons], "length {length:?}");
        let b = rows(&players, &MediaPopup::new(&players), t0, WIDTH);
        assert_eq!(b.cells().1, 3);
        assert_eq!(tick_due(true, true, 1.0, 0, length.map(|l| l as u64)), None, "nothing to redraw: no tick");
    }
    let mut players = Players::default();
    add_player(&mut players, "radio", 3, player_properties("Playing", "Live Stream", &[], None));
    assert_eq!(lines(&players), [Line::Title, Line::Buttons], "no artist: no artist row");
}

#[test]
fn an_incapable_button_is_dim_skipped_and_ignored() {
    let t0 = Instant::now();
    let mut players = Players::default();
    let u = add_player(
        &mut players,
        "lumen",
        7,
        with_ability(player_properties("Playing", "Paper Lanterns", &["The Quiet Hours"], Some(LEN)), "CanGoNext", false),
    );
    players.set_position(&u, PositionSync { at: t0, us: 0 });
    let mut popup = MediaPopup::new(&players);
    let b = rows(&players, &popup, t0, WIDTH);
    assert_eq!(&b.rows[3].styles()[21..22], "m", "⏭ drawn dim");
    assert_eq!(key(&mut popup, &players, Key::Right), MediaAction::Nothing, "→ has no capable button to go to");
    assert_eq!(popup.button, 1);
    assert_eq!(press(&mut popup, &players, (21, 3), WIDTH), MediaAction::Nothing, "a click on ⏭ is ignored");
    assert_eq!(popup.button, 1, "and moves nothing");
    assert_eq!(key(&mut popup, &players, Key::Enter), MediaAction::Control(Control::PlayPause));
    // Nothing capable at all: the button row cannot be selected, and with one player nothing can.
    let mut players = Players::default();
    let mut p = player_properties("Playing", "Paper Lanterns", &[], Some(LEN));
    for k in ["CanPlay", "CanPause", "CanGoNext", "CanGoPrevious"] {
        p = with_ability(p, k, false);
    }
    add_player(&mut players, "lumen", 7, p);
    let mut popup = MediaPopup::new(&players);
    let b = rows(&players, &popup, t0, WIDTH);
    assert!(!b.rows.iter().any(|g| g.styles().contains('S')), "no selection band anywhere");
    // No artist: title, time, buttons — the buttons are row 2, ⏯ at boxed column 16.
    assert_eq!(&b.rows[2].styles()[16..17], "m", "⏯ dim too (Paused would ask CanPlay, Playing CanPause)");
    for k in [Key::Up, Key::Down, Key::Left, Key::Right, Key::Enter] {
        assert_eq!(key(&mut popup, &players, k), MediaAction::Nothing, "{k:?}");
    }
}

/// A player whose four abilities are `can_play`, `can_pause`, `can_next`, `can_previous`, playing a
/// 4:05 track.
fn playing_with_abilities(can_play: bool, can_pause: bool, can_next: bool, can_previous: bool) -> Vec<(String, Value)> {
    let mut p = player_properties("Playing", "Paper Lanterns", &[], Some(LEN));
    for (name, can) in [("CanPlay", can_play), ("CanPause", can_pause), ("CanGoNext", can_next), ("CanGoPrevious", can_previous)] {
        p = with_ability(p, name, can);
    }
    p
}

/// When the button asked for cannot be used, the popup moves to the first one that can: play/pause,
/// then next, then previous; with none, it stays on play/pause.
#[test]
fn the_selected_button_falls_back_in_the_order_play_pause_next_previous() {
    let button_for = |abilities: Vec<(String, Value)>| {
        let mut players = Players::default();
        add_player(&mut players, "lumen", 7, abilities);
        MediaPopup::new(&players).button
    };
    assert_eq!(button_for(playing_with_abilities(true, true, true, true)), 1, "play/pause when it can be used");
    assert_eq!(button_for(playing_with_abilities(true, false, true, true)), 2, "next before previous");
    assert_eq!(button_for(playing_with_abilities(true, false, false, true)), 0, "previous last");
    assert_eq!(button_for(playing_with_abilities(false, false, false, false)), 1, "none can: play/pause");
}

/// With no button that can be used, the selection starts on the first player, never on the buttons.
#[test]
fn with_no_usable_button_the_selection_starts_on_the_first_player() {
    let mut players = Players::default();
    add_player(&mut players, "lumen", 7, playing_with_abilities(false, false, false, false));
    add_player(&mut players, "beta", 8, player_properties("Paused", "Quiet Song", &[], Some(LEN)));
    let popup = MediaPopup::new(&players);
    assert_eq!(lines(&players).get(popup.selected), Some(&Line::Player(0)));
}

/// Until the position has been read, the time row stands at 0:00 with an empty bar.
#[test]
fn the_time_row_stands_at_zero_until_the_position_is_read() {
    let mut players = Players::default();
    add_player(&mut players, "lumen", 7, player_properties("Playing", "Paper Lanterns", &[], Some(LEN)));
    let b = rows(&players, &MediaPopup::new(&players), Instant::now(), WIDTH);
    assert_eq!(row_texts(&b)[1], format!(" 0:00 {} 4:05", "─".repeat(20)));
}

#[test]
fn long_and_wide_titles_are_cut_to_the_popup_width() {
    let t0 = Instant::now();
    for title in ["a".repeat(40), "日本語のとても長い曲のタイトルです日本語".to_string()] {
        let mut players = Players::default();
        add_player(&mut players, "lumen", 7, player_properties("Playing", &title, &["The Quiet Hours"], Some(LEN)));
        let b = rows(&players, &MediaPopup::new(&players), t0, WIDTH);
        assert_eq!(b.rows[0].width(), WIDTH + 2, "{title}");
        let shown = b.rows[0].text();
        let shown = shown.trim();
        assert!(shown.ends_with('…'), "cut: {shown}");
        assert!(text_width(shown) <= WIDTH, "{shown}: {} cells", text_width(shown));
        assert_eq!(b.rows[0].cells()[WIDTH as usize + 1].ch, ' ', "the right pad cell is never written over");
    }
}

#[test]
fn keys_move_between_the_buttons_and_the_players() {
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    add_player(&mut players, "beta", 8, player_properties("Paused", "Quiet Song", &[], Some(LEN)));
    add_player(&mut players, "gamma", 9, player_properties("Paused", "Other Song", &[], Some(LEN)));
    let mut p = MediaPopup::new(&players);
    assert_eq!((p.selected, p.button), (3, 1), "the buttons row, play/pause");
    assert_eq!(key(&mut p, &players, Key::Up), MediaAction::Nothing, "nothing selectable above the buttons");
    assert_eq!(key(&mut p, &players, Key::Right), MediaAction::Redraw);
    assert_eq!(p.button, 2);
    assert_eq!(key(&mut p, &players, Key::Right), MediaAction::Nothing, "clamped, never wrapping");
    assert_eq!(key(&mut p, &players, Key::Enter), MediaAction::Control(Control::Next));
    assert_eq!(key(&mut p, &players, Key::Left), MediaAction::Redraw);
    assert_eq!(key(&mut p, &players, Key::Left), MediaAction::Redraw);
    assert_eq!(key(&mut p, &players, Key::Enter), MediaAction::Control(Control::Previous));
    assert_eq!(key(&mut p, &players, Key::Down), MediaAction::Redraw);
    assert_eq!(p.selected, 5, "over the separator, onto the first player");
    assert_eq!(key(&mut p, &players, Key::Left), MediaAction::Nothing, "← → only on the buttons row");
    let first = players.shown().next().map(|q| q.bus_name.clone()).unwrap();
    assert_eq!(key(&mut p, &players, Key::Enter), MediaAction::Pin(first));
    assert_eq!(key(&mut p, &players, Key::Down), MediaAction::Redraw);
    assert_eq!(key(&mut p, &players, Key::Down), MediaAction::Redraw);
    assert_eq!(key(&mut p, &players, Key::Down), MediaAction::Nothing, "the last player");
    assert_eq!(key(&mut p, &players, Key::Up), MediaAction::Redraw);
    assert_eq!(key(&mut p, &players, Key::Escape), MediaAction::Close);
}

#[test]
fn a_press_maps_cells_to_buttons_and_players() {
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    add_player(&mut players, "beta", 8, player_properties("Paused", "Quiet Song", &[], Some(LEN)));
    let mut p = MediaPopup::new(&players);
    // Boxed columns: the pad is column 0, so content column c is cell c + 1. Buttons at content
    // 10, 15, 20, each taking the 2 cells either side of it.
    assert_eq!(press(&mut p, &players, (21, 3), WIDTH), MediaAction::Control(Control::Next));
    assert_eq!((p.selected, p.button), (3, 2), "the press selects what it ran");
    assert_eq!(press(&mut p, &players, (9, 3), WIDTH), MediaAction::Control(Control::Previous), "content 8: ⏮'s left edge");
    assert_eq!(press(&mut p, &players, (13, 3), WIDTH), MediaAction::Control(Control::Previous), "content 12: ⏮'s right edge");
    assert_eq!(press(&mut p, &players, (14, 3), WIDTH), MediaAction::Control(Control::PlayPause), "content 13: ⏯'s left edge");
    assert_eq!(press(&mut p, &players, (23, 3), WIDTH), MediaAction::Control(Control::Next), "content 22: ⏭'s right edge");
    assert_eq!(press(&mut p, &players, (24, 3), WIDTH), MediaAction::Nothing, "past ⏭");
    assert_eq!(press(&mut p, &players, (7, 3), WIDTH), MediaAction::Nothing, "before ⏮");
    assert_eq!(press(&mut p, &players, (0, 3), WIDTH), MediaAction::Nothing, "the pad cell");
    assert_eq!(press(&mut p, &players, (5, 0), WIDTH), MediaAction::Nothing, "the title");
    assert_eq!(press(&mut p, &players, (5, 4), WIDTH), MediaAction::Nothing, "the separator");
    let second = players.shown().nth(1).map(|q| q.bus_name.clone()).unwrap();
    assert_eq!(press(&mut p, &players, (3, 6), WIDTH), MediaAction::Pin(second));
    assert_eq!(p.selected, 6);
    assert_eq!(press(&mut p, &players, (3, 40), WIDTH), MediaAction::Nothing, "below the rows");
    // The hit map is the drawn one, at the width the rows were drawn at.
    let wide = rows(&players, &p, t0, 40);
    assert_eq!(wide.rows[3].cells()[26].ch, SKIP_NEXT, "40 wide: ⏭ at content 25");
    assert_eq!(press(&mut p, &players, (26, 3), 40), MediaAction::Control(Control::Next));
    assert_eq!(press(&mut p, &players, (21, 3), 40), MediaAction::Control(Control::PlayPause), "⏯ at content 20");
}

#[test]
fn the_tick_runs_only_while_open_playing_and_before_the_end() {
    let len = Some(LEN as u64);
    assert_eq!(tick_due(false, true, 1.0, 102_250_000, len), None, "closed");
    assert_eq!(tick_due(true, false, 1.0, 102_250_000, len), None, "paused or stopped");
    assert_eq!(tick_due(true, true, 0.0, 102_250_000, len), None, "rate 0: the position stands still");
    assert_eq!(tick_due(true, true, f64::NAN, 102_250_000, len), None);
    assert_eq!(tick_due(true, true, 1.0, 102_250_000, None), None, "unknown length: no time row");
    assert_eq!(tick_due(true, true, 1.0, LEN as u64, len), None, "at the end: the timer stops");
    assert_eq!(tick_due(true, true, 1.0, 102_250_000, len), Some(Duration::from_millis(750) + SLACK), "the next whole second");
    assert_eq!(tick_due(true, true, 1.0, 102_000_000, len), Some(Duration::from_secs(1) + SLACK));
    // Faster than 1×, the whole second waited for is the first one at least
    // 1 − 1/rate real seconds away: about one redraw a real second whatever the rate, never 2
    // or 16, and 1× unchanged.
    assert_eq!(tick_due(true, true, 2.0, 102_250_000, len), Some(Duration::from_micros(875_000) + SLACK), "twice as fast: 104 s");
    assert_eq!(tick_due(true, true, 16.0, 102_000_000, len), Some(Duration::from_micros(937_500) + SLACK), "16×: 117 s");
    assert_eq!(tick_due(true, true, 0.5, 102_250_000, len), Some(Duration::from_millis(1500) + SLACK), "slower: the next second");
    assert_eq!(tick_due(true, true, 1.0, 244_900_000, len), Some(Duration::from_millis(100) + SLACK), "the last tick lands on the end");
    assert_eq!(tick_due(true, true, 2.0, 244_900_000, len), Some(Duration::from_millis(50) + SLACK), "even sooner");
    // 20 real seconds of playing, tick after tick: about 20 redraws at any rate from 1 up.
    for rate in [1.0, 2.0, 4.0, 16.0] {
        let (mut pos, mut real, mut ticks) = (0u64, Duration::ZERO, 0);
        while let Some(due) = tick_due(true, true, rate, pos, Some(10_000_000_000)) {
            real += due;
            if real > Duration::from_secs(20) {
                break;
            }
            pos += (due.as_secs_f64() * 1e6 * rate) as u64;
            ticks += 1;
        }
        assert!((19..=21).contains(&ticks), "rate {rate}: {ticks} ticks in 20 s");
    }
}

/// The position beyond the length (a player reporting 6:40 of a 4:05 track).
#[test]
fn a_position_beyond_the_length_is_clamped_and_stops_the_tick() {
    let t0 = Instant::now();
    let mut players = Players::default();
    let u = add_player(&mut players, "lumen", 7, player_properties("Playing", "Paper Lanterns", &["The Quiet Hours"], Some(LEN)));
    players.set_position(&u, PositionSync { at: t0, us: 400_000_000 });
    let b = rows(&players, &MediaPopup::new(&players), t0, WIDTH);
    assert_eq!(row_texts(&b)[2], format!(" 4:05 {} 4:05", "━".repeat(20)), "full, never past the bar");
    let p = players.get(&u).unwrap();
    let pos = media::position_now(p, t0).unwrap_or(0);
    assert_eq!(tick_due(true, true, p.rate, pos, p.track.length_us), None, "the end is reached: no tick");
    assert_eq!(tick_due(true, true, 1.0, 400_000_000, Some(LEN as u64)), None, "even unclamped");
}

/// A track change while the popup is open. The rows follow, and once the
/// position is read again (Mpris asks on a track change while open) the tick restarts from 0:00.
#[test]
fn a_track_change_while_open_updates_the_rows_and_the_tick() {
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    let mut popup = MediaPopup::new(&players);
    let before = rows(&players, &popup, t0, WIDTH);
    let _ = players.apply(":1.7", &player_properties("Playing", "Second Song", &["Other Band"], Some(200_000_000)), &[]);
    players.set_position(":1.7", PositionSync { at: t0, us: 0 });
    popup.fit(&players);
    let after = rows(&players, &popup, t0, WIDTH);
    assert_ne!(before, after);
    let t = row_texts(&after);
    assert_eq!((t[0].as_str(), t[1].as_str()), (" Second Song", " Other Band"));
    assert_eq!(t[2], format!(" 0:00 {} 3:20", "─".repeat(20)));
    let p = players.get(":1.7").unwrap();
    assert_eq!(
        tick_due(true, true, p.rate, media::position_now(p, t0).unwrap_or(0), p.track.length_us),
        Some(Duration::from_secs(1) + SLACK)
    );
}

/// A pause while open. The timer is disarmed, and ⏯ shows play.
#[test]
fn a_pause_while_open_stops_the_tick_and_shows_play() {
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    let _ = players.apply(":1.7", &[("PlaybackStatus".to_string(), Value::Str("Paused".into()))], &[]);
    let p = players.get(":1.7").unwrap();
    assert_eq!(tick_due(true, p.status == Status::Playing, p.rate, 102_000_000, p.track.length_us), None);
    let b = rows(&players, &MediaPopup::new(&players), t0, WIDTH);
    assert_eq!(b.rows[3].cells()[16].ch, PLAY);
}

/// Until the position is read (the popup just opened, or the read failed), the
/// time row stands at 0:00 — nothing to redraw, so no tick.
#[test]
fn an_unknown_position_never_ticks() {
    let t0 = Instant::now();
    let mut players = Players::default();
    let u = add_player(&mut players, "lumen", 7, player_properties("Playing", "Paper Lanterns", &[], Some(LEN)));
    let p = players.get(&u).unwrap();
    assert_eq!(player_tick(true, p, t0), None, "position unknown");
    players.set_position(&u, PositionSync { at: t0, us: 102_250_000 });
    let p = players.get(&u).unwrap();
    assert_eq!(player_tick(true, p, t0), Some(Duration::from_millis(750) + SLACK), "read: the next whole second");
    assert_eq!(player_tick(false, p, t0), None, "closed");
}

/// A refresh (a key, a host output) never moves a tick already armed ahead.
#[test]
fn a_refresh_keeps_the_armed_tick() {
    let now = Instant::now();
    let second = Some(Duration::from_secs(1));
    assert_eq!(next_deadline(second, Some(now + Duration::from_millis(300)), now), Some(now + Duration::from_millis(300)), "kept");
    assert_eq!(next_deadline(second, Some(now), now), Some(now + Duration::from_secs(1)), "due now or past: a new one");
    assert_eq!(next_deadline(second, None, now), Some(now + Duration::from_secs(1)), "none armed");
    assert_eq!(next_deadline(None, Some(now + Duration::from_millis(300)), now), None, "no tick due: removed");
}

/// A tick whose rows did not change commits nothing (`Popups::draw` compares with `last`): two
/// instants in the same second of the track render the very same rows.
#[test]
fn two_instants_in_the_same_second_render_the_same_rows() {
    let t0 = Instant::now();
    let players = one_playing_player(t0);
    let popup = MediaPopup::new(&players);
    assert_eq!(rows(&players, &popup, t0, WIDTH), rows(&players, &popup, t0 + Duration::from_millis(400), WIDTH));
    assert_ne!(rows(&players, &popup, t0, WIDTH), rows(&players, &popup, t0 + Duration::from_millis(1_000), WIDTH));
}

#[test]
fn media_hover_selects_the_button() {
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    add_player(&mut players, "beta", 8, player_properties("Paused", "Quiet Song", &[], Some(LEN)));
    let mut p = MediaPopup::new(&players);
    // ⏭ is at content 20 (cell 21): the pointer there selects the buttons row and that button.
    assert_eq!(hover(&mut p, &players, (21, 3), WIDTH), MediaAction::Redraw);
    assert_eq!((p.selected, p.button), (3, 2));
    assert_eq!(hover(&mut p, &players, (21, 3), WIDTH), MediaAction::Nothing, "nothing moved: no redraw");
    // A second player's row (the first of the list: row 6 below the separator).
    assert_eq!(hover(&mut p, &players, (5, 6), WIDTH), MediaAction::Redraw);
    assert_eq!(p.selected, 6, "the player under the pointer");
    assert_eq!(p.chosen, Some(Chosen::Player("org.mpris.MediaPlayer2.beta".into())), "remembered across changes");
    // Hovering never activates, and a title or a separator selects nothing.
    assert_eq!(hover(&mut p, &players, (5, 0), WIDTH), MediaAction::Nothing);
    assert_eq!(hover(&mut p, &players, (5, 4), WIDTH), MediaAction::Nothing);
    assert_eq!(p.selected, 6);
}

#[test]
fn time_row_seeks_with_arrows_and_click_only_when_can_seek() {
    use crate::media::popup::{SEEK_STEP_US, seek_offset_to};
    let t0 = Instant::now();
    let mut players = one_playing_player(t0);
    let mut p = MediaPopup::new(&players);
    // Without CanSeek: Up from Buttons stays on Buttons, clicking the bar does nothing.
    assert_eq!(p.selected, 3);
    assert_eq!(key(&mut p, &players, Key::Up), MediaAction::Nothing);
    assert_eq!(press(&mut p, &players, (15, 2), WIDTH), MediaAction::Nothing);
    assert_eq!(seek_offset_to(players.active().unwrap(), 60_000_000, t0), None);

    // Advertise CanSeek: Up reaches Line::Time (row 2), arrows emit ±5 s relative seeks.
    let _ = players.apply(":1.7", &[("CanSeek".into(), Value::Bool(true))], &[]);
    assert_eq!(key(&mut p, &players, Key::Up), MediaAction::Redraw);
    assert_eq!((p.selected, p.chosen.clone()), (2, Some(Chosen::Time)));
    assert_eq!(key(&mut p, &players, Key::Left), MediaAction::Seek(-SEEK_STEP_US));
    assert_eq!(key(&mut p, &players, Key::Right), MediaAction::Seek(SEEK_STEP_US));
    // Selected time row paints on the selection band while preserving accent/muted tints.
    let b = rows(&players, &p, t0, WIDTH);
    assert_eq!(b.rows[2].cells()[6].style.bg, alpheus_bar::layout::grid::tint::Tint::Selection);

    // Clicking the progress bar (row 2, content cols 5..25 -> Boxed cols 6..26).
    assert_eq!(press(&mut p, &players, (6, 2), WIDTH), MediaAction::SeekTo(0), "bar start -> 0:00");
    assert_eq!(press(&mut p, &players, (25, 2), WIDTH), MediaAction::SeekTo(LEN as u64), "bar end -> length");
    assert_eq!(press(&mut p, &players, (5, 2), WIDTH), MediaAction::Nothing, "space before bar");
    assert_eq!(press(&mut p, &players, (26, 2), WIDTH), MediaAction::Nothing, "space after bar");

    // seek_offset_to turns target into signed delta from current position (102_000_000 µs at t0).
    let active = players.active().unwrap();
    assert_eq!(seek_offset_to(active, 120_000_000, t0), Some(18_000_000));
    assert_eq!(seek_offset_to(active, 0, t0), Some(-102_000_000));
    assert_eq!(seek_offset_to(active, 999_000_000, t0), Some(LEN - 102_000_000), "clamped to length");
}
