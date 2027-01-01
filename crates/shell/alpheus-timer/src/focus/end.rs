//! `End`, what came to its end, and the notification it becomes.

use crate::focus::lengths::Lengths;
use crate::focus::phase::Phase;
use crate::focus::text::length_text;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;

/// What came to its end, for the notification, the sound and the log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Countdown {
        total: u64,
    },
    /// A work session ended; `next` is the break that starts.
    WorkDone {
        next: Phase,
    },
    /// A break ended; `round` is the work round that starts.
    BreakDone {
        round: u8,
    },
    /// The long break ended: the whole set is over after `rounds` rounds.
    SetDone {
        rounds: u8,
    },
    /// The stopwatch reached its one-day cap and stopped itself.
    StopwatchCap,
}

/// The notification an end becomes, shaped like `alert_notification`.
///
/// Normal urgency, the notification server's own timeout, and one tag (`timer`) so that a
/// Pomodoro's next notice replaces the last while it is still on screen. None for the stopwatch's
/// cap, which says nothing.
pub fn incoming(end: End, l: &Lengths) -> Option<Incoming> {
    let (summary, body) = match end {
        End::Countdown { total } => ("Timer done".to_string(), length_text(total)),
        End::WorkDone { next: Phase::LongBreak } => ("Break time".into(), format!("Long break \u{b7} {}", length_text(l.long))),
        End::WorkDone { next } => ("Break time".into(), format!("Short break \u{b7} {}", length_text(l.phase(next)))),
        End::BreakDone { round } => ("Back to work".into(), format!("Round {round} of {} \u{b7} {}", l.rounds, length_text(l.work))),
        End::SetDone { rounds } => ("Pomodoro done".into(), format!("{rounds} {}", if rounds == 1 { "round" } else { "rounds" })),
        End::StopwatchCap => return None,
    };
    Some(Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary,
        body,
        actions: Vec::new(),
        urgency: Urgency::Normal,
        // -1 asks for the server's default timeout.
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: Some("timer".into()),
        value: None,
    })
}
