//! Outages: why a session ended (`Outage`, tagged on the `io::Error`), a service gone, and the
//! per-domain log rate limit.
//!
//! Never:
//! - say more than a fixed word: a log line names the domain and the reason, never a service's
//!   message, an object path or a profile (each feature's log guardrail checks its own files);
//! - log a repeated outage: the rate limit is what keeps a service that flaps from filling the
//!   journal.
//!
//! See: docs/decisions.md ("A source that is down is not a state", "Logs carry fixed words and
//! numbers only"), docs/features/failed.md (a manager that fails to answer).

use crate::wire::domain::Domain;
use crate::wire::props::Props;
use std::io;

/// The service a call went to is gone (ServiceUnknown, NameHasNoOwner): an absence (NotFound) like
/// any other, marked so a reader can tell it from one object gone (UnknownObject).
#[derive(Debug)]
struct ServiceGone(String);

impl std::fmt::Display for ServiceGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ServiceGone {}

/// Why a session ended: a single domain's read failing, its
/// own "–" already published while the others keep their last published
/// value — versus the bus itself going away (the connection lost, or never
/// made), which blanks all three: nothing can be trusted then. Carried by
/// the `io::Error` `session` returns, as an explicit tag (`tag`,
/// `outage_of`), never by matching the error's message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outage {
    Domain(Domain),
    Bus,
}

/// Ties an `Outage` to the real error without losing it: `Display` and
/// `source` both delegate to it, only `outage_of` reads the tag back.
#[derive(Debug)]
struct Tagged {
    outage: Outage,
    source: io::Error,
}

impl std::fmt::Display for Tagged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.source)
    }
}

impl std::error::Error for Tagged {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

pub fn service_gone(text: String) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, ServiceGone(text))
}

/// `e` says the service itself is gone (`service_gone`), not one of its objects.
pub fn is_service_gone(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|r| r.is::<ServiceGone>())
}

/// An object gone between two reads (a connection going down): nothing to
/// read, not an outage. `pub`: its callers are the readers.
pub fn optional(r: io::Result<Props>) -> io::Result<Option<Props>> {
    match r {
        Ok(p) => Ok(Some(p)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn tag(source: io::Error, outage: Outage) -> io::Error {
    io::Error::new(source.kind(), Tagged { outage, source })
}

/// The `Outage` an `io::Error` from `session` carries; `Bus` if it isn't
/// tagged (`next_signal` failing, the connection never coming up — nothing
/// ties those to one domain).
pub(crate) fn outage_of(e: &io::Error) -> Outage {
    e.get_ref().and_then(|r| r.downcast_ref::<Tagged>()).map_or(Outage::Bus, |t| t.outage)
}

/// Whether a read failure is worth a log line: a real failure
/// is; an absence (NotFound: the service left after `GetNameOwner`, its
/// `NameOwnerChanged` follows and re-reads it) isn't — logging it on every
/// such ordinary comings and goings of a service would be noise. Rate
/// limiting for a failure that keeps recurring stays in `supervise`
/// (`first || succeeded`), not duplicated here.
pub(crate) fn worth_logging(kind: io::ErrorKind) -> bool {
    kind != io::ErrorKind::NotFound
}
