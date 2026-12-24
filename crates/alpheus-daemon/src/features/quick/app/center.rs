//! The panel's `More…` and `Mixer…` rows that open the managed window.

use crate::shell::popup::popup_close::PopupClose;
use crate::wayland::App;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_vocab::popup::popup_kind::PopupKind;

impl App {
    /// The managed window (`center/app.rs`), asked as the launcher's `--center` verb does, then the
    /// panel closes.
    pub(super) fn quick_center(&mut self, ask: CenterAsk) {
        self.center_verb(&Request::Center(ask));
        self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::Activated);
    }
}
