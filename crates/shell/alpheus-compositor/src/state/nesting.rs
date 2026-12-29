//! The bound on JSON nesting a Sway reply or a Mango line is held to before it is parsed.

/// Levels of JSON nesting (`{` and `[`) a Sway reply or a Mango line may reach, checked before
/// serde_json recurses into it. Measured on a 256 KiB thread (the compositor thread's stack) in a
/// debug build: serde_json overflows at 128 levels of sway's object/`nodes` shape and at about 110
/// levels of objects with several keys (before its own limit of 128); with 24 KiB of the stack
/// already used, the latter parse at 95 levels and overflow at 100. A release build refuses 1,000
/// levels at 128 even on 64 KiB. 90 levels parse in both shapes with that 24 KiB used
/// (`sway::tests::a_reply_at_max_nesting_parses_on_the_compositor_stack`). They hold about 44
/// Sway containers (a tree `sway::MAX_DEPTH` deep would need about 130 levels); a real tree nests
/// a handful, a Mango line 4.
pub const MAX_NESTING: usize = 90;

/// The text nests past MAX_NESTING, counted outside strings. One pass, no recursion.
pub(crate) fn too_deep(bytes: &[u8]) -> bool {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for &b in bytes {
        if in_string {
            match b {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_NESTING {
                    return true;
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}
