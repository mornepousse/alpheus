//! Tests of the record filter: each inotify record by its watch and mask.

use crate::privacy::camera::is_video;
use crate::privacy::camera::record::Record;
use crate::privacy::camera::record::classify;
use alpheus_base::sys::inotify::event::Event;

#[test]
fn each_inotify_record_is_classified_by_its_watch_and_mask() {
    const DEV: i32 = 1;
    const NODE: i32 = 2;
    let ev = |wd, mask, name: &'static [u8]| Event { wd, mask, name };
    let c = |e: Event| classify(&e, DEV);
    assert_eq!(c(ev(DEV, libc::IN_Q_OVERFLOW, b"")), Record::Trigger);
    assert_eq!(c(ev(-1, libc::IN_Q_OVERFLOW, b"")), Record::Trigger);
    for m in [libc::IN_OPEN, libc::IN_CLOSE_WRITE, libc::IN_CLOSE_NOWRITE] {
        assert_eq!(c(ev(NODE, m, b"")), Record::Trigger, "{m:#x}");
    }
    assert_eq!(c(ev(DEV, libc::IN_OPEN, b"video0")), Record::Ignored, "an open on the dir itself is no node open");
    assert_eq!(c(ev(DEV, libc::IN_CREATE, b"video0")), Record::Appeared("video0".into()));
    assert_eq!(c(ev(DEV, libc::IN_ATTRIB, b"video12")), Record::Appeared("video12".into()));
    assert_eq!(c(ev(DEV, libc::IN_DELETE, b"video0")), Record::Gone("video0".into()));
    assert_eq!(c(ev(DEV, libc::IN_CREATE, b"snd0")), Record::Ignored);
    assert_eq!(c(ev(DEV, libc::IN_DELETE, b"tty0")), Record::Ignored);
    assert_eq!(c(ev(NODE, libc::IN_IGNORED, b"")), Record::Ignored);
    assert_eq!(c(ev(DEV, libc::IN_IGNORED, b"")), Record::Ignored);
    assert!(is_video(b"video0") && is_video(b"video") && !is_video(b"vid") && !is_video(b"xvideo0"));
}
