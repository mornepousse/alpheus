//! The clock's one source on the loop and the period it was armed for: a minute, or a second when
//! `[clock] format` or `date` shows seconds. A change of the format that changes the period arms
//! the source again, in place of the old one: never a second timer.
//!
//! Never:
//! - keep two clock sources, or arm one for a period that did not change;
//! - build the timer here: `startup` builds it (`clock_source`) and hands the way to arm it.

use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};

/// What arms the clock's source for a period (`seconds`): None when the loop refused it.
pub type Arm<D> = fn(&LoopHandle<'static, D>, bool) -> Option<RegistrationToken>;

#[derive(Debug, Default)]
pub struct ClockTick {
    token: Option<RegistrationToken>,
    /// The period armed: true for one tick a second.
    seconds: bool,
}

impl ClockTick {
    /// Arms the source for `seconds` (at start, once). False: the loop refused it.
    pub fn start<D: 'static>(&mut self, handle: &LoopHandle<'static, D>, seconds: bool, arm: Arm<D>) -> bool {
        self.seconds = seconds;
        self.token = arm(handle, seconds);
        self.token.is_some()
    }

    /// Follows a format that now wants `seconds`: the source is replaced when the period differs,
    /// left alone otherwise. True when it was armed again.
    pub fn follow<D: 'static>(&mut self, handle: &LoopHandle<'static, D>, seconds: bool, arm: Arm<D>) -> bool {
        if self.token.is_none() || self.seconds == seconds {
            return false;
        }
        // The new source first: a loop that refuses it leaves the clock ticking as it was.
        let Some(new) = arm(handle, seconds) else {
            super::clock_kept();
            return false;
        };
        if let Some(old) = self.token.replace(new) {
            handle.remove(old);
        }
        self.seconds = seconds;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay_client_toolkit::reexports::calloop::EventLoop;
    use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
    use std::time::Duration;

    /// What each firing of the test's clock saw: the period it was armed for.
    #[derive(Default)]
    struct Fires(Vec<bool>);

    /// Stands for `startup::clock_source`: fires at once, then not again within the test.
    fn arm(handle: &LoopHandle<'static, Fires>, seconds: bool) -> Option<RegistrationToken> {
        let timer = Timer::immediate();
        handle
            .insert_source(timer, move |_, _, fires: &mut Fires| {
                fires.0.push(seconds);
                TimeoutAction::ToDuration(Duration::from_secs(3600))
            })
            .ok()
    }

    fn run(l: &mut EventLoop<'static, Fires>, fires: &mut Fires) {
        l.dispatch(Some(Duration::from_millis(5)), fires).unwrap();
    }

    #[test]
    fn a_seconds_format_rechooses_the_tick_period() {
        let mut l = EventLoop::<Fires>::try_new().unwrap();
        let (mut tick, mut fires) = (ClockTick::default(), Fires::default());
        assert!(tick.start(&l.handle(), false, arm));
        run(&mut l, &mut fires);
        assert!(!tick.follow(&l.handle(), false, arm), "the same period is left alone");
        assert!(tick.follow(&l.handle(), true, arm), "minutes to seconds");
        run(&mut l, &mut fires);
        assert!(tick.follow(&l.handle(), false, arm), "and back");
        run(&mut l, &mut fires);
        assert_eq!(fires.0, [false, true, false], "each armed once, the replaced sources never fire again");
    }

    #[test]
    fn a_refused_source_leaves_the_old_one_ticking() {
        let mut l = EventLoop::<Fires>::try_new().unwrap();
        let (mut tick, mut fires) = (ClockTick::default(), Fires::default());
        tick.start(&l.handle(), false, arm);
        assert!(!tick.follow(&l.handle(), true, |_, _| None), "the loop refused the new period");
        run(&mut l, &mut fires);
        assert_eq!(fires.0, [false], "the old source still fires");
        assert!(!tick.seconds, "and the period is the old one");
    }

    #[test]
    fn a_replaced_source_is_gone() {
        let mut l = EventLoop::<Fires>::try_new().unwrap();
        let (mut tick, mut fires) = (ClockTick::default(), Fires::default());
        tick.start(&l.handle(), false, arm);
        tick.follow(&l.handle(), true, arm);
        // Both were due at once: only the second source exists.
        run(&mut l, &mut fires);
        assert_eq!(fires.0, [true]);
    }
}
