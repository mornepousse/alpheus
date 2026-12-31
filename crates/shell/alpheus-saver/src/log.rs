//! Fixed-word logging on stderr and silent panic hook for `alpheus-saver`.

use std::io::{self, Write};

/// Writes one prefixed line to `out`, ignoring a closed pipe.
fn write_to(out: &mut impl Write, line: &str) {
    let _ = writeln!(out, "alpheus-saver: {line}");
}

/// Logs one fixed line on standard error.
pub fn write(line: &str) {
    write_to(&mut io::stderr(), line);
}

/// Replaces the default panic hook so no panic payload reaches stderr.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let (file, line, column) = info.location().map_or(("<unknown>", 0, 0), |l| (l.file(), l.line(), l.column()));
        let thread = std::thread::current();
        write(&format!("thread '{}' panicked at {file}:{line}:{column} (message not logged)", thread.name().unwrap_or("<unnamed>")));
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_prefixes_the_program_name() {
        let mut buf = Vec::new();
        write_to(&mut buf, "started");
        assert_eq!(String::from_utf8(buf).unwrap(), "alpheus-saver: started\n");
    }
}
