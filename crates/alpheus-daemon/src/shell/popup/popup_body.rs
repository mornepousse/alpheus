//! `PopupBody`, what a popup shows.

use crate::features::notify::Panel;
use crate::shell::popup::menu_body::MenuBody;
use alpheus_quick::panel::Quick;
use alpheus_vocab::popup::module_popup::ModulePopup;

/// What a popup shows: a tray item's menu, its hover tooltip, or one of the module popups
/// (`ModulePopup`); dropped whole on close.
pub enum PopupBody {
    Menu(MenuBody),
    /// The calendar: its month is `CalendarApp`'s.
    Calendar,
    /// One row of text.
    Tooltip(String),
    /// The media module's popup (title, time, buttons, players).
    Media,
    /// The notifications panel under the bell (the media card, the history, DND, Clear all).
    Panel(Panel),
    /// The quick settings panel, boxed: it is several times the other bodies' size.
    Quick(Box<Quick>),
    /// The ⏻ power menu.
    Power,
    /// The privacy popup: its rows are drawn from `Bar.privacy`, nothing kept here.
    Privacy,
    /// The resources popup: figures and graphs per item, `Monitor…`.
    Resources,
    /// The timer popup.
    Timer,
}

impl PopupBody {
    /// The module whose click opened this popup, if any.
    pub fn module_popup(&self) -> Option<ModulePopup> {
        match self {
            PopupBody::Calendar => Some(ModulePopup::Calendar),
            PopupBody::Media => Some(ModulePopup::Media),
            PopupBody::Panel(_) => Some(ModulePopup::Panel),
            PopupBody::Quick(_) => Some(ModulePopup::Quick),
            PopupBody::Power => Some(ModulePopup::Power),
            PopupBody::Privacy => Some(ModulePopup::Privacy),
            PopupBody::Resources => Some(ModulePopup::Resources),
            PopupBody::Timer => Some(ModulePopup::Timer),
            PopupBody::Menu(_) | PopupBody::Tooltip(_) => None,
        }
    }
}
