//! The configuration errors' notices handed to the daemon's own server: on `App`, as they need the
//! executor, the server and the bubbles (docs/ARCHITECTURE.md, "`App` only hands out").

use crate::actions::Button;
use crate::config::ModuleId;
use crate::features::notify::Posting;
use crate::wayland::App;

impl App {
    /// A bar click's command run, its failure said in a bubble once per module and button
    /// (`ConfigErrorsApp::click_result`).
    pub(crate) fn config_errors_click(&mut self, module: ModuleId, button: Button, argv: &[String]) {
        let result = crate::actions::run(self.exec.as_ref(), argv);
        let serving = self.notifications().is_some_and(|n| n.held());
        if let Some(n) = self.config_errors.click_result(module, button, result, serving) {
            self.notify_post(n, Posting::PLAIN);
        }
    }
}
