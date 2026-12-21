//! The password buffer's tests: what it holds, what it wipes, the page it owns and the lock on it.

use super::*;
use std::io;
use std::io::Read;

type S = Secret<64>;

fn raw<const N: usize>(s: &Secret<N>) -> &[u8; N] {
    &s.buf.0
}

fn typed(text: &str) -> S {
    let mut s = S::new();
    for c in text.chars() {
        assert!(s.push(c));
    }
    s
}

fn fill(s: &mut S, c: char, times: usize) {
    for _ in 0..times {
        assert!(s.push(c));
    }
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
    let mut t = S::new();
    fill(&mut t, 'x', 64 - 3);
    assert!(!t.push('🔒'), "four bytes do not fit in three");
    assert_eq!(t.len(), 64 - 3);
    assert!(raw(&t)[64 - 3..].iter().all(|b| *b == 0), "nothing of it was written");
    assert!(t.push('€'), "three bytes still fit");
    assert_eq!(t.len(), 64);
}

#[test]
fn the_buffer_never_grows_past_its_capacity() {
    let mut s = S::new();
    fill(&mut s, 'x', 64);
    assert!(!s.push('x'), "full");
    assert_eq!(s.len(), 64);
    let mut t = S::new();
    fill(&mut t, 'x', 64 - 2);
    assert!(!t.push('€'), "three bytes do not fit in two");
    assert_eq!(t.len(), 64 - 2, "and nothing was half-written");
}

#[test]
fn wipe_zeroes_every_byte() {
    let mut s = typed("hunter2");
    s.wipe();
    assert!(s.is_empty());
    assert!(raw(&s).iter().all(|b| *b == 0));
    s.push('x');
    s.buf.0[63] = 0xAA;
    s.wipe();
    assert!(raw(&s).iter().all(|b| *b == 0), "the tail too: a wipe never trusts the length");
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
    let mut long: &[u8] = &[b'x'; 65];
    assert!(s.read_from(&mut long, 65).is_err());
    assert!(s.is_empty());
    let mut full: &[u8] = &[b'y'; 64];
    s.read_from(&mut full, 64).unwrap();
    assert_eq!(s.len(), 64, "exactly the capacity is accepted");
}

/// The layout assumes 4 KiB pages (`align(4096)`, the kB counts below): on a kernel with larger
/// pages `munlock` would span more than one buffer.
#[test]
fn the_layout_assumes_4_kib_pages() {
    // SAFETY: sysconf(3) has no preconditions.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    assert_eq!(page, 4096, "Secret's layout assumes 4 KiB pages; this system has {page}");
}

/// Each Secret owns a whole page, whatever its capacity: its munlock never unlocks another's bytes.
#[test]
fn a_secret_owns_a_page_of_its_own() {
    assert_eq!(size_of::<Page<510>>(), 4096);
    assert_eq!(align_of::<Page<510>>(), 4096);
    assert_eq!(size_of::<Page<1024>>(), 4096);
    assert_eq!(size_of::<Page<4096>>(), 4096);
    let all: Vec<_> = (0..8).map(|_| S::new()).collect();
    let mut pages: Vec<_> = all.iter().map(|s| s.buf.0.as_ptr() as usize).collect();
    assert!(pages.iter().all(|a| a % 4096 == 0), "buffers are page-aligned");
    pages.sort_unstable();
    pages.dedup();
    assert_eq!(pages.len(), all.len(), "no two secrets share a page");
}

#[test]
fn two_secrets_never_share_a_page() {
    let (a, b) = (Secret::<510>::new(), Secret::<510>::new());
    let page = |s: &Secret<510>| s.bytes().as_ptr() as usize / 4096;
    assert_ne!(page(&a), page(&b), "dropping one would munlock the other");
}

/// A `Secret` that is moved keeps its buffer where it was locked: only a pointer moves.
#[test]
fn a_moved_secret_keeps_its_locked_page() {
    let first = S::new();
    let at = first.buf.0.as_ptr();
    let moved = first;
    assert_eq!(moved.buf.0.as_ptr(), at);
    let held = Some(moved);
    assert_eq!(held.as_ref().map(|s| s.buf.0.as_ptr()), Some(at));
}

/// Locked bytes of the process, in kB; process-wide, so the tests that count run in a child.
fn vmlck_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let v = status.lines().find_map(|l| l.strip_prefix("VmLck:")).unwrap();
    v.split_whitespace().next().unwrap().parse().unwrap()
}

/// This test binary again, running only `name` (set `limit_memlock` for a process whose mlock is
/// refused). Other tests lock pages from their own threads, so the counting runs in a child.
fn in_child(name: &str, var: &str, limit_memlock: bool) {
    use std::os::unix::process::CommandExt;
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", name, "--nocapture", "--test-threads=1"]).env(var, "1");
    if limit_memlock {
        // SAFETY: setrlimit(2) only, async-signal-safe, in the child between fork and exec.
        unsafe {
            cmd.pre_exec(|| {
                let zero = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                if libc::setrlimit(libc::RLIMIT_MEMLOCK, &zero) == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
            });
        }
    }
    let out = cmd.output().unwrap();
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the child test ran: {stdout}");
}

/// mlock may be refused (a tiny RLIMIT_MEMLOCK in a sandbox): then the Secret says so, and when it
/// says it is locked, the kernel agrees.
#[test]
fn a_locked_buffer_shows_in_the_process_locked_memory() {
    let s = S::new();
    if s.is_locked() {
        assert!(vmlck_kb() >= 4);
    }
}

/// Dropping one secret releases exactly its own page: the other stays locked, and a moved one
/// releases its heap page, not a stack one.
#[test]
fn dropping_a_secret_leaves_the_other_locked() {
    const VAR: &str = "ALPHEUS_SECRET_DROP_CHILD";
    if std::env::var_os(VAR).is_none() {
        return in_child("secret::tests::dropping_a_secret_leaves_the_other_locked", VAR, false);
    }
    let base = vmlck_kb();
    let (a, b) = (S::new(), S::new());
    if !(a.is_locked() && b.is_locked()) {
        return; // mlock refused (RLIMIT_MEMLOCK): nothing to observe
    }
    let both = vmlck_kb();
    assert_eq!(both, base + 8, "two pages locked, one each");
    drop(a);
    assert_eq!(vmlck_kb(), both - 4, "one page released, the other still locked");
    let moved = Some(b);
    assert_eq!(vmlck_kb(), both - 4, "moving unlocks nothing");
    drop(moved);
    assert_eq!(vmlck_kb(), base);
}

/// What Drop runs: every byte zeroed, the page unlocked.
#[test]
fn scrub_zeroes_every_byte_and_unlocks() {
    let mut s = typed("plover-Xyzzy-42");
    s.scrub();
    assert!(raw(&s).iter().all(|b| *b == 0));
    assert!(s.is_empty() && !s.is_locked());
}

/// A refused mlock never stops the buffer: it says so (`is_locked`) and works unlocked. Skipped as
/// root, whose mlock ignores the limit (CAP_IPC_LOCK).
#[test]
fn a_refused_mlock_never_stops_the_buffer() {
    const VAR: &str = "ALPHEUS_SECRET_REFUSED_CHILD";
    if std::env::var_os(VAR).is_none() {
        // SAFETY: geteuid(2) cannot fail.
        if unsafe { libc::geteuid() } != 0 {
            in_child("secret::tests::a_refused_mlock_never_stops_the_buffer", VAR, true);
        }
        return;
    }
    let mut a = S::new();
    let b = S::new();
    assert!(!a.is_locked() && !b.is_locked(), "RLIMIT_MEMLOCK 0 refuses mlock");
    fill(&mut a, 'p', 15);
    assert_eq!(a.bytes(), b"ppppppppppppppp");
    a.wipe();
    assert!(raw(&a).iter().all(|b| *b == 0));
}
