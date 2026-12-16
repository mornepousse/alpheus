//! Tests of the Voice tab's items and of the tab's place among the others.

use super::*;
use crate::app::action::Tab;
use crate::app::worker::Domain;
use alpheus_common::wire::voice::{FeedKind, SpeedPlace, VoiceFrom, VoicePick, VoiceSettings};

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

fn items_of(body: VoiceBody) -> Vec<Item> {
    items(&Loadable::Ready(body))
}

fn all(rows: &[VoiceItem]) -> Vec<Item> {
    rows.iter().copied().map(Item::Voice).collect()
}

#[test]
fn voice_items_follow_the_body() {
    use VoiceItem::*;
    let on = |f: fn(&mut VoiceSettings)| {
        let mut s = settings();
        f(&mut s);
        VoiceBody::On(s)
    };
    let cases: [(&str, VoiceBody, Vec<Item>); 5] = [
        ("off", VoiceBody::Off, vec![]),
        ("a fixed speed", on(|s| s.speed_at = SpeedPlace::Nowhere), all(&[Choice, Try, Edit, Reset])),
        ("no voices", on(|s| (s.voices.clear(), s.voice = None).1), all(&[Speed, Try, Edit, Reset])),
        ("no lexicon", on(|s| s.lexicon = None), all(&[Speed, Choice, Try, Reset])),
        ("everything", on(|_| {}), all(&[Speed, Choice, Try, Edit, Reset])),
    ];
    for (what, body, want) in cases {
        assert_eq!(items_of(body), want, "{what}");
    }
    for loading in [Loadable::Loading, Loadable::Failed("the alpheus daemon is not running".into())] {
        assert_eq!(items(&loading), vec![], "{loading:?}");
    }
}

#[test]
fn the_voice_tab_is_ninth_and_keyed_9() {
    assert_eq!(Tab::from_slug("voice"), Some(Tab::Voice));
    assert_eq!(Tab::from_slug("read"), Some(Tab::Voice));
    assert_eq!(Tab::from_slug("speech"), Some(Tab::Voice));
    assert_eq!(Tab::Voice.index(), 8);
    assert_eq!(Tab::ALL.last(), Some(&Tab::Voice));
    assert_eq!(crate::app::tab::digit(Tab::Voice.index()), Some("9"));
    assert_eq!(Tab::Voice.spec().refresh, None, "the page reads when shown and after a change, never on a period");
    assert_eq!(Tab::Voice.domains(), &[Domain::Voice]);
}
