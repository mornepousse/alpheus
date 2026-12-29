//! What a whole `bar.toml` gives for `timer_config.rs`.

use crate::bar::bar_config::BarConfig;
use crate::panels::timer_idle::TimerIdle;
use std::path::PathBuf;

#[test]
fn timer_defaults_and_bounds() {
    let d = BarConfig::default().timer;
    assert_eq!((d.countdown, d.work, d.short_break, d.long_break, d.rounds), (10, 25, 5, 15, 4));
    assert!(d.sound.is_none());
    assert_eq!(d.idle, TimerIdle::Glyph);
    assert_eq!(d.proc_dir, PathBuf::from("/proc"));
    let c = BarConfig::from_text("[timer]\nproc_dir = \"/tmp/y\"\n").unwrap();
    assert_eq!(c.timer.proc_dir, PathBuf::from("/tmp/y"));
    let c = BarConfig::from_text("[timer]\nwork = 50\nidle = \"hidden\"\n").unwrap();
    assert_eq!((c.timer.work, c.timer.idle), (50, TimerIdle::Hidden));
    assert_eq!(c.timer.countdown, 10, "the rest keeps its default");
    let ok = BarConfig::from_text("[timer]\ncountdown = 1\nwork = 180\nshort_break = 1\nlong_break = 180\nrounds = 12\n");
    assert!(ok.is_ok(), "bounds included: {ok:?}");
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for (text, key) in [
        ("[timer]\ncountdown = 0", "timer.countdown"),
        ("[timer]\nwork = 181", "timer.work"),
        ("[timer]\nshort_break = 0", "timer.short_break"),
        ("[timer]\nlong_break = 0", "timer.long_break"),
        ("[timer]\nrounds = 13", "timer.rounds"),
        ("[timer]\nrounds = 0", "timer.rounds"),
        ("[timer]\nsound = [\"\"]", "a command's program is blank, line 2"),
        ("[timer]\nsound = [\"a\\u0000b\"]", "an argument of a command holds a NUL, line 2"),
    ] {
        assert!(err(text).contains(key), "{text}: {}", err(text));
    }
    assert!(err("[timer]\nproc_dir = \"proc\"").contains("timer.proc_dir must be an absolute path"));
    assert!(err("[timer]\nidle = \"dim\"").contains("unknown variant"));
    assert!(err("[timer]\nbeep = true").contains("beep"), "unknown key refused");
}
