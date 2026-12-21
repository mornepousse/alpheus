//! The reading queue, the model: one sentence in the engine and one player alive, a lookahead
//! held when ready. Pure: the glue (`app/read/mod.rs`) starts the children and carries out each `Act`.
//!
//! Two kinds of engine: a run per sentence (`Feed::PerSentence`), or one engine per reading fed a
//! sentence a line at a time (`Feed::Lines`). The rules are the same; `Synth(n)` is a run in the
//! first and a line written in the second.
//!
//! Never:
//! - start a synthesis ahead of the one lookahead: `Synth(n+1)` goes with `Play(n)`;
//! - leave a file behind: every end of the reading asks `Remove` for each file it may have;
//! - keep a sentence past the reading: `Drop` wipes them.

use super::{Feed, Speed, SpeedAt};
use alpheus_common::launcher_ipc::wipe;

/// What the glue does next, in order. `EndEngine` and `EndPlayer` mean ended by us: the glue drops
/// the child and its watches, so no end comes back for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// `Feed::Lines`: the engine is started, once.
    StartEngine,
    /// Sentence n to the engine: a run (`PerSentence`), or a line written (`Lines`).
    Synth(usize),
    /// `Feed::Lines`: after the last answer, the engine's input is closed.
    CloseInput,
    Play(usize),
    PausePlayer,
    ResumePlayer,
    EndEngine,
    EndPlayer,
    /// The WAV of sentence n goes.
    Remove(usize),
    /// The reading failed: the glue says so, once.
    Failed,
    /// The reading is over (it ended, or was stopped).
    Finished,
}

/// What the pill shows of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadView {
    /// The sentence playing or awaited, from 1.
    pub at: usize,
    pub of: usize,
    /// The sentence is awaited from the engine.
    pub waiting: bool,
    pub paused: bool,
    /// `None` when the speed is fixed.
    pub speed: Option<Speed>,
}

pub struct Reader {
    sentences: Vec<String>,
    speed: Speed,
    at: SpeedAt,
    feed: Feed,
    /// The sentence playing, or awaited, or held.
    cur: usize,
    /// The sentence in the engine.
    synth: Option<usize>,
    /// A sentence whose WAV is ready and held.
    ready: Option<usize>,
    player: Option<usize>,
    paused: bool,
    waiting: bool,
    /// `Lines`: the engine is started and has not ended.
    engine: bool,
    /// `Lines`: `CloseInput` was given.
    input_closed: bool,
    /// Finished, stopped or failed: nothing more comes out.
    over: bool,
}

impl Reader {
    pub fn start(sentences: Vec<String>, speed: Speed, at: SpeedAt, feed: Feed) -> (Reader, Vec<Act>) {
        let empty = sentences.is_empty();
        let mut r = Reader {
            sentences,
            speed,
            at,
            feed,
            cur: 0,
            synth: None,
            ready: None,
            player: None,
            paused: false,
            waiting: true,
            engine: false,
            input_closed: false,
            over: empty,
        };
        if empty {
            return (r, vec![Act::Finished]);
        }
        r.synth = Some(0);
        let acts = match feed {
            Feed::PerSentence => vec![Act::Synth(0)],
            Feed::Lines => {
                r.engine = true;
                vec![Act::StartEngine, Act::Synth(0)]
            }
        };
        (r, acts)
    }

    /// The sentence the engine has now, if any: an answer line is for it.
    pub fn awaited(&self) -> Option<usize> {
        self.synth.filter(|_| !self.over)
    }

    pub fn sentence(&self, n: usize) -> &str {
        self.sentences.get(n).map_or("", String::as_str)
    }

    pub fn speed(&self) -> Speed {
        self.speed
    }

    pub fn view(&self) -> ReadView {
        ReadView {
            at: self.cur + 1,
            of: self.sentences.len(),
            waiting: self.waiting,
            paused: self.paused,
            speed: (self.at != SpeedAt::Nowhere).then_some(self.speed),
        }
    }

    /// The engine's answer for sentence `n`: a run's end (`PerSentence`) or an answer line (`Lines`);
    /// `ready` says its WAV is there.
    pub fn synth_ended(&mut self, n: usize, ready: bool) -> Vec<Act> {
        if self.over || self.synth != Some(n) {
            return Vec::new();
        }
        if !ready {
            return self.failure(Some(n));
        }
        self.synth = None;
        let mut acts = Vec::new();
        if self.player.is_none() && !self.paused {
            acts.extend(self.start_play(n));
        } else {
            self.ready = Some(n);
        }
        if self.feed == Feed::Lines && n + 1 == self.sentences.len() {
            self.input_closed = true;
            acts.push(Act::CloseInput);
        }
        acts
    }

    /// `Lines`: the engine ended. After `CloseInput` that is its clean end; before, a failure.
    pub fn engine_ended(&mut self) -> Vec<Act> {
        if self.over || self.feed != Feed::Lines || !self.engine {
            return Vec::new();
        }
        if self.input_closed {
            self.engine = false;
            return Vec::new();
        }
        let acts = self.failure(None);
        self.engine = false;
        acts
    }

    /// The glue's own failure (a refused `send`, a line too long, an answer with nothing awaited, a
    /// child that cannot be watched): the failure list, once.
    pub fn fail(&mut self) -> Vec<Act> {
        self.failure(None)
    }

    pub fn player_ended(&mut self, n: usize, ok: bool) -> Vec<Act> {
        if self.over || self.player != Some(n) {
            return Vec::new();
        }
        if !ok {
            return self.failure(None);
        }
        self.player = None;
        let mut acts = vec![Act::Remove(n)];
        self.advance(n, &mut acts);
        acts
    }

    /// Pause or resume. With no player (a sentence awaited, or one held) the pause holds the next.
    pub fn toggle_pause(&mut self) -> Vec<Act> {
        if self.over {
            return Vec::new();
        }
        if !self.paused {
            self.paused = true;
            return if self.player.is_some() { vec![Act::PausePlayer] } else { Vec::new() };
        }
        self.paused = false;
        if self.player.is_some() {
            return vec![Act::ResumePlayer];
        }
        self.ready.take().map_or_else(Vec::new, |n| self.start_play(n))
    }

    /// A speed step. In the engine the sentence is made again (the lookahead too); in the player it
    /// is played again, the engine untouched; fixed or clamped: nothing. Clears a pause.
    pub fn step_speed(&mut self, faster: bool) -> Vec<Act> {
        let stepped = self.speed.step(faster);
        // A speed in the engine of a fed reading cannot be applied (the engine is one run): nothing
        // moves, so the model never believes a held playback went on.
        let applicable = !matches!((self.at, self.feed), (SpeedAt::Nowhere, _) | (SpeedAt::Engine, Feed::Lines));
        if self.over || !applicable || stepped == self.speed {
            return Vec::new();
        }
        self.speed = stepped;
        let was_paused = std::mem::take(&mut self.paused);
        match (self.at, self.feed) {
            (SpeedAt::Engine, Feed::PerSentence) => self.resynth(),
            (SpeedAt::Player, _) => match (self.player, self.ready) {
                (Some(n), _) => vec![Act::EndPlayer, Act::Play(n)],
                (None, Some(n)) if was_paused => {
                    self.ready = None;
                    self.start_play(n)
                }
                _ => Vec::new(),
            },
            _ => Vec::new(), // checked above: not reached
        }
    }

    /// Skips the sentence playing; nothing while one is awaited. Clears a pause.
    pub fn next(&mut self) -> Vec<Act> {
        if self.over {
            return Vec::new();
        }
        if let Some(n) = self.player.take() {
            self.paused = false;
            let mut acts = vec![Act::EndPlayer, Act::Remove(n)];
            self.advance(n, &mut acts);
            return acts;
        }
        match (self.paused, self.ready) {
            (true, Some(n)) => {
                self.paused = false;
                self.ready = None;
                self.start_play(n)
            }
            _ => Vec::new(),
        }
    }

    pub fn stop(&mut self) -> Vec<Act> {
        if self.over {
            return Vec::new();
        }
        let mut acts = self.teardown(None);
        acts.push(Act::Finished);
        acts
    }

    /// Plays `n`, and asks for the next sentence.
    fn start_play(&mut self, n: usize) -> Vec<Act> {
        self.player = Some(n);
        self.cur = n;
        self.waiting = false;
        let mut acts = vec![Act::Play(n)];
        if n + 1 < self.sentences.len() {
            self.synth = Some(n + 1);
            acts.push(Act::Synth(n + 1));
        }
        acts
    }

    /// The player of `ended` is gone: the next sentence plays, is awaited, or the reading ends.
    fn advance(&mut self, ended: usize, acts: &mut Vec<Act>) {
        let next = ended + 1;
        if next >= self.sentences.len() {
            self.over = true;
            if self.engine_alive() {
                acts.push(Act::EndEngine);
            }
            self.engine = false;
            acts.push(Act::Finished);
            return;
        }
        self.cur = next;
        match self.ready {
            Some(n) if !self.paused => {
                self.ready = None;
                acts.extend(self.start_play(n));
            }
            Some(_) => {}
            None => self.waiting = true,
        }
    }

    /// The sentence made again, whatever was in hand dropped.
    fn resynth(&mut self) -> Vec<Act> {
        let cur = self.cur;
        let mut acts = self.teardown_children(None, true);
        self.ready = None;
        self.player = None;
        self.synth = Some(cur);
        self.waiting = true;
        acts.push(Act::Synth(cur));
        acts
    }

    fn engine_alive(&self) -> bool {
        match self.feed {
            Feed::PerSentence => self.synth.is_some(),
            Feed::Lines => self.engine,
        }
    }

    /// Every file that may exist, in order, `extra` (a sentence that failed) among them.
    fn live(&self, extra: Option<usize>) -> Vec<usize> {
        let mut live: Vec<usize> = [self.player, self.ready, self.synth, extra].into_iter().flatten().collect();
        live.sort_unstable();
        live.dedup();
        live
    }

    /// The engine and the player ended (the player first when `player_first`), their files removed.
    fn teardown_children(&mut self, extra: Option<usize>, player_first: bool) -> Vec<Act> {
        let mut ends = Vec::new();
        if self.engine_alive() {
            ends.push(Act::EndEngine);
        }
        if self.player.is_some() {
            ends.push(Act::EndPlayer);
        }
        if player_first {
            ends.reverse();
        }
        ends.extend(self.live(extra).into_iter().map(Act::Remove));
        ends
    }

    /// The end of everything: the children ended, the files removed, nothing left.
    fn teardown(&mut self, extra: Option<usize>) -> Vec<Act> {
        let acts = self.teardown_children(extra, false);
        self.over = true;
        self.engine = false;
        self.synth = None;
        self.ready = None;
        self.player = None;
        self.paused = false;
        self.waiting = false;
        acts
    }

    /// The failure list, once. `failed`: a sentence whose answer was refused (its file goes too; a
    /// run that ended has no engine to end).
    fn failure(&mut self, failed: Option<usize>) -> Vec<Act> {
        if self.over {
            return Vec::new();
        }
        if failed.is_some() && self.feed == Feed::PerSentence {
            self.synth = None;
        }
        let mut acts = self.teardown(failed);
        acts.push(Act::Failed);
        acts
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.sentences.iter_mut().for_each(wipe);
    }
}

#[cfg(test)]
mod tests;
