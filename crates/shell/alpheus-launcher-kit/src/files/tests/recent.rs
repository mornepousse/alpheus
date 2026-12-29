use crate::files::file_facts::FileFacts;
use crate::files::recent::{MAX_MOUNTINFO, read};
use crate::files::recent_plan::RecentPlan;
use crate::files::stat::{Stat, stat_real};
use crate::files::xbel::MAX_XBEL;
use alpheus_base::files::testing::TempDir;
use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

fn bookmark(path: &str, date: &str) -> String {
    format!("<bookmark href=\"file://{path}\" modified=\"{date}\" visited=\"{date}\"></bookmark>\n")
}

/// A local root: a readable mount table always has one.
const ROOT: &str = "1 0 0:1 / / rw - ext4 a rw\n";

fn plan(dir: &Path, xbel: &str, mountinfo: &str) -> RecentPlan {
    fs::write(dir.join("recently-used.xbel"), xbel).unwrap();
    fs::write(dir.join("mountinfo"), mountinfo).unwrap();
    RecentPlan { xbel: dir.join("recently-used.xbel"), mountinfo: dir.join("mountinfo"), limit: 100 }
}

#[test]
fn reads_marks_and_stats() {
    let d = TempDir::new("recent-reads");
    // The mount point is a real directory under the temp dir: the walk to a remote entry stops at
    // the first component that is not there (`/mnt` is absent in a build sandbox).
    let nas = d.join("mnt/nas");
    fs::create_dir_all(&nas).unwrap();
    let nas_file = format!("{}/b.txt", nas.display());
    let xbel = format!(
        "{}{}{}",
        bookmark("/home/user/a.txt", "2026-12-14T09:00:00Z"),
        bookmark(&nas_file, "2026-12-13T09:00:00Z"),
        bookmark("/home/user/gone.txt", "2026-12-12T09:00:00Z"),
    );
    let p = plan(&d, &xbel, &format!("{ROOT}2 1 0:2 / {} rw - nfs4 b rw\n", nas.display()));
    let asked = RefCell::new(Vec::new());
    let stat = |path: &Path| {
        asked.borrow_mut().push(path.to_string_lossy().into_owned());
        if path.ends_with("gone.txt") { Stat::Missing } else { Stat::Present(FileFacts { size: 12, mtime: 34 }) }
    };
    let files = read(&p, &stat);
    assert_eq!(files.len(), 3);
    assert_eq!(*asked.borrow(), ["/home/user/a.txt", "/home/user/gone.txt"], "the remote entry is never stat'ed");
    let [a, nas, gone] = [&files[0], &files[1], &files[2]];
    assert_eq!((a.remote, a.missing, a.facts), (false, false, Some(FileFacts { size: 12, mtime: 34 })));
    assert_eq!((nas.path.as_str(), nas.remote, nas.missing, nas.facts), (nas_file.as_str(), true, false, None));
    assert_eq!((gone.remote, gone.missing, gone.facts), (false, true, None));
}

#[test]
fn a_file_over_4_mib_is_not_read() {
    let d = TempDir::new("recent-big");
    let p = plan(&d, "", ROOT);
    let f = fs::OpenOptions::new().write(true).open(&p.xbel).unwrap();
    f.set_len(MAX_XBEL + 1).unwrap();
    assert!(read(&p, &|_| Stat::Missing).is_empty());
}

#[test]
fn absent_is_empty() {
    let d = TempDir::new("recent-absent");
    let p = RecentPlan { xbel: d.join("none.xbel"), mountinfo: d.join("none"), limit: 10 };
    assert!(read(&p, &|_| Stat::Missing).is_empty());
}

/// Without a mount table nothing is known to be local, and the xbel itself may be on a network
/// mount: nothing is opened, stat'ed or listed.
#[test]
fn an_unreadable_mount_table_reads_nothing() {
    let d = TempDir::new("recent-nomounts");
    let mut p = plan(&d, &bookmark("/mnt/nas/b.txt", "2026-12-14T09:00:00Z"), ROOT);
    p.mountinfo = d.join("missing");
    assert!(read(&p, &|_| panic!("stat'ed")).is_empty());
}

/// A table cut at the cap may have lost its late lines: the same fail closed.
#[test]
fn a_truncated_mount_table_reads_nothing() {
    let d = TempDir::new("recent-cutmounts");
    let p = plan(&d, &bookmark("/home/user/a.txt", "2026-12-14T09:00:00Z"), ROOT);
    fs::write(&p.mountinfo, vec![b'x'; MAX_MOUNTINFO as usize + 1]).unwrap();
    assert!(read(&p, &|_| panic!("stat'ed")).is_empty());
}

/// A table that is readable but holds no `/` (empty, garbage) is as good as none.
#[test]
fn a_mount_table_without_a_root_reads_nothing() {
    let d = TempDir::new("recent-noroot");
    for table in ["", "garbage\n", "2 1 0:2 / /mnt/nas rw - nfs4 b rw\n"] {
        let p = plan(&d, &bookmark("/home/user/a.txt", "2026-12-14T09:00:00Z"), table);
        assert!(read(&p, &|_| panic!("stat'ed")).is_empty(), "{table:?}");
    }
}

/// The xbel itself is checked against the table before it is looked at: on a network mount, or
/// reached by a link into one (`~/.local/share` is often a link), it is not read.
#[test]
fn an_xbel_on_a_remote_mount_is_not_read() {
    use std::os::unix::fs::symlink;
    let d = TempDir::new("recent-xbel-remote");
    let root: &Path = &d;
    fs::create_dir_all(root.join("nas")).unwrap();
    let table = format!("{ROOT}2 1 0:2 / {}/nas rw - nfs4 b rw\n", root.display());
    let p = plan(&d, "", &table);
    let marks = bookmark("/home/user/a.txt", "2026-12-14T09:00:00Z");
    fs::write(root.join("nas/recently-used.xbel"), &marks).unwrap();
    symlink(root.join("nas"), root.join("share")).unwrap();
    for xbel in ["nas/recently-used.xbel", "share/recently-used.xbel"] {
        let remote = RecentPlan { xbel: root.join(xbel), ..p.clone() };
        assert!(read(&remote, &|_| panic!("stat'ed")).is_empty(), "{xbel}");
    }
    fs::write(&p.xbel, &marks).unwrap();
    assert_eq!(read(&p, &|_| Stat::Missing).len(), 1, "a local xbel is read");
}

/// A mount table that is not UTF-8 is still read: the lines that are fine count.
#[test]
fn a_mount_table_with_invalid_bytes_is_read_lossily() {
    let d = TempDir::new("recent-lossy");
    let nas = d.join("mnt/nas");
    fs::create_dir_all(&nas).unwrap();
    let p = plan(&d, &bookmark(&format!("{}/b.txt", nas.display()), "2026-12-14T09:00:00Z"), "");
    let mut table = ROOT.as_bytes().to_vec();
    table.extend_from_slice(format!("1 0 0:1 / {}/mnt/", d.display()).as_bytes());
    table.extend_from_slice(b"\xff rw - ext4 a rw\n");
    table.extend_from_slice(format!("2 1 0:2 / {} rw - nfs4 b rw\n", nas.display()).as_bytes());
    fs::write(&p.mountinfo, table).unwrap();
    let files = read(&p, &|_| panic!("stat'ed"));
    assert!(files[0].remote);
}

/// A path through a link into a network mount is remote: it is never stat'ed, whatever the link's
/// shape (absolute, relative, chained, looping), and nothing under the mount is touched.
#[test]
fn a_link_into_a_remote_mount_is_remote() {
    use std::os::unix::fs::symlink;
    let d = TempDir::new("recent-links");
    let root: &Path = &d;
    for dir in ["mnt/nfs", "local"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    symlink(root.join("mnt/nfs"), root.join("nas")).unwrap();
    symlink("mnt/nfs", root.join("rel")).unwrap();
    symlink(root.join("nas"), root.join("hop")).unwrap();
    symlink(root.join("hop"), root.join("chain")).unwrap();
    symlink("mnt/../mnt/nfs", root.join("dots")).unwrap();
    symlink(root.join("loop2"), root.join("loop1")).unwrap();
    symlink(root.join("loop1"), root.join("loop2")).unwrap();
    symlink(root.join("local"), root.join("here")).unwrap();
    let names = ["nas", "rel", "chain", "dots", "loop1", "mnt/nfs", "local", "here"];
    let xbel: String = names.iter().map(|n| bookmark(&format!("{}/{n}/f.txt", root.display()), "2026-12-14T09:00:00Z")).collect();
    let table = format!("{ROOT}1 0 0:1 / {}/mnt/nfs rw - nfs4 s rw\n", root.display());
    let p = plan(&d, &xbel, &table);
    let asked = RefCell::new(Vec::new());
    let files = read(&p, &|path: &Path| {
        asked.borrow_mut().push(path.to_path_buf());
        Stat::Missing
    });
    let remote: Vec<(&str, bool)> = names.iter().zip(&files).map(|(n, f)| (*n, f.remote)).collect();
    assert_eq!(
        remote,
        [
            ("nas", true),
            ("rel", true),
            ("chain", true),
            ("dots", true),
            ("loop1", true),
            ("mnt/nfs", true),
            ("local", false),
            ("here", false)
        ]
    );
    assert_eq!(asked.borrow().len(), 2, "only the two local ones were stat'ed: {:?}", asked.borrow());
}

#[test]
fn stat_real_says_missing_only_for_a_file_that_is_not_there() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new("recent-stat");
    fs::write(d.join("a.txt"), "abc").unwrap();
    assert_eq!(stat_real(&d.join("a.txt")), Stat::Present(FileFacts { size: 3, mtime: fs::metadata(d.join("a.txt")).unwrap().mtime() }));
    assert_eq!(stat_real(&d.join("none.txt")), Stat::Missing);
    assert_eq!(stat_real(&d.join("a.txt/inside")), Stat::Missing, "a file used as a folder: not a directory");
    // A folder one cannot enter says nothing about the file: it is present, with no facts.
    fs::create_dir(d.join("locked")).unwrap();
    fs::write(d.join("locked/b.txt"), "").unwrap();
    fs::set_permissions(d.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let denied = fs::metadata(d.join("locked/b.txt")).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    let got = stat_real(&d.join("locked/b.txt"));
    fs::set_permissions(d.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
    if denied {
        assert_eq!(got, Stat::Unknown);
    }
}

#[test]
fn an_unknown_stat_is_neither_missing_nor_given_facts() {
    let d = TempDir::new("recent-unknown");
    let p = plan(&d, &bookmark("/home/user/a.txt", "2026-12-14T09:00:00Z"), ROOT);
    let files = read(&p, &|_| Stat::Unknown);
    assert_eq!((files[0].remote, files[0].missing, files[0].facts), (false, false, None));
}

/// A FIFO where the xbel should be is not opened: opening it would block the scan thread.
#[test]
fn a_fifo_is_not_opened() {
    use std::os::unix::ffi::OsStrExt;
    let d = TempDir::new("recent-fifo");
    let p = plan(&d, "", ROOT);
    fs::remove_file(&p.xbel).unwrap();
    let name = std::ffi::CString::new(p.xbel.as_os_str().as_bytes()).unwrap();
    // SAFETY: `name` is a NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(read(&p, &|_| Stat::Missing).is_empty());
}

#[test]
fn the_limit_is_kept() {
    let d = TempDir::new("recent-limit");
    let xbel = format!("{}{}", bookmark("/a", "2026-12-14T09:00:00Z"), bookmark("/b", "2026-12-15T09:00:00Z"));
    let mut p = plan(&d, &xbel, ROOT);
    p.limit = 1;
    let files = read(&p, &|_| Stat::Missing);
    assert_eq!(files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["/b"]);
}

#[test]
fn the_plan_follows_the_environment() {
    let var =
        |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v));
    let p = RecentPlan::from_env(var(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/u")]), 7).unwrap();
    assert_eq!(p.xbel, PathBuf::from("/data/recently-used.xbel"));
    assert_eq!((p.mountinfo.as_path(), p.limit), (Path::new("/proc/self/mountinfo"), 7));
    assert_eq!(
        RecentPlan::from_env(var(&[("HOME", "/home/u")]), 7).unwrap().xbel,
        PathBuf::from("/home/u/.local/share/recently-used.xbel")
    );
    assert_eq!(
        RecentPlan::from_env(var(&[("XDG_DATA_HOME", "rel"), ("HOME", "/home/u")]), 7).unwrap().xbel,
        PathBuf::from("/home/u/.local/share/recently-used.xbel")
    );
    assert_eq!(RecentPlan::from_env(var(&[("HOME", "/home/u")]), 0), None, "0 turns the read off");
    assert_eq!(RecentPlan::from_env(var(&[]), 7), None);
}
