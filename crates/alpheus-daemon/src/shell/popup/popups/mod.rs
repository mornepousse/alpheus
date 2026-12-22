//! The popup host as one object: the open popup, the keyboard it shares with the launcher, the
//! `xdg_wm_base` it is made through and what the pointer remembers about it. One field of `App`
//! (`App::popup`); what needs more than these (the launcher, the menu's session, the module hooks)
//! stays on `App`: `popup_open` and `popup_close` (open.rs, mod.rs).
//!
//! See: docs/ARCHITECTURE.md ("The core").

mod paint;

use super::*;
use crate::config::ResourcesConfig;
use crate::features::calendar::{Calendar, CalendarApp, CalendarOut};
use crate::features::resources::{ResourcesAction, ResourcesApp};
use crate::grid::Grid;
use crate::list::Boxed;
use crate::shell::host::{OpenAsk, PopupKind};
use crate::system::Resources;
use crate::wayland::Surface;
use smithay_client_toolkit::output::OutputState;

pub(crate) use paint::PaintCtx;

/// The popup host: nothing resident at rest (`open` is None, the keyboard unbound).
pub(crate) struct Popups {
    /// The open popup (menu, tooltip, calendar...); None at rest.
    open: Option<OpenPopup>,
    /// The bound keyboard and what follows its keys.
    keyboard: Keyboard,
    /// xdg_wm_base, for the popups; None: no popups (logged once at startup).
    xdg: Option<XdgShell>,
    /// Whether the bar's layer surface goes `Exclusive` while a grabbing popup is open
    /// (`bar_exclusive_during_grab`): decided once at startup from the compositor.
    exclusive_during_grab: bool,
    /// The last press's time ON THE OPEN POPUP's surface: never the bar's `last_press` (a mouse click
    /// inside a menu running an entry sends dbusmenu's `Event` with THIS time).
    press_time: u32,
    /// The module popup last closed by `done`, and when (the calendar on Hyprland and niri; the media
    /// popup): a left press on that module within `RECENT_CLOSE_WINDOW` only closes.
    recently_closed: Option<(ModulePopup, Instant)>,
    /// What the host's `Prepare` made for the popup it is about to open (`popup_prepare`).
    prepared: Option<open::Prepared>,
    /// The asks of the loop pass (`shell/host`): what is shown stays with its owners.
    host: crate::shell::host::Host,
    /// The leaves of two module popups, held here: `App` has no room for a field (its ratchet).
    /// Each is reached only through the routing methods below, which map its `Out`.
    calendar: CalendarApp,
    resources: ResourcesApp,
}

impl Popups {
    /// A host at rest: nothing open, the keyboard unbound.
    pub(crate) fn new(xdg: Option<XdgShell>, exclusive_during_grab: bool) -> Self {
        Popups {
            open: None,
            keyboard: Keyboard::default(),
            xdg,
            exclusive_during_grab,
            press_time: 0,
            recently_closed: None,
            prepared: None,
            host: Default::default(),
            calendar: CalendarApp::default(),
            resources: ResourcesApp::default(),
        }
    }

    /// A grabbing popup closed: its bar stops holding the keyboard, if `popup_open` made it `Exclusive`
    /// (`exclusive_during_grab`: not on Hyprland, unless `keyed`). The bar is found by the parent's
    /// surface IDENTITY, never by `anchor.output` or a bar's `name`: a name can change after the fact
    /// (`update_output`) or be shared for a moment by two bars, and the wrong bar, or none, would stay
    /// stuck `Exclusive`.
    pub(super) fn release_bar(&self, surfaces: &[Surface], parent: &wl_surface::WlSurface, keyed: bool) {
        if !(self.exclusive_during_grab || keyed) {
            return;
        }
        let Some(i) = position_by(surfaces, |s| s.layer.wl_surface(), parent) else { return };
        let layer = &surfaces[i].layer;
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
    }

    /// The asks of the loop pass.
    pub(crate) fn host(&self) -> &crate::shell::host::Host {
        &self.host
    }

    pub(crate) fn host_mut(&mut self) -> &mut crate::shell::host::Host {
        &mut self.host
    }

    /// Keeps what `Prepare` made until the popup is shown (`None`: it failed).
    pub(super) fn set_prepared(&mut self, prepared: Option<open::Prepared>) {
        self.prepared = prepared;
    }

    pub(super) fn take_prepared(&mut self) -> Option<open::Prepared> {
        self.prepared.take()
    }

    /// Whether a popup is open, a tooltip included.
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether the open popup holds the keyboard (everything but a tooltip).
    pub(crate) fn grabbing(&self) -> bool {
        self.open.as_ref().is_some_and(|p| p.grab)
    }

    /// The open popup's body, if any.
    pub(crate) fn body(&self) -> Option<&PopupBody> {
        self.open.as_ref().map(|p| &p.body)
    }

    /// The open popup's body, mutably.
    pub(crate) fn body_mut(&mut self) -> Option<&mut PopupBody> {
        self.open.as_mut().map(|p| &mut p.body)
    }

    /// The open popup's notification panel, if that is what it holds.
    pub(crate) fn panel(&self) -> Option<&Panel> {
        match self.body() {
            Some(PopupBody::Panel(p)) => Some(p),
            _ => None,
        }
    }

    /// The open popup's quick panel, if that is what it holds.
    pub(crate) fn quick(&self) -> Option<&Quick> {
        match self.body() {
            Some(PopupBody::Quick(q)) => Some(q),
            _ => None,
        }
    }

    /// The open popup's quick panel, mutably.
    pub(crate) fn quick_mut(&mut self) -> Option<&mut Quick> {
        match self.body_mut() {
            Some(PopupBody::Quick(q)) => Some(q),
            _ => None,
        }
    }

    /// Whether `surface` is the open popup's own.
    pub(crate) fn owns(&self, surface: &wl_surface::WlSurface) -> bool {
        self.open.as_ref().is_some_and(|p| p.wl_surface() == surface)
    }

    /// The bar surface the open popup hangs under, compared by identity, never by output name.
    pub(crate) fn parent(&self) -> Option<&wl_surface::WlSurface> {
        self.open.as_ref().map(OpenPopup::parent_surface)
    }

    /// Whether the open popup hangs under `parent`.
    pub(crate) fn hangs_from(&self, parent: &wl_surface::WlSurface) -> bool {
        self.parent() == Some(parent)
    }

    /// Whether `popup` is the open one's `xdg_popup`.
    pub(crate) fn is_popup(&self, popup: &Popup) -> bool {
        self.open.as_ref().is_some_and(|o| o.popup == *popup)
    }

    /// A press on the clock: the calendar's open, or its close when it is shown. `make` builds the
    /// calendar (the locale is read at an open only).
    pub(crate) fn calendar_toggle(&mut self, anchor: Anchor, make: impl FnOnce() -> Calendar) {
        let shown = matches!(self.body(), Some(PopupBody::Calendar));
        let out = self.calendar.toggle(shown, anchor, make);
        self.calendar_out(out);
    }

    pub(crate) fn calendar_key(&mut self, k: Key) {
        let out = self.calendar.key(k);
        self.calendar_out(out);
    }

    pub(crate) fn calendar_pointer(&mut self, kind: PopupPointer) {
        let out = self.calendar.pointer(kind);
        self.calendar_out(out);
    }

    /// The host opened the calendar (answered `Opened`).
    pub(crate) fn calendar_opened(&self) {
        self.calendar.opened();
    }

    /// The calendar went or was refused.
    pub(crate) fn calendar_closed(&mut self) {
        self.calendar.closed();
    }

    /// What the calendar answered: the host's ask, close or repaint (the one `match`).
    fn calendar_out(&mut self, out: CalendarOut) {
        match out {
            CalendarOut::Nothing => {}
            CalendarOut::Open { anchor, rows } => self.host.ask_open(OpenAsk::popup(anchor, PopupBody::Calendar, Input::Grab, rows)),
            CalendarOut::Close(why) => self.host.close_popup(PopupKind::CALENDAR, why),
            CalendarOut::Repaint(rows) => self.host.repaint(PopupKind::CALENDAR, rows),
        }
    }

    /// The resources popup made for an open, and its first rows.
    pub(crate) fn resources_open(&mut self, monitor: bool, r: &Resources, c: &ResourcesConfig) -> Boxed {
        self.resources.open(monitor, r, c)
    }

    pub(crate) fn resources_key(&mut self, k: Key) -> ResourcesAction {
        self.resources.key(k)
    }

    pub(crate) fn resources_pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer, c: &ResourcesConfig) -> ResourcesAction {
        self.resources.pointer(cell, kind, c)
    }

    /// The open resources popup's rows with the current figures.
    pub(crate) fn resources_rows(&self, r: &Resources, c: &ResourcesConfig) -> Option<Boxed> {
        self.resources.rows(r, c)
    }

    /// The resources popup went or was refused.
    pub(crate) fn resources_closed(&mut self) {
        self.resources.closed();
    }

    /// Whether the open popup is the media popup.
    pub(crate) fn media_shown(&self) -> bool {
        matches!(self.body(), Some(PopupBody::Media))
    }

    /// Whether the open popup is the power menu.
    pub(crate) fn power_shown(&self) -> bool {
        matches!(self.body(), Some(PopupBody::Power))
    }

    /// Whether the open popup is the privacy list.
    pub(crate) fn privacy_shown(&self) -> bool {
        matches!(self.body(), Some(PopupBody::Privacy))
    }

    /// Whether the open popup is the resources popup.
    pub(crate) fn resources_shown(&self) -> bool {
        matches!(self.body(), Some(PopupBody::Resources))
    }

    /// Whether the open popup is the timer popup.
    pub(crate) fn timer_shown(&self) -> bool {
        matches!(self.body(), Some(PopupBody::Timer))
    }

    /// Whether the open popup took the keyboard without a grab (a verb opened it).
    pub(crate) fn opened_by_verb(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.keyed)
    }

    /// Takes the open popup out, whole: its pool and buffers go with it when dropped.
    pub(super) fn take(&mut self) -> Option<OpenPopup> {
        self.host.touch();
        self.open.take()
    }

    /// Makes `popup` the open one (the caller closed any other).
    pub(super) fn install(&mut self, popup: OpenPopup) {
        self.host.touch();
        self.open = Some(popup);
    }

    /// The module popup open and when a verb opened it (`--popup`'s debounce reads it).
    pub(super) fn shown_by_verb(&self) -> Option<(ModulePopup, Option<Instant>)> {
        self.open.as_ref().and_then(|o| o.body.module_popup().map(|p| (p, o.verb_at)))
    }

    /// xdg_wm_base, if the compositor has it.
    pub(super) fn xdg(&self) -> Option<&XdgShell> {
        self.xdg.as_ref()
    }

    /// Whether the bar's layer surface goes `Exclusive` while a grabbing popup is open.
    pub(super) fn exclusive_during_grab(&self) -> bool {
        self.exclusive_during_grab
    }

    /// The shared keyboard, for reads (`mods`, `repeat`, `time`, `is_bound`).
    pub(crate) fn keyboard(&self) -> &Keyboard {
        &self.keyboard
    }

    /// The shared keyboard, for the keyboard's own handlers (shell/popup/keyboard.rs): the rest of
    /// the daemon goes through the narrow methods below.
    pub(super) fn keyboard_mut(&mut self) -> &mut Keyboard {
        &mut self.keyboard
    }

    /// The seat lost its keyboard (or the seat itself): it goes now (`Keyboard::lost`).
    pub(crate) fn lose_keyboard(&mut self) {
        self.keyboard.lost();
    }

    /// A surface going away no longer holds the keyboard's focus; true when it did.
    pub(crate) fn forget_focus(&mut self, surface: &wl_surface::WlSurface) -> bool {
        self.keyboard.forget_focus(surface)
    }

    /// Drops the keyboards retired during the last `dispatch` (the loop calls it right after it).
    pub(crate) fn drain_retired(&mut self) {
        self.keyboard.drain_retired();
    }

    /// Drops a keyboard left with a half-typed dead key (`Keyboard::reset_compose`).
    pub(crate) fn reset_compose(&mut self) {
        self.keyboard.reset_compose();
    }

    /// The last press's time on the open popup's surface.
    pub(crate) fn press_time(&self) -> u32 {
        self.press_time
    }

    /// Records the time of a press on the open popup's surface.
    pub(crate) fn set_press_time(&mut self, time: u32) {
        self.press_time = time;
    }

    /// The module popup the compositor just closed (`done`) and when: the press that follows only closes.
    pub(super) fn note_closed_by_done(&mut self, popup: ModulePopup, at: Instant) {
        self.recently_closed = Some((popup, at));
    }

    /// Whether a press on `pressed` only closes: the compositor's `done` just closed that same module
    /// popup (`closed_by_done`). Any press consumes the record.
    pub(crate) fn only_closes(&mut self, pressed: Option<ModulePopup>, now: Instant) -> bool {
        crate::wayland::closed_by_done(&mut self.recently_closed, pressed, now)
    }

    /// The open popup's own wheel accumulator, never the bar's.
    pub(crate) fn wheel_mut(&mut self) -> Option<&mut Wheel> {
        self.open.as_mut().map(|p| &mut p.wheel)
    }
}

/// Cells a popup may take under `surface`'s bar: its columns, and the output's rows below the bar
/// (720 px of output when it reports no size).
pub(crate) fn popup_room(surface: &Surface, outputs: &OutputState, bar_height: u32) -> (u16, u16) {
    (surface.last.as_ref().map_or(0, Grid::width), rows_below(surface.output_height(outputs), bar_height))
}

/// The rows of `output_height` px under a bar of `bar_height` px (a row is one bar height).
fn rows_below(output_height: u32, bar_height: u32) -> u16 {
    (output_height / bar_height.max(1)).saturating_sub(1).min(u32::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_at_rest_has_no_popup_no_keyboard_and_no_memory() {
        let mut popups = Popups::new(None, true);
        assert!(!popups.is_open() && !popups.grabbing());
        assert!(popups.body().is_none() && popups.body_mut().is_none() && popups.wheel_mut().is_none());
        assert!(popups.quick().is_none() && popups.quick_mut().is_none() && popups.panel().is_none());
        assert!(popups.parent().is_none() && popups.shown_by_verb().is_none());
        assert!(!popups.keyboard().is_bound());
        assert!(!popups.only_closes(Some(ModulePopup::Calendar), Instant::now()), "no record: a press opens");
    }

    #[test]
    fn a_press_right_after_a_done_only_closes_that_popup_and_consumes_the_record() {
        let (mut popups, t0) = (Popups::new(None, false), Instant::now());
        popups.note_closed_by_done(ModulePopup::Calendar, t0);
        assert!(!popups.only_closes(Some(ModulePopup::Media), t0), "another module's press opens");
        popups.note_closed_by_done(ModulePopup::Calendar, t0);
        assert!(popups.only_closes(Some(ModulePopup::Calendar), t0), "the same module's press only closes");
        assert!(!popups.only_closes(Some(ModulePopup::Calendar), t0), "the record is consumed");
    }

    #[test]
    fn the_rows_under_a_bar_are_the_output_in_bar_heights_less_the_bar() {
        assert_eq!(rows_below(1080, 30), 35);
        assert_eq!(rows_below(720, 22), 31);
        assert_eq!(rows_below(20, 30), 0, "an output shorter than the bar has no room");
        assert_eq!(rows_below(100, 0), 99, "a zero bar height counts as one px");
        assert_eq!(rows_below(u32::MAX, 1), u16::MAX, "never wraps");
    }
}
