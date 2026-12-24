//! The privacy indicators' off-delay on the daemon: one timer, the bar's, armed only while an
//! indicator is pending off, popup open or not.
//!
//! Never: let the popup own the timer, or arm it without a pending off (`sync_off` takes the
//! model's deadline, which is None without one).
//!
//! See: docs/features/privacy.md

use super::Out;
use alpheus_bar::state::capture_view::CaptureView;
use alpheus_bar::state::msg::Msg;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_status::privacy::indicators::Privacy;
use alpheus_status::privacy::render_popup::RenderPopup as _;
use alpheus_surface::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::{Duration, Instant};

/// The privacy module's state on the daemon: the machine (holds, delays, ignore list) and the
/// off-delay's timer. The bar holds only the view of it (`Bar.privacy`), set after each change.
pub(crate) struct PrivacyApp {
    machine: Privacy,
    off_delay: DeadlineTimer,
}

impl PrivacyApp {
    pub(crate) fn new() -> PrivacyApp {
        PrivacyApp { machine: Privacy::new(Vec::new()), off_delay: DeadlineTimer::new() }
    }

    /// The same, ignoring the apps `[privacy] ignore` names.
    pub(crate) fn ignoring(mut self, ignore: Vec<String>) -> PrivacyApp {
        self.machine = Privacy::new(ignore);
        self
    }

    /// Feeds the machine from a sound or compositor message, at `now`; called before the bar
    /// applies it. True when what is shown changed. Without `privacy` in the config's modules
    /// nothing is read or kept. A compositor that is down counts as not casting.
    pub(crate) fn feed(&mut self, m: &Msg, config: &BarConfig, now: Instant) -> bool {
        if !config.modules.contains(&ModuleId::Privacy) {
            return false;
        }
        match m {
            Msg::Sound(None) => self.machine.set_sound(None, false, now),
            Msg::Sound(Some(s)) => self.machine.set_sound(s.capture.as_ref(), s.source.map(|v| v.muted).unwrap_or(false), now),
            Msg::Compositor(Some(c)) => self.machine.set_casting(c.casting, c.cast_hold, now),
            Msg::Compositor(None) => self.machine.set_casting(false, Duration::ZERO, now),
            _ => false,
        }
    }

    /// The cameras a scan found held, at `now`. True when what is shown changed.
    pub(crate) fn set_devices(&mut self, camera: alpheus_vocab::privacy::indicator::Indicator, now: Instant) -> bool {
        self.machine.set_devices(camera, now)
    }

    /// alpheus's own recording started or ended, at `now`. True when what is shown changed.
    pub(crate) fn set_recording(&mut self, recording: bool, now: Instant) -> bool {
        self.machine.set_recording(recording, now)
    }

    /// Applies what is due at `now`. True when what is shown changed.
    pub(crate) fn due(&mut self, now: Instant) -> bool {
        self.machine.due(now)
    }

    /// The popup's rows.
    pub(crate) fn render(&self) -> alpheus_bar::widgets::boxed::Boxed {
        self.machine.render()
    }

    /// What the bar paints of the machine now.
    fn view(&self) -> CaptureView {
        CaptureView::new(self.machine.shown().clone(), self.machine.mic_muted())
    }

    /// What is shown changed: the bar's `view` follows the machine (the bar is redrawn after the
    /// pass), and the answer says what the popup and the root do next.
    pub(crate) fn publish(&mut self, view: &mut CaptureView, popup_open: bool) -> Out {
        *view = self.view();
        super::app::changed(&self.machine, popup_open)
    }

    /// Arms the timer at the machine's earliest pending off, removes it when there is none.
    pub(crate) fn sync_off<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, fire: fn(&mut D, Instant)) {
        self.off_delay.sync_opt(handle, self.machine.deadline(), fire);
    }

    /// Called first by the timer's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.off_delay.fired();
    }
}

#[cfg(test)]
mod tests {
    //! Nothing is armed at rest: the object builds its timer without a loop handle, so there is
    //! nothing to arm until a pending off is synced. The feed reads a sound or compositor message
    //! only with the module, and what it shows is what the bar's view says.
    use super::*;
    use alpheus_base::sys::clock::LocalTime;
    use alpheus_common::backends::sound::volume::Volume;
    use alpheus_compositor::state::example::example;
    use alpheus_sources::sound::sound_state::SoundState;

    const H: LocalTime = LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 };

    #[test]
    fn nothing_is_armed_at_rest() {
        assert!(!PrivacyApp::new().off_delay.is_armed());
    }

    fn holding_the_mic() -> SoundState {
        let mic = alpheus_vocab::privacy::indicator::Indicator { names: vec!["firefox".into()], unnamed: false };
        SoundState { capture: Some(alpheus_vocab::privacy::capture::Capture { mic, ..Default::default() }), ..SoundState::default() }
    }

    #[test]
    fn feed_reads_a_message_only_with_the_module() {
        let now = Instant::now();
        let mut p = PrivacyApp::new();
        let on = &BarConfig::default();
        assert!(on.modules.contains(&ModuleId::Privacy));
        assert!(p.feed(&Msg::Sound(Some(holding_the_mic())), on, now), "the microphone lights");
        assert!(p.view().shown().mic.active());
        assert!(!p.feed(&Msg::Sound(Some(holding_the_mic())), on, now), "same capture: nothing changed");
        let mut muted = holding_the_mic();
        muted.source = Some(Volume { percent: 40, muted: true });
        assert!(p.feed(&Msg::Sound(Some(muted)), on, now), "the mute flip changes what is drawn");
        assert!(p.view().mic_muted());
        assert!(p.feed(&Msg::Sound(None), on, now), "the source down: no capture");
        assert!(!p.view().mic_muted());
        // The off-delay keeps it shown for now; it goes once due.
        assert!(p.machine.deadline().is_some());

        let mut config = BarConfig::default();
        config.modules.retain(|m| *m != ModuleId::Privacy);
        let mut off = PrivacyApp::new();
        assert!(!off.feed(&Msg::Sound(Some(holding_the_mic())), &config, now));
        assert!(!off.view().shown().mic.active() && off.machine.deadline().is_none(), "nothing kept");
    }

    #[test]
    fn feed_reads_the_compositor_casting_even_when_the_bar_draws_the_same() {
        let (now, on) = (Instant::now(), &BarConfig::default());
        let mut p = PrivacyApp::new();
        let mut e = example();
        assert!(!p.feed(&Msg::Compositor(Some(e.clone())), on, now), "not casting");
        e.casting = true;
        assert!(p.feed(&Msg::Compositor(Some(e.clone())), on, now), "the screen lights");
        assert!(p.view().shown().screen.active());
        e.casting = false;
        e.cast_hold = Duration::ZERO;
        p.feed(&Msg::Compositor(Some(e)), on, now);
        assert!(p.view().shown().screen.active(), "the off-delay still applies");
        p.feed(&Msg::Compositor(None), on, now);
        assert!(p.machine.deadline().is_some());
        assert!(p.due(now + alpheus_status::privacy::indicators::OFF_DELAY));
        assert!(!p.view().shown().screen.active());
    }

    #[test]
    fn feed_ignores_every_other_message() {
        let on = &BarConfig::default();
        let mut p = PrivacyApp::new();
        assert!(!p.feed(&Msg::Clock(H), on, Instant::now()));
        assert!(!p.feed(&Msg::Network(None), on, Instant::now()));
        assert!(!p.view().shown().mic.active());
    }
}
