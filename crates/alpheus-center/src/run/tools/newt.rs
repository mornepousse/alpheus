//! The colours newt tools open with, unless the user set their own.

use std::ffi::OsString;

/// The colors newt tools (`nmtui`, `nmtui-edit`) open with: the terminal's own palette, `default`
/// keeping its background, dark text on blue for everything active or selected. One string with no
/// whitespace: newt splits the variable on `;:` and blanks and silently drops a malformed entry.
/// See: docs/features/control-center.md.
pub const NEWT_PALETTE: &str = "root=white,default;window=white,default;border=blue,default;shadow=default,default;title=brightblue,default;button=white,gray;actbutton=black,blue;compactbutton=white,default;checkbox=white,default;actcheckbox=black,blue;entry=white,black;disentry=gray,default;label=white,default;listbox=white,default;actlistbox=black,blue;sellistbox=black,blue;actsellistbox=black,blue;textbox=white,default;acttextbox=black,blue;helpline=gray,default;roottext=gray,default;emptyscale=,black;fullscale=,blue";

/// The palette to hand to a tool, or `None` when the user chose their own. `newtInit` ignores
/// `NEWT_COLORS_FILE` whenever `NEWT_COLORS` is defined, even empty, so an empty value counts as set.
/// `var` is the environment lookup (a closure, so tests do not read the real one).
pub fn newt_colors(var: impl Fn(&str) -> Option<OsString>) -> Option<&'static str> {
    (var("NEWT_COLORS").is_none() && var("NEWT_COLORS_FILE").is_none()).then_some(NEWT_PALETTE)
}
