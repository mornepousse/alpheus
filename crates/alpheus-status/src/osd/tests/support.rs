//! What the OSD's tests share: sound states, settled memories and a pill's row read back.

use crate::osd::heard::Heard;
use crate::osd::passive::Passive;
use crate::osd::passive::track_watch::TrackWatch;
use crate::osd::watch::Watch;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::sound::device_name::DeviceName;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Duration;
use std::time::Instant;

pub(super) const OUT: &str = "alsa_output.desk";

pub(super) const IN: &str = "alsa_input.desk";

/// A volume of `percent`, muted or not.
pub(super) fn volume(percent: u8, muted: bool) -> Volume {
    Volume { percent, muted }
}

/// A named device: its node name and the label the card shows.
#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
pub(super) fn device(node: &str, label: &str) -> Option<DeviceName> {
    Some(DeviceName { node: node.into(), label: label.into() })
}

/// A sound state with the default sink at `sink` and the default source at `mic`, each named.
pub(super) fn sound_state(sink: u8, sink_muted: bool, mic: u8, mic_muted: bool) -> SoundState {
    SoundState {
        sink: Some(volume(sink, sink_muted)),
        source: Some(volume(mic, mic_muted)),
        sink_name: device(OUT, "Desk speakers"),
        source_name: device(IN, "Desk microphone"),
        sinks: None,
        capture: None,
        headset: None,
        departed: None,
    }
}

/// `n` milliseconds.
pub(super) fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A watch past its start-up grace, its last state `sound_state(84, false, 100, false)`; and that time.
pub(super) fn settled_watch() -> (Watch, Instant) {
    let t0 = Instant::now();
    let mut w = Watch::default();
    assert_eq!(w.sound(Some(&sound_state(84, false, 100, false)), t0, false), Heard::Baseline);
    (w, t0 + Duration::from_secs(5))
}

/// The text of each row.
pub(super) fn row_texts(b: &Boxed) -> Vec<String> {
    b.rows.iter().map(|g| g.text()).collect()
}

/// The style code of each cell, one string per row (see `Grid::styles`).
pub(super) fn row_styles(b: &Boxed) -> Vec<String> {
    b.rows.iter().map(|g| g.styles()).collect()
}

// ---- The passive kinds: Bluetooth, do-not-disturb, the power profile. ----

/// A watch that heard its baseline `value` at `t0`; and `t0`.
pub(super) fn heard_baseline<T: PartialEq + Clone + std::fmt::Debug>(value: T) -> (Passive<T>, Instant) {
    let t0 = Instant::now();
    let mut p = Passive::default();
    assert_eq!(p.hear(Some(value), t0), None, "the baseline never shows");
    (p, t0)
}

/// Bluetooth on with these connected devices.
pub(super) fn bt_on(names: &[&str]) -> BtState {
    BtState::On { devices: names.iter().map(|n| BtDevice { name: (*n).into(), battery: None }).collect() }
}

/// The bell's view.
pub(super) fn bell(dnd: bool, serving: bool) -> NotifyView {
    NotifyView { unread: 0, dnd, serving }
}

/// power-profiles-daemon with `active`.
pub(super) fn profile(active: Option<Profile>) -> ProfileState {
    ProfileState { active, offered: Profile::ALL.to_vec() }
}

// ---- The keyboard layout and the track. ----

/// A compositor state whose keyboard layout is `layout`.
pub(super) fn layout_state(layout: Option<&str>) -> CompositorState {
    CompositorState { layout: layout.map(String::from), ..CompositorState::default() }
}

/// The active player's view: playing or not, with this title.
pub(super) fn track(playing: bool, title: &str) -> MediaView {
    MediaView { playing, title: title.into() }
}

/// A track watch that heard its baseline `track(true, "A")` at `t0`, and a time past its grace.
pub(super) fn settled_track() -> (TrackWatch, Instant) {
    let t0 = Instant::now();
    let mut w = TrackWatch::default();
    assert_eq!(w.hear(Some(&track(true, "A")), t0), None, "the baseline never shows");
    (w, t0 + Duration::from_secs(5))
}
