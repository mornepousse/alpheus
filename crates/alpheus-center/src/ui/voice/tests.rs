//! The Voice tab's whole screen as snapshots, at 80 by 24 (the classic chrome) and 87 by 26 (the rail).

use crate::app::action::Tab;
use crate::app::testing::ready_app;
use crate::app::{App, Loadable};
use crate::backends::daemon::{NOT_RUNNING, OLDER};
use crate::ui::testing::draw;
use alpheus_common::wire::voice::{FeedKind, SpeedPlace, VoiceBody, VoiceFrom, VoicePick, VoiceSettings};
use std::time::Instant;

fn settings() -> VoiceSettings {
    VoiceSettings {
        feed: FeedKind::Lines,
        speed: 150,
        speed_saved: true,
        speed_at: SpeedPlace::Engine,
        voice: Some(VoicePick { index: 0, from: VoiceFrom::Saved }),
        lexicon: Some("/home/u/.config/alpheus/lexicon.txt".into()),
        voices: vec!["Alpha".into(), "Beta".into()],
    }
}

fn app(read: Loadable<VoiceBody>) -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Voice, Instant::now());
    a.data.voice = read;
    a
}

fn on(f: impl FnOnce(&mut VoiceSettings)) -> Loadable<VoiceBody> {
    let mut s = settings();
    f(&mut s);
    Loadable::Ready(VoiceBody::On(s))
}

fn shot(name: &str, read: Loadable<VoiceBody>) {
    let a = app(read);
    for (w, h) in [(80, 24), (87, 26)] {
        let text = draw(&a, w, h).0.join("\n");
        insta::assert_snapshot!(format!("{name}_{w}x{h}"), text);
    }
}

#[test]
fn off() {
    shot("off", Loadable::Ready(VoiceBody::Off));
}

#[test]
fn on_with_everything() {
    shot("everything", on(|_| {}));
}

#[test]
fn a_saved_voice_the_configuration_no_longer_offers() {
    shot("stale", on(|s| s.voice = Some(VoicePick { index: 0, from: VoiceFrom::Stale })));
}

#[test]
fn a_fixed_speed() {
    shot("fixed", on(|s| s.speed_at = SpeedPlace::Nowhere));
}

#[test]
fn the_configuration_speed_and_no_lexicon() {
    shot("config", on(|s| (s.speed_saved = false, s.lexicon = None, s.feed = FeedKind::Run).2));
}

#[test]
fn the_daemon_is_not_running() {
    shot("not_running", Loadable::Failed(NOT_RUNNING.into()));
}

#[test]
fn the_daemon_is_older() {
    shot("older", Loadable::Failed(OLDER.into()));
}

#[test]
fn loading() {
    shot("loading", Loadable::Loading);
}
