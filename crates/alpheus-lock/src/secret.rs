//! The password's only home: a fixed 1 KiB buffer, locked in RAM (`mlock`: never written
//! to swap), wiped with volatile writes after each attempt and on drop, in the parent and in each
//! authentication child. It cannot be printed or copied, and `bytes()` is the only way to read it.
//!
//! A key that would not fit is refused whole (no half-written character); the field then refuses
//! the attempt (`field.rs`), so a password longer than the buffer is never sent cut short.

use crate::log;
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering, compiler_fence};

/// Bytes a password may take; the wire refuses anything longer (`wire::header`).
pub const CAPACITY: usize = 1024;

/// Set once this process has said its buffer is not locked in memory.
static REPORTED: AtomicBool = AtomicBool::new(false);

/// The buffer on a page of its own: `munlock` works on whole pages and is not counted, so a
/// Secret that shared its page with another would unlock the other's bytes when dropped.
#[repr(C, align(4096))]
struct Page([u8; CAPACITY]);

pub struct Secret {
    buf: Box<Page>,
    len: usize,
    locked: bool,
}

impl Secret {
    /// A fresh, empty buffer, locked in RAM when the kernel allows it. A refusal (RLIMIT_MEMLOCK)
    /// never stops the lock: it is logged once per process and the buffer works unlocked.
    pub fn new() -> Secret {
        let buf = Box::new(Page([0u8; CAPACITY]));
        // SAFETY: mlock(2) over the CAPACITY bytes `buf` owns, allocated until `Drop` unlocks them.
        let locked = unsafe { libc::mlock(buf.0.as_ptr().cast(), CAPACITY) } == 0;
        if !locked && first_refusal(&REPORTED) {
            log::write("the password buffer is not locked in memory");
        }
        Secret { buf, len: 0, locked }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn bytes(&self) -> &[u8] {
        self.buf.0.get(..self.len).unwrap_or(&[])
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Characters typed (UTF-8 code points, counted by their lead bytes): the field's dots.
    pub fn chars(&self) -> usize {
        self.bytes().iter().filter(|b| **b & 0xC0 != 0x80).count()
    }

    /// Appends `c` whole; false, and nothing written, when it would not fit.
    pub fn push(&mut self, c: char) -> bool {
        let mut tmp = [0u8; 4];
        let n = c.encode_utf8(&mut tmp).len();
        let end = self.len + n;
        let fits = match (self.buf.0.get_mut(self.len..end), tmp.get(..n)) {
            (Some(dst), Some(src)) => {
                dst.copy_from_slice(src);
                self.len = end;
                true
            }
            _ => false,
        };
        wipe_bytes(&mut tmp);
        fits
    }

    /// Removes the last character (all its bytes) and wipes them; false when empty.
    pub fn pop(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        let mut start = self.len - 1;
        while start > 0 && self.buf.0.get(start).is_some_and(|b| b & 0xC0 == 0x80) {
            start -= 1;
        }
        if let Some(tail) = self.buf.0.get_mut(start..self.len) {
            wipe_bytes(tail);
        }
        self.len = start;
        true
    }

    /// Zeroes the whole buffer, not only the typed part.
    pub fn wipe(&mut self) {
        wipe_bytes(&mut self.buf.0[..]);
        self.len = 0;
    }

    /// Reads exactly `len` bytes from `r` (the child's side of the wire). Longer than CAPACITY is
    /// refused before reading; a short read leaves the buffer wiped.
    pub fn read_from(&mut self, r: &mut impl Read, len: usize) -> io::Result<()> {
        self.wipe();
        let Some(dst) = self.buf.0.get_mut(..len) else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a password longer than the buffer"));
        };
        if let Err(e) = r.read_exact(dst) {
            self.wipe();
            return Err(e);
        }
        self.len = len;
        Ok(())
    }
}

impl Default for Secret {
    fn default() -> Self {
        Secret::new()
    }
}

impl Secret {
    /// Drop's body, apart so a test can see its effect: every byte zeroed, then the page unlocked.
    fn scrub(&mut self) {
        self.wipe();
        if self.locked {
            // SAFETY: the range `new` locked, still owned by `buf` (freed after this).
            unsafe { libc::munlock(self.buf.0.as_ptr().cast(), CAPACITY) };
            self.locked = false;
        }
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.scrub();
    }
}

/// True the first time only: a refused `mlock` is logged once per process, not once per buffer.
fn first_refusal(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::Relaxed)
}

/// Zeroes `bytes` with volatile writes, which the compiler cannot remove as dead stores; the fence
/// keeps later code (a free, a reuse) from being moved before them.
pub fn wipe_bytes(bytes: &mut [u8]) {
    for b in bytes.iter_mut() {
        // SAFETY: `b` is a valid, aligned, exclusive reference to one byte.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(s: &Secret) -> &[u8; CAPACITY] {
        &s.buf.0
    }

    fn typed(s: &str) -> Secret {
        let mut x = Secret::new();
        for c in s.chars() {
            assert!(x.push(c));
        }
        x
    }

    #[test]
    fn characters_are_counted_not_bytes() {
        let s = typed("é€a");
        assert_eq!((s.len(), s.chars()), (6, 3));
        assert_eq!(s.bytes(), "é€a".as_bytes());
    }

    #[test]
    fn backspace_removes_one_character_and_wipes_its_bytes() {
        let mut s = typed("é€a");
        assert!(s.pop());
        assert_eq!(s.bytes(), "é€".as_bytes());
        assert!(s.pop());
        assert_eq!(s.bytes(), "é".as_bytes());
        assert!(raw(&s)[2..6].iter().all(|b| *b == 0), "the euro sign's three bytes are wiped");
        assert!(s.pop());
        assert!(!s.pop(), "empty: nothing to remove");
        assert!(raw(&s).iter().all(|b| *b == 0));
    }

    /// A four-byte character (outside the BMP) goes in and out whole.
    #[test]
    fn a_four_byte_character_is_never_split() {
        let mut s = typed("a🔒");
        assert_eq!((s.len(), s.chars()), (5, 2));
        assert!(s.pop());
        assert_eq!(s.bytes(), b"a");
        assert!(raw(&s)[1..5].iter().all(|b| *b == 0));
        let mut t = Secret::new();
        for _ in 0..CAPACITY - 3 {
            assert!(t.push('x'));
        }
        assert!(!t.push('🔒'), "four bytes do not fit in three");
        assert_eq!(t.len(), CAPACITY - 3);
        assert!(raw(&t)[CAPACITY - 3..].iter().all(|b| *b == 0), "nothing of it was written");
        assert!(t.push('€'), "three bytes still fit");
        assert_eq!(t.len(), CAPACITY);
    }

    #[test]
    fn the_buffer_never_grows_past_its_capacity() {
        let mut s = Secret::new();
        for _ in 0..CAPACITY {
            assert!(s.push('x'));
        }
        assert!(!s.push('x'), "full");
        assert_eq!(s.len(), CAPACITY);
        let mut t = Secret::new();
        for _ in 0..CAPACITY - 2 {
            t.push('x');
        }
        assert!(!t.push('€'), "three bytes do not fit in two");
        assert_eq!(t.len(), CAPACITY - 2, "and nothing was half-written");
    }

    #[test]
    fn wipe_zeroes_every_byte() {
        let mut s = typed("hunter2");
        s.wipe();
        assert!(s.is_empty());
        assert!(raw(&s).iter().all(|b| *b == 0));
    }

    #[test]
    fn wipe_bytes_zeroes_any_slice() {
        let mut b = *b"plover-Xyzzy-42";
        wipe_bytes(&mut b);
        assert_eq!(b, [0u8; 15]);
    }

    #[test]
    fn read_from_takes_exactly_the_length_and_refuses_more_than_capacity() {
        let mut s = typed("old");
        let mut r: &[u8] = b"abcdef";
        s.read_from(&mut r, 4).unwrap();
        assert_eq!(s.bytes(), b"abcd");
        // Not a plain slice: `&[u8]`'s own read_exact copies nothing on a short read, a stream does.
        let mut short = (&b"ab"[..]).chain(io::empty());
        assert!(s.read_from(&mut short, 4).is_err(), "the peer ended early");
        assert!(s.is_empty() && raw(&s).iter().all(|b| *b == 0), "a failed read leaves nothing behind");
        let mut long: &[u8] = &[b'x'; CAPACITY + 1];
        assert!(s.read_from(&mut long, CAPACITY + 1).is_err());
        assert!(s.is_empty());
        let mut full: &[u8] = &[b'y'; CAPACITY];
        s.read_from(&mut full, CAPACITY).unwrap();
        assert_eq!(s.len(), CAPACITY, "exactly the capacity is accepted");
    }

    /// mlock may be refused (a tiny RLIMIT_MEMLOCK in a sandbox): then the Secret says so, and when
    /// it says it is locked, the kernel agrees.
    #[test]
    fn a_locked_buffer_shows_in_the_process_locked_memory() {
        let s = Secret::new();
        if s.is_locked() {
            let status = std::fs::read_to_string("/proc/self/status").unwrap();
            let kb: u64 =
                status.lines().find_map(|l| l.strip_prefix("VmLck:")).and_then(|v| v.split_whitespace().next()).unwrap().parse().unwrap();
            assert!(kb >= 4, "VmLck {kb} kB");
        }
    }

    /// A refused mlock never stops the lock: it is said once per process, then the buffer works
    /// unlocked.
    #[test]
    fn a_refused_mlock_is_reported_once() {
        let flag = AtomicBool::new(false);
        assert!(first_refusal(&flag));
        assert!(!first_refusal(&flag));
        assert!(!first_refusal(&flag));
    }

    /// The layout assumes 4 KiB pages (`align(4096)`): a larger page would span several buffers.
    #[test]
    fn the_layout_assumes_4_kib_pages() {
        // SAFETY: sysconf(3) has no preconditions.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        assert_eq!(page, 4096, "Secret's layout assumes 4 KiB pages; this system has {page}");
    }

    /// Each Secret owns a whole page: its munlock never unlocks another's bytes.
    #[test]
    fn a_secret_owns_its_page() {
        let (a, b) = (Secret::new(), Secret::new());
        for s in [&a, &b] {
            assert_eq!(raw(s).as_ptr() as usize % 4096, 0, "page-aligned");
        }
        assert_eq!(std::mem::size_of::<Page>(), 4096);
    }

    /// What Drop runs: every byte zeroed, the page unlocked.
    #[test]
    fn scrub_zeroes_every_byte_and_unlocks() {
        let mut s = typed("plover-Xyzzy-42");
        s.scrub();
        assert!(raw(&s).iter().all(|b| *b == 0));
        assert!(s.is_empty() && !s.is_locked());
    }

    const REFUSED_CHILD: &str = "ALPHEUS_LOCK_TEST_MLOCK_REFUSED";

    /// The refusal path for real: this test binary again, with RLIMIT_MEMLOCK 0, running only
    /// `refused_mlock_child`. mlock fails there; the Secret still works and says so once. Skipped
    /// as root, whose mlock ignores the limit (CAP_IPC_LOCK).
    #[test]
    fn a_refused_mlock_never_stops_the_buffer() {
        use std::os::unix::process::CommandExt;
        // SAFETY: geteuid(2) cannot fail.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "secret::tests::refused_mlock_child", "--ignored", "--nocapture", "--test-threads=1"]);
        cmd.env(REFUSED_CHILD, "1");
        // SAFETY: setrlimit(2) only, async-signal-safe, in the child between fork and exec.
        unsafe {
            cmd.pre_exec(|| {
                let zero = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                if libc::setrlimit(libc::RLIMIT_MEMLOCK, &zero) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
            });
        }
        let out = cmd.output().unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{stdout}\n{stderr}");
        assert!(stdout.contains("1 passed"), "the child test ran: {stdout}");
        assert_eq!(stderr.matches("alpheus-lock: the password buffer is not locked in memory").count(), 1, "{stderr}");
    }

    /// Run only by `a_refused_mlock_never_stops_the_buffer` (ignored otherwise, and a no-op
    /// without its variable).
    #[test]
    #[ignore]
    fn refused_mlock_child() {
        if std::env::var_os(REFUSED_CHILD).is_none() {
            return;
        }
        let mut a = Secret::new();
        let b = Secret::new();
        assert!(!a.is_locked() && !b.is_locked(), "RLIMIT_MEMLOCK 0 refuses mlock");
        for c in "plover-Xyzzy-42".chars() {
            assert!(a.push(c));
        }
        assert_eq!(a.bytes(), b"plover-Xyzzy-42");
        a.wipe();
        assert!(raw(&a).iter().all(|b| *b == 0));
    }
}
