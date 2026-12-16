//! `/proc/self/mountinfo`, as far as the files need it: which paths sit on a network or FUSE mount,
//! where a `stat` or a read can hang. Pure: text in, answers out; no log, no slice by range.

/// Whether a filesystem type is a network or FUSE one, or an automounter's (a `stat` there can
/// trigger the mount): `nfs*`, `9p*`, `fuse` and `fuse.*`, and `cifs`, `smb3`, `smbfs`, `ncpfs`, `afs`,
/// `coda`, `ceph`, `glusterfs`, `lustre`, `ocfs2`, `gfs2`, `davfs`, `autofs`. This follows util-linux's
/// `mnt_fstype_is_netfs` (libmount) as remembered, not checked against its source; `fuseblk` is a
/// local block device behind FUSE and is not remote.
pub fn remote_type(fstype: &str) -> bool {
    matches!(
        fstype,
        "cifs"
            | "smb3"
            | "smbfs"
            | "ncpfs"
            | "afs"
            | "coda"
            | "ceph"
            | "glusterfs"
            | "lustre"
            | "ocfs2"
            | "gfs2"
            | "davfs"
            | "autofs"
            | "fuse"
    ) || fstype.starts_with("nfs")
        || fstype.starts_with("9p")
        || fstype.starts_with("fuse.")
}

/// The mount points and whether each is remote, in the file's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mounts(Vec<(String, bool)>);

/// `mountinfo`'s text. The mount point is the 5th field, the type the first one after the ` - `
/// separator; a malformed line is skipped.
pub fn parse(text: &str) -> Mounts {
    Mounts(text.lines().filter_map(line).collect())
}

fn line(l: &str) -> Option<(String, bool)> {
    let mut fields = l.split(' ');
    let point = unescape(fields.nth(4)?)?;
    let fstype = fields.skip_while(|f| *f != "-").nth(1)?;
    Some((point, remote_type(fstype)))
}

/// `\040` and the other octal escapes of a mount point.
fn unescape(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        let mut code = 0u32;
        for _ in 0..3 {
            code = code * 8 + u32::from(bytes.next().filter(|d| (b'0'..=b'7').contains(d))? - b'0');
        }
        out.push(u8::try_from(code).ok()?);
    }
    String::from_utf8(out).ok()
}

impl Mounts {
    /// Whether the table holds the root mount: a readable table without one (empty, garbage) says
    /// nothing about where anything is, and is held as unreadable.
    pub fn has_root(&self) -> bool {
        self.0.iter().any(|(point, _)| point == "/")
    }

    /// The longest mount point that is a prefix of `path` on a component boundary decides; with two
    /// at the same point (stacked), the later one.
    pub fn is_remote(&self, path: &str) -> bool {
        let mut best: Option<(usize, bool)> = None;
        for (point, remote) in &self.0 {
            let Some(rest) = path.strip_prefix(point.as_str()) else { continue };
            let boundary = point.ends_with('/') || rest.is_empty() || rest.starts_with('/');
            if boundary && best.is_none_or(|(len, _)| point.len() >= len) {
                best = Some((point.len(), *remote));
            }
        }
        best.is_some_and(|(_, remote)| remote)
    }
}

#[cfg(test)]
mod tests;
