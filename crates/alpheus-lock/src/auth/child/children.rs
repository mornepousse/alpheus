//! The authentication children (docs/features/lock.md, "How it is built"). Two are forked at start, before any thread or Wayland
//! connection exists: the one in use and a spare (a fork once the parent has
//! threads may only run async-signal-safe code before exec, which PAM is not). Each one:
//! - first of all keeps no descriptor of the parent's but stdio and its own socket (the lock
//!   file's above all: a child that outlived its parent would keep the flock, and the next
//!   alpheus-lock would exit 0 without locking);
//! - dies with the parent (`PR_SET_PDEATHSIG`, and EOF on its socket);
//! - is hardened like the parent;
//! - runs `serve` over its socketpair and nothing else.
//!
//! A child that dies (a PAM module crashing) gives way to the spare once; with none left, the
//! field says "Authentication unavailable" and the session stays locked.

use super::{Link, fork_child, reap_now};
use crate::Hardening;
use crate::auth::authenticator::Authenticator;
use crate::auth::expiry::Expiry;
use crate::auth::reap::Reap;
use std::collections::VecDeque;
use std::io;
use std::time::{Duration, Instant};

/// The child in use and its spare.
pub const CHILDREN: usize = 2;

/// A check with no answer by then is a hung child (Mae, 2026-10-09): it is killed, the spare
/// takes over. Never an unlock.
pub const CHECK_DEADLINE: Duration = Duration::from_secs(30);

/// The children, the one in use first.
pub struct Children {
    links: VecDeque<Link>,
    /// The deadline of the check in flight, if one is.
    due: Option<Instant>,
    /// How long a check may take: CHECK_DEADLINE, always, outside tests and the fake binary.
    limit: Duration,
    /// Killed children not reaped yet, retried without waiting (at most the children ever forked).
    unreaped: Vec<libc::pid_t>,
    reap: Reap,
}

impl Children {
    /// Forks `count` children (start-up only); a failed fork is a line, and fewer children.
    pub fn fork<A: Authenticator, F: Fn() -> Option<A>>(make: &F, hardening: &Hardening, count: usize) -> (Children, Vec<String>) {
        let mut links = VecDeque::new();
        let mut warnings = Vec::new();
        for _ in 0..count {
            match fork_child(make, hardening) {
                Ok(link) => links.push_back(link),
                Err(e) => warnings.push(format!("authentication child: fork failed: {e}")),
            }
        }
        (Children { links, due: None, limit: CHECK_DEADLINE, unreaped: Vec::new(), reap: reap_now }, warnings)
    }

    /// A shorter deadline, so a headless test of the hung check takes seconds. Only in unit tests
    /// and behind `fake-auth` (a guardrail pins both); the production locker has CHECK_DEADLINE.
    #[cfg(any(test, feature = "fake-auth"))]
    pub fn with_deadline(mut self, limit: Duration) -> Children {
        self.limit = limit;
        self
    }

    /// Retries, without waiting, the children killed but not reaped yet.
    pub fn reap_pending(&mut self) {
        let reap = self.reap;
        self.unreaped.retain(|pid| !reap(*pid));
    }

    /// Killed children still owed a reap.
    pub fn unreaped(&self) -> &[libc::pid_t] {
        &self.unreaped
    }

    pub fn current(&self) -> Option<&Link> {
        self.links.front()
    }

    /// Sends an attempt to the child in use and starts its deadline.
    pub fn submit(&mut self, password: &[u8], now: Instant) -> io::Result<()> {
        self.reap_pending();
        let link = self.links.front().ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "no authentication child"))?;
        link.send(password)?;
        // A huge limit (the fake's variable) must not overflow the clock: fall back to the default.
        self.due = now.checked_add(self.limit).or_else(|| now.checked_add(CHECK_DEADLINE));
        Ok(())
    }

    /// The child in use answered: no deadline any more.
    pub fn answered(&mut self) {
        self.reap_pending();
        self.due = None;
    }

    /// When the check in flight is due (the event loop's timer).
    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }

    /// At or past the deadline, kills and reaps the child in use (SIGKILL: a hung PAM module
    /// reads no EOF) and gives way to the spare. Never an unlock.
    pub fn expire(&mut self, now: Instant) -> Expiry {
        match self.due {
            Some(due) if due <= now => {
                if self.lost() {
                    Expiry::SpareTookOver
                } else {
                    Expiry::NoChildLeft
                }
            }
            _ => Expiry::Pending,
        }
    }

    /// The child in use died (EOF on its socket) or hung past its deadline: killed if it still
    /// runs, reaped without waiting (a pid not reaped yet is retried later), and its attempt with it; true if a spare took over.
    pub fn lost(&mut self) -> bool {
        if let Some(link) = self.links.pop_front() {
            let reap = self.reap;
            self.unreaped.extend(link.end(reap));
        }
        self.reap_pending();
        self.due = None;
        !self.links.is_empty()
    }

    pub fn len(&self) -> usize {
        self.links.len()
    }

    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    /// "2 (pids 101, 102)": for the log (the tests read the pids there).
    pub fn describe(&self) -> String {
        let pids: Vec<String> = self.links.iter().map(|l| l.pid.to_string()).collect();
        format!("{} (pids {})", pids.len(), pids.join(", "))
    }
}

impl Drop for Children {
    fn drop(&mut self) {
        // One last non-blocking try; the process is ending, init reaps what is left.
        self.reap_pending();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SOCKET_FD, only_the_socket, stdio_open};
    use super::*;
    use crate::auth::authenticator::serve;
    use crate::auth::decoder;
    use crate::auth::wire::{self, FAIL, OK, Verdict};
    use crate::fake::{FAKE_EXPIRED, FAKE_EXPIRED_MESSAGE, FAKE_HANG};
    use crate::fake::{FAKE_PASSWORD, Fake};
    use crate::process::instance::{self, Instance};
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    fn read_answer(link: &Link) -> Option<Verdict> {
        let mut r = link.reader().ok()?;
        r.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let mut d = decoder::Decoder::new();
        loop {
            let mut b = [0u8; 1];
            r.read_exact(&mut b).ok()?;
            if let Some(v) = d.push(b[0]) {
                return Some(v);
            }
        }
    }

    /// True once `pid` is no child of ours to wait for: reaped already.
    fn reaped(pid: libc::pid_t) -> bool {
        let mut status = 0;
        // SAFETY: waitpid(2) without blocking, on a pid this test forked.
        unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) == -1 }
    }

    /// Retries the pending reaps (never waiting) until `pid` is settled, then checks it is reaped.
    fn settled(children: &mut Children, pid: libc::pid_t) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(3) {
            children.reap_pending();
            if !children.unreaped().contains(&pid) {
                return reaped(pid);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn ended(pid: libc::pid_t) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(3) {
            let mut status = 0;
            // SAFETY: waitpid(2) on a child this test forked, without blocking.
            if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } == pid {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Whether `pid` still runs (not gone, not a zombie): for a process this test does not parent.
    fn running(pid: libc::pid_t) -> bool {
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { return false };
        let state = stat.rsplit_once(')').and_then(|(_, rest)| rest.trim_start().chars().next());
        !matches!(state, None | Some('Z' | 'X'))
    }

    #[test]
    fn serve_answers_each_attempt_and_stops_at_the_parents_end() {
        let (mut parent, mut child) = UnixStream::pair().unwrap();
        parent.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let t = std::thread::spawn(move || serve(&mut child, &mut Fake));
        for (attempt, want) in [(&b"wrong"[..], FAIL), (FAKE_PASSWORD.as_bytes(), OK)] {
            wire::send(&mut parent, attempt).unwrap();
            let mut b = [9u8; 1];
            parent.read_exact(&mut b).unwrap();
            assert_eq!(b[0], want);
        }
        drop(parent);
        t.join().unwrap();
    }

    #[test]
    fn serve_carries_an_account_refusal() {
        let (mut parent, mut child) = UnixStream::pair().unwrap();
        parent.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let t = std::thread::spawn(move || serve(&mut child, &mut Fake));
        wire::send(&mut parent, FAKE_EXPIRED.as_bytes()).unwrap();
        let mut d = decoder::Decoder::new();
        let got = loop {
            let mut b = [0u8; 1];
            parent.read_exact(&mut b).unwrap();
            if let Some(v) = d.push(b[0]) {
                break v;
            }
        };
        assert_eq!(got, Verdict::AccountRefused(FAKE_EXPIRED_MESSAGE.into()));
        drop(parent);
        t.join().unwrap();
    }

    #[test]
    fn serve_stops_on_a_malformed_attempt() {
        let (mut parent, mut child) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || serve(&mut child, &mut Fake));
        parent.write_all(&u16::MAX.to_le_bytes()).unwrap();
        t.join().unwrap();
        let mut b = [0u8; 1];
        assert_eq!(parent.read(&mut b).unwrap(), 0, "the child closed: EOF");
    }

    #[test]
    fn a_forked_child_checks_and_keeps_only_its_socket() {
        let _unrelated = std::fs::File::open("/proc/self/status").unwrap(); // an fd the child must not keep
        let link = fork_child(&|| Some(Fake), &Hardening::KeepDumpable).unwrap();
        link.send(b"wrong").unwrap();
        assert_eq!(read_answer(&link), Some(Verdict::Fail));
        link.send(FAKE_PASSWORD.as_bytes()).unwrap();
        assert_eq!(read_answer(&link), Some(Verdict::Ok));
        let fds: Vec<i32> = std::fs::read_dir(format!("/proc/{}/fd", link.pid()))
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .collect();
        assert!(fds.contains(&3), "its socket is fd 3: {fds:?}");
        assert!(fds.iter().all(|fd| *fd <= 3), "nothing of the parent's but stdio and its socket: {fds:?}");
    }

    /// The lock file's descriptor never lives on in a child: a child that outlived its parent (a
    /// hung PAM module) would keep the flock, and the next alpheus-lock would exit 0 without
    /// locking.
    #[test]
    fn a_child_never_holds_the_lock_file() {
        let runtime = std::env::temp_dir().join(format!("alpheus-lock-auth-{}-lockfd", std::process::id()));
        let _ = std::fs::remove_dir_all(&runtime);
        let p = instance::path(&runtime);
        let Instance::Mine(file) = instance::claim(&p) else { panic!("not claimed") };
        // A second number on the same lock, far above the socket's: in the locker the lock file is
        // usually fd 3, which the socket replaces; this one only the closing of the rest removes.
        // SAFETY: fcntl(2) F_DUPFD_CLOEXEC on a descriptor `file` owns; the copy is closed below.
        let high = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 200) };
        assert!(high >= 200, "dup failed");
        let lock_fd = file.as_raw_fd();
        let link = fork_child(&|| Some(Fake), &Hardening::KeepDumpable).unwrap();
        link.send(FAKE_PASSWORD.as_bytes()).unwrap();
        assert_eq!(read_answer(&link), Some(Verdict::Ok), "the child is past its start");
        for e in std::fs::read_dir(format!("/proc/{}/fd", link.pid())).unwrap().flatten() {
            let target = std::fs::read_link(e.path()).unwrap_or_default();
            assert_ne!(target, p, "the child holds the lock file as fd {:?} (the parent's {lock_fd}, {high})", e.file_name());
        }
        drop(file);
        // SAFETY: close(2) of the copy made above, owned by nothing else.
        unsafe { libc::close(high) };
        // Other tests of this binary fork too; one may briefly share the description.
        let mut again = instance::claim(&p);
        for _ in 0..100 {
            if matches!(again, Instance::Mine(_)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            again = instance::claim(&p);
        }
        assert!(matches!(again, Instance::Mine(_)), "the living child keeps the flock");
        drop(link);
        let _ = std::fs::remove_dir_all(&runtime);
    }

    /// A child dies with its parent even when it is stuck in a check and never reads the EOF
    /// (PR_SET_PDEATHSIG). The parent here is a forked go-between, so the test process lives on.
    #[test]
    fn a_child_dies_with_its_parent() {
        let mut fds = [0i32; 2];
        // SAFETY: pipe(2) into an array of two ints.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: fork(2); the go-between forks the child, writes its pid and leaves through
        // _exit, never returning into the harness.
        let middle = unsafe { libc::fork() };
        assert!(middle >= 0);
        if middle == 0 {
            let code = match fork_child(&|| Some(Fake), &Hardening::KeepDumpable) {
                Ok(link) => {
                    let _ = link.send(FAKE_HANG.as_bytes());
                    let pid = link.pid().to_ne_bytes();
                    // SAFETY: write(2) of 4 bytes to the pipe's write end.
                    unsafe { libc::write(fds[1], pid.as_ptr().cast(), pid.len()) };
                    std::thread::sleep(Duration::from_millis(300)); // the child is in `check`
                    std::mem::forget(link); // its socket stays open: only the death signal ends the child
                    0
                }
                Err(_) => 1,
            };
            // SAFETY: _exit(2), no unwinding into the harness.
            unsafe { libc::_exit(code) };
        }
        // SAFETY: close(2) of our copy of the write end.
        unsafe { libc::close(fds[1]) };
        let mut pid = [0u8; 4];
        // SAFETY: read(2) of 4 bytes into `pid`.
        let n = unsafe { libc::read(fds[0], pid.as_mut_ptr().cast(), pid.len()) };
        // SAFETY: close(2) of the read end.
        unsafe { libc::close(fds[0]) };
        assert!(ended(middle), "the go-between did not exit");
        assert_eq!(n, 4, "no pid from the go-between");
        let child = libc::pid_t::from_ne_bytes(pid);
        let t = Instant::now();
        while running(child) && t.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let alive = running(child);
        if alive {
            // SAFETY: kill(2) towards the child this test's go-between forked.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        assert!(!alive, "the child outlived its parent");
    }

    #[test]
    fn a_child_ends_with_its_link() {
        let link = fork_child(&|| Some(Fake), &Hardening::KeepDumpable).unwrap();
        let pid = link.pid();
        drop(link);
        assert!(ended(pid), "the child outlived its link");
    }

    #[test]
    fn a_child_that_cannot_start_closes_at_once() {
        let link = fork_child(&|| None::<Fake>, &Hardening::KeepDumpable).unwrap();
        assert_eq!(read_answer(&link), None, "EOF: the parent will say unavailable");
    }

    #[test]
    fn the_spare_takes_over_once() {
        let (mut children, warnings) = Children::fork(&|| Some(Fake), &Hardening::KeepDumpable, CHILDREN);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(children.len(), 2);
        assert!(children.describe().starts_with("2 (pids "), "{}", children.describe());
        let first = children.current().unwrap().pid();
        // SAFETY: kill(2) towards a child this test forked.
        unsafe { libc::kill(first, libc::SIGKILL) };
        assert!(children.lost(), "a spare was there");
        assert!(settled(&mut children, first), "the lost child is reaped, not left a zombie");
        let spare = children.current().unwrap();
        assert_ne!(spare.pid(), first);
        spare.send(FAKE_PASSWORD.as_bytes()).unwrap();
        assert_eq!(read_answer(spare), Some(Verdict::Ok));
        assert!(!children.lost(), "no second spare");
        assert!(children.current().is_none() && children.is_empty());
    }

    /// Mae, 2026-10-09: a check with no answer within CHECK_DEADLINE kills that child; the spare
    /// takes over, and with none left the field says unavailable. Never an unlock.
    #[test]
    fn a_check_that_hangs_is_killed_at_its_deadline() {
        let (mut children, _) = Children::fork(&|| Some(Fake), &Hardening::KeepDumpable, CHILDREN);
        assert_eq!(children.deadline(), None, "nothing in flight");
        let now = Instant::now();
        children.submit(FAKE_HANG.as_bytes(), now).unwrap();
        assert_eq!(children.deadline(), Some(now + CHECK_DEADLINE));
        let first = children.current().unwrap().pid();
        assert_eq!(children.expire(now + CHECK_DEADLINE - Duration::from_millis(1)), Expiry::Pending);
        assert_eq!(children.current().unwrap().pid(), first, "not before the deadline");
        assert_eq!(children.expire(now + CHECK_DEADLINE), Expiry::SpareTookOver);
        assert!(settled(&mut children, first), "killed and reaped");
        assert_eq!(children.deadline(), None, "the attempt went with the child");
        assert_eq!(children.len(), 1);
        children.submit(FAKE_PASSWORD.as_bytes(), now).unwrap();
        assert_eq!(read_answer(children.current().unwrap()), Some(Verdict::Ok), "the spare answers");
        children.answered();
        assert_eq!(children.deadline(), None);
        assert_eq!(children.expire(now + CHECK_DEADLINE * 2), Expiry::Pending, "an answered check has no deadline");
        children.submit(FAKE_HANG.as_bytes(), now).unwrap();
        let spare = children.current().unwrap().pid();
        assert_eq!(children.expire(now + CHECK_DEADLINE), Expiry::NoChildLeft);
        assert!(settled(&mut children, spare) && children.is_empty() && children.deadline().is_none());
        assert!(children.submit(b"x", now).is_err(), "no child: nothing sent");
    }

    /// The production deadline is Mae's 30 s; `with_deadline` (test builds only) is the one way to
    /// change it.
    #[test]
    fn the_deadline_is_thirty_seconds_unless_a_test_shortens_it() {
        assert_eq!(CHECK_DEADLINE, Duration::from_secs(30));
        let (children, _) = Children::fork(&|| Some(Fake), &Hardening::KeepDumpable, 0);
        assert_eq!(children.limit, CHECK_DEADLINE);
        let mut short = children.with_deadline(Duration::from_millis(250));
        let now = Instant::now();
        let _ = short.submit(b"x", now); // no child: nothing sent, no deadline
        assert_eq!(short.deadline(), None);
        let (kids, _) = Children::fork(&|| Some(Fake), &Hardening::KeepDumpable, 1);
        let mut kids = kids.with_deadline(Duration::from_millis(250));
        kids.submit(FAKE_HANG.as_bytes(), now).unwrap();
        assert_eq!(kids.deadline(), Some(now + Duration::from_millis(250)));
        assert_eq!(kids.expire(now + Duration::from_millis(250)), Expiry::NoChildLeft);
    }

    #[test]
    fn an_absurd_deadline_falls_back_to_the_default() {
        let (kids, _) = Children::fork(&|| Some(Fake), &Hardening::KeepDumpable, 1);
        let mut kids = kids.with_deadline(Duration::MAX);
        let now = Instant::now();
        kids.submit(FAKE_HANG.as_bytes(), now).unwrap();
        assert_eq!(kids.deadline(), Some(now + CHECK_DEADLINE));
    }

    fn lingering(_: libc::pid_t) -> bool {
        false
    }

    /// A killed child that cannot be reaped at once (uninterruptible sleep) never blocks the loop:
    /// `expire` returns, the pid is kept, and reaped later by a non-blocking retry.
    #[test]
    fn a_child_that_lingers_after_sigkill_is_not_waited_for() {
        let (mut children, _) = Children::fork(&|| Some(Fake), &Hardening::KeepDumpable, CHILDREN);
        children.reap = lingering;
        let now = Instant::now();
        children.submit(FAKE_HANG.as_bytes(), now).unwrap();
        let first = children.current().unwrap().pid();
        assert_eq!(children.expire(now + CHECK_DEADLINE), Expiry::SpareTookOver, "returned although the pid cannot be reaped");
        assert_eq!(children.unreaped(), [first], "kept for a later retry");
        children.reap_pending();
        assert_eq!(children.unreaped(), [first], "still lingering: still kept");
        children.reap = reap_now;
        assert!(settled(&mut children, first), "reaped once the retry can");
        assert!(children.unreaped().is_empty());
    }

    /// The parent opened /dev/null on any closed stdio slot, so the lock file is never 0–2; the
    /// child checks again: with stdio closed its socket may be there.
    #[test]
    fn a_child_socket_on_a_stdio_slot_moves_and_stdio_is_reopened() {
        // SAFETY: fork(2); the child makes only syscalls and leaves through _exit.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            let mut fds = [0i32; 2];
            // SAFETY: close(2) of stdin, then socketpair(2) into an array of two ints: the first
            // end takes the lowest free number, 0.
            let made = unsafe {
                libc::close(0);
                libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr())
            };
            let placed = made == 0 && fds[0] == 0 && only_the_socket(fds[0]) && stdio_open();
            // SAFETY: an all-zero `libc::stat` is a valid value, overwritten by the calls below.
            let (mut st, mut null): (libc::stat, libc::stat) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
            // SAFETY: fstat(2) and stat(2) into zeroed structs; a NUL-terminated path.
            let ok = unsafe {
                libc::fstat(0, &mut st) == 0
                    && libc::stat(c"/dev/null".as_ptr(), &mut null) == 0
                    && st.st_rdev == null.st_rdev
                    && libc::fstat(SOCKET_FD, &mut st) == 0
                    && st.st_mode & libc::S_IFMT == libc::S_IFSOCK
                    && libc::fcntl(SOCKET_FD + 1, libc::F_GETFD) == -1
            };
            // SAFETY: _exit(2), no unwinding into the harness.
            unsafe { libc::_exit(if placed && ok { 0 } else { 1 }) };
        }
        let mut status = 0;
        // SAFETY: waitpid(2) on the child just forked.
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        assert!(libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0, "status {status}");
    }

    #[test]
    fn stdio_open_fills_a_closed_slot_with_dev_null() {
        // SAFETY: fork(2); the child makes only syscalls and leaves through _exit.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            // SAFETY: close(2) of stdout and stderr in this child only, then fcntl(2) reads.
            let ok = unsafe {
                libc::close(1);
                libc::close(2);
                stdio_open() && libc::fcntl(1, libc::F_GETFD) >= 0 && libc::fcntl(2, libc::F_GETFD) >= 0
            };
            // SAFETY: _exit(2), no unwinding into the harness.
            unsafe { libc::_exit(if ok { 0 } else { 1 }) };
        }
        let mut status = 0;
        // SAFETY: waitpid(2) on the child just forked.
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        assert!(libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0, "status {status}");
    }
}
