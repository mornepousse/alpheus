//! What the quiet leaves answered, mapped by the root: one `match` per leaf (arms of at most five
//! lines), the calls into the other features made here and nowhere else.
//!
//! Never: put a leaf's own logic here; it returns an `Out` and this file does what the `Out` asks.
//!
//! See: docs/ARCHITECTURE.md ("Leaves"), docs/decisions.md ("The quiet features are leaves").

use crate::actions::Button;
use crate::config::ModuleId;
use crate::features::config_errors::Out as ConfigOut;
use crate::features::dnd::{Out as DndOut, sharing_enabled};
use crate::features::notify::Posting;
use crate::wayland::App;
use alpheus_common::launcher_ipc::DndVerb;
use std::time::Instant;

impl App {
    /// A bar click's command run, its failure said in a bubble once per module and button
    /// (`ConfigErrorsApp::click_result`).
    pub(crate) fn config_errors_click(&mut self, module: ModuleId, button: Button, argv: &[String]) {
        let result = crate::actions::run(self.exec.as_ref(), argv);
        let serving = self.notifications().is_some_and(|n| n.held());
        let out = self.config_errors.click_result(module, button, result, serving);
        self.config_errors_out(out);
    }

    /// What the configuration errors answered: a bubble goes through the service.
    pub(crate) fn config_errors_out(&mut self, out: ConfigOut) {
        if let ConfigOut::Notice(n) = out {
            self.bus.post(*n, Posting::PLAIN);
        }
    }

    /// Every user path (the bell's middle click, the panel's row, the quick row).
    pub(crate) fn set_dnd(&mut self, on: bool) {
        let out = self.dnd.set(on);
        self.dnd_out(out);
    }

    /// A launcher verb; `until` is the end `dnd_end_unix` allowed.
    pub(crate) fn dnd_verb(&mut self, verb: DndVerb, until: Option<u64>) {
        let out = self.dnd.verb(verb, until);
        self.dnd_out(out);
    }

    /// A capture's start or end (the privacy indicators changed).
    pub(crate) fn dnd_sharing_follow(&mut self) {
        let sharing = self.bar.privacy.shown().screen.active();
        let out = self.dnd.sharing_follow(sharing_enabled(&self.bar.config), sharing);
        self.dnd_out(out);
    }

    /// The wall clock against a timed end: by the timer and by every clock tick.
    pub(crate) fn dnd_check_clock(&mut self) {
        let out = self.dnd.check_clock(sharing_enabled(&self.bar.config), alpheus_common::local_time::unix_secs());
        self.dnd_out(out);
    }

    /// What do-not-disturb answered.
    pub(crate) fn dnd_out(&mut self, out: DndOut) {
        match out {
            DndOut::Nothing => {}
            DndOut::Timer => self.dnd_timer_sync(),
            DndOut::Changed { edge } => self.dnd_changed(edge),
        }
    }

    /// The model changed: the server and the hooks hear an on/off change, the muted bell shows it
    /// without a server, the quick row follows, the end's timer moves.
    fn dnd_changed(&mut self, edge: Option<bool>) {
        if let Some(on) = edge {
            self.notify_act(move |n| {
                n.act(|c| {
                    c.set_dnd(on);
                    Vec::new()
                });
            });
            self.hooks_dnd(on);
        }
        if self.notifications().is_none() && self.bar.notifications.is_some() {
            self.bell_without_server();
        }
        self.quick_refresh();
        self.dnd_timer_sync();
    }

    /// The end's timer, moved to the model's end.
    fn dnd_timer_sync(&mut self) {
        self.dnd.sync_end(self.loop_handle.as_ref(), alpheus_common::local_time::unix_secs(), App::dnd_tick);
    }

    /// The timer fired: calloop dropped it (`fired` first), then the wall clock decides.
    fn dnd_tick(app: &mut App, _: Instant) {
        app.dnd.fired();
        app.dnd_check_clock();
    }
}
