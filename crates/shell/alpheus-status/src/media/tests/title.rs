//! Tests of the title the bar and the popup show, and of the bar's view.

use crate::media::tests::support::players_from;
use crate::media::tests::support::properties;
use crate::media::tests::support::string_value;
use crate::media::title::display_title;
use crate::media::title::player_name;
use crate::media::title::view;
use alpheus_bar::layout::grid::text_width;
use alpheus_base::width::truncate_title;
use alpheus_sources::session::players::Players;
use alpheus_sources::session::players::track::Track;
use alpheus_sources::session::value::Value;
use alpheus_vocab::media::media_view::MediaView;

// ---- what the bar shows ----

#[test]
fn the_title_falls_back_to_the_url_then_the_name() {
    let track =
        |title: Option<&str>, url: Option<&str>| Track { title: title.map(String::from), url: url.map(String::from), ..Track::default() };
    let bus = "org.mpris.MediaPlayer2.vlc.instance4242";
    assert_eq!(display_title(&track(Some("Song"), Some("file:///a/b.mp3")), Some("VLC"), bus), "Song");
    assert_eq!(display_title(&track(None, Some("file:///music/My%20Song.mp3")), Some("VLC"), bus), "My Song.mp3");
    assert_eq!(display_title(&track(None, Some("https://radio.example/live/stream?id=3#x")), None, bus), "stream");
    assert_eq!(display_title(&track(None, Some("file:///music/Album/")), None, bus), "Album", "a trailing slash");
    assert_eq!(display_title(&track(None, Some("file:///a/100%")), None, bus), "100%", "a lone % stays");
    assert_eq!(display_title(&track(None, Some("")), Some("VLC media player"), bus), "VLC media player", "no url: the identity");
    assert_eq!(display_title(&track(None, None), None, bus), "vlc", "no identity: the bus name's first label");
    assert_eq!(player_name(None, "org.mpris.MediaPlayer2.spotify"), "spotify");
    assert_eq!(player_name(Some(""), "org.mpris.MediaPlayer2.spotify"), "spotify");
    // Never the scheme nor the host — a url with no path segment is no title.
    assert_eq!(display_title(&track(None, Some("file:///")), Some("VLC"), bus), "VLC", "file:/// alone");
    assert_eq!(display_title(&track(None, Some("https://radio.example/")), None, bus), "vlc", "a host alone");
    assert_eq!(display_title(&track(None, Some("https://radio.example")), None, bus), "vlc", "a host, no slash");
    assert_eq!(display_title(&track(None, Some("https://radio.example/?id=3")), None, bus), "vlc", "a host and a query");
    assert_eq!(display_title(&track(None, Some("/music/Song.ogg")), None, bus), "Song.ogg", "a bare path");
}

/// A title of combining marks or zero-width characters alone draws nothing: it is
/// blank, so the url or the player's name stands in.
/// An escape made of letters (`%C3%A9` is é) is decoded like one made of digits (`%20`).
#[test]
fn percent_escapes_with_letters_in_a_url_are_decoded() {
    let track = Track { url: Some("file:///music/Caf%C3%A9%20Noir.flac".into()), ..Track::default() };
    assert_eq!(display_title(&track, None, "org.mpris.MediaPlayer2.lumen"), "Café Noir.flac");
}

#[test]
fn a_title_that_takes_no_cell_is_blank() {
    let meta = |title: &str| {
        Track::from_metadata(&properties(&[
            ("xesam:title", string_value(title)),
            ("xesam:artist", Value::StrList(vec!["\u{200b}".into(), "Ann".into()])),
        ]))
    };
    let t = meta("\u{301}\u{302}\u{200d}");
    assert_eq!(t.title, None);
    assert_eq!(t.artists, ["Ann"], "a zero-width artist is none either");
    assert_eq!(display_title(&t, Some("VLC"), "org.mpris.MediaPlayer2.vlc"), "VLC");
    assert_eq!(meta("e\u{301}").title.as_deref(), Some("e\u{301}"), "a mark on a base stays");
    let mut p = players_from(&[("spotify", ":1.4", "Playing")]);
    p.set_identity(":1.4", "\u{fe0f}");
    assert_eq!(p.get(":1.4").unwrap().identity, None);
}

#[test]
fn view_is_none_without_an_active_player_and_truncated_otherwise() {
    assert_eq!(view(&Players::default(), 30), None, "no player");
    assert_eq!(view(&players_from(&[("mpv", ":1.1", "Stopped")]), 30), None, "every player stopped");
    let mut p = players_from(&[("spotify", ":1.4", "Playing")]);
    p.apply(":1.4", &properties(&[("Metadata", Value::Map(properties(&[("xesam:title", string_value("Bohemian Rhapsody"))])))]), &[]);
    assert_eq!(view(&p, 30), Some(MediaView { playing: true, title: "Bohemian Rhapsody".into() }));
    assert_eq!(view(&p, 8), Some(MediaView { playing: true, title: "Bohemia…".into() }));
    p.apply(":1.4", &properties(&[("PlaybackStatus", string_value("Paused"))]), &[]);
    assert_eq!(view(&p, 30).map(|v| v.playing), Some(false));
}

// ---- truncation ----

#[test]
fn truncation_counts_cells_like_the_grid() {
    assert_eq!(truncate_title("Bohemian Rhapsody", 30), "Bohemian Rhapsody");
    assert_eq!(truncate_title("12345678", 8), "12345678", "exactly the width");
    assert_eq!(truncate_title("123456789", 8), "1234567…");
    assert_eq!(truncate_title("日本語のタイトル", 8), "日本語…", "CJK: two cells each, 7 + 1");
    assert_eq!(truncate_title("日本語のタイトル", 9), "日本語の…");
    assert_eq!(truncate_title("🦀🦀🦀🦀", 6), "🦀🦀…");
    assert_eq!(truncate_title("e\u{301}lan", 10), "élan", "recomposed, as the grid writes it");
    assert_eq!(truncate_title("abc", 0), "");
    assert_eq!(truncate_title("abc", 1), "…");
    for (s, max) in [("日本語のタイトル", 8), ("🦀🦀🦀🦀", 5), ("a👨\u{200d}👩\u{200d}👧b", 6), ("ab🇫🇷🇩🇪", 4)]
    {
        assert!(text_width(&truncate_title(s, max)) <= max, "{s} at {max}");
    }
}

#[test]
fn truncation_never_splits_a_cluster() {
    assert_eq!(truncate_title("aq\u{301}bc", 3), "aq\u{301}…", "a combining mark stays with its base");
    assert_eq!(truncate_title("abc\u{2764}\u{fe0f}def", 5), "abc\u{2764}\u{fe0f}…", "a variation selector stays with its base");
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(truncate_title(&format!("ab{family}"), 7), "ab…", "a ZWJ family whole or not at all");
    assert_eq!(truncate_title(&format!("ab{family}"), 8), format!("ab{family}"), "it fits: 2 + 6 cells");
    assert_eq!(truncate_title(&format!("ab{family}cd"), 9), format!("ab{family}…"));
    assert_eq!(truncate_title("ab👍\u{1f3fd}c", 5), "ab…", "a skin tone stays with its hand");
    assert_eq!(truncate_title("ab🇫🇷🇩🇪", 4), "ab…", "a flag is two regional indicators");
    assert_eq!(truncate_title("ab🇫🇷🇩🇪", 5), "ab🇫🇷…");
}
