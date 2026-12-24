//! What the tests of the media model share: values, tracks and players as a bus would give them.

use alpheus_sources::session::players::MPRIS_PREFIX;
use alpheus_sources::session::players::Players;
use alpheus_sources::session::players::player::Player;
use alpheus_sources::session::players::position_sync::PositionSync;
use alpheus_sources::session::players::track::Track;
use alpheus_sources::session::value::Value;
use std::time::Instant;

/// A D-Bus string value.
pub(super) fn string_value(x: &str) -> Value {
    Value::Str(x.into())
}

/// A D-Bus list of strings.
pub(super) fn string_list_value(xs: &[&str]) -> Value {
    Value::StrList(xs.iter().map(|x| x.to_string()).collect())
}

/// Property entries as a player sends them: names and values.
pub(super) fn properties(entries: &[(&str, Value)]) -> Vec<(String, Value)> {
    entries.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// The track read from `Metadata` entries.
pub(super) fn track_from(entries: &[(&str, Value)]) -> Track {
    Track::from_metadata(&properties(entries))
}

/// Players with one player per (bus suffix, unique, status), added and set in that order.
pub(super) fn players_from(spec: &[(&str, &str, &str)]) -> Players {
    let mut p = Players::default();
    for (name, unique, status) in spec {
        assert!(p.add(format!("{MPRIS_PREFIX}{name}"), unique.to_string()));
        p.apply(unique, &properties(&[("PlaybackStatus", string_value(status))]), &[]);
    }
    p
}

/// The unique name of the active player, if there is one.
pub(super) fn active_player(p: &Players) -> Option<&str> {
    p.active().map(|a| a.unique.as_str())
}

// ---- time ----

/// A player with the given status, track length and rate, whose position was read as `sync_us` at `at`.
pub(super) fn player_with_position(status: &str, length: Option<u64>, rate: f64, sync_us: u64, at: Instant) -> Player {
    let mut p = players_from(&[("spotify", ":1.4", status)]);
    let mut meta = vec![("xesam:title", string_value("Song"))];
    if let Some(l) = length {
        meta.push(("mpris:length", Value::Int(l as i64)));
    }
    p.apply(":1.4", &properties(&[("Metadata", Value::Map(properties(&meta))), ("Rate", Value::Float(rate))]), &[]);
    p.set_position(":1.4", PositionSync { at, us: sync_us });
    p.get(":1.4").unwrap().clone()
}
