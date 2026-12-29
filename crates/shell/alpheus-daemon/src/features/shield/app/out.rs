//! What the root does after a Shield transition (`startup/route/shield.rs`).
//!
//! It is one small fixed struct per event, never a list. Each field is one thing to carry out; `steps` hands them to the
//! root one by one, in a fixed order, with no allocation.
//!
//! Never: grow a field into a `Vec` (a repeated step is merged: a publish twice is one publish).

use super::step::Step;
use crate::shell::socket::pending::Pending;
use alpheus_common::exec::argv::Argv;
use alpheus_shield::shield::notice_kind::NoticeKind;
use alpheus_shield::shield::run::job::Job;
use alpheus_shield::shield::state::edge::Edge;
use alpheus_vocab::shield::quick_out::QuickOut;

type Spawn = (Job, u64, Argv);
type Picker = (Vec<String>, Vec<(u32, String)>, Pending);

/// What the root does after a transition.
#[must_use]
#[derive(Default)]
pub(crate) struct Out {
    /// At most two workers (a verb that switches and reads).
    spawn: [Option<Spawn>; 2],
    quick: Option<QuickOut>,
    auto_refused: bool,
    /// At most three notices (a failed switch, a flag edge, a nothing-blocked).
    notices: [Option<NoticeKind>; 3],
    hooks: Option<bool>,
    publish: bool,
    timer: bool,
    /// The inner edge is what the flag did, if anything.
    auto: Option<Option<Edge>>,
    picker: Option<Picker>,
}

impl Out {
    /// `Bar.shield` follows the model.
    pub(crate) fn published() -> Out {
        Out { publish: true, ..Out::default() }
    }

    /// The view and the timer follow the model.
    pub(crate) fn tracked() -> Out {
        Out { publish: true, timer: true, ..Out::default() }
    }

    /// The model moved: the view, the timer and automatic Shield follow.
    pub(crate) fn followed(edge: Option<Edge>) -> Out {
        Out::tracked().auto(Some(edge))
    }

    pub(crate) fn spawned(job: Job, generation: u64, argv: Argv) -> Out {
        Out { spawn: [Some((job, generation, argv)), None], ..Out::default() }
    }

    pub(crate) fn noticed(kind: NoticeKind) -> Out {
        Out { notices: [Some(kind), None, None], ..Out::default() }
    }

    pub(crate) fn with_quick(quick: QuickOut) -> Out {
        Out { quick: Some(quick), ..Out::default() }
    }

    pub(crate) fn with_picker(lines: Vec<String>, ids: Vec<(u32, String)>, pending: Pending) -> Out {
        Out { picker: Some((lines, ids, pending)), ..Out::default() }
    }

    pub(crate) fn refused_switch() -> Out {
        Out { auto_refused: true, ..Out::noticed(NoticeKind::SwitchFailed) }
    }

    /// Automatic Shield hears `edge` (None: nothing changed, the state is read again).
    pub(crate) fn auto(mut self, edge: Option<Option<Edge>>) -> Out {
        self.auto = edge;
        self
    }

    /// The hooks hear the flag's edge, if there was one (true: on).
    pub(crate) fn hooking(mut self, edge: Option<Edge>) -> Out {
        self.hooks = edge.map(|e| e == Edge::On);
        self
    }

    /// Adds what `later` asks after what this one asks. A step that is already asked is asked once;
    /// the flag's edge for automatic Shield is kept over a later "no edge". A list that is full
    /// drops the newest entry, which the leaf's own tests bound (no event fills one).
    pub(crate) fn then(mut self, later: Out) -> Out {
        for s in later.spawn.into_iter().flatten() {
            push(&mut self.spawn, s);
        }
        for n in later.notices.into_iter().flatten() {
            push(&mut self.notices, n);
        }
        self.quick = later.quick.or(self.quick);
        self.auto_refused |= later.auto_refused;
        self.hooks = later.hooks.or(self.hooks);
        self.publish |= later.publish;
        self.timer |= later.timer;
        self.auto = match (self.auto, later.auto) {
            (Some(Some(edge)), _) => Some(Some(edge)),
            (_, other) => other,
        };
        self.picker = self.picker.or(later.picker);
        self
    }

    /// Whether there is nothing to carry out.
    #[cfg(test)]
    pub(crate) fn asks_nothing(self) -> bool {
        self.steps().next().is_none()
    }

    /// The steps, in the order the root carries them out: workers, the panel's news, the refusal,
    /// the notices, the hooks, the view, the timer, automatic Shield, the picker.
    pub(crate) fn steps(self) -> impl Iterator<Item = Step> {
        Steps { out: self, phase: 0 }
    }
}

/// The steps of one `Out`, taken one at a time.
struct Steps {
    out: Out,
    phase: u8,
}

impl Iterator for Steps {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        loop {
            let out = &mut self.out;
            let step = match self.phase {
                0 => out.spawn.iter_mut().find_map(Option::take).map(|(job, generation, argv)| Step::Spawn(job, generation, argv)),
                1 => out.quick.take().map(Step::Quick),
                2 => std::mem::take(&mut out.auto_refused).then_some(Step::AutoRefused),
                3 => out.notices.iter_mut().find_map(Option::take).map(Step::Notice),
                4 => out.hooks.take().map(Step::Hooks),
                5 => std::mem::take(&mut out.publish).then_some(Step::Publish),
                6 => std::mem::take(&mut out.timer).then_some(Step::Timer),
                7 => out.auto.take().map(Step::Auto),
                8 => out.picker.take().map(|(lines, ids, pending)| Step::Picker { lines, ids, pending }),
                _ => return None,
            };
            if step.is_some() {
                return step;
            }
            self.phase += 1;
        }
    }
}

/// Puts `item` in the first free slot; a full list drops it.
fn push<T, const N: usize>(slots: &mut [Option<T>; N], item: T) {
    debug_assert!(slots.iter().any(Option::is_none), "a Shield answer list is full");
    if let Some(slot) = slots.iter_mut().find(|s| s.is_none()) {
        *slot = Some(item);
    }
}
