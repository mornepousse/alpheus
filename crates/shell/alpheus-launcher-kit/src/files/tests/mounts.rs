use crate::files::mounts::{Mounts, parse, remote_type};

const MOUNTINFO: &str = "\
22 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw
23 22 8:3 / /home rw,relatime shared:2 - btrfs /dev/sda3 rw
24 22 0:40 / /mnt/my\\040share rw,relatime shared:3 - cifs //nas.example/share rw
25 22 0:41 / /run/user/1000/gvfs rw,nosuid,nodev,relatime shared:4 - fuse.gvfsd-fuse gvfsd-fuse rw
26 22 0:42 / /mnt/disk rw,relatime - fuseblk /dev/sdb1 rw
not a mountinfo line
27 22 0:43 / /mnt/nas
";

#[test]
fn parses_points_and_types() {
    let m = parse(MOUNTINFO);
    assert!(m.is_remote("/mnt/my share/a"));
    assert!(m.is_remote("/mnt/my share"));
    assert!(m.is_remote("/run/user/1000/gvfs/x"));
    assert!(!m.is_remote("/home/user/a"));
    assert!(!m.is_remote("/mnt/my sharex"), "a component boundary, not a string prefix");
    assert!(!m.is_remote("/mnt/disk/a"), "fuseblk is local");
    assert!(!m.is_remote("/mnt/nas/a"), "a malformed line is skipped");
    assert!(!m.is_remote("/etc/passwd"));
}

#[test]
fn the_longest_mount_point_decides() {
    let m = parse("1 0 0:1 / / rw - ext4 a rw\n2 1 0:2 / /srv rw - nfs4 b rw\n3 2 0:3 / /srv/local rw - ext4 c rw\n");
    assert!(m.is_remote("/srv/data"));
    assert!(!m.is_remote("/srv/local/data"));
    assert!(!m.is_remote("/srv2"));
}

#[test]
fn remote_types() {
    for t in [
        "nfs",
        "nfs4",
        "nfsd",
        "cifs",
        "smb3",
        "smbfs",
        "ncpfs",
        "9p",
        "9p2000",
        "ceph",
        "glusterfs",
        "lustre",
        "afs",
        "davfs",
        "fuse",
        "fuse.sshfs",
        "fuse.gvfsd-fuse",
        "autofs",
        "coda",
        "ocfs2",
        "gfs2",
    ] {
        assert!(remote_type(t), "{t}");
    }
    for t in ["ext4", "btrfs", "tmpfs", "fuseblk", "xfs", "overlay", ""] {
        assert!(!remote_type(t), "{t}");
    }
}

#[test]
fn an_empty_table_knows_nothing() {
    assert!(!Mounts::default().is_remote("/a"));
}
