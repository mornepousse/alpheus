//! The keyboard the launcher, the notepad and the grabbing popups share: bound while one of them
//! is open, released (and retired, never dropped inside a dispatch) once none is.
//!
//! Never: a launcher call outside its guard; a keymap or key kept at rest.
//! See: docs/decisions.md ("The launcher keeps its keyboard after a close").

use super::*;
use crate::features::captures::Lost;
use crate::wayland::surface_id::SurfaceId;

impl App {
    /// Whether the keyboard is needed: the launcher, the quick notepad, or a grabbing popup.
    pub(crate) fn keyboard_wanted(&self) -> bool {
        self.launcher_is_open() || self.notes_is_open() || self.select.is_open() || self.pick.is_open() || self.popup.grabbing()
    }

    /// Binds the keyboard (with repeat on the event loop) on the seat if none: the launcher is open, or a
    /// grabbing popup. (The guardrail counts the binding call: never name it in a comment.)
    pub(crate) fn keyboard_acquire(&mut self, qh: &QueueHandle<App>) {
        if self.keyboard_wanted() {
            self.popup.keyboard_mut().keep();
        }
        if self.popup.keyboard().is_bound() || !self.keyboard_wanted() {
            return;
        }
        let (Some(handle), Some(seat)) = (self.loop_handle.clone(), self.seat.clone()) else { return };
        let repeat = Box::new(|app: &mut App, _: &wl_keyboard::WlKeyboard, event: KeyEvent| {
            // SCTK's own repeat: the quick panel lets only the arrows repeat.
            app.popup.keyboard_mut().repeat = true;
            app.key_event(event);
            app.popup.keyboard_mut().repeat = false;
        });
        match overlay::repeat::keyboard_with_repeat(&mut self.seats, qh, &seat, handle, repeat) {
            Ok(k) => self.popup.keyboard_mut().device = Some(k),
            // UnsupportedCapability just means the seat has no keyboard yet
            // (retried once the capability appears, new_capability): routine,
            // not worth a line every time.
            Err(e) if crate::shell::overlay::should_log_keyboard_error(&e) => {
                log(&format!("keyboard: {word}", word = alpheus_base::log::error_word(&e)));
            }
            Err(_) => {}
        }
    }

    /// The release `Keyboard::release` decides, once the launcher, the pad, the captures or a grabbing
    /// popup no longer need it.
    pub(crate) fn keyboard_release(&mut self) {
        let wanted = self.keyboard_wanted();
        self.popup.keyboard_mut().release(wanted);
    }

    /// A key went up or the focus left: the release `keyboard_release` deferred, if any, now.
    pub(crate) fn keyboard_release_deferred(&mut self) {
        let wanted = self.keyboard_wanted();
        self.popup.keyboard_mut().release_after_key(wanted);
    }

    /// A key (press or repeat): to the launcher when it is open, else to a grabbing popup.
    pub(crate) fn key_event(&mut self, event: KeyEvent) {
        self.popup.keyboard_mut().time = event.time;
        // The capture selector is never open with the launcher, the pad or a popup (it closes them
        // as it opens): it takes the keys first, whatever `key_to` says.
        if self.select.is_open() {
            self.select_guarded("key", move |app| {
                let mods = app.popup.keyboard().mods();
                app.select.key(event.keysym, mods, &mut app.fonts, &app.roles, app.bar.config.height)
            });
            return;
        }
        // The colour picker likewise.
        if self.pick.is_open() {
            self.pick_guarded("key", move |app| app.pick.key(event.keysym, &mut app.fonts, &app.roles, app.bar.config.height));
            return;
        }
        match key_to(self.launcher_is_open(), self.notes_is_open(), self.popup.grabbing()) {
            KeyTo::Launcher => {
                let out = self.launcher_guarded("key", move |app| app.launcher_key(event));
                if let Some(out) = out {
                    self.map_launcher(out);
                }
            }
            KeyTo::Notes => {
                let (repeat, mods) = (self.popup.keyboard().repeat(), self.popup.keyboard().mods());
                let out = self.notes_guarded("key", move |app| app.notes.key(event, repeat, mods));
                if let Some(out) = out {
                    self.notes.sync_timer(self.loop_handle.as_ref());
                    self.notes_outcome(out);
                }
            }
            KeyTo::Popup => {
                if let Some(k) = popup_key_of(&event, self.popup.keyboard().mods(), self.popup.power_shown()) {
                    self.popup_key(k);
                }
            }
            KeyTo::Nobody => {}
        }
    }
}

impl Keyboard {
    /// The modifiers the compositor last reported on the bound keyboard.
    pub(crate) fn mods(&self) -> Mods {
        self.mods
    }

    /// Whether the key being handled is SCTK's repeat, not a press.
    pub(crate) fn repeat(&self) -> bool {
        self.repeat
    }

    /// The last key's time (dbusmenu Event's timestamp).
    pub(crate) fn time(&self) -> u32 {
        self.time
    }

    /// Whether a keyboard is bound right now.
    pub(crate) fn is_bound(&self) -> bool {
        self.device.is_some()
    }

    /// The surface `surface` going away: the focus it held is forgotten, never waited on.
    pub(crate) fn forget_focus(&mut self, surface: &wl_surface::WlSurface) -> bool {
        let held = self.focus.as_ref() == Some(surface);
        if held {
            self.focus = None;
        }
        held
    }

    /// Drops the keyboards retired since the last `dispatch` (never inside one).
    pub(crate) fn drain_retired(&mut self) {
        self.retired.drain();
    }

    /// A dead key was left half typed: the keyboard goes (SCTK never resets its compose state), and
    /// the next acquire binds a new one. Nothing happens when no key is half typed.
    pub(crate) fn reset_compose(&mut self) {
        if self.composing.take() {
            self.lost();
        }
    }

    /// Wanted again before a deferred release happened: kept.
    pub(crate) fn keep(&mut self) {
        self.release_deferred = false;
    }

    /// The host's request (`Step::Keyboard`): what `keyboard_acquire` and `keyboard_release` do at the
    /// call sites it replaces. Wanted: a release deferred is cancelled, and whether a keyboard must
    /// be bound now comes back. Not wanted: `release`'s decision (`Keep`, `Defer` or `Now`).
    pub(crate) fn set_wanted(&mut self, wanted: bool) -> bool {
        if wanted {
            self.keep();
            !self.is_bound()
        } else {
            self.release(false);
            false
        }
    }

    /// release() once nothing `wanted` it and no key is down (`release_decision`): else at that key's
    /// release or the focus leaving. What the released keyboard reported is gone with it.
    pub(crate) fn release(&mut self, wanted: bool) {
        let focus_alive = self.focus.as_ref().is_some_and(Proxy::is_alive);
        match release_decision(wanted, &self.keys_down, focus_alive) {
            Release::Keep => return,
            Release::Defer => {
                self.release_deferred = true;
                return;
            }
            Release::Now => {}
        }
        self.release_deferred = false;
        if let Some(k) = self.device.take() {
            // The keyboards released before and still held: 0 unless one is still in use elsewhere.
            let earlier = self.retired.len();
            self.retire(k);
            log(&format!("keyboard released ({earlier} retired)"));
        }
        self.keys_down.clear();
        self.focus = None;
        self.mods = Mods::default();
    }

    /// A key went up or the focus left: the release `release` deferred, if any, now.
    pub(crate) fn release_after_key(&mut self, wanted: bool) {
        if self.release_deferred {
            self.release(wanted);
        }
    }

    /// The seat lost its keyboard: the object goes now, whoever wanted it, and with it the
    /// modifiers it reported (a Ctrl held then must not stick to the next keyboard).
    /// A key repeating then, with no `leave` first, keeps repeating until its surface dies: SCTK
    /// gives no way to stop it (`retired`'s module doc).
    pub(crate) fn lost(&mut self) {
        if let Some(k) = self.device.take() {
            // The seat took it away (a virtual keyboard going): not a release the host asked for, so the
            // log tells it apart ("keyboard lost", never "keyboard released").
            let earlier = self.retired.len();
            self.retire(k);
            log(&format!("keyboard lost ({earlier} retired)"));
        }
        (self.keys_down, self.focus, self.release_deferred) = (KeysDown::default(), None, false);
        self.mods = Mods::default();
    }

    /// Releases `k` and keeps it until no one else holds it (`retired`): wayland-backend drops its own
    /// reference when it reads the compositor's `delete_id`, inside calloop's dispatch, and the last
    /// one dropped there would remove SCTK's repeat token from the loop while calloop borrows it.
    /// Before version 3 there is no release: the backend keeps the object to the end, never ours.
    fn retire(&mut self, k: wl_keyboard::WlKeyboard) {
        if k.version() >= 3 {
            k.release();
            self.retired.hold(k);
        }
    }
}

impl KeyboardHandler for App {
    #[allow(clippy::too_many_arguments)]
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
        held: &[u32],
        _: &[Keysym],
    ) {
        // The keys already down count: their release must not make another key look up.
        self.popup.keyboard_mut().keys_down.entered(held);
        self.popup.keyboard_mut().focus = Some(surface.clone());
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &wl_surface::WlSurface, _: u32) {
        // A leave ends every repeat (SCTK): no key counts as down any more.
        self.popup.keyboard_mut().keys_down.clear();
        self.popup.keyboard_mut().focus = None;
        // Ownership decided first, outside any guard (`surface_id`).
        match self.surface_id(surface) {
            Some(SurfaceId::Launcher) => {
                self.launcher_guarded("focus", |app| app.launcher_close(crate::shell::overlay::CloseReason::FocusLost));
            }
            Some(SurfaceId::Notes) => {
                self.notes_guarded("focus", |app| app.notes_close(crate::shell::overlay::CloseReason::FocusLost));
            }
            Some(SurfaceId::Select) => {
                self.select_guarded("focus", |app| app.select.close(Lost::FocusLeft.select()));
            }
            Some(SurfaceId::Pick) => {
                self.pick_guarded("focus", |app| app.pick.close(Lost::FocusLeft.pick()));
            }
            // The bars, the popup and the small surfaces take the keyboard's focus without closing anything.
            Some(SurfaceId::Wallpaper | SurfaceId::Bubbles | SurfaceId::Osd | SurfaceId::Popup | SurfaceId::Bar(_)) | None => {}
        }
        self.keyboard_release_deferred();
    }

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.popup.keyboard_mut().pressed(&event);
        self.key_event(event);
    }

    /// wl_keyboard v10 repeats (compositor-side); calloop repeats go through
    /// the callback given at bind time, to the same place.
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.popup.keyboard_mut().repeat = true;
        self.key_event(event);
        self.popup.keyboard_mut().repeat = false;
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.popup.keyboard_mut().keys_down.released(event.raw_code);
        if self.select.is_open() {
            self.select_guarded("key", move |app| app.select.key_released(event.keysym, &mut app.fonts, &app.roles, app.bar.config.height));
        }
        self.keyboard_release_deferred();
    }

    /// wlroots sends the keymap to every bound keyboard when the seat's active one changes (a second
    /// keyboard, an input method, a layout reload) and SCTK compiles it: a keyboard kept past the
    /// launcher's close is dropped here, after that one compile, not recompiled at every change.
    fn update_keymap(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: Keymap<'_>) {
        // A no-op while the keyboard is wanted (the first keymap, at the bind, arrives then).
        self.keyboard_release();
    }

    #[allow(clippy::too_many_arguments)]
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.popup.keyboard_mut().mods = Mods { ctrl: m.ctrl, shift: m.shift, alt: m.alt, logo: m.logo };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A keyboard that holds Ctrl and one key down, with no device bound.
    fn holding() -> Keyboard {
        let mut k = Keyboard::default();
        k.keys_down.entered(&[30]);
        k.mods.ctrl = true;
        k
    }

    #[test]
    fn a_wanted_keyboard_keeps_what_it_reported() {
        let mut k = holding();
        k.release(true);
        assert!(k.mods.ctrl && k.keys_down != KeysDown::default());
    }

    #[test]
    fn an_unwanted_keyboard_forgets_what_it_reported() {
        let mut k = holding();
        k.release_deferred = true;
        k.release(false);
        assert!(!k.mods.ctrl && k.keys_down == KeysDown::default() && !k.release_deferred);
    }

    #[test]
    fn a_lost_keyboard_forgets_even_when_wanted() {
        let mut k = holding();
        k.release_deferred = true;
        k.lost();
        assert!(!k.mods.ctrl && k.keys_down == KeysDown::default() && k.focus.is_none() && !k.release_deferred);
    }

    #[test]
    fn a_deferred_release_runs_only_when_one_was_asked() {
        let mut k = holding();
        k.release_after_key(false);
        assert!(k.mods.ctrl, "nothing was deferred: nothing released");
        k.release_deferred = true;
        k.release_after_key(false);
        assert!(!k.mods.ctrl, "the deferred release ran");
    }

    #[test]
    fn a_wanted_keyboard_cancels_a_deferred_release() {
        let mut k = holding();
        k.release_deferred = true;
        k.keep();
        assert!(!k.release_deferred);
    }
}
