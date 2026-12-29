//! Tests of the leaf alone (`MediaApp`): the popup's state and what it answers, with the players
//! handed in. No bus, no clock: each test passes the instant it wants.

use super::MediaApp;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_sources::session::players::Players;
use alpheus_sources::session::players::position_sync::PositionSync;
use alpheus_sources::session::value::Value;
use alpheus_status::media::popup::media_action::MediaAction;
use alpheus_surface::keys::key::Key;
use std::time::Instant;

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

/// What `MediaApp` answers to `key` after an open on `players` at `t0`.
fn check(players: &Players, t0: Instant, key: Key) -> MediaAction {
    let mut app = MediaApp::new();
    assert!(app.open(players, t0).is_some());
    app.key(Some(players), key)
}

#[test]
fn nothing_opens_without_a_shown_player() {
    let mut app = MediaApp::new();
    assert!(app.open(&Players::default(), Instant::now()).is_none(), "a race: the player stopped before the click");
    assert_eq!(app.key(Some(&Players::default()), Key::Escape), MediaAction::Nothing, "no popup held");
}

#[test]
fn escape_closes_and_the_press_and_hover_answer_through_the_players() {
    let t0 = Instant::now();
    let players = one_playing_player(t0);
    assert_eq!(check(&players, t0, Key::Escape), MediaAction::Close);
    let mut app = MediaApp::new();
    app.open(&players, t0);
    let press = PopupPointer::Press(alpheus_bar::input::button::Button::Left);
    assert_eq!(app.pointer(None, Some((0, 0)), press), MediaAction::Nothing, "no players: nothing");
    assert_eq!(app.pointer(Some(&players), None, press), MediaAction::Nothing, "off every cell");
    assert_eq!(app.pointer(Some(&players), Some((0, 0)), PopupPointer::Scroll(1)), MediaAction::Nothing);
}

#[test]
fn the_rows_follow_the_players_and_none_means_close() {
    let t0 = Instant::now();
    let mut app = MediaApp::new();
    app.open(&one_playing_player(t0), t0);
    assert!(app.rows(Some(&one_playing_player(t0)), t0).is_some());
    assert!(app.rows(Some(&Players::default()), t0).is_none(), "no player shown: the popup closes");
    assert!(app.rows(None, t0).is_none(), "no connection: the same");
    app.closed();
    assert!(app.rows(Some(&one_playing_player(t0)), t0).is_none(), "dropped with the popup");
}
