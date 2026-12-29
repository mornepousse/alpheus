//! The system libpam, by hand: the PAM calls and a conversation that answers with the password.
//!
//! The calls are pam_start, pam_authenticate, pam_acct_mgmt and pam_end; the conversation answers
//! the hidden prompt. No crate, no bindgen; linked
//! through Nix (`pkgs.pam`). Service `alpheus-lock`, for the current user. Called only in the
//! authentication child, never in a test (guardrail). Values from Linux-PAM's _pam_types.h.
//!
//! The conversation: `PAM_PROMPT_ECHO_OFF` gets the password; `PAM_TEXT_INFO`
//! and `PAM_ERROR_MSG` get no answer and are never logged, but the last one's text is kept,
//! cleaned and capped, for an account refusal (Mae, 2026-10-09: an expired password, pam_access,
//! faillock: "Account refused by the system" and the system's own words); anything else, `PAM_PROMPT_ECHO_ON`
//! included, ends the conversation with `PAM_CONV_ERR`, which fails closed. The user name is never
//! asked for (pam_start already has it), so a visible question is refused rather than answered:
//! nothing typed in the field ever goes to a prompt that could echo it.

use crate::auth::authenticator::Authenticator;
use crate::auth::verdict::Verdict;
use crate::auth::wire;
use crate::password::secret::wipe_bytes;
use alpheus_common::text;
use std::ffi::{CStr, CString, c_char, c_int, c_void};

pub const SERVICE: &CStr = c"alpheus-lock";

/// Where Linux-PAM reads service files: the system directory and the two vendor ones.
pub const SERVICE_DIRS: [&str; 3] = ["/etc/pam.d", "/usr/lib/pam.d", "/usr/etc/pam.d"];

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;
const PAM_ERROR_MSG: c_int = 3;
const PAM_TEXT_INFO: c_int = 4;
const PAM_MAX_NUM_MSG: c_int = 32;

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    /// PAM's prompt text: never read (the style alone decides), part of the C layout.
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    /// Unused by Linux-PAM (always 0, from calloc), part of the C layout.
    resp_retcode: c_int,
}

type Conv = unsafe extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int;

#[repr(C)]
struct PamConv {
    conv: Option<Conv>,
    appdata_ptr: *mut c_void,
}

#[repr(C)]
struct PamHandle {
    _opaque: [u8; 0],
}

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const PamConv, handle: *mut *mut PamHandle) -> c_int;
    fn pam_authenticate(handle: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_acct_mgmt(handle: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_end(handle: *mut PamHandle, status: c_int) -> c_int;
}

/// What a message gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Password,
    Nothing,
    Refuse,
}

struct ConvData<'a> {
    password: &'a [u8],
    /// The last informational or error message's text, as `system_message` keeps it.
    message: Option<String>,
}

/// The real authenticator: PAM service `alpheus-lock` for the current user.
pub struct Pam {
    user: CString,
}

/// Whether a regular file named after `SERVICE` can be opened in one of `dirs`, as PAM's own
/// fopen does. Without it PAM falls back to its `other` service, which denies everything on
/// Fedora and NixOS: the user would lock and never unlock. A file this user cannot read counts
/// as missing.
pub fn service_installed(dirs: &[&std::path::Path]) -> bool {
    dirs.iter().any(|d| std::fs::File::open(d.join("alpheus-lock")).and_then(|f| f.metadata()).is_ok_and(|m| m.is_file()))
}

/// Before anything is locked: `None` when the service exists, else the exit code, after one
/// fixed line on standard error.
pub fn preflight(dirs: &[&std::path::Path]) -> Option<i32> {
    if service_installed(dirs) {
        return None;
    }
    crate::log::write("the PAM service alpheus-lock is not installed, so the lock was refused (docs/features/lock.md, Wiring)");
    Some(crate::session::app::EXIT_ERROR)
}

// The visible-question arm is spelled out beside the catch-all so the rule reads in the code.
#[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
fn answer(style: c_int) -> Answer {
    match style {
        PAM_PROMPT_ECHO_OFF => Answer::Password,
        PAM_ERROR_MSG | PAM_TEXT_INFO => Answer::Nothing,
        // A visible question (a user name, a one-time code) never gets the password.
        PAM_PROMPT_ECHO_ON => Answer::Refuse,
        _ => Answer::Refuse,
    }
}

/// PAM's message as the field may show it: control and bidi characters gone (`text::clean`),
/// trimmed, at most `wire::MESSAGE_CHARS` characters. None when empty, or when it holds the
/// password (a module that echoes it), before or after cleaning.
fn system_message(raw: &[u8], password: &[u8]) -> Option<String> {
    let holds = |hay: &[u8]| !password.is_empty() && hay.windows(password.len()).any(|w| w == password);
    if holds(raw) {
        return None;
    }
    let cleaned = text::clean(&String::from_utf8_lossy(raw));
    let kept = wire::cap(cleaned.trim());
    (!kept.is_empty() && !holds(kept.as_bytes())).then(|| kept.to_string())
}

/// The conversation callback: one answer per message, in a calloc'd array PAM frees, each answer a
/// malloc'd copy PAM frees too (Linux-PAM overwrites it first). A conversation that gives up wipes
/// and frees what it had filled, and hands PAM nothing.
unsafe extern "C" fn conversation(num_msg: c_int, msg: *mut *const PamMessage, resp: *mut *mut PamResponse, appdata: *mut c_void) -> c_int {
    if num_msg <= 0 || num_msg > PAM_MAX_NUM_MSG || msg.is_null() || resp.is_null() || appdata.is_null() {
        return PAM_CONV_ERR;
    }
    let n = num_msg as usize;
    // SAFETY: `appdata` is the ConvData `check` gave pam_start, alive for the whole conversation.
    let password = unsafe { (*appdata.cast::<ConvData>()).password };
    // SAFETY: calloc(3) of n zeroed responses (null answers); PAM frees them.
    let replies = unsafe { libc::calloc(n, size_of::<PamResponse>()) }.cast::<PamResponse>();
    if replies.is_null() {
        return PAM_BUF_ERR;
    }
    for i in 0..n {
        // SAFETY: Linux-PAM passes an array of `num_msg` message pointers.
        let m = unsafe { *msg.add(i) };
        // SAFETY: a non-null message pointer from PAM points to a valid message.
        let style = if m.is_null() { -1 } else { unsafe { (*m).msg_style } };
        match answer(style) {
            Answer::Nothing => {
                // SAFETY: a non-null message's text from PAM is a NUL-terminated string, alive
                // for the call.
                let raw = if m.is_null() || unsafe { (*m).msg }.is_null() { None } else { Some(unsafe { CStr::from_ptr((*m).msg) }) };
                if let Some(raw) = raw {
                    let kept = system_message(raw.to_bytes(), password);
                    // SAFETY: as for `password` above; no other reference to the data is alive.
                    unsafe { (*appdata.cast::<ConvData>()).message = kept };
                }
            }
            Answer::Password => {
                // SAFETY: malloc(3) of the password plus its NUL; PAM frees it.
                let copy = unsafe { libc::malloc(password.len() + 1) }.cast::<u8>();
                if copy.is_null() {
                    // SAFETY: the first `i` answers were filled above.
                    unsafe { free_replies(replies, i) };
                    return PAM_BUF_ERR;
                }
                // SAFETY: `copy` has room for the bytes and the NUL; `replies` has `n` entries.
                unsafe {
                    std::ptr::copy_nonoverlapping(password.as_ptr(), copy, password.len());
                    *copy.add(password.len()) = 0;
                    (*replies.add(i)).resp = copy.cast();
                }
            }
            Answer::Refuse => {
                // SAFETY: as above.
                unsafe { free_replies(replies, i) };
                return PAM_CONV_ERR;
            }
        }
    }
    // SAFETY: `resp` is PAM's out pointer.
    unsafe { *resp = replies };
    PAM_SUCCESS
}

/// Wipes and frees the first `filled` answers, then the array (a conversation that gives up).
///
/// # Safety
/// `replies` comes from calloc with at least `filled` entries, each null or a NUL-terminated
/// malloc'd string.
unsafe fn free_replies(replies: *mut PamResponse, filled: usize) {
    for i in 0..filled {
        // SAFETY: per the contract above.
        unsafe {
            let r = (*replies.add(i)).resp;
            if !r.is_null() {
                wipe_bytes(std::slice::from_raw_parts_mut(r.cast::<u8>(), libc::strlen(r)));
                libc::free(r.cast());
            }
        }
    }
    // SAFETY: the array came from calloc.
    unsafe { libc::free(replies.cast()) };
}

/// The current user's name: getpwuid_r(getuid()).
fn user_name() -> Option<CString> {
    let mut buf = vec![0 as c_char; 4096];
    // SAFETY: a zeroed passwd is a valid out struct for getpwuid_r.
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: valid out pointers and a buffer of the given length, alive for the call.
    let rc = unsafe { libc::getpwuid_r(libc::getuid(), &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result) };
    if rc != 0 || result.is_null() || pwd.pw_name.is_null() {
        return None;
    }
    // SAFETY: pw_name points into `buf`, NUL-terminated, alive here.
    Some(unsafe { CStr::from_ptr(pwd.pw_name) }.to_owned())
}

/// The verdict from pam_authenticate's and pam_acct_mgmt's results.
fn outcome(authenticated: c_int, account: c_int, message: Option<String>) -> Verdict {
    if authenticated != PAM_SUCCESS {
        Verdict::Fail
    } else if account == PAM_SUCCESS {
        Verdict::Ok
    } else {
        Verdict::AccountRefused(message.unwrap_or_default())
    }
}

impl Pam {
    pub fn for_current_user() -> Option<Pam> {
        user_name().map(|user| Pam { user })
    }
}

impl Authenticator for Pam {
    /// pam_authenticate, then pam_acct_mgmt: Ok only when both succeed; an account refused after
    /// a right password (expired, pam_access, faillock…) is AccountRefused with the last message
    /// PAM sent. `pam_setcred` is not called: Kerberos and AFS tickets are not refreshed. The
    /// caller wipes `password` after this returns, so after pam_end.
    fn check(&mut self, password: &[u8]) -> Verdict {
        if password.contains(&0) {
            return Verdict::Fail; // never typed (keys::translate drops control characters); refused anyway
        }
        let mut data = ConvData { password, message: None };
        let conv = PamConv { conv: Some(conversation), appdata_ptr: (&mut data as *mut ConvData).cast() };
        let mut handle: *mut PamHandle = std::ptr::null_mut();
        // SAFETY: NUL-terminated strings, a conversation and its data alive until pam_end below,
        // an out pointer.
        let started = unsafe { pam_start(SERVICE.as_ptr(), self.user.as_ptr(), &conv, &mut handle) };
        if started != PAM_SUCCESS || handle.is_null() {
            return Verdict::Fail;
        }
        // SAFETY: `handle` came from pam_start and is ended exactly once below.
        let authenticated = unsafe { pam_authenticate(handle, 0) };
        let account = if authenticated == PAM_SUCCESS {
            // SAFETY: as above.
            unsafe { pam_acct_mgmt(handle, 0) }
        } else {
            authenticated
        };
        // SAFETY: as above.
        unsafe { pam_end(handle, account) };
        outcome(authenticated, account, data.message.take())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn the_service_file_is_looked_for_in_each_directory() {
        let (a, b, c) = (TempPath::dir("pam-a"), TempPath::dir("pam-b"), TempPath::dir("pam-c"));
        let dirs = [a.as_path(), b.as_path(), c.as_path()];
        assert!(!service_installed(&dirs), "no file, no service");
        for (i, d) in dirs.iter().enumerate() {
            std::fs::write(d.join("alpheus-lock"), "auth include login\n").unwrap();
            assert!(service_installed(&dirs), "found in directory {i}");
            std::fs::remove_file(d.join("alpheus-lock")).unwrap();
        }
        std::fs::create_dir(a.join("alpheus-lock")).unwrap();
        assert!(!service_installed(&dirs), "a directory is not a service file");
    }

    /// PAM opens the file (fopen): one the user cannot read is as good as missing, and `other`
    /// would deny everything. Root reads anything, so the test only runs for an ordinary user.
    #[test]
    fn an_unreadable_service_file_is_not_installed() {
        use std::os::unix::fs::PermissionsExt;
        let d = TempPath::dir("pam-unreadable");
        let file = d.join("alpheus-lock");
        std::fs::write(&file, "auth include login\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::File::open(&file).is_ok() {
            eprintln!("skipped: this user reads a mode 000 file (root)");
            return;
        }
        assert!(!service_installed(&[d.as_path()]), "a file PAM cannot open is not a service");
    }

    #[test]
    fn a_missing_service_refuses_before_anything_is_locked() {
        let empty = TempPath::dir("pam-empty");
        let full = TempPath::dir("pam-full");
        std::fs::write(full.join("alpheus-lock"), "").unwrap();
        assert_eq!(preflight(&[empty.as_path()]), Some(crate::session::app::EXIT_ERROR));
        assert_eq!(preflight(&[empty.as_path(), full.as_path()]), None);
    }

    /// Calls the conversation as PAM would, with fake messages; never libpam.
    fn converse(styles: &[c_int], password: &[u8]) -> (c_int, Vec<Option<Vec<u8>>>) {
        let texts = [c"Password: ", c"info", c"error"];
        let msgs: Vec<(c_int, &CStr)> = styles.iter().enumerate().map(|(i, s)| (*s, texts[i % 3])).collect();
        let (rc, answers, _) = converse_with(&msgs, password);
        (rc, answers)
    }

    /// `converse` with the texts given, and the message the conversation kept.
    fn converse_with(msgs: &[(c_int, &CStr)], password: &[u8]) -> (c_int, Vec<Option<Vec<u8>>>, Option<String>) {
        let styles: Vec<c_int> = msgs.iter().map(|(s, _)| *s).collect();
        let messages: Vec<PamMessage> = msgs.iter().map(|(s, t)| PamMessage { msg_style: *s, msg: t.as_ptr() }).collect();
        let mut pointers: Vec<*const PamMessage> = messages.iter().map(|m| m as *const PamMessage).collect();
        let mut data = ConvData { password, message: None };
        let mut resp: *mut PamResponse = std::ptr::null_mut();
        // SAFETY: arrays of `styles.len()` messages and pointers, a response slot and the data, all
        // alive for the call; the answers are freed below as PAM would.
        let rc = unsafe { conversation(styles.len() as c_int, pointers.as_mut_ptr(), &mut resp, (&mut data as *mut ConvData).cast()) };
        let mut answers = Vec::new();
        if !resp.is_null() {
            for i in 0..styles.len() {
                // SAFETY: `resp` holds `styles.len()` answers on success.
                let r = unsafe { (*resp.add(i)).resp };
                // SAFETY: a non-null answer is a NUL-terminated string from the conversation.
                answers.push((!r.is_null()).then(|| unsafe { CStr::from_ptr(r) }.to_bytes().to_vec()));
                // SAFETY: each answer was malloc'd by the conversation; free(NULL) is a no-op.
                unsafe { libc::free(r.cast()) };
            }
            // SAFETY: the array was calloc'd by the conversation.
            unsafe { libc::free(resp.cast()) };
        }
        (rc, answers, data.message)
    }

    #[test]
    fn the_conversation_keeps_the_last_system_message() {
        let msgs = [
            (PAM_TEXT_INFO, c"first"),
            (PAM_PROMPT_ECHO_OFF, c"Password: "),
            (PAM_ERROR_MSG, c"You are required to change your password immediately"),
        ];
        let (rc, answers, message) = converse_with(&msgs, b"plover");
        assert_eq!(rc, PAM_SUCCESS);
        assert_eq!(answers, [None, Some(b"plover".to_vec()), None]);
        assert_eq!(message.as_deref(), Some("You are required to change your password immediately"));
        let (_, _, message) = converse_with(&[(PAM_PROMPT_ECHO_OFF, c"Password: ")], b"plover");
        assert_eq!(message, None, "a prompt is not a message");
    }

    #[test]
    fn a_system_message_is_cleaned_capped_and_never_the_password() {
        assert_eq!(system_message(b"  Account\texpired\x1b[31m \xe2\x80\xae!  ", b"pw").as_deref(), Some("Account expired[31m !"));
        let long = "x".repeat(wire::MESSAGE_CHARS + 10);
        assert_eq!(system_message(long.as_bytes(), b"pw").map(|m| m.chars().count()), Some(wire::MESSAGE_CHARS));
        assert_eq!(system_message(b"bad password: plover-Xyzzy-42", b"plover-Xyzzy-42"), None, "never the password");
        assert_eq!(system_message("bad: plover\u{200b}-Xyzzy".as_bytes(), b"plover-Xyzzy"), None, "nor once cleaned");
        assert_eq!(system_message(b"bad: a\tb", b"a\tb"), None, "nor before cleaning");
        assert_eq!(system_message(b" \n\t ", b"pw"), None, "nothing to show");
        assert_eq!(system_message(b"\xff\xfeok", b"pw").as_deref(), Some("\u{fffd}\u{fffd}ok"), "not UTF-8: replaced, not dropped");
    }

    #[test]
    fn a_refused_account_is_never_ok() {
        const PAM_AUTH_ERR: c_int = 7;
        const PAM_ACCT_EXPIRED: c_int = 13;
        const PAM_NEW_AUTHTOK_REQD: c_int = 12;
        const PAM_PERM_DENIED: c_int = 6;
        assert_eq!(outcome(PAM_SUCCESS, PAM_SUCCESS, Some("hi".into())), Verdict::Ok);
        assert_eq!(outcome(PAM_AUTH_ERR, PAM_AUTH_ERR, Some("x".into())), Verdict::Fail, "a wrong password says nothing more");
        for acct in [PAM_ACCT_EXPIRED, PAM_NEW_AUTHTOK_REQD, PAM_PERM_DENIED] {
            assert_eq!(outcome(PAM_SUCCESS, acct, Some("expired".into())), Verdict::AccountRefused("expired".into()), "{acct}");
        }
        assert_eq!(outcome(PAM_SUCCESS, PAM_PERM_DENIED, None), Verdict::AccountRefused(String::new()));
    }

    #[test]
    fn only_the_hidden_prompt_gets_the_password() {
        assert_eq!(answer(PAM_PROMPT_ECHO_OFF), Answer::Password);
        assert_eq!(answer(PAM_TEXT_INFO), Answer::Nothing);
        assert_eq!(answer(PAM_ERROR_MSG), Answer::Nothing);
        assert_eq!(answer(PAM_PROMPT_ECHO_ON), Answer::Refuse, "a visible question never gets the password");
        assert_eq!(answer(99), Answer::Refuse);
    }

    #[test]
    fn the_conversation_answers_the_password_prompt_and_ignores_messages() {
        let (rc, answers) = converse(&[PAM_PROMPT_ECHO_OFF, PAM_TEXT_INFO], b"plover");
        assert_eq!(rc, PAM_SUCCESS);
        assert_eq!(answers, [Some(b"plover".to_vec()), None]);
    }

    #[test]
    fn the_conversation_fails_closed() {
        assert_eq!(converse(&[PAM_PROMPT_ECHO_ON], b"plover"), (PAM_CONV_ERR, Vec::new()));
        assert_eq!(converse(&[PAM_PROMPT_ECHO_OFF, PAM_PROMPT_ECHO_ON], b"plover"), (PAM_CONV_ERR, Vec::new()), "nothing half-answered");
        assert_eq!(converse(&[], b"plover").0, PAM_CONV_ERR);
    }

    #[test]
    fn the_current_user_has_a_name() {
        let name = user_name().expect("getpwuid_r(getuid())");
        assert!(!name.as_bytes().is_empty());
    }
}
