//! Tests of a notification's text: the cleaners, the caps, and the glyph of an app.

use crate::notify::text::{CHAT, DEVICE, DOWNLOAD, EMAIL, NETWORK, app_label, glyph_for};
use alpheus_bar::layout::{grid::text_width, icons};
use alpheus_sources::session::clamp::{
    MAX_APP, MAX_BODY, MAX_HINT, MAX_KEY, MAX_LABEL, action, app_text, body_text, cap_bytes, hint_text, strip_markup, summary_text,
};
use alpheus_vocab::notify::action::Action;

// ---- cleaning ----

#[test]
fn markup_is_stripped_and_the_five_entities_decoded() {
    assert_eq!(strip_markup("<b>Download</b> finished"), "Download finished");
    assert_eq!(strip_markup("<a href=\"https://example.org/?a=1&amp;b=2\">link</a>"), "link", "an attribute with an entity");
    assert_eq!(strip_markup("Tom &amp; Jerry &lt;3 &gt; &quot;hi&quot; &apos;x&apos;"), "Tom & Jerry <3 > \"hi\" 'x'");
    assert_eq!(strip_markup("&amp;lt;b&amp;gt;"), "&lt;b&gt;", "decoded once, never twice");
    assert_eq!(strip_markup("&lt;b&gt;bold&lt;/b&gt;"), "<b>bold</b>", "an escaped tag is text, not markup");
    assert_eq!(strip_markup("&nbsp;&#39; & alone &amp"), "&nbsp;&#39; & alone &amp", "anything but the five stays as sent");
}

#[test]
fn hostile_markup_never_hides_text_nor_panics() {
    assert_eq!(strip_markup("<b><i><u>deep</u></i></b>"), "deep", "nested");
    assert_eq!(strip_markup("1 < 2 and 3 > 2"), "1 < 2 and 3 > 2", "a < before a space opens no tag");
    assert_eq!(strip_markup("a <b"), "a <b", "unclosed at the end: text");
    assert_eq!(strip_markup("x <oops and <b>more</b>"), "x <oops and more", "a < inside a tag: the first one was text");
    assert_eq!(strip_markup("<script>alert('x')</script>"), "alert('x')", "a script is text, never run");
    assert_eq!(strip_markup("<a title=\"1 > 0\">ok</a>"), "ok", "a > inside quotes ends no tag");
    assert_eq!(strip_markup("<!-- note --><?xml?>text"), "text");
    assert_eq!(strip_markup("<é>x"), "<é>x", "< then a non-ASCII letter opens no tag");
    assert_eq!(strip_markup("<x \"unclosed quote> then <b>b</b>"), "<x \"unclosed quote> then <b>b</b>", "unclosed to the end: all text");
    for s in ["", "<", ">", "&", "<<<", "</", "<!"] {
        assert_eq!(strip_markup(s), s, "{s:?}");
    }
    for hostile in ["<".repeat(100_000), "<a".repeat(50_000), "<a \"".repeat(25_000), "&amp;".repeat(20_000), "<b>".repeat(33_000)] {
        let body = body_text(&hostile);
        assert!(body.len() <= MAX_BODY, "{} bytes from {}", body.len(), &hostile[..8]);
    }
}

#[test]
fn a_100_kb_field_keeps_its_cap_cut_on_a_character() {
    let huge = "é".repeat(50_000) + "tail";
    let body = body_text(&huge);
    assert_eq!(body.len(), MAX_BODY);
    assert!(body.chars().all(|c| c == 'é'));
    assert_eq!(summary_text(&"日本".repeat(20_000)).len(), 255, "85 three-byte characters: the 86th would pass 256");
    assert_eq!(app_text(&"a".repeat(100_000)).len(), MAX_APP);
    assert_eq!(hint_text(&"x".repeat(100_000)).map(|h| h.len()), Some(MAX_HINT));
}

#[test]
fn cap_bytes_never_splits_a_character() {
    assert_eq!(cap_bytes("abc", 3), "abc");
    assert_eq!(cap_bytes("abcd", 3), "abc");
    assert_eq!(cap_bytes("aé", 2), "a", "é is two bytes");
    assert_eq!(cap_bytes("日本", 5), "日");
    assert_eq!(cap_bytes("🦀x", 3), "", "four bytes: nothing fits");
    assert_eq!(cap_bytes("🦀x", 4), "🦀");
    assert_eq!(cap_bytes("é", 0), "");
    let s = "aé日🦀b";
    for max in 0..12 {
        let cut = cap_bytes(s, max);
        assert!(cut.len() <= max && s.starts_with(&cut), "{max}: {cut:?}");
    }
}

#[test]
fn controls_and_bidi_overrides_go_and_newlines_stay_in_the_body_only() {
    assert_eq!(body_text("line 1\r\nline 2\n\tline 3"), "line 1\nline 2\n line 3");
    assert_eq!(summary_text("two\nlines"), "two lines");
    assert_eq!(summary_text("evil\u{202e}gnp.exe"), "evilgnp.exe", "a right-to-left override removed");
    assert_eq!(body_text("a\u{1b}[31mb\u{0}c\u{200b}d"), "a[31mbcd");
    assert_eq!(summary_text("a\u{200d}b"), "a\u{200d}b", "a ZWJ is text shaping: kept");
    assert_eq!(app_text("  Firefox \n"), "Firefox", "trimmed");
    assert_eq!(app_text("<b>Firefox</b>"), "<b>Firefox</b>", "the app name is never parsed as markup");
    assert_eq!(body_text("\n\n  text  \n\n"), "text");
    assert_eq!(hint_text(" \t\n"), None, "blank: absent");
    assert_eq!(hint_text(" firefox\n"), Some("firefox".into()));
}

#[test]
fn line_breaks_in_markup_and_unicode_separators_are_line_breaks() {
    assert_eq!(body_text("one<br>two<br/>three<br />four<BR>five"), "one\ntwo\nthree\nfour\nfive");
    assert_eq!(summary_text("one<br>two<br/>three"), "one two three", "one line: a space");
    assert_eq!(body_text("a\u{2028}b\u{2029}c"), "a\nb\nc");
    assert_eq!(summary_text("a\u{2028}b\u{2029}c"), "a b c");
    assert_eq!(body_text("<brick>wall</brick>"), "wall", "only br itself");
    assert_eq!(strip_markup("x<br>y"), "x\ny");
}

/// A `<br>` is known by its first token, cut at whitespace or `/`: spaces before the slash or
/// the `>`, and attributes, keep it a line break; a longer name never is one.
#[test]
fn a_br_with_spaces_or_attributes_is_a_line_break() {
    assert_eq!(body_text("a<br / >b<br/ >c<br clear=\"all\">d<BR\tclear=x>e<br\n/>f"), "a\nb\nc\nd\ne\nf");
    assert_eq!(body_text("a<brx>b<br-x/>c<b r>d"), "abcd", "another name: removed, no break");
}

#[test]
fn an_action_needs_a_sane_key_and_its_label_is_capped() {
    assert_eq!(action("default", "Open"), Some(Action { key: "default".into(), label: "Open".into() }));
    assert_eq!(action("", "Empty key"), None);
    assert_eq!(action(&"k".repeat(MAX_KEY + 1), "Long"), None, "a key goes back as sent: refused, never cut");
    assert!(action(&"k".repeat(MAX_KEY), "Max").is_some());
    assert_eq!(action("a\u{1}b", "Control"), None);
    assert_eq!(action("reply", &"é".repeat(100)).map(|a| a.label.len()), Some(MAX_LABEL));
    assert_eq!(action("x", "<b>Reply</b>\n").map(|a| a.label), Some("<b>Reply</b>".into()), "a label is plain text");
}

// ---- glyphs ----

#[test]
fn the_glyph_comes_from_the_table_then_the_category_then_the_first_letter() {
    assert_eq!(glyph_for("firefox", None), '\u{f0239}');
    assert_eq!(glyph_for("org.telegram.desktop", Some("im.received")), '\u{f2c6}', "the app's own glyph first");
    assert_eq!(glyph_for("equibop", None), '\u{f066f}');
    assert_eq!(glyph_for("Unknown Mailer", Some("email.arrived")), EMAIL);
    assert_eq!(glyph_for("chatty", Some("im.received")), CHAT);
    assert_eq!(glyph_for("nm", Some("network.connected")), NETWORK);
    assert_eq!(glyph_for("udiskie", Some("device.added")), DEVICE);
    assert_eq!(glyph_for("fetcher", Some("transfer.complete")), DOWNLOAD);
    assert_eq!(glyph_for("org.gnome.Calendar", Some("x-gnome.reminder")), 'C', "reverse DNS: the last label's letter");
    assert_eq!(glyph_for("org.example.", None), 'O', "an empty last label: the whole name's");
    assert_eq!(glyph_for("notify-send", None), 'N');
    assert_eq!(glyph_for("élan app", None), 'É');
    assert_eq!(glyph_for("", None), icons::GENERIC, "the portal's empty name");
    assert_eq!(glyph_for("…", None), icons::GENERIC);
    assert_eq!(glyph_for("微信", None), icons::GENERIC, "a letter two cells wide never stands in for a glyph");
    assert_eq!(glyph_for("微x", None), 'X', "the first one-cell letter");
    assert_eq!(app_label("org.gnome.Fractal"), "Fractal");
    assert_eq!(app_label("firefox"), "firefox");
    assert_eq!(app_label("org.example."), "org.example.", "an empty last label: the whole name");
    assert_eq!(app_label("Unknown Mailer"), "Unknown Mailer");
    for g in [EMAIL, CHAT, NETWORK, DEVICE, DOWNLOAD] {
        assert_eq!(text_width(&g.to_string()), 1, "{g:?}");
    }
}

/// A reverse-DNS identity whose last label has no one-cell letter ("微") falls back to the first letter
/// of the whole identity.
#[test]
fn a_reverse_dns_whose_last_label_has_no_letter_takes_the_identitys_first_letter() {
    assert_eq!(glyph_for("org.example.微", None), 'O');
}

#[test]
fn a_subdivision_flag_survives_in_the_title_and_the_body() {
    let flag = "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}";
    assert_eq!(summary_text(&format!("Match {flag}")), format!("Match {flag}"));
    assert_eq!(body_text(&format!("{flag} wins")), format!("{flag} wins"));
}
