//! Tests of the notification server's model (`mod.rs`): the cleaners, ids, tags and merging, the
//! timeouts, the spam guards, the bubbles' queue, the history, do-not-disturb and the rules. No
//! clock, no bus and no daemon: each test passes the `Instant` it wants.

use crate::notify::{
    center::{
        BUCKET, Center, MAX_BUCKETS, MAX_LIVE,
        tests::support::{DROP, MUTE, center, critical, history, note, ruled, shown},
    },
    close_reason::CloseReason,
    effect::Effect,
    tests::support::secs,
};
use alpheus_config::notify::{notifications_config::NotificationsConfig, rule_urgency::RuleUrgency};
use alpheus_sources::session::clamp::body_text;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::{Duration, Instant};

/// A body of only markup strips to empty; the notification still shows.
#[test]
fn a_body_of_only_markup_strips_to_empty_and_still_shows() {
    assert_eq!(body_text("<b></b><i><u></u></i><br/>"), "", "a line break alone is trimmed away");
    assert_eq!(body_text("<b></b>\n<i> </i>"), "", "and the blank lines left behind are trimmed");
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(Incoming { body: body_text("<b></b>"), ..note("Firefox", "Download finished") }, t0, 0);
    assert_eq!(shown(&c), [id], "a summary alone is a notification");
    assert_eq!(c.entry(id).map(|e| e.body.as_str()), Some(""));
}

// ---- ids, revisions, tags ----

#[test]
fn ids_count_from_1_and_an_unknown_replaces_id_makes_the_counter_jump() {
    let (mut c, t0) = (center(), Instant::now());
    assert_eq!(c.notify(note("a", "one"), t0, 0), 1);
    assert_eq!(c.notify(note("a", "two"), t0, 0), 2);
    assert_eq!(c.notify(Incoming { replaces_id: 7_000_000, ..note("Equibop", "tagged") }, t0, 0), 7_000_000, "taken as is");
    assert_eq!(c.notify(note("a", "three"), t0, 0), 7_000_001, "the counter jumps past it");
    assert_eq!(c.notify(Incoming { replaces_id: 5, ..note("b", "low") }, t0, 0), 5, "an unknown id below the counter");
    assert_eq!(c.notify(note("a", "four"), t0, 0), 7_000_002, "it never moves the counter back");
}

/// The counter wraps past u32::MAX to 1, never 0, never an id in use.
#[test]
fn ids_wrap_past_u32_max_to_1_and_skip_ids_still_in_use() {
    let (mut c, t0) = (center(), Instant::now());
    assert_eq!(c.notify(note("a", "first"), t0, 0), 1, "1 stays in use");
    assert_eq!(c.notify(Incoming { replaces_id: u32::MAX - 1, ..note("a", "near") }, t0, 0), u32::MAX - 1);
    assert_eq!(c.notify(note("a", "max"), t0, 0), u32::MAX);
    assert_eq!(c.notify(note("a", "wrapped"), t0, 0), 2, "past u32::MAX: 1 is taken, so 2; never 0");
    assert!(c.history().all(|e| e.id != 0));
}

#[test]
fn a_known_replaces_id_updates_in_place_and_shows_again() {
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(note("Firefox", "Downloading 10%"), t0, 600);
    c.notify(note("Thunderbird", "Mail"), t0, 601);
    c.expire(t0 + secs(6));
    c.mark_read();
    assert!(c.bubbles().is_empty());
    let again = c.notify(Incoming { replaces_id: id, ..note("Firefox", "Downloading 90%") }, t0 + secs(7), 607);
    assert_eq!(again, id, "the same id");
    let e = c.entry(id).unwrap();
    assert_eq!((e.revision, e.summary.as_str(), e.live, e.read, e.at), (2, "Downloading 90%", true, false, 607));
    assert_eq!(history(&c), ["Downloading 90%", "Mail"], "one entry, now the newest");
    assert_eq!(shown(&c), [id], "shown again");
}

#[test]
fn the_same_tag_from_the_same_app_replaces_it() {
    let (mut c, t0) = (center(), Instant::now());
    let tagged = |app: &str, summary: &str| Incoming { tag: Some("volume".into()), ..note(app, summary) };
    let id = c.notify(tagged("notify-send", "Volume 40%"), t0, 0);
    assert_eq!(c.notify(tagged("notify-send", "Volume 45%"), t0, 0), id, "same tag: same id");
    assert_eq!(history(&c), ["Volume 45%"]);
    assert_eq!(c.entry(id).map(|e| e.revision), Some(2));
    assert_ne!(c.notify(tagged("other-script", "Volume 50%"), t0, 0), id, "another application's tag is its own");
    assert_eq!(c.history().count(), 2);
}

#[test]
fn value_updates_replace_by_tag_and_do_not_merge_different_percentages() {
    let (mut c, t0) = (center(), Instant::now());
    let ms = Duration::from_millis;
    let tagged = |v: u8| Incoming { tag: Some("dl".into()), value: Some(v), ..note("dl", "Archive") };
    let id = c.notify(tagged(20), t0, 0);
    assert_eq!(c.entry(id).and_then(|e| e.value), Some(20));
    assert_eq!(c.notify(tagged(80), t0 + ms(200), 0), id, "same tag replaces in place");
    assert_eq!(c.entry(id).and_then(|e| e.value), Some(80));
    assert_eq!(c.entry(id).map(|e| e.revision), Some(2));

    let first = c.notify(Incoming { value: Some(30), ..note("tool", "Working") }, t0, 0);
    let second = c.notify(Incoming { value: Some(60), ..note("tool", "Working") }, t0 + ms(200), 0);
    assert_ne!(second, first, "different value does not merge away a progress step");
    assert_eq!(c.notify(Incoming { value: Some(60), ..note("tool", "Working") }, t0 + ms(400), 0), second, "same value still merges");
}

// ---- spam ----

#[test]
fn an_identical_notification_within_one_second_merges() {
    let (mut c, t0) = (center(), Instant::now());
    let ms = Duration::from_millis;
    let id = c.notify(note("Slack", "ping"), t0, 0);
    assert_eq!(c.notify(note("Slack", "ping"), t0 + ms(500), 0), id, "within 1 s: the same one");
    assert_eq!(c.notify(note("Slack", "ping"), t0 + ms(1_400), 0), id, "the window slides with each merge");
    assert_eq!(c.history().count(), 1);
    assert_ne!(c.notify(note("Slack", "ping"), t0 + ms(2_500), 0), id, "1.1 s of quiet: a new one");
    let pong = c.notify(note("Slack", "pong"), t0 + ms(2_600), 0);
    assert_ne!(c.notify(Incoming { body: "more".into(), ..note("Slack", "pong") }, t0 + ms(2_700), 0), pong, "another body");
}

#[test]
fn a_merge_never_swallows_a_higher_urgency_nor_a_bubble_owed() {
    let (mut c, t0) = (center(), Instant::now());
    let ms = Duration::from_millis;
    let normal = c.notify(note("upower", "Battery low"), t0, 0);
    let urgent = c.notify(critical("upower", "Battery low"), t0 + ms(100), 0);
    assert_ne!(urgent, normal, "normal then critical: a new one");
    assert_eq!(c.entry(urgent).map(|e| e.urgency), Some(Urgency::Critical));
    assert_eq!(shown(&c), [urgent, normal]);

    let mut c = Center::new(&NotificationsConfig::default(), true);
    let quiet = c.notify(note("Slack", "ping"), t0, 0);
    assert_eq!(c.notify(note("Slack", "ping"), t0 + ms(100), 0), quiet, "both history only: merged");
    c.set_dnd(false);
    let loud = c.notify(note("Slack", "ping"), t0 + ms(200), 0);
    assert_ne!(loud, quiet, "the first had no bubble, this one gets one: never swallowed");
    assert_eq!(shown(&c), [loud]);
    assert_eq!(c.notify(note("Slack", "ping"), t0 + ms(300), 0), loud, "into a live one: merged");
    assert_eq!(c.history().count(), 2);

    let mut c = center();
    for i in 0..BUCKET {
        c.notify(note("spammer", &format!("n{i}")), t0, 0);
    }
    let refused = c.notify(note("spammer", "again"), t0, 0);
    assert!(!c.entry(refused).unwrap().live, "the bucket is empty");
    assert_eq!(c.notify(note("spammer", "again"), t0 + ms(100), 0), refused, "still no token: merged, no duplicate");

    let mut c = center();
    for i in 0..MAX_BUCKETS {
        let id = c.notify(note(&format!("app{i}"), "x"), t0, 0);
        c.close(id, CloseReason::Dismissed, t0);
    }
    let newcomer = c.notify(note("newcomer", "hi"), t0, 0);
    assert!(!c.entry(newcomer).unwrap().live, "no bucket left for a new identity");
    assert_eq!(c.notify(note("newcomer", "hi"), t0 + ms(100), 0), newcomer, "still none: merged");
}

/// A merge slides the window but never outlives the bucket: the token that comes back a
/// second after the bucket ran dry gives the next copy its bubble, even inside the window.
#[test]
fn a_token_back_ends_a_merge_inside_a_sliding_window() {
    let (mut c, t0) = (center(), Instant::now());
    let ms = Duration::from_millis;
    for i in 0..BUCKET {
        c.notify(note("spammer", &format!("n{i}")), t0, 0);
    }
    let dry = c.notify(note("spammer", "again"), t0, 0);
    assert!(!c.entry(dry).unwrap().live, "the bucket is dry at t0");
    assert_eq!(c.notify(note("spammer", "again"), t0 + ms(900), 0), dry, "+0.9 s, no token yet: merged, the window slides");
    let fresh = c.notify(note("spammer", "again"), t0 + ms(1_100), 0);
    assert_ne!(fresh, dry, "+1.1 s, still in the slid window, but a token is back: a new one");
    assert!(c.entry(fresh).unwrap().live, "with its bubble");
}

/// A copy merged into a live bubble still waiting beyond `max_visible` brings it to the top,
/// as a fresh one would, with the copy's time (the history stays newest first, times in order);
/// one already shown keeps its place and its time.
#[test]
fn a_merge_into_a_waiting_bubble_brings_it_to_the_top() {
    let (mut c, t0) = (center(), Instant::now());
    let ms = Duration::from_millis;
    let ids: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|s| c.notify(note(s, s), t0, 600)).collect();
    assert_eq!(shown(&c), [ids[4], ids[3], ids[2], ids[1]], "a waits");
    assert_eq!(c.notify(note("a", "a"), t0 + ms(500), 601), ids[0], "merged");
    assert_eq!(shown(&c), [ids[0], ids[4], ids[3], ids[2]], "and on top");
    assert_eq!(history(&c), ["a", "e", "d", "c", "b"], "the newest in the history too");
    assert_eq!(c.entry(ids[0]).map(|e| e.at), Some(601), "with the copy's time");
    assert_eq!(c.notify(note("d", "d"), t0 + ms(600), 601), ids[3]);
    assert_eq!(shown(&c), [ids[0], ids[4], ids[3], ids[2]], "shown already: it stays where it is");
    assert_eq!(c.entry(ids[3]).map(|e| e.at), Some(600), "and keeps its time");
}

/// A copy merged into a waiting bubble shows it at once: its timeout starts then, and the one it
/// pushes back waits again, its timer stopped.
#[test]
fn a_merge_that_shows_a_waiting_bubble_starts_its_timeout() {
    let (mut c, t0) = (center(), Instant::now());
    let ms = Duration::from_millis;
    let ids: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|s| c.notify(note(s, s), t0, 600)).collect();
    c.notify(note("a", "a"), t0 + ms(500), 600);
    assert_eq!(shown(&c), [ids[0], ids[4], ids[3], ids[2]]);
    let gone = c.expire(t0 + secs(5));
    assert_eq!(gone.len(), 3, "e, d and c; b was pushed back: {gone:?}");
    assert_eq!(shown(&c), [ids[0], ids[1]]);
    assert_eq!(c.next_expiry(), Some(t0 + ms(5_500)), "a, from the merge");
    assert_eq!(c.expire(t0 + ms(5_500)), [Effect::Closed(ids[0], CloseReason::Expired)]);
    assert_eq!(c.next_expiry(), Some(t0 + secs(10)), "b, shown again at +5 s, gets a whole timeout");
}

/// The portal sends an empty app name: the desktop entry's last label is shown.
#[test]
fn a_portal_notification_shows_its_desktop_entrys_last_label() {
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(Incoming { desktop_entry: Some("org.gnome.Fractal".into()), ..note("", "Lina: hi") }, t0, 0);
    assert_eq!(c.entry(id).map(|e| (e.app.as_str(), e.identity.as_str())), Some(("Fractal", "org.gnome.Fractal")));
    let named = c.notify(Incoming { desktop_entry: Some("org.gnome.Fractal".into()), ..note("Fractal Beta", "x") }, t0, 0);
    assert_eq!(c.entry(named).map(|e| e.app.as_str()), Some("Fractal Beta"), "a name sent wins");
}

/// An empty desktop entry is no desktop entry: the identity and the display name are the app's.
#[test]
fn an_empty_desktop_entry_leaves_the_app_name_as_the_identity() {
    let mut c = center();
    let id = c.notify(Incoming { desktop_entry: Some(String::new()), ..note("Fictional", "x") }, Instant::now(), 0);
    assert_eq!(c.entry(id).map(|e| (e.identity.as_str(), e.app.as_str())), Some(("Fictional", "Fictional")));
}

/// A rule with an empty app (the config refuses one; `Center::new` takes it as is) must not match a
/// notification whose desktop entry is empty: an empty entry names nothing.
#[test]
fn an_empty_desktop_entry_matches_no_rule() {
    let mut c = ruled(&[("", MUTE, None)]);
    c.notify(Incoming { desktop_entry: Some(String::new()), ..note("Fictional", "x") }, Instant::now(), 0);
    assert_eq!(shown(&c).len(), 1, "not muted: the empty entry is not a name");
}

#[test]
fn a_muted_app_gets_no_bubble_but_is_kept_and_unread() {
    let mut c = ruled(&[("Chatty", MUTE, None)]);
    c.notify(note("chatty", "hi"), Instant::now(), 0);
    assert!(c.bubbles().is_empty());
    assert_eq!(c.history().count(), 1);
    assert_eq!(c.view(true).unread, 1);
}

#[test]
fn a_dropped_app_is_answered_but_never_stored() {
    let mut c = ruled(&[("Spam", DROP, None)]);
    let t = Instant::now();
    let (a, b) = (c.notify(note("Spam", "1"), t, 0), c.notify(note("Spam", "2"), t, 0));
    assert!(a != 0 && b != 0 && a != b);
    assert_eq!(c.notify(Incoming { replaces_id: 7, ..note("Spam", "3") }, t, 0), 7);
    assert_eq!(c.history().count(), 0);
    assert!(c.bubbles().is_empty());
    assert_eq!(c.view(true).unread, 0);
}

/// The shutdown's warning is set apart from the user's rules: a drop, a mute or a lowering urgency
/// rule on app `alpheus` never hides it, while an ordinary notice from the same app obeys them.
#[test]
fn an_exempt_notice_ignores_every_rule() {
    for rule in [(DROP, None), (MUTE, None), (None, Some(RuleUrgency::Low))] {
        let mut c = ruled(&[("alpheus", rule.0, rule.1)]);
        let t = Instant::now();
        let id = c.notify_exempt(critical("alpheus", "Powering off in 1 min"), t, 0);
        assert!(id != 0);
        assert_eq!(c.bubbles().len(), 1, "{rule:?}: the bubble shows");
        assert_eq!(c.history().next().map(|e| e.urgency), Some(Urgency::Critical), "{rule:?}: still critical");
        // The same notice through the rules is subject to them.
        let mut c = ruled(&[("alpheus", rule.0, rule.1)]);
        c.notify(critical("alpheus", "Powering off in 1 min"), t, 0);
        let obeyed = c.bubbles().is_empty() || c.history().next().is_some_and(|e| e.urgency != Urgency::Critical);
        assert!(obeyed, "{rule:?}: an ordinary notice obeys the rule");
    }
}

#[test]
fn an_urgency_rule_replaces_the_senders() {
    let mut c = ruled(&[("Pager", None, Some(RuleUrgency::Critical))]);
    c.set_dnd(true);
    c.notify(note("Pager", "up"), Instant::now(), 0);
    assert_eq!(c.history().next().unwrap().urgency, Urgency::Critical);
    assert_eq!(c.bubbles().len(), 1, "critical shows under do-not-disturb");
    let mut c = ruled(&[("Pager", None, Some(RuleUrgency::Low))]);
    c.notify(critical("Pager", "up"), Instant::now(), 0);
    assert_eq!(c.history().next().unwrap().urgency, Urgency::Low);
}

#[test]
fn mute_wins_over_a_critical_urgency() {
    let mut c = ruled(&[("Pager", MUTE, Some(RuleUrgency::Critical))]);
    c.notify(note("Pager", "up"), Instant::now(), 0);
    assert!(c.bubbles().is_empty());
    assert_eq!(c.history().count(), 1);
}

#[test]
fn the_first_matching_rule_wins() {
    let mut c = ruled(&[("A", MUTE, None), ("a", DROP, None)]);
    c.notify(note("A", "x"), Instant::now(), 0);
    assert_eq!(c.history().count(), 1, "stored, not dropped");
}

#[test]
fn rules_match_the_whole_name_in_any_case() {
    let mut c = ruled(&[("Fire", MUTE, None)]);
    c.notify(note("Firefox", "x"), Instant::now(), 0);
    assert_eq!(c.bubbles().len(), 1, "a part of the name is no match");
    let mut c = ruled(&[("FIREFOX", MUTE, None)]);
    c.notify(note("firefox", "x"), Instant::now(), 0);
    assert!(c.bubbles().is_empty());
}

#[test]
fn rules_match_the_desktop_entry() {
    let mut c = ruled(&[("org.example.chatty", MUTE, None)]);
    c.notify(Incoming { desktop_entry: Some("org.example.chatty".into()), ..note("", "x") }, Instant::now(), 0);
    assert!(c.bubbles().is_empty());
    assert_eq!(c.history().count(), 1);
}

#[test]
fn a_muted_duplicate_still_merges() {
    let mut c = ruled(&[("Chatty", MUTE, None)]);
    let t = Instant::now();
    c.notify(note("Chatty", "same"), t, 0);
    c.notify(note("Chatty", "same"), t + Duration::from_millis(200), 0);
    assert_eq!(c.history().count(), 1);
    assert!(c.bubbles().is_empty());
}

#[test]
fn a_dropped_flood_spends_no_token() {
    let mut c = ruled(&[("Spam", DROP, None)]);
    let t = Instant::now();
    for i in 0..20 {
        c.notify(note("Spam", &format!("s{i}")), t, 0);
    }
    for i in 0..10 {
        c.notify(note("Other", &format!("o{i}")), t, 0);
    }
    assert_eq!(c.history().count(), 10);
    assert_eq!(c.bubbles().len(), 4, "visible");
    assert_eq!(c.slots.iter().filter(|s| s.entry.live).count(), 10, "all ten got a bubble");
    assert!(c.buckets.iter().all(|b| b.identity != "Spam"), "no bucket for the dropped app");
    assert!(c.buckets.iter().any(|b| b.identity == "Other"));
}

#[test]
fn a_muted_critical_demotes_nobody() {
    let mut c = ruled(&[("Pager", MUTE, Some(RuleUrgency::Critical))]);
    let t = Instant::now();
    for i in 0..MAX_LIVE {
        c.notify(note(&format!("App{i}"), "x"), t, 0);
    }
    assert_eq!(c.slots.iter().filter(|s| s.entry.live).count(), MAX_LIVE);
    c.take_effects();
    c.notify(note("Pager", "up"), t, 0);
    assert!(c.take_effects().is_empty());
    assert_eq!(c.slots.iter().filter(|s| s.entry.live).count(), MAX_LIVE);
}

#[test]
fn a_mute_replacing_a_live_bubble_closes_it() {
    let mut c = ruled(&[("Chatty", MUTE, None)]);
    let t = Instant::now();
    // A live bubble from a name the rule does not match, then replaced under a name it does.
    let live = c.notify(note("Chat", "a"), t, 0);
    assert_eq!(c.bubbles().len(), 1);
    c.take_effects();
    assert_eq!(c.notify(Incoming { replaces_id: live, ..note("Chatty", "b") }, t, 0), live);
    assert_eq!(c.take_effects(), vec![Effect::Closed(live, CloseReason::Expired)]);
    assert!(c.bubbles().is_empty());
}

#[test]
fn a_peers_repeat_never_merges_into_the_shells_own_notice() {
    let mut c = center();
    let t0 = Instant::now();
    let own = c.notify_exempt(note("alpheus", "Powering off"), t0, 0);
    let peer = c.notify_from(note("alpheus", "Powering off"), t0, 0);
    assert_ne!(own, peer, "the peer is given its own id");
    assert!(c.is_own(own) && c.sent_by_peer(peer));
    // And the other way round.
    let own2 = c.notify_exempt(note("alpheus", "Powering off"), t0, 0);
    assert_ne!(own2, peer);
    assert!(c.sent_by_peer(peer), "the peer's entry stays the peer's");
}
