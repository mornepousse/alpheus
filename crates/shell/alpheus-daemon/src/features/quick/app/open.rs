//! The quick panel's open: the click or the verb that toggles it, and where it opens.
//!
//! It also has what is read at the open, and the panel built and asked of the host.

use super::out::Out;
use super::{airplane_at_open, panel_live, toggle_state};
use crate::features::quick::{self};
use crate::shell::debounce::verb_debounced;
use crate::shell::host::ask::OpenAsk;
use crate::shell::host::popup_ask::PopupAsk;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use crate::shell::popup::popups::popup_room;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::exec::path_dirs::path_dirs;
use alpheus_config::panels::toggle::Toggle;
use alpheus_config::{bar::module_id::ModuleId, notify::osd_config::OsdConfig, panels::quick_config::QuickConfig};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_ipc::radios::kbd_backlight::{self, Kbd};
use alpheus_ipc::radios::wifi_qr::wifi_qr_program;
use alpheus_quick::panel::backlight::Backlight;
use alpheus_quick::panel::focus::Focus;
use alpheus_quick::panel::quick::Quick;
use alpheus_quick::panel::taken::opened_sound;
use alpheus_sources::backlight;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::sink::Sink;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;
use alpheus_vocab::popup::module_popup::ModulePopup;
use alpheus_vocab::popup::popup_kind::PopupKind;
use std::path::Path;
use std::time::Instant;

/// What the panel's open still needs once Shield's view is fresh (`quick_open`, run by the root).
#[derive(Debug, PartialEq)]
pub(crate) struct Open {
    anchor: PopupAnchor,
    input: Input,
    focus: Focus,
    sinks: Vec<Sink>,
    headset: Option<Headset>,
    room: u16,
}

/// The backlight as the panel shows it: the OSD's device and directory, read once.
fn backlight_at_open(osd: &OsdConfig) -> Option<Backlight> {
    backlight::named_level(&osd.backlight_dir, &osd.backlight).map(|(device, percent)| Backlight { device, percent })
}

/// The keyboard backlight, read once at open; nothing read with `[quick] kbd_backlight = false`.
fn kbd_at_open(c: &QuickConfig) -> Option<Kbd> {
    if !c.kbd_backlight {
        return None;
    }
    kbd_backlight::find(&c.kbd_backlight_dir)
}

impl App {
    /// Whether `quick` is in `modules`.
    pub(crate) fn quick_enabled(&self) -> bool {
        self.bar.config.modules.contains(&ModuleId::Quick)
    }

    /// The bar a verb opens under: the focused output's, else the first configured one.
    pub(crate) fn verb_bar(&self) -> Option<&crate::wayland::app::surface::Surface> {
        let (_, focused) = crate::features::notify::focused_output(&self.bar.compositor, &self.outputs);
        if let Some(name) = focused.as_deref()
            && let Some(bar) = self.surfaces.iter().find(|s| s.name == name && s.configured)
        {
            return Some(bar);
        }
        self.surfaces.iter().find(|s| s.configured)
    }

    /// The verb's anchor: the last cell of the bar on the focused output (the positioner slides the
    /// panel left into the output), else of the first configured bar.
    pub(crate) fn quick_anchor(&self) -> Option<PopupAnchor> {
        let s = self.verb_bar()?;
        // The width of the last painted grid, or 1 for a bar not painted yet; never 0, so that
        // `columns - 1` below cannot go below zero.
        let columns = s.last.as_ref().map_or(1, |g| g.width()).max(1);
        Some(PopupAnchor { output: s.name.clone(), start: columns - 1, end: columns })
    }

    /// Toggles the panel: open, it closes (a second click, or the verb again). `anchor`: the clicked
    /// module's cells, the keyboard taken with a grab; None (the verb): under the right end of the
    /// bar on the focused output, the keyboard taken without one.
    pub(crate) fn quick_toggle(&mut self, anchor: Option<PopupAnchor>, focus: Focus) -> Out {
        if self.popup.quick().is_some() {
            self.popup.host_mut().close_popup(PopupKind::QUICK, if anchor.is_some() { PopupClose::OutsideClick } else { PopupClose::Verb });
            return Out::Nothing;
        }
        if !self.quick_enabled() {
            return Out::Nothing;
        }
        let (anchor, input) = match anchor {
            Some(a) => (a, Input::Grab),
            None => {
                if let Some(a) = self.quick_anchor() {
                    (a, Input::Keys)
                } else {
                    log("quick: no bar to open under");
                    return Out::Nothing;
                }
            }
        };
        // `let ... else` takes the value out of the `Some`, or runs the block, which must leave the
        // function: no bar of that name, so no panel.
        let Some(i) = self.surfaces.iter().position(|s| s.name == anchor.output) else { return Out::Nothing };
        let room = popup_room(&self.surfaces[i], &self.outputs, self.bar.config.height).1.saturating_sub(1);
        // From here the sound thread publishes the list (Scope::Panel): every way out below, and
        // every close, goes back through `quick_closed`. Shield's view is made fresh first (the root
        // maps `before_panel`), then the root runs the rest (`quick_open`).
        let (sinks, headset) = quick_open_sound(self);
        let watched = self.theme.watch.as_ref().is_some_and(|w| w.shield_armed());
        Out::Open { watched, panel_open: self.popup.quick().is_some(), open: Open { anchor, input, focus, sinks, headset, room } }
    }

    /// The open's second half, once Shield's view is fresh: the panel built and asked of the host, or
    /// nothing to show and everything it started gone back.
    pub(crate) fn quick_open(&mut self, Open { anchor, input, focus, sinks, headset, room }: Open) -> Out {
        let built = quick_build(self, focus, sinks, headset, room);
        let Some((q, rows, what)) = built else {
            log("quick: nothing to show");
            return self.quick_closed();
        };
        let (columns, height) = rows.cells();
        self.quick.opening = Some((input == Input::Keys, what));
        let ask = PopupAsk::new(PopupKind::Module(ModulePopup::Quick), anchor, (columns, height), input, PopupBody::Quick(Box::new(q)));
        self.popup.host_mut().ask_open(OpenAsk::Popup(ask.painted(rows)));
        Out::Nothing
    }

    /// `alpheus-launch --quick [sound]`, answered before the launcher's guard
    /// (`shell/socket/glue/mod.rs`, `watch_connection`): toggles the panel on the focused output, the keyboard without a grab;
    /// a verb within TOGGLE_DEBOUNCE of the verb's own open is ignored. Done, also
    /// without the module (nothing opens); what the panel asks of the others goes to `map_quick`.
    pub(crate) fn quick_verb(&mut self, request: &Request) -> Reply {
        let Request::Quick(verb) = request else { return Reply::Done };
        if !self.quick_enabled() {
            log("quick: asked, but the quick module is not in modules");
            return Reply::Done;
        }
        if self.popup.quick().is_some() && verb_debounced(self.quick.verb_opened, Instant::now()) {
            log("quick: toggle debounced");
            return Reply::Done;
        }
        let focus = match verb {
            QuickVerb::Top => Focus::Top,
            QuickVerb::Sound => Focus::Sound,
            QuickVerb::Wifi => Focus::Wifi,
            QuickVerb::Bluetooth => Focus::Bluetooth,
            QuickVerb::Vpn => Focus::Vpn,
            QuickVerb::Shield => Focus::Shield,
            QuickVerb::Dnd => Focus::Dnd,
            QuickVerb::Battery => Focus::Battery,
        };
        let out = self.quick_toggle(None, focus);
        self.map_quick(out);
        Reply::Done
    }
}

/// The sound thread's list of sinks and the headset, taken at the open; both empty with no tap.
fn quick_open_sound(app: &mut App) -> (Vec<Sink>, Option<Headset>) {
    let opened = app.quick.sound_tap.as_ref().map(|t| t.open());
    match opened {
        Some(s) => {
            let (sinks, headset, redraw) = opened_sound(&mut app.bar, s);
            if redraw {
                app.dirty = true;
            }
            (sinks, headset)
        }
        None => (Vec::new(), None),
    }
}

/// The panel's state at the open, its rows and what it shows; `None` when it is empty.
fn quick_build(
    app: &App,
    focus: Focus,
    sinks: Vec<Sink>,
    headset: Option<Headset>,
    room: u16,
) -> Option<(Quick, alpheus_bar::widgets::boxed::Boxed, String)> {
    let backlight = backlight_at_open(&app.bar.config.osd);
    let toggles = [toggle_state(&app.bar.config.quick, Toggle::KeepAwake), toggle_state(&app.bar.config.quick, Toggle::NightLight)];
    let live = panel_live(&app.bar, &app.dnd.model(), &app.auto);
    let mut q = Quick::new(focus, &live, sinks, backlight, toggles, room);
    q.set_headset(headset);
    q.set_kbd(kbd_at_open(&app.bar.config.quick));
    q.set_airplane(airplane_at_open(&app.bar.config.quick));
    // Looked up at each open (a few stats): the Wi-Fi QR program on the `$PATH`, or beside the daemon.
    let exe = std::env::current_exe().unwrap_or_default();
    q.wifi.share = wifi_qr_program(&path_dirs(|k| std::env::var_os(k)), &exe, Path::is_file);
    if q.is_empty(&live) {
        None
    } else {
        let rows = quick::rows(&live, &q);
        let what = quick::describe(&live, &q);
        Some((q, rows, what))
    }
}
