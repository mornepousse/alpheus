//! The tests of the wallpaper's scheduler.

use super::purpose::{after, repair};
use super::view::{View, missing_sizes, refresh_wanted, sizes_to_paint, stranded};
use super::*;
use crate::features::wallpaper::decode::size::Size;

fn set(name: &str) -> Intent {
    Intent { name: name.into(), purpose: Purpose::Set { run_then: true, remember: true } }
}

fn refresh(name: &str) -> Intent {
    Intent { name: name.into(), purpose: Purpose::Refresh }
}

#[test]
fn a_stale_generation_is_dropped() {
    let mut job = Job::default();
    let (a, _) = job.ask(set("a.png")).unwrap();
    assert!(job.is_current(a));
    assert_eq!(job.ask(set("b.png")), None, "one runs: b is queued");
    assert!(!job.is_current(a));
    let (done, next) = job.ended(a);
    assert_eq!(done, None, "a stale thread's intent is dropped");
    let (b, intent) = next.unwrap();
    assert_eq!(intent, set("b.png"));
    assert!(job.is_current(b) && b != a);
}

#[test]
fn one_thread_at_a_time_the_latest_set_wins() {
    let mut job = Job::default();
    let (a, _) = job.ask(set("a.png")).unwrap();
    assert_eq!(job.ask(set("b.png")), None);
    assert_eq!(job.ask(set("c.png")), None);
    let (_, next) = job.ended(a);
    let (c, intent) = next.unwrap();
    assert_eq!(intent, set("c.png"));
    let (done, next) = job.ended(c);
    assert_eq!(done, Some(set("c.png")));
    assert_eq!(next, None);
    assert!(job.ask(set("d.png")).is_some(), "idle again: a set starts at once");
}

#[test]
fn a_refresh_never_drops_a_queued_set() {
    let mut job = Job::default();
    let (a, _) = job.ask(set("a.png")).unwrap();
    assert_eq!(job.ask(set("b.png")), None);
    assert_eq!(job.ask(refresh("a.png")), None);
    let (_, next) = job.ended(a);
    assert_eq!(next.map(|n| n.1), Some(set("b.png")));
}

#[test]
fn a_refresh_does_not_supersede_a_running_set() {
    let mut job = Job::default();
    let (a, _) = job.ask(set("a.png")).unwrap();
    assert_eq!(job.ask(refresh("a.png")), None);
    assert!(job.is_current(a), "the running set stays current");
    let (done, next) = job.ended(a);
    assert_eq!(done, Some(set("a.png")));
    assert_eq!(next.map(|n| n.1), Some(refresh("a.png")), "the refresh runs after it");
}

#[test]
fn a_refresh_replaces_a_queued_refresh_and_a_set_replaces_a_queued_refresh() {
    let mut job = Job::default();
    let (a, _) = job.ask(set("a.png")).unwrap();
    job.ask(refresh("x.png"));
    job.ask(refresh("y.png"));
    let (_, next) = job.ended(a);
    let (r, intent) = next.unwrap();
    assert_eq!(intent, refresh("y.png"));
    job.ask(set("z.png"));
    job.ask(refresh("w.png"));
    let (_, next) = job.ended(r);
    assert_eq!(next.map(|n| n.1), Some(set("z.png")));
}

fn view(size: Option<Size>, shown: Option<(Size, &str)>) -> View<'_> {
    View { size, shown }
}

#[test]
fn missing_sizes_dedupes_physical_sizes() {
    let views = [view(Some((1920, 1080)), None), view(Some((1920, 1080)), None), view(Some((3840, 2160)), None)];
    assert_eq!(missing_sizes(&views, "a.png"), vec![(1920, 1080), (3840, 2160)]);
}

#[test]
fn missing_sizes_follows_outputs_added_and_gone() {
    let views = [
        view(None, None),
        view(Some((1920, 1080)), Some(((1920, 1080), "a.png"))),
        view(Some((2560, 1440)), Some(((1920, 1080), "a.png"))),
        view(Some((1366, 768)), Some(((1366, 768), "other.png"))),
    ];
    assert_eq!(missing_sizes(&views, "a.png"), vec![(2560, 1440), (1366, 768)]);
    assert!(missing_sizes(&[], "a.png").is_empty());
}

#[test]
fn after_keeps_the_name_and_then_on_failure() {
    let set = |run_then, remember| Purpose::Set { run_then, remember };
    assert_eq!(after(set(true, true), false), (false, false));
    assert_eq!(after(set(true, true), true), (true, true));
    assert_eq!(after(set(false, true), true), (true, false));
    assert_eq!(after(set(true, false), true), (false, true));
    assert_eq!(after(Purpose::Refresh, true), (false, false));
}

#[test]
fn busy_while_a_thread_runs() {
    let mut job = Job::default();
    assert!(!job.busy());
    let (a, _) = job.ask(set("a.png")).unwrap();
    assert!(job.busy());
    let (_, next) = job.ended(a);
    assert!(next.is_none() && !job.busy());
    let (b, _) = job.ask(set("b.png")).unwrap();
    job.ask(refresh("b.png"));
    job.ended(b);
    assert!(job.busy(), "the queued refresh started and runs");
}

#[test]
fn a_refresh_is_wanted_while_the_first_set_runs() {
    let one = [view(Some((1920, 1080)), None), view(Some((2560, 1440)), None)];
    // Nothing shown yet, a set in flight: the second output must be asked for.
    assert!(refresh_wanted(None, &one, true));
    // Nothing shown, nothing in flight (the set failed or none was asked): nothing to do.
    assert!(!refresh_wanted(None, &one, false));
    // No configured output: nothing to paint on.
    assert!(!refresh_wanted(None, &[view(None, None)], true));
    // A name shown: wanted only for a size that lacks it.
    let shown = [view(Some((1, 1)), Some(((1, 1), "a.png"))), view(Some((2, 2)), None)];
    assert!(refresh_wanted(Some("a.png"), &shown, false));
    assert!(!refresh_wanted(Some("a.png"), &shown[..1], false));
}

#[test]
fn a_set_asks_every_size_and_a_refresh_only_the_missing_ones() {
    let set = Purpose::Set { run_then: true, remember: true };
    let views = [view(Some((1, 1)), Some(((1, 1), "a.png"))), view(Some((2, 2)), None), view(None, None)];
    assert_eq!(sizes_to_paint(set, &views, "a.png"), vec![(1, 1), (2, 2)], "the file may have changed");
    assert_eq!(sizes_to_paint(Purpose::Refresh, &views, "a.png"), vec![(2, 2)]);
}

#[test]
fn a_refused_first_set_puts_the_painted_backdrops_back_on_the_colour() {
    let set = Purpose::Set { run_then: true, remember: true };
    let views = [view(Some((1, 1)), Some(((1, 1), "a.png"))), view(Some((2, 2)), None)];
    assert_eq!(stranded(set, false, None, &views), vec![0]);
    assert!(stranded(set, false, Some("old.png"), &views).is_empty(), "repair paints the old name");
    assert!(stranded(set, true, None, &views).is_empty(), "it worked");
    assert!(stranded(Purpose::Refresh, false, None, &views).is_empty());
}

#[test]
fn a_start_that_ends_at_once_leaves_the_job_idle() {
    let mut job = Job::default();
    let (a, _) = job.ask(set("a.png")).unwrap();
    assert_eq!(job.ask(refresh("a.png")), None);
    // A start that failed (no thread, a panic caught): the job ends it, the queued one starts.
    let (done, next) = job.ended(a);
    assert_eq!(done, Some(set("a.png")));
    let (b, _) = next.unwrap();
    let (_, next) = job.ended(b);
    assert!(next.is_none() && !job.busy(), "idle again, nothing stuck running");
}

#[test]
fn a_refused_set_repairs_the_screens_with_the_name_shown() {
    let purpose = Purpose::Set { run_then: true, remember: true };
    assert_eq!(repair(purpose, false, Some("old.png")), Some(refresh("old.png")));
    assert_eq!(repair(purpose, false, None), None, "nothing was ever shown");
    assert_eq!(repair(purpose, true, Some("old.png")), None, "it worked");
    assert_eq!(repair(Purpose::Refresh, false, Some("old.png")), None, "a refresh that fails changes nothing");
}
