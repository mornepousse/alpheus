//! SCTK 0.21 protocol handlers for `alpheus-saver`.

use std::time::Instant;

use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};

use super::{App, EXIT_OK};
use crate::dismiss::SaverKey;

fn map_keysym(sym: Keysym) -> SaverKey {
    match sym {
        Keysym::Left | Keysym::h | Keysym::H => SaverKey::Left,
        Keysym::Right | Keysym::l | Keysym::L => SaverKey::Right,
        Keysym::space => SaverKey::Space,
        Keysym::Escape => SaverKey::Escape,
        Keysym::q | Keysym::Q => SaverKey::Quit,
        Keysym::c | Keysym::C => SaverKey::ToggleClock,
        Keysym::plus | Keysym::equal | Keysym::KP_Add => SaverKey::PixelUp,
        Keysym::minus | Keysym::KP_Subtract => SaverKey::PixelDown,
        _ => SaverKey::Other,
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        let target = layer.wl_surface();
        self.surfaces.retain(|s| s.wl_surface() != target);
        if self.surfaces.is_empty() {
            self.exit = Some(EXIT_OK);
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        let target = layer.wl_surface();
        let Some(idx) = self.surfaces.iter().position(|s| s.wl_surface() == target) else {
            return;
        };
        let seed = self.base_seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        if let Some(s) = self.surfaces.get_mut(idx) {
            if configure.new_size.0 > 0 && configure.new_size.1 > 0 {
                s.size = configure.new_size;
            }
            s.update_canvas_size(self.pixel_size, self.scene_kind, seed, &self.banner);
        }
        self.redraw_all(Instant::now());
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        let factor = factor.max(1);
        let Some(idx) = self.surfaces.iter().position(|s| s.wl_surface() == surface) else {
            return;
        };
        let seed = self.base_seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut changed = false;
        if let Some(s) = self.surfaces.get_mut(idx)
            && s.scale != factor
        {
            s.scale = factor;
            s.update_canvas_size(self.pixel_size, self.scene_kind, seed, &self.banner);
            changed = true;
        }
        if changed {
            self.redraw_all(Instant::now());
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
        self.cover_output(qh, output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else {
            return;
        };
        let Some(idx) = self.surfaces.iter().position(|s| s.output == output) else {
            return;
        };
        let scale = info.scale_factor.max(1);
        let seed = self.base_seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut changed = false;
        if let Some(s) = self.surfaces.get_mut(idx)
            && s.scale != scale
        {
            s.scale = scale;
            s.update_canvas_size(self.pixel_size, self.scene_kind, seed, &self.banner);
            changed = true;
        }
        if changed {
            self.redraw_all(Instant::now());
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.surfaces.retain(|s| s.output != output);
        if self.surfaces.is_empty() {
            self.exit = Some(EXIT_OK);
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if self.seat.is_none() {
            self.seat = Some(seat.clone());
        }
        if self.seat.as_ref() != Some(&seat) {
            return;
        }
        match cap {
            Capability::Keyboard if self.keyboard.is_none() => {
                if let Ok(k) = self.seats.get_keyboard(qh, &seat, None) {
                    self.keyboard = Some(k);
                }
            }
            Capability::Pointer if self.pointer.is_none() => {
                if let Ok(p) = self.seats.get_pointer(qh, &seat) {
                    self.pointer = Some(p);
                }
            }
            _ => {}
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if self.seat.as_ref() != Some(&seat) {
            return;
        }
        match cap {
            Capability::Keyboard => self.release_keyboard(),
            Capability::Pointer => self.release_pointer(),
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.as_ref() == Some(&seat) {
            self.release_keyboard();
            self.release_pointer();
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
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        let now = Instant::now();
        let cmd = self.dismiss.on_key(map_keysym(event.keysym), now);
        self.apply_command(cmd, now);
    }

    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, pointer: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        let now = Instant::now();
        for ev in events {
            match ev.kind {
                PointerEventKind::Enter { serial } => {
                    // Hide the mouse cursor while the screensaver is visible.
                    pointer.set_cursor(serial, None, 0, 0);
                    self.dismiss.on_pointer_enter(ev.position);
                }
                PointerEventKind::Motion { .. } => {
                    let cmd = self.dismiss.on_pointer_motion(ev.position, now);
                    self.apply_command(cmd, now);
                }
                PointerEventKind::Press { .. } => {
                    let cmd = self.dismiss.on_button(now);
                    self.apply_command(cmd, now);
                }
                PointerEventKind::Leave { .. } | PointerEventKind::Release { .. } | PointerEventKind::Axis { .. } => {}
            }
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
delegate_registry!(App);
