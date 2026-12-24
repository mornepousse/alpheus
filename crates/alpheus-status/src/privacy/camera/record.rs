//! `Record`, what one inotify record of the device folder means.

use crate::privacy::camera::camera_watch::NODE_MASK;
use crate::privacy::camera::is_video;
use alpheus_base::sys::inotify::event::Event;

/// What one inotify record asks of the glue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// Something may have opened or closed a node (or records were lost): scan after the debounce.
    Trigger,
    /// A `video*` name appeared or changed on `dev_dir`: watch it (again).
    Appeared(String),
    /// A `video*` name went from `dev_dir`: forget it.
    Gone(String),
    Ignored,
}

/// The meaning of one record, `dev_wd` being the watch on `dev_dir` itself. A queue overflow is a
/// trigger like any other.
pub(crate) fn classify(ev: &Event, dev_wd: i32) -> Record {
    if ev.mask & libc::IN_Q_OVERFLOW != 0 {
        return Record::Trigger;
    }
    if ev.wd != dev_wd {
        return if ev.mask & NODE_MASK != 0 { Record::Trigger } else { Record::Ignored };
    }
    if !is_video(ev.name) {
        return Record::Ignored;
    }
    if ev.mask & (libc::IN_CREATE | libc::IN_ATTRIB) != 0 {
        Record::Appeared(String::from_utf8_lossy(ev.name).into_owned())
    } else if ev.mask & libc::IN_DELETE != 0 {
        Record::Gone(String::from_utf8_lossy(ev.name).into_owned())
    } else {
        Record::Ignored
    }
}
