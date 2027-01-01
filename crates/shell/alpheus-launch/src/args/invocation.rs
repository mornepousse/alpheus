//! `Invocation`, what one command line asks for, and the request it sends.

use super::end_arg::EndArg;
use alpheus_common::local_time::wall_clock;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use alpheus_ipc::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_ipc::launcher_ipc::verbs::custom::CustomVerb;
use alpheus_ipc::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_ipc::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow;
use alpheus_ipc::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_ipc::launcher_ipc::verbs::timer::TimerVerb;
use alpheus_ipc::launcher_ipc::verbs::wallpaper::WallpaperVerb;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Toggle,
    Close,
    Dmenu {
        prompt: Option<String>,
        flags: DmenuFlags,
    },
    Dnd(DndVerb, Option<EndArg>),
    ClearNotifications,
    FailedRefresh,
    Osd(OsdVerb),
    OsdShow(OsdShow),
    Custom(CustomVerb),
    Bar(BarVerb),
    Quick(QuickVerb),
    Popup(PopupVerb),
    Center(CenterAsk),
    Calc,
    Windows,
    Timer(TimerVerb),
    Notes,
    /// `--notes-append TEXT` (`Some`) or `--notes-append -` (`None`, read from stdin), with an
    /// optional `#tag` (`--tag TAG`) appended to the line.
    NotesAppend {
        text: Option<String>,
        tag: Option<String>,
    },
    Clipboard,
    ClipboardClear,
    Tools,
    Binds,
    Kill,
    Power,
    Shield(ShieldVerb),
    Capture(CaptureVerb),
    Wallpaper(WallpaperVerb),
    Help,
}

/// The request an invocation sends, `now` being the Unix time (for `--until`). Only the
/// invocations that carry one: Help and Dmenu are `run`'s own.
pub fn request_of(i: Invocation, now: i64) -> Result<Request, String> {
    Ok(match i {
        Invocation::Toggle => Request::Toggle,
        Invocation::Close => Request::Close,
        Invocation::Dnd(v, None) => Request::Dnd(v),
        Invocation::Dnd(_, Some(EndArg::For(secs))) => Request::DndOn(DndEnd::For(secs)),
        Invocation::Dnd(_, Some(EndArg::Until(h, m))) => {
            let at = wall_clock::next_local(h, m, now).ok_or("no such local time")?;
            Request::DndOn(DndEnd::Until(u64::try_from(at).map_err(|_| "no such local time")?))
        }
        Invocation::ClearNotifications => Request::ClearNotifications,
        Invocation::FailedRefresh => Request::FailedRefresh,
        Invocation::Osd(v) => Request::Osd(v),
        Invocation::OsdShow(show) => Request::OsdShow(show),
        Invocation::Custom(v) => Request::Custom(v),
        Invocation::Bar(v) => Request::Bar(v),
        Invocation::Quick(v) => Request::Quick(v),
        Invocation::Popup(v) => Request::Popup(v),
        Invocation::Center(ask) => Request::Center(ask),
        Invocation::Calc => Request::Calc,
        Invocation::Windows => Request::Windows,
        Invocation::Timer(v) => Request::Timer(v),
        Invocation::Notes => Request::Notes,
        Invocation::NotesAppend { text: Some(text), tag } => Request::NotesAppend(match tag {
            Some(tag) => format!("{text} #{tag}"),
            None => text,
        }),
        Invocation::Clipboard => Request::Clipboard,
        Invocation::ClipboardClear => Request::ClipboardClear,
        Invocation::Tools => Request::Tools,
        Invocation::Binds => Request::Binds,
        Invocation::Kill => Request::Kill,
        Invocation::Power => Request::Power,
        Invocation::Shield(v) => Request::Shield(v),
        Invocation::Capture(v) => Request::Capture(v),
        Invocation::Wallpaper(v) => Request::Wallpaper(v),
        Invocation::Help | Invocation::Dmenu { .. } | Invocation::NotesAppend { text: None, .. } => {
            return Err("not a plain request".into());
        }
    })
}

pub(super) fn choose(slot: &mut Option<Invocation>, i: Invocation) -> Result<(), String> {
    if slot.is_some() {
        return Err(
            "only one of --toggle, --close, --dmenu, --dnd, --clear-notifications, --failed-refresh, --osd, --custom, --bar, --quick, --popup, --center, --calc, --windows, --timer, --notes, --notes-append, --clipboard, --clipboard-clear, --tools, --binds, --kill, --power, --shield, --capture, --wallpaper, --help"
                .into(),
        );
    }
    *slot = Some(i);
    Ok(())
}
