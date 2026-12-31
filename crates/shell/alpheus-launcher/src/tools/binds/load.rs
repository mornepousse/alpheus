//! The walk through the config's files, each handed to its dialect's parser.

use crate::tools::binds::dialect::Dialect;
use crate::tools::binds::files::Files;
use crate::tools::binds::limits::{MAX_BYTES, MAX_FILES};
use crate::tools::binds::parse::Parse;
use crate::tools::binds::roots::Roots;
use crate::tools::binds::{Binds, hyprland, mango, niri, sway};
use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};

/// The walk over the files: the paths taken so far (read or queued, MAX_FILES at most), the queue,
/// the bytes read.
struct Walk<'a> {
    files: &'a dyn Files,
    st: Parse,
    taken: Vec<PathBuf>,
    queue: VecDeque<PathBuf>,
    bytes: usize,
}

impl Walk<'_> {
    /// Queues `path` unless it was taken already; past MAX_FILES, counts it instead.
    fn take(&mut self, path: PathBuf) {
        if self.taken.contains(&path) {
            return;
        }
        if self.taken.len() >= MAX_FILES {
            self.st.out.cut.files += 1;
            return;
        }
        self.taken.push(path.clone());
        self.queue.push_back(path);
    }

    /// Reads and parses one file, queueing its includes; false when it could not be read.
    fn visit(&mut self, path: &Path) -> bool {
        let left = MAX_BYTES.saturating_sub(self.bytes);
        if left == 0 {
            self.st.out.cut.bytes += 1;
            return false;
        }
        let Some(mut text) = self.files.read(path, left + 1) else {
            return false;
        };
        if text.len() > left {
            // Cut at the budget, then back to the end of the last whole line.
            let mut end = left;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(text.get(..end).and_then(|t| t.rfind('\n')).map_or(0, |n| n + 1));
            self.st.out.cut.bytes += 1;
        }
        self.bytes += text.len();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.st.start_file(name);
        let here = path.parent().unwrap_or_else(|| Path::new("/"));
        let includes = match self.st.dialect {
            Dialect::Mango => mango::parse(&text, here, &mut self.st),
            Dialect::Sway => sway::parse(&text, here, &mut self.st, self.files, &self.taken),
            Dialect::Hyprland => hyprland::parse(&text, here, &mut self.st, self.files, &self.taken),
            Dialect::Niri => niri::parse(&text, here, &mut self.st, self.files, &self.taken),
        };
        for p in includes {
            self.take(normal(&p));
        }
        true
    }
}

/// Reads the bindings from `roots` through `files`, within the bounds.
pub fn load(dialect: Dialect, roots: &Roots, files: &dyn Files) -> Binds {
    let mut walk = Walk { files, st: Parse::new(dialect), taken: Vec::new(), queue: VecDeque::new(), bytes: 0 };
    match roots {
        Roots::Each(paths) => {
            for p in paths {
                walk.take(normal(p));
            }
            // The roots come first in the queue; includes queue behind them.
            for _ in 0..walk.queue.len() {
                if let Some(p) = walk.queue.pop_front()
                    && walk.visit(&p)
                {
                    walk.st.out.found = true;
                }
            }
        }
        Roots::FirstOf(paths) => {
            for p in paths {
                let p = normal(p);
                walk.taken.push(p.clone());
                if walk.visit(&p) {
                    walk.st.out.found = true;
                    break;
                }
                walk.taken.pop();
            }
        }
    }
    while let Some(p) = walk.queue.pop_front() {
        walk.visit(&p);
    }
    walk.st.out
}

/// `path` with its `.` components dropped and each `..` taking off the component before, so the
/// same file always has the same path (the cycle check compares them).
pub(super) fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(c);
                }
            }
            c => out.push(c),
        }
    }
    out
}
