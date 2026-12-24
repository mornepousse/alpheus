//! The gamma table of a colour temperature, written to an anonymous file for the compositor to read.

use crate::features::auto::night::ramp::{ramp_entry, whitepoint};
use std::fs::File;
use std::io::{Seek, Write};
use std::os::fd::FromRawFd;

/// The tables of `kelvin` in a memfd, read from its start (`MFD_CLOEXEC`: no child inherits it).
pub(super) fn ramp_file(size: u32, kelvin: u16) -> std::io::Result<File> {
    // SAFETY: a plain syscall with a NUL-terminated name; the descriptor is checked and owned below.
    let fd = unsafe { libc::memfd_create(c"alpheus-gamma".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is a fresh descriptor nothing else owns.
    let mut file = unsafe { File::from_raw_fd(fd) };
    // One channel at a time through a stack buffer: no table of the whole ramp in memory.
    let mut buf = [0_u8; 512];
    for channel in whitepoint(kelvin) {
        for first in (0..size).step_by(buf.len() / 2) {
            let n = (size - first).min(buf.len() as u32 / 2);
            for (k, out) in buf.as_chunks_mut::<2>().0.iter_mut().take(n as usize).enumerate() {
                out.copy_from_slice(&ramp_entry(first + k as u32, size, channel).to_ne_bytes());
            }
            file.write_all(&buf[..n as usize * 2])?;
        }
    }
    file.rewind()?;
    Ok(file)
}
