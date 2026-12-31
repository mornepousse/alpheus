//! The OSD's leaf: the trigger memory and the pill's hide timer.
//!
//! It says what the surface must do about a message, a verb or the timer. No Wayland: the glue (`surface.rs`) owns the layer, the pool
//! and the buffers, and the root maps the `Out` (`App::map_osd`).
//!
//! Never:
//! - name `App` or `wayland`: the timer's callback is given in by the root;
//! - read the clock: every method takes `now`.
//!
//! See: docs/features/osd.md and docs/decisions.md ("Brightness is shown on request, read once").

use alpheus_bar::state::msg::Msg;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::log::write as log;
use alpheus_config::{bar::bar_config::BarConfig, bar::module_id::ModuleId, notify::osd_kind::OsdKind};
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow;
use alpheus_notify::notify::bubble_moves;
use alpheus_sources::backlight;
use alpheus_status::osd::display::{Osd, timeout};
use alpheus_status::osd::heard::Heard;
use alpheus_status::osd::pill::{Pill, describe};
use alpheus_status::osd::rows::rows;
use alpheus_surface::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::Instant;
use surface::OpenOsd;

/// The pill's Wayland surface.
pub(super) mod surface;

/// What the surface must do, answered by every entry of the leaf; `App::map_osd` carries it out.
#[must_use]
#[derive(Debug, PartialEq)]
pub(crate) enum Out {
    /// Nothing shows, nothing changes.
    Nothing,
    /// The row the surface shows now (`what`: the log line's words): created, updated or moved.
    Row { boxed: Boxed, what: String },
    /// The surface goes (`why`: the log line's words).
    Drop(&'static str),
}

/// Where a row goes on the surface.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// No surface: made on the focused output.
    Create,
    /// The surface stays and shows the new row.
    Update,
    /// The row changed and the focus moved: the surface goes, a new one is made.
    Move,
}

/// The OSD on the daemon: the trigger memory and the pill with its deadline, the surface while
/// the pill shows (glue, `surface.rs`) and the hide timer.
pub(crate) struct OsdApp {
    /// The OSD's trigger memory and the pill shown with its deadline (`mod.rs`): a few words at rest.
    model: Osd,
    /// The OSD's surface while the pill shows; None at rest.
    open: Option<OpenOsd>,
    /// The pill's hide timer: armed only while it shows.
    timer: DeadlineTimer,
}

impl OsdApp {
    /// Nothing shown, nothing armed. Written out (not derived) so the guardrail that lists every
    /// timer still counts this one.
    pub(crate) fn new() -> OsdApp {
        OsdApp { model: Osd::default(), open: None, timer: DeadlineTimer::new() }
    }

    /// A message of the bar, before the bar applies it: the pill it asks for, if any. A sound
    /// message goes through the trigger rules (`osd::Watch`) and a passive kind's (Bluetooth, the
    /// bell's view, the power profile, the compositor's keyboard layout, the active player) through
    /// `osd::Kinds`; the pill shows when its kind is listed. Returns at once unless the module is
    /// on and the message's kind is listed, so a kind not listed keeps no memory either.
    pub(crate) fn heard(&mut self, m: &Msg, config: &BarConfig, now: Instant) -> Out {
        match self.pill_for(m, config, now) {
            Some(pill) => self.show(pill, now, config),
            None => Out::Nothing,
        }
    }

    fn pill_for(&mut self, m: &Msg, config: &BarConfig, now: Instant) -> Option<Pill> {
        let kind = match m {
            Msg::Sound(_) => return self.heard_sound(m, config, now),
            Msg::Bluetooth(_) => OsdKind::Bluetooth,
            Msg::Notifications(_) => OsdKind::Dnd,
            Msg::Profile(_) => OsdKind::Profile,
            Msg::Compositor(_) => OsdKind::Layout,
            Msg::Media(_) => OsdKind::Track,
            _ => return None,
        };
        if !osd_shows(config, kind) {
            return None;
        }
        let kinds = &mut self.model.kinds;
        match m {
            Msg::Bluetooth(s) => kinds.bluetooth(s.as_ref(), now),
            Msg::Notifications(view) => kinds.dnd(*view, now),
            Msg::Profile(s) => kinds.profile(s.as_ref(), now),
            Msg::Compositor(s) => kinds.layout(s.as_ref(), now),
            Msg::Media(v) => kinds.track(v.as_ref(), now),
            _ => None,
        }
    }

    /// Every sound message: the trigger rules, then the pill when they say so and its kind is
    /// listed. Nothing without the module, nor without a `volume` or `mic` kind.
    fn heard_sound(&mut self, m: &Msg, config: &BarConfig, now: Instant) -> Option<Pill> {
        let Msg::Sound(s) = m else { return None };
        if !osd_shows(config, OsdKind::Volume) && !osd_shows(config, OsdKind::Mic) {
            return None;
        }
        match self.model.sound(s.as_ref(), now) {
            Heard::Baseline => {
                log("osd: sound baseline");
                None
            }
            Heard::Show(pill) => {
                let kind = if matches!(pill, Pill::Mic(_)) { OsdKind::Mic } else { OsdKind::Volume };
                osd_shows(config, kind).then_some(pill)
            }
            Heard::Quiet => None,
        }
    }

    /// The one way to show something (sound and the brightness verb): the pill replaced, its
    /// deadline `timeout_ms` from now, the row the surface follows.
    pub(crate) fn show(&mut self, pill: Pill, now: Instant, config: &BarConfig) -> Out {
        let what = describe(&pill);
        self.model.show(pill, now, timeout(&config.osd));
        match self.model.shown() {
            Some(pill) => Out::Row { boxed: rows(pill, config.osd.width), what },
            None => Out::Drop("hidden"),
        }
    }

    /// `alpheus-launch --osd brightness` (reads backlight once) and `--osd show` (shows a
    /// script-supplied pill). With the module off (or `brightness` not in `[osd] kinds`, or no
    /// backlight), nothing shows (the verb is answered Done all the same, exit 0).
    pub(crate) fn verb(&mut self, request: &Request, config: &BarConfig, now: Instant) -> Out {
        match request {
            Request::Osd(OsdVerb::Brightness) => {
                if !osd_enabled(config) {
                    log("osd: brightness asked, but the osd module is not in modules");
                    return Out::Nothing;
                }
                if !osd_shows(config, OsdKind::Brightness) {
                    log("osd: brightness asked, but brightness is not in osd.kinds");
                    return Out::Nothing;
                }
                let cfg = &config.osd;
                if let Some(p) = backlight::level(&cfg.backlight_dir, &cfg.backlight) {
                    self.show(Pill::Brightness(p), now, config)
                } else {
                    log("osd: no backlight device, nothing shown");
                    Out::Nothing
                }
            }
            Request::OsdShow(show) => {
                if !osd_enabled(config) {
                    log("osd: custom pill asked, but the osd module is not in modules");
                    return Out::Nothing;
                }
                let pill = match show {
                    OsdShow::Level { icon, percent } => Pill::CustomLevel { icon: *icon, percent: *percent },
                    OsdShow::Text { icon, label, word } => Pill::CustomText { icon: *icon, label: label.clone(), word: word.clone() },
                };
                self.show(pill, now, config)
            }
            _ => Out::Nothing,
        }
    }

    /// The hide timer fired: expired at the real time, never before the deadline it was armed
    /// for; a later change moved the deadline, which the caller's `sync` arms again.
    pub(crate) fn expire(&mut self, now: Instant) -> Out {
        self.timer.fired();
        match self.model.expire(now) {
            true => Out::Drop("timeout"),
            false => Out::Nothing,
        }
    }

    /// The compositor closed the pill, or its output went: hidden, never reopened; the next change
    /// shows a new one.
    pub(crate) fn hidden(&mut self) {
        self.model.hide();
    }

    /// The hide timer follows the pill's deadline: armed only while it shows.
    pub(crate) fn sync<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, tick: fn(&mut D, Instant)) {
        let deadline = self.model.deadline();
        self.timer.sync_opt(handle, deadline, tick);
    }
}

/// Whether `osd` is in the bar's `modules`.
fn osd_enabled(config: &BarConfig) -> bool {
    config.modules.contains(&ModuleId::Osd)
}

/// Whether the module is on and `[osd] kinds` lists `kind`.
fn osd_shows(config: &BarConfig, kind: OsdKind) -> bool {
    osd_enabled(config) && config.osd.kinds.contains(&kind)
}

/// Where `boxed` goes: `on` is the row and the output name of the surface shown, if any, `focused`
/// the name of the focused output (None: the compositor's choice).
pub(crate) fn place(on: Option<(&Boxed, Option<&str>)>, boxed: &Boxed, focused: Option<&str>) -> Place {
    match on {
        None => Place::Create,
        Some((row, name)) if bubble_moves(row != boxed, focused, name) => Place::Move,
        Some(_) => Place::Update,
    }
}

#[cfg(test)]
mod tests;
