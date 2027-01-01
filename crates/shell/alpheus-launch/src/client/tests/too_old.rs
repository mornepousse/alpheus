//! A daemon older than the program: exit 3 naming the option, and its other errors left alone.

use crate::client::reply::reply_to_exit;
use crate::{EXIT_ERROR, EXIT_UNREACHABLE};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use alpheus_ipc::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_ipc::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_ipc::launcher_ipc::verbs::timer::TimerVerb;
use alpheus_ipc::launcher_ipc::verbs::wallpaper::WallpaperVerb;

/// What a request's refusal by a daemon too old looks like on the wire (`socket::describe`).
fn old_daemon_answer(request: &Request, error: &str) -> (i32, String) {
    let mut err = Vec::new();
    let code = reply_to_exit(request, Reply::Error(error.into()), &[], &mut Vec::new(), &mut err);
    (code, String::from_utf8_lossy(&err).into_owned())
}

/// A daemon that has never heard of the verb answers an unknown request: exit 3, naming the option.
#[test]
fn an_unknown_request_exits_3_naming_the_option() {
    for (request, option) in [
        (Request::Calc, "--calc"),
        (Request::Notes, "--notes"),
        (Request::NotesAppend("buy milk".into()), "--notes-append"),
        (Request::Quick(QuickVerb::Top), "--quick"),
        (Request::Timer(TimerVerb::Stop), "--timer"),
        (Request::Timer(TimerVerb::Shutdown(60)), "--timer"),
        (Request::Kill, "--kill"),
        (Request::Capture(CaptureVerb::Full), "--capture"),
        (Request::Wallpaper(WallpaperVerb::Next), "--wallpaper"),
        (Request::Bar(BarVerb::Toggle), "--bar"),
        (Request::Center(CenterAsk::default()), "--center"),
        (Request::Shield(ShieldVerb::On), "--shield"),
    ] {
        let word = option.trim_start_matches("--");
        let (code, err) = old_daemon_answer(&request, &format!("malformed request: unknown request \"{word}\""));
        assert_eq!(code, EXIT_UNREACHABLE, "{request:?}");
        assert!(err.contains(&format!("`{option}`")) && err.contains("older"), "{err}");
    }
    // The timed do-not-disturb, an unknown request "dnd" to a daemon that knows only `dnd <word>`,
    // and a displays verb name the flag they lack.
    let dnd = "malformed request: unknown request \"dnd\"";
    assert!(old_daemon_answer(&Request::DndOn(DndEnd::For(60)), dnd).1.contains("`--dnd on --for`"));
    assert!(old_daemon_answer(&Request::DndOn(DndEnd::Until(1_763_229_600)), dnd).1.contains("`--dnd on --until`"));
    let (code, err) = old_daemon_answer(&Request::OutputsKeep, "malformed request: unknown request \"outputs-keep\"");
    assert!(code == EXIT_UNREACHABLE && err.contains("`displays`"), "{err}");
}

/// A daemon that has the verb but not this word of it answers an unknown word: exit 3 too.
#[test]
fn an_unknown_word_exits_3_naming_the_option() {
    for (request, kind, word, option) in [
        (Request::Quick(QuickVerb::Sound), "quick", "sound", "--quick"),
        (Request::Timer(TimerVerb::Pause), "timer", "pause", "--timer"),
        (Request::Capture(CaptureVerb::AreaSave), "capture", "area-save", "--capture"),
        (Request::Shield(ShieldVerb::Allow), "shield", "allow", "--shield"),
    ] {
        let (code, err) = old_daemon_answer(&request, &format!("malformed request: unknown {kind} word \"{word}\""));
        assert_eq!(code, EXIT_UNREACHABLE, "{request:?}");
        assert!(err.contains(&format!("`{option}`")), "{err}");
    }
}

/// A daemon's own refusals, even a malformed request that is not an unknown one, keep exit 2 and
/// their text.
#[test]
fn another_daemon_error_keeps_its_own_exit() {
    for (request, error) in [
        (Request::Quick(QuickVerb::Sound), "no [quick] session command is set"),
        (Request::Timer(TimerVerb::Pause), "the timer module is not in modules"),
        (Request::Calc, "malformed request: header too long"),
        (Request::Calc, "malformed request: unknown thing \"calc\""),
    ] {
        let (code, err) = old_daemon_answer(&request, error);
        assert_eq!(code, EXIT_ERROR, "{error}");
        assert!(err.contains(error), "{err}");
        assert!(!err.contains("older"), "{err}");
    }
}

#[test]
fn an_older_daemon_refuses_popup_with_exit_3() {
    let (code, err) = old_daemon_answer(&Request::Popup(PopupVerb::Media), "malformed request: unknown request \"popup\"");
    assert!(code == EXIT_UNREACHABLE && err.contains("`--popup`") && err.contains("older"), "{err}");
}
