use super::*;

const BOTH: [Feed; 2] = [Feed::PerSentence, Feed::Lines];

fn texts(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("Sentence {i}.")).collect()
}

fn start(feed: Feed, at: SpeedAt, n: usize) -> (Reader, Vec<Act>) {
    Reader::start(texts(n), Speed(100), at, feed)
}

/// The first acts of a reading of `feed`.
fn first(feed: Feed) -> Vec<Act> {
    match feed {
        Feed::PerSentence => vec![Act::Synth(0)],
        Feed::Lines => vec![Act::StartEngine, Act::Synth(0)],
    }
}

/// A reading of three sentences with sentence 0 playing and 1 in the engine.
fn playing(feed: Feed, at: SpeedAt) -> Reader {
    let (mut r, acts) = start(feed, at, 3);
    assert_eq!(acts, first(feed));
    assert_eq!(r.synth_ended(0, true), [Act::Play(0), Act::Synth(1)]);
    r
}

#[test]
fn one_lookahead_never_more() {
    for feed in BOTH {
        let (mut r, acts) = start(feed, SpeedAt::Nowhere, 3);
        assert_eq!(acts, first(feed));
        assert_eq!(r.synth_ended(0, true), [Act::Play(0), Act::Synth(1)], "{feed:?}");
        assert!(r.synth_ended(1, true).is_empty(), "{feed:?}: 1 is held, 2 waits for Play(1)");
        assert_eq!(r.awaited(), None);
    }
}

#[test]
fn a_slow_engine_makes_the_pill_wait() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Nowhere);
        assert_eq!(r.view().at, 1);
        assert!(!r.view().waiting);
        assert_eq!(r.player_ended(0, true), [Act::Remove(0)]);
        assert!(r.view().waiting, "{feed:?}");
        assert_eq!((r.view().at, r.view().of), (2, 3));
        assert_eq!(r.synth_ended(1, true), [Act::Play(1), Act::Synth(2)]);
        assert!(!r.view().waiting);
    }
}

#[test]
fn a_fresh_reading_waits_for_its_first_sentence() {
    for feed in BOTH {
        let (r, _) = start(feed, SpeedAt::Nowhere, 3);
        assert!(r.view().waiting && r.view().at == 1, "{feed:?}");
        assert_eq!(r.awaited(), Some(0));
    }
}

#[test]
fn pause_goes_to_the_player_only() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Nowhere);
        assert_eq!(r.toggle_pause(), [Act::PausePlayer]);
        assert!(r.view().paused);
        assert!(r.synth_ended(1, true).is_empty(), "the engine goes on, held");
        assert_eq!(r.toggle_pause(), [Act::ResumePlayer]);
        assert!(!r.view().paused);
    }
}

#[test]
fn a_pause_between_sentences_holds_the_next() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Nowhere);
        assert_eq!(r.player_ended(0, true), [Act::Remove(0)], "waiting for 1");
        assert!(r.toggle_pause().is_empty(), "no player: nothing to stop");
        assert!(r.view().paused);
        assert!(r.synth_ended(1, true).is_empty(), "{feed:?}: held, not played");
        assert_eq!(r.toggle_pause(), [Act::Play(1), Act::Synth(2)]);
        assert!(!r.view().paused && !r.view().waiting);
    }
}

#[test]
fn a_pause_while_a_lookahead_is_ready_holds_it_after_the_player_ends() {
    let mut r = playing(Feed::PerSentence, SpeedAt::Nowhere);
    r.synth_ended(1, true);
    assert_eq!(r.toggle_pause(), [Act::PausePlayer]);
    assert_eq!(r.next(), [Act::EndPlayer, Act::Remove(0), Act::Play(1), Act::Synth(2)], "next clears the pause");
    assert!(!r.view().paused);
}

#[test]
fn a_speed_step_resynthesises_with_speed_in_the_engine() {
    let mut r = playing(Feed::PerSentence, SpeedAt::Engine);
    assert_eq!(r.step_speed(true), [Act::EndPlayer, Act::EndEngine, Act::Remove(0), Act::Remove(1), Act::Synth(0)]);
    assert_eq!(r.speed(), Speed(125));
    assert_eq!(r.view().speed, Some(Speed(125)));
    assert!(r.view().waiting);
    assert_eq!(r.synth_ended(0, true), [Act::Play(0), Act::Synth(1)]);
    // A lookahead already ready goes too, and the engine has no run to end.
    r.synth_ended(1, true);
    assert_eq!(r.step_speed(false), [Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Synth(0)]);
}

#[test]
fn a_speed_step_replays_with_speed_in_the_player() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Player);
        assert_eq!(r.step_speed(true), [Act::EndPlayer, Act::Play(0)], "{feed:?}: the engine untouched");
        assert_eq!(r.speed(), Speed(125));
        assert!(r.synth_ended(1, true).is_empty(), "the lookahead in the engine is kept");
        assert_eq!(r.player_ended(0, true), [Act::Remove(0), Act::Play(1), Act::Synth(2)]);
    }
}

#[test]
fn a_fixed_speed_and_the_clamps_change_nothing() {
    let mut r = playing(Feed::PerSentence, SpeedAt::Nowhere);
    assert!(r.step_speed(true).is_empty());
    assert_eq!(r.view().speed, None);
    let (mut r, _) = Reader::start(texts(2), Speed(300), SpeedAt::Player, Feed::Lines);
    r.synth_ended(0, true);
    assert!(r.step_speed(true).is_empty(), "already at 3.0");
}

#[test]
fn a_speed_step_clears_a_pause() {
    let mut r = playing(Feed::Lines, SpeedAt::Player);
    r.toggle_pause();
    assert_eq!(r.step_speed(true), [Act::EndPlayer, Act::Play(0)]);
    assert!(!r.view().paused);
}

/// An engine speed with a fed engine has no way to be applied: the model must not believe the
/// speed moved, nor that a held playback went on, when nothing was done.
#[test]
fn a_speed_the_feed_cannot_apply_changes_nothing() {
    let mut r = playing(Feed::Lines, SpeedAt::Engine);
    assert_eq!(r.toggle_pause(), [Act::PausePlayer]);
    assert!(r.step_speed(true).is_empty());
    assert_eq!(r.speed(), Speed(100), "the speed did not move");
    assert!(r.view().paused, "the player is still held");
}

#[test]
fn next_ends_the_player_and_plays_the_lookahead() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Nowhere);
        r.synth_ended(1, true);
        assert_eq!(r.next(), [Act::EndPlayer, Act::Remove(0), Act::Play(1), Act::Synth(2)], "{feed:?}");
        assert_eq!(r.view().at, 2);
    }
}

#[test]
fn next_while_waiting_does_nothing() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Nowhere);
        r.player_ended(0, true);
        assert!(r.next().is_empty(), "{feed:?}");
        assert!(r.view().waiting);
        let (mut fresh, _) = start(feed, SpeedAt::Nowhere, 2);
        assert!(fresh.next().is_empty(), "the first sentence is awaited");
    }
}

#[test]
fn next_on_the_last_finishes() {
    for feed in BOTH {
        let (mut r, _) = start(feed, SpeedAt::Nowhere, 1);
        let closes = if feed == Feed::Lines { vec![Act::Play(0), Act::CloseInput] } else { vec![Act::Play(0)] };
        assert_eq!(r.synth_ended(0, true), closes);
        let end = match feed {
            Feed::PerSentence => vec![Act::EndPlayer, Act::Remove(0), Act::Finished],
            Feed::Lines => vec![Act::EndPlayer, Act::Remove(0), Act::EndEngine, Act::Finished],
        };
        assert_eq!(r.next(), end, "{feed:?}");
        assert!(r.next().is_empty() && r.stop().is_empty(), "over");
    }
}

#[test]
fn the_last_player_ending_finishes() {
    let (mut r, _) = start(Feed::PerSentence, SpeedAt::Nowhere, 2);
    r.synth_ended(0, true);
    r.synth_ended(1, true);
    assert_eq!(r.player_ended(0, true), [Act::Remove(0), Act::Play(1)]);
    assert_eq!(r.player_ended(1, true), [Act::Remove(1), Act::Finished]);
}

#[test]
fn stop_ends_both_and_removes_every_file() {
    let mut r = playing(Feed::PerSentence, SpeedAt::Nowhere);
    assert_eq!(r.stop(), [Act::EndEngine, Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Finished]);
    assert!(r.stop().is_empty() && r.toggle_pause().is_empty() && r.synth_ended(1, true).is_empty(), "nothing after");
    let mut r = playing(Feed::Lines, SpeedAt::Nowhere);
    r.synth_ended(1, true);
    assert_eq!(r.stop(), [Act::EndEngine, Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Finished]);
}

#[test]
fn a_failed_engine_or_player_fails_once() {
    for feed in BOTH {
        let mut r = playing(feed, SpeedAt::Nowhere);
        // A run that ended badly has no engine to end; a fed engine that answered badly has.
        let want = match feed {
            Feed::PerSentence => vec![Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Failed],
            Feed::Lines => vec![Act::EndEngine, Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Failed],
        };
        assert_eq!(r.synth_ended(1, false), want, "{feed:?}: an engine failure");
        assert!(r.player_ended(0, false).is_empty() && r.fail().is_empty(), "once");
        let mut r = playing(feed, SpeedAt::Nowhere);
        assert_eq!(r.player_ended(0, false), [Act::EndEngine, Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Failed]);
    }
}

/// A `PerSentence` engine with no run alive is not ended.
#[test]
fn a_failure_without_a_run_omits_the_engine() {
    let mut r = playing(Feed::PerSentence, SpeedAt::Nowhere);
    r.synth_ended(1, true);
    assert_eq!(r.fail(), [Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Failed]);
}

#[test]
fn a_stale_synth_end_is_ignored() {
    let mut r = playing(Feed::PerSentence, SpeedAt::Nowhere);
    assert!(r.synth_ended(0, true).is_empty() && r.synth_ended(2, true).is_empty());
    assert_eq!(r.awaited(), Some(1));
}

#[test]
fn lines_the_last_answer_closes_the_input() {
    let (mut r, _) = start(Feed::Lines, SpeedAt::Nowhere, 3);
    assert_eq!(r.synth_ended(0, true), [Act::Play(0), Act::Synth(1)]);
    assert!(r.synth_ended(1, true).is_empty());
    assert_eq!(r.player_ended(0, true), [Act::Remove(0), Act::Play(1), Act::Synth(2)]);
    assert_eq!(r.synth_ended(2, true), [Act::CloseInput]);
    assert!(r.engine_ended().is_empty(), "the end after the input was closed");
    assert_eq!(r.player_ended(1, true), [Act::Remove(1), Act::Play(2)]);
    assert_eq!(r.player_ended(2, true), [Act::Remove(2), Act::Finished], "no EndEngine: it ended");
}

#[test]
fn lines_an_engine_that_ends_early_fails() {
    let mut r = playing(Feed::Lines, SpeedAt::Nowhere);
    assert_eq!(r.engine_ended(), [Act::EndEngine, Act::EndPlayer, Act::Remove(0), Act::Remove(1), Act::Failed]);
    assert!(r.engine_ended().is_empty(), "once");
}

#[test]
fn lines_awaited_follows_the_feed() {
    let (mut r, _) = start(Feed::Lines, SpeedAt::Nowhere, 2);
    assert_eq!(r.awaited(), Some(0));
    assert_eq!(r.synth_ended(0, true), [Act::Play(0), Act::Synth(1)]);
    assert_eq!(r.awaited(), Some(1));
    assert_eq!(r.synth_ended(1, true), [Act::CloseInput]);
    assert_eq!(r.awaited(), None, "after the last answer");
    let (mut r, _) = start(Feed::Lines, SpeedAt::Nowhere, 3);
    r.synth_ended(0, true);
    r.synth_ended(1, true);
    assert_eq!(r.awaited(), None, "1 answered, 0 still playing");
}

#[test]
fn an_empty_reading_is_over_at_once() {
    let (mut r, acts) = Reader::start(Vec::new(), Speed(100), SpeedAt::Nowhere, Feed::Lines);
    assert_eq!(acts, [Act::Finished]);
    assert!(r.stop().is_empty());
}

#[test]
fn the_sentences_are_kept_for_the_glue() {
    let (r, _) = start(Feed::PerSentence, SpeedAt::Nowhere, 2);
    assert_eq!(r.sentence(1), "Sentence 1.");
}
