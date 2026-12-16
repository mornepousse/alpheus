use super::*;

#[test]
fn the_uri_is_reencoded_and_holds_no_quote() {
    assert_eq!(path_uri("/home/user/it's a #1 100%/Été.txt"), "file:///home/user/it%27s%20a%20%231%20100%25/%C3%89t%C3%A9.txt");
    assert_eq!(path_uri("/home/user/a-b_c.d~e/f"), "file:///home/user/a-b_c.d~e/f", "the unreserved set stays");
}

use crate::features::launcher::config::LauncherConfig;
use crate::features::launcher::files::rank::tests::file;
use crate::features::launcher::run::{SYSTEMD_RUN, Spawner};
use alpheus_common::exec::fake::FakeExecutor;
use smithay_client_toolkit::reexports::calloop::EventLoop;
use std::cell::Cell;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::time::Duration;

const GDBUS: &str = "gdbus call --session --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1 \
    --method org.freedesktop.FileManager1.ShowItems";

fn config() -> LauncherConfig {
    LauncherConfig::from_text("open = [\"xdg-open\"]").unwrap()
}

fn fake() -> FakeExecutor {
    let fake = FakeExecutor::new();
    fake.watch_ok("gdbus", None);
    fake
}

fn items(path: &str, spawner: Spawner) -> ShowItems {
    show_items(&file(path, false), &config(), spawner)
}

#[test]
fn show_items_uri_is_reencoded_and_holds_no_quote() {
    let i = items("/home/user/it's a #1 100%/Été.txt", Spawner::Detached);
    assert_eq!(i.gdbus.get(9).map(String::as_str), Some("['file:///home/user/it%27s%20a%20%231%20100%25/%C3%89t%C3%A9.txt']"));
    assert_eq!(i.fallback, Some(vec!["xdg-open".to_string(), "/home/user/it's a #1 100%".to_string()]));
}

#[test]
fn the_exact_gdbus_line() {
    let fake = fake();
    let run = begin(&fake, items("/home/user/Documents/report.pdf", Spawner::Detached));
    assert!(run.is_some());
    assert_eq!(fake.children().first().map(|c| c.line()), Some(format!("{GDBUS} ['file:///home/user/Documents/report.pdf']  --timeout 2")));
}

#[test]
fn the_fallback_is_wrapped_in_a_scope_and_absent_without_open() {
    let i = items("/home/user/Documents/report.pdf", Spawner::SystemdScope);
    let want: Vec<String> = SYSTEMD_RUN.iter().map(|s| s.to_string()).chain(["xdg-open".into(), "/home/user/Documents".into()]).collect();
    assert_eq!(i.fallback, Some(want));
    let none = LauncherConfig::from_text("open = []").unwrap();
    assert_eq!(show_items(&file("/home/user/a.txt", false), &none, Spawner::Detached).fallback, None);
}

#[test]
fn a_folder_row_shows_itself_and_falls_back_on_its_parent() {
    let i = show_items(&file("/home/user/Projects", true), &config(), Spawner::Detached);
    assert_eq!(i.gdbus.get(9).map(String::as_str), Some("['file:///home/user/Projects']"));
    assert_eq!(i.fallback, Some(vec!["xdg-open".to_string(), "/home/user".to_string()]));
}

#[test]
fn exit_0_runs_no_fallback() {
    let fake = fake();
    fake.ok("xdg-open /home/user/Documents", "");
    let mut run = begin(&fake, items("/home/user/Documents/report.pdf", Spawner::Detached)).unwrap();
    assert!(!run.ended(&fake), "still running");
    fake.children()[0].end(Some(0));
    assert!(run.ended(&fake));
    assert_eq!(fake.calls().len(), 1, "gdbus alone: {:?}", fake.calls());
}

#[test]
fn exit_1_or_a_signal_runs_the_fallback() {
    for end in [Some(1), None] {
        let fake = fake();
        fake.ok("xdg-open /home/user/Documents", "");
        let mut run = begin(&fake, items("/home/user/Documents/report.pdf", Spawner::Detached)).unwrap();
        fake.children()[0].end(end);
        assert!(run.ended(&fake));
        assert_eq!(fake.calls().last().map(String::as_str), Some("xdg-open /home/user/Documents"), "{end:?}");
    }
}

#[test]
fn a_gdbus_that_does_not_start_opens_the_parent_at_once() {
    let fake = FakeExecutor::new();
    fake.ok("xdg-open /home/user/Documents", "");
    assert!(begin(&fake, items("/home/user/Documents/report.pdf", Spawner::Detached)).is_none());
    assert_eq!(fake.calls().last().map(String::as_str), Some("xdg-open /home/user/Documents"));
    assert!(fake.children().is_empty());
}

#[test]
fn a_failed_fallback_is_not_a_panic() {
    let fake = fake();
    let mut run = begin(&fake, items("/home/user/Documents/report.pdf", Spawner::Detached)).unwrap();
    fake.children()[0].end(Some(1));
    assert!(run.ended(&fake), "nothing programmed: the fallback fails, the run still ends");
}

#[test]
fn dropping_a_run_kills_its_child() {
    let fake = fake();
    let run = begin(&fake, items("/home/user/a.txt", Spawner::Detached)).unwrap();
    drop(run);
    assert!(fake.children()[0].killed(), "a second Open folder replaces the first");
}

#[test]
fn a_scope_that_cannot_start_retries_the_fallback_bare() {
    use alpheus_common::exec::ExecError;
    let fake = fake();
    let scoped = format!("{} xdg-open /home/user/Documents", SYSTEMD_RUN.join(" "));
    fake.respond(&scoped, Err(ExecError::NotFound));
    fake.ok("xdg-open /home/user/Documents", "");
    let mut run = begin(&fake, items("/home/user/Documents/report.pdf", Spawner::SystemdScope)).unwrap();
    fake.children()[0].end(Some(1));
    assert!(run.ended(&fake));
    let calls = fake.calls();
    assert_eq!(calls.get(calls.len().saturating_sub(2)), Some(&scoped));
    assert_eq!(calls.last().map(String::as_str), Some("xdg-open /home/user/Documents"), "retried without systemd-run");
}

#[test]
fn a_scope_that_fails_for_another_reason_is_not_retried_bare() {
    use alpheus_common::exec::ExecError;
    let fake = fake();
    let scoped = format!("{} xdg-open /home/user/Documents", SYSTEMD_RUN.join(" "));
    fake.respond(&scoped, Err(ExecError::Io("denied".into())));
    fake.ok("xdg-open /home/user/Documents", "");
    let mut run = begin(&fake, items("/home/user/Documents/report.pdf", Spawner::SystemdScope)).unwrap();
    fake.children()[0].end(Some(1));
    assert!(run.ended(&fake));
    assert!(!fake.calls().iter().any(|c| c == "xdg-open /home/user/Documents"), "only a missing systemd-run falls back bare");
}

type Loop = EventLoop<'static, ()>;

/// A socket pair's source on a loop of `()`, standing for the call's pidfd: the writer, and how many
/// times the source fired.
fn watched_pipe(event_loop: &Loop) -> (UnixStream, Rc<Cell<u32>>, RegistrationToken) {
    let (rd, wr) = UnixStream::pair().unwrap();
    let fired = Rc::new(Cell::new(0u32));
    let seen = fired.clone();
    let token = event_loop
        .handle()
        .insert_source(Generic::new(rd, Interest::READ, Mode::Edge), move |_, _, _: &mut ()| {
            seen.set(seen.get() + 1);
            Ok(PostAction::Continue)
        })
        .unwrap();
    (wr, fired, token)
}

fn poke(event_loop: &mut Loop, mut wr: &UnixStream) {
    // A removed source drops its end: the write may then fail, which is the point.
    let _ = wr.write_all(b"x");
    event_loop.dispatch(Some(Duration::from_millis(50)), &mut ()).unwrap();
}

#[test]
fn a_pending_call_is_given_up_with_its_watch_and_its_child() {
    let fake = fake();
    let mut event_loop = Loop::try_new().unwrap();
    let (wr, fired, token) = watched_pipe(&event_loop);
    let mut run = begin(&fake, items("/home/user/a.txt", Spawner::Detached)).unwrap();
    run.watch = Some(token);
    let mut slot = Some(run);
    poke(&mut event_loop, &wr);
    assert_eq!(fired.get(), 1, "the watch is live");
    cancel(&mut slot, Some(&event_loop.handle()));
    assert!(slot.is_none());
    assert!(fake.children()[0].killed(), "its child is killed by the drop");
    poke(&mut event_loop, &wr);
    assert_eq!(fired.get(), 1, "its watch is off the loop");
    cancel(&mut slot, Some(&event_loop.handle()));
}

#[test]
fn the_answer_removes_the_watch_once_and_a_running_call_stays() {
    let fake = fake();
    let mut slot = begin(&fake, items("/home/user/a.txt", Spawner::Detached));
    assert_eq!(settle(&mut slot, &fake), PostAction::Continue);
    assert!(slot.is_some(), "still running: kept");
    fake.children()[0].end(Some(0));
    assert_eq!(settle(&mut slot, &fake), PostAction::Remove);
    assert!(slot.is_none());
    assert_eq!(settle(&mut slot, &fake), PostAction::Remove, "nothing pending: removed");
}
