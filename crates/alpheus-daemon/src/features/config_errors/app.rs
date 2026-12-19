//! The configuration errors' notices handed to the daemon's own server: on `App`, as they need the
//! executor, the server and the bubbles (docs/ARCHITECTURE.md, "`App` only hands out").

use crate::actions::Button;
use crate::config::ModuleId;
use crate::session_bus::notifications::minute_now;
use crate::wayland::App;
use std::time::Instant;

impl App {
    /// A bar click's command run, its failure said in a bubble once per module and button
    /// (`ConfigErrorsApp::click_result`).
    pub(crate) fn config_errors_click(&mut self, module: ModuleId, button: Button, argv: &[String]) {
        let result = crate::actions::run(self.exec.as_ref(), argv);
        let serving = self.notifications().is_some_and(|n| n.held());
        if let Some(n) = self.config_errors.click_result(module, button, result, serving) {
            self.notify_act(move |s| {
                s.act(|c| {
                    c.notify(n, Instant::now(), minute_now());
                    c.take_effects()
                });
            });
        }
    }
}
