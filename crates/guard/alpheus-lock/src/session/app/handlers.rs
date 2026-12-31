//! The protocol handlers of `App`: session lock, compositor, output, seat, keyboard, shm and
//! registry. Moved out of `session.rs` to keep it under the size ceiling; the code is unchanged.

use super::*;

impl SessionLockHandler for App {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.locked = true;
        log("session locked");
    }

    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        let (code, why) = finished_exit(self.locked);
        log(why);
        // After `finished`, destroy is legal: dropping the lock sends it.
        self.lock = None;
        self.exit = Some(code);
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        lock_surface: SessionLockSurface,
        configure: SessionLockSurfaceConfigure,
        _: u32,
    ) {
        let Some(i) = self.surface_of(lock_surface.wl_surface()) else { return };
        if let Some(s) = self.surfaces.get_mut(i) {
            s.size = configure.new_size;
            log(&format!("painted {} {}x{} at scale {}", s.name, s.size.0, s.size.1, s.scale));
        }
        self.refresh(i);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        let Some(i) = self.surface_of(surface) else { return };
        let factor = factor.max(1);
        if self.surfaces.get(i).is_some_and(|s| s.scale != factor) {
            if let Some(s) = self.surfaces.get_mut(i) {
                s.scale = factor;
            }
            self.refresh(i);
        }
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}

    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}

    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.cover(qh, output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else { return };
        let Some(i) = self.surfaces.iter().position(|s| s.output == output) else { return };
        let scale = info.scale_factor.max(1);
        let mut changed = false;
        if let Some(s) = self.surfaces.get_mut(i) {
            if let Some(name) = info.name {
                s.name = name;
            }
            changed = s.scale != scale;
            s.scale = scale;
        }
        if changed {
            self.refresh(i);
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if let Some(i) = self.surfaces.iter().position(|s| s.output == output) {
            let was_active = self.active() == Some(i);
            let gone = self.surfaces.remove(i);
            // The focus is held by identity, so an earlier surface going shifts nothing; the focused
            // one going leaves it dangling: the field falls back to the first output.
            self.focus = layout::focus_after_removal(self.focus.take(), gone.lock_surface.wl_surface());
            if let Some(content) = gone.content.as_ref() {
                self.focus = layout::focus_after_removal(self.focus.take(), &content.surface);
            }
            log(&format!("{} gone", gone.name));
            // The field moves to the new first output at once, before any keyboard enter.
            if let Some(next) = layout::refresh_after_removal(was_active, self.surfaces.len()) {
                self.refresh(next);
            }
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c != Capability::Keyboard || self.keyboard.is_some() {
            return;
        }
        let repeat = Box::new(|app: &mut App, keyboard: &wl_keyboard::WlKeyboard, event: KeyEvent| app.repeated(keyboard, event));
        match self.seats.get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat) {
            Ok(k) => {
                self.keyboard = Some(k);
                self.seat = Some(seat);
            }
            Err(e) => log(&format!("keyboard: {e}")),
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Keyboard && self.seat.as_ref() == Some(&seat) {
            self.keyboard_gone();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.as_ref() == Some(&seat) {
            self.keyboard_gone();
            self.seat = None;
        }
    }
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        let before = self.active();
        self.focus = Some(surface.clone());
        let after = self.active();
        if before != after {
            for i in [before, after].into_iter().flatten() {
                self.refresh(i);
            }
            if let Some(name) = after.and_then(|i| self.surfaces.get(i)).map(|s| s.name.clone()) {
                log(&format!("the field is on {name}"));
            }
        }
    }

    /// The field stays where it was until another surface gets the keyboard.
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.key(event);
    }

    /// The repeat the seat's keyboard asks for goes through the callback, to the same place.
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, keyboard: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.repeated(keyboard, event);
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        forget(event);
    }

    fn update_keymap(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, keymap: Keymap<'_>) {
        let next = keymap::parse_xkb_layouts(&keymap.as_string());
        if next != self.layouts {
            self.layouts = next;
            self.repaint_field();
        }
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        layout: u32,
    ) {
        self.mods = Mods { ctrl: m.ctrl, shift: m.shift, alt: m.alt, logo: m.logo };
        let changed = m.caps_lock != self.caps || layout != self.layout_index;
        self.caps = m.caps_lock;
        self.layout_index = layout;
        if changed {
            self.repaint_field();
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_dispatch2!(App);
// Neither the viewporter nor a viewport has events.
delegate_noop!(App: ignore WpViewporter);
delegate_noop!(App: ignore WpViewport);
delegate_registry!(App);
