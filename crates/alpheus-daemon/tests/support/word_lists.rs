//! Word lists of `guardrails.rs`'s guards: data only, kept out of the suite's file so that it stays under
//! its size ceiling.

/// Every other way to write on a socket, refused in the Mango and Sway sources: their one `write_all(` is the only write.
pub const OTHER_WRITES: [&str; 8] =
    [".write(", "libc::write", "libc::send", "send_to(", "write_vectored(", "write!(", "writeln!(", "write_fmt("];

/// The placeholders an OSD log line may interpolate: an error's word, the output's connector name
/// (or a fixed phrase), `describe`'s words, a buffer's size, a drop's literal reason and a count.
pub const OSD_LOG_PLACEHOLDERS: [&str; 7] = ["{word}", "{place}", "{what}", "{w}", "{h}", "{why}", "{shown}"];
