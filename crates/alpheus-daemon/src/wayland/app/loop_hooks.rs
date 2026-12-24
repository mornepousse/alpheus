//! What the loop asks of `App` once per pass: the deferred redraw and the launcher's windows.

use alpheus_bar::state::bar::Bar;

use crate::wayland::app::App;

impl crate::startup::feed::DeferredRedraw for App {
    fn bar_mut(&mut self) -> &mut Bar {
        &mut self.bar
    }
    fn dirty_mut(&mut self) -> &mut bool {
        &mut self.dirty
    }
    fn redraw_now(&mut self) {
        self.redraw_all();
    }
    fn flush_osd(&mut self) {
        self.osd.draw(&mut self.fonts, &self.roles, self.bar.config.height);
    }
}

impl crate::startup::windows_feed::WindowsFeed for App {
    fn windows_dirty_mut(&mut self) -> &mut bool {
        &mut self.windows_dirty
    }
    fn feed_windows_now(&mut self) {
        crate::features::launcher::launcher_windows_changed(self);
    }
}
