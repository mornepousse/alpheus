//! `/proc/self/mountinfo`, as far as the files need it: which paths sit on a network or FUSE mount,
//! where a `stat` or a read can hang. Pure: text in, answers out; no log, no slice by range.
//!
//! The remote types are the network and FUSE filesystems (the kernel's names, as `mountinfo`
//! writes them); `fuseblk` is a local block device behind FUSE.

/// Whether a filesystem type is a network or FUSE one.
pub fn remote_type(fstype: &str) -> bool {
    matches!(
        fstype,
        "nfs" | "nfs4" | "cifs" | "smb3" | "smbfs" | "ncpfs" | "9p" | "ceph" | "glusterfs" | "lustre" | "afs" | "davfs" | "fuse"
    ) || fstype.starts_with("fuse.")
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
