//! `Cause`, why a copy or a save failed, in the notice's words.
//!
//! See: docs/features/captures.md

/// Why a copy or a save failed, when it can be said in the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    ProgramNotFound,
    TimedOut,
    ProgramFailed,
    NotWritable,
    DiskFull,
}

impl Cause {
    pub fn words(self) -> &'static str {
        match self {
            Cause::ProgramNotFound => "copy program not found",
            Cause::TimedOut => "copy timed out",
            Cause::ProgramFailed => "copy program failed",
            Cause::NotWritable => "folder not writable",
            Cause::DiskFull => "disk full",
        }
    }

    /// What a file's error says, when it is one of the disk's two.
    pub fn of_io(e: &std::io::Error) -> Option<Cause> {
        use std::io::ErrorKind;
        match e.kind() {
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Some(Cause::NotWritable),
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Some(Cause::DiskFull),
            _ => None,
        }
    }
}
