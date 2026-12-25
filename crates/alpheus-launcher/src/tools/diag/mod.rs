//! The Tools menu's diagnostics tools, pure half: the nmap scans' argv and the `Subnet` seam.
//!
//! The ten scans' argv are built from a target and ports typed in the box; the `Subnet` seam is
//! what the host sweep reads from `/proc/net/route`.
//!
//! Never:
//! - go through a shell for a scan: each value (target, ports, subnet) is one whole argv element,
//!   and a target comes after `--`, so one that starts with `-` is a host, never an nmap option;
//! - sweep what is not a local net: a route with no connected line, or a net outside /16 to /30
//!   (a /31, a /32, anything wider than /16), gives no subnet, and the box says "no network";
//! - run anything or log anything: `app.rs` starts the argv, in the launcher's held terminal, and
//!   logs a fixed word.
//!
//! See: docs/features/tools-menu.md ("The diagnostics tools"), docs/decisions.md ("The diagnostics
//! tools run in the held terminal, and the scan's target is typed").

pub mod argv;
pub mod proc_subnet;
pub mod scan;
pub mod subnet;

#[cfg(test)]
mod tests;
