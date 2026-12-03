//! The user names a request may authenticate as, from polkit's identities.
//!
//! Polkit lists users by uid and groups by gid. `users` turns that list into names in polkit's
//! order, a group becoming its members, and puts the current user first when listed, so the
//! card's first choice is the likeliest. The account database is behind `Accounts`: `System`
//! asks libc (NSS loads its modules into the process, which is why this lives in the prompt and
//! never in the resident), tests use a fake.
//!
//! Never:
//! - run in the resident agent: NSS would grow it for good (plan, Decision 2);
//! - derive `Debug` on anything holding names: they stay out of logs.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use alpheus_common::polkit_request::Identity;
use std::ffi::{CStr, CString};
use std::ptr;

pub trait Accounts {
    fn user_name(&self, uid: u32) -> Option<String>;
    /// `gr_mem`, in order.
    fn group_members(&self, gid: u32) -> Option<Vec<String>>;
    fn user_exists(&self, name: &str) -> bool;
}

/// The machine's accounts, through `getpwuid_r`, `getgrgid_r` and `getpwnam_r`.
pub struct System;

/// Largest buffer the `*_r` calls may grow to on `ERANGE`.
const MAX_BUF: usize = 1 << 20;

/// Runs `call` with a buffer that doubles on `ERANGE`; `Some` only when the entry was found.
fn with_buffer<T>(mut call: impl FnMut(*mut libc::c_char, usize) -> (libc::c_int, Option<T>)) -> Option<T> {
    let mut buf = vec![0 as libc::c_char; 1024];
    loop {
        let (rc, found) = call(buf.as_mut_ptr(), buf.len());
        if rc == libc::ERANGE && buf.len() < MAX_BUF {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        return if rc == 0 { found } else { None };
    }
}

/// A C string the libc owns, as a `String` (lossy).
///
/// # Safety
/// `p` must be null or point to a NUL-terminated string valid for the call.
unsafe fn lossy(p: *const libc::c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees `p` is a valid NUL-terminated string.
    Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

impl Accounts for System {
    fn user_name(&self, uid: u32) -> Option<String> {
        with_buffer(|buf, len| {
            // SAFETY: an all-zero `passwd` is a valid out-parameter for getpwuid_r.
            let mut pw: libc::passwd = unsafe { std::mem::zeroed() };
            let mut res: *mut libc::passwd = ptr::null_mut();
            // SAFETY: `pw`, `buf` (of `len` bytes) and `res` outlive the call.
            let rc = unsafe { libc::getpwuid_r(uid, &raw mut pw, buf, len, &raw mut res) };
            // SAFETY: when `res` is non-null `pw_name` points into `buf`, still alive here.
            let name = if res.is_null() { None } else { unsafe { lossy(pw.pw_name) } };
            (rc, name)
        })
    }

    fn group_members(&self, gid: u32) -> Option<Vec<String>> {
        with_buffer(|buf, len| {
            // SAFETY: an all-zero `group` is a valid out-parameter for getgrgid_r.
            let mut gr: libc::group = unsafe { std::mem::zeroed() };
            let mut res: *mut libc::group = ptr::null_mut();
            // SAFETY: `gr`, `buf` (of `len` bytes) and `res` outlive the call.
            let rc = unsafe { libc::getgrgid_r(gid, &raw mut gr, buf, len, &raw mut res) };
            if res.is_null() {
                return (rc, None);
            }
            let mut members = Vec::new();
            let mut at = gr.gr_mem;
            // SAFETY: `gr_mem` is a NULL-terminated array of NUL-terminated strings inside `buf`.
            unsafe {
                while !at.is_null() && !(*at).is_null() {
                    members.extend(lossy(*at));
                    at = at.add(1);
                }
            }
            (rc, Some(members))
        })
    }

    fn user_exists(&self, name: &str) -> bool {
        let Ok(c) = CString::new(name) else { return false };
        with_buffer(|buf, len| {
            // SAFETY: an all-zero `passwd` is a valid out-parameter for getpwnam_r.
            let mut pw: libc::passwd = unsafe { std::mem::zeroed() };
            let mut res: *mut libc::passwd = ptr::null_mut();
            // SAFETY: `c` is NUL-terminated; `pw`, `buf` and `res` outlive the call.
            let rc = unsafe { libc::getpwnam_r(c.as_ptr(), &raw mut pw, buf, len, &raw mut res) };
            (rc, (!res.is_null()).then_some(()))
        })
        .is_some()
    }
}

/// The names to choose from, in polkit's order, each once, the current user (`me`) first when
/// listed. `None` when nothing is left. The chosen user is index 0.
pub fn users(ids: &[Identity], accounts: &impl Accounts, me: u32) -> Option<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if !names.contains(&name) {
            names.push(name);
        }
    };
    for id in ids {
        match *id {
            Identity::User(uid) => {
                if let Some(name) = accounts.user_name(uid) {
                    add(name);
                }
            }
            Identity::Group(gid) => {
                for member in accounts.group_members(gid).unwrap_or_default() {
                    if accounts.user_exists(&member) {
                        add(member);
                    }
                }
            }
        }
    }
    if let Some(mine) = accounts.user_name(me)
        && let Some(at) = names.iter().position(|n| *n == mine)
    {
        names[..=at].rotate_right(1);
    }
    (!names.is_empty()).then_some(names)
}

#[cfg(test)]
mod tests;
