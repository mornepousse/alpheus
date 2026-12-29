//! The request the polkit agent hands its prompt, and the byte format that carries it.
//!
//! `alpheus-polkit` (resident) encodes a `Request` and writes it on the stdin of
//! `alpheus-polkit-prompt`, which decodes it. The format is `b"AP1"`, then length-prefixed
//! strings (u32 LE), the two helper paths (a tag, then a string) and the identities (a u32 LE
//! count, then a tag and a u32 LE id each). Every size is capped and checked as it is read.
//! `encode` does not cap the cookie: cutting it would break the authentication, so the resident
//! refuses a `BeginAuthentication` whose cookie is over `MAX_COOKIE`, and `decode` refuses
//! it too.
//! `probe_helper` finds polkit's authentication helper, by socket or setuid binary.
//!
//! Never:
//! - derive `Debug` on `Request`: it carries the cookie and the message, which no log may show;
//! - read an unbounded field: every length is checked against its cap before anything is taken;
//! - touch the disk itself: `probe_helper` asks the caller's `exists`, so tests use no real path.
//!
//! See: docs/features/polkit.md.

pub mod decode;
pub mod identity;
pub mod probe;
pub mod request;

#[cfg(test)]
mod tests;
