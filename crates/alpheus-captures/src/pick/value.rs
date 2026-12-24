//! The text of a picked colour, as `[captures] pick_format` writes it.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use alpheus_common::theme::rgb::Rgb;

/// The value's text when `[captures] pick_format` is left alone: `#RRGGBB`.
pub const DEFAULT_FORMAT: &str = "{hex}";

/// The value's text: `format` with `{r}`, `{g}` and `{b}` (0 to 255) and `{hex}` (`#RRGGBB`, upper
/// case) filled in; anything else is kept as written. A configured `pick_format` never holds any
/// other `{…}`: the config refuses it (`check_pick_format`), so a literal brace pair cannot occur.
pub fn value_text(colour: Rgb, format: &str) -> String {
    let Rgb(r, g, b) = colour;
    format
        .replace("{hex}", &format!("#{r:02X}{g:02X}{b:02X}"))
        .replace("{r}", &r.to_string())
        .replace("{g}", &g.to_string())
        .replace("{b}", &b.to_string())
}
