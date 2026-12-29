//! `Loaded`, what a state file read at start makes of the timer and the shutdown.

use crate::focus::lengths::Lengths;
use crate::focus::timer::Timer as Model;
use crate::poweroff::shutdown::Shutdown;
use crate::steps::dropped::Dropped;
use crate::steps::due::step;
use crate::steps::load_ctx::LoadCtx;

/// What a state file read at start makes of the timer.
#[derive(Debug, PartialEq, Eq)]
pub struct Loaded {
    pub model: Model,
    /// The shutdown on file, even one whose end has passed: the wiring warns first.
    pub shutdown: Option<Shutdown>,
    /// Why a shutdown on file was dropped, if it was.
    pub dropped: Option<Dropped>,
    /// The file was there and unreadable (to be dropped).
    pub unreadable: bool,
    /// An end passed while the daemon was not running (applied once, silently).
    pub ended: bool,
}

/// Reads the state file's text (None when there is no file) into the timer to start with.
pub fn load(text: Option<&str>, l: &Lengths, now: u64, ctx: &LoadCtx) -> Loaded {
    // No file, or a file we cannot read: start idle.
    let idle = Model::Idle { done: false };
    let Some(text) = text else { return Loaded { model: idle, shutdown: None, dropped: None, unreadable: false, ended: false } };
    let Some((model, shutdown)) = Model::parse_pair(text, now) else {
        return Loaded { model: idle, shutdown: None, dropped: None, unreadable: true, ended: false };
    };
    // A shutdown is kept only if it can run and was scheduled during this boot: a file left by an
    // earlier session must never power the machine off after the next login.
    let (shutdown, dropped) = match shutdown {
        Some(_) if !ctx.has_poweroff => (None, Some(Dropped::NoPoweroff)),
        Some(s) if ctx.boot_secs.is_none_or(|b| s.set < b.saturating_mul(1000)) => (None, Some(Dropped::BeforeBoot)),
        other => (other, None),
    };
    // An end that passed while the daemon was not running is applied now, once.
    let (model, end, _) = step(model, l, now);
    Loaded { model, shutdown, dropped, unreadable: false, ended: end.is_some() }
}
