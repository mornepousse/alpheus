//! Tests of the card's rows.

use super::*;
use crate::field::Notice;
use crate::picture::Picture;

fn span(text: &str, tone: Tone) -> Span {
    Span { text: text.into(), tone }
}

fn text(row: &[Span]) -> String {
    row.iter().map(|s| s.text.as_str()).collect()
}

fn width(row: &[Span]) -> usize {
    text(row).width()
}

// Sample labels (the polkit prompt's; its own tests pin its rows against production).
const TITLE: &str = "\u{f023} Authentication required";
const KEYS: &str = "⏎ Authenticate  Esc Cancel";
const KEYS_TAB: &str = "  Tab User";

fn keys_for(users: &[String]) -> String {
    if users.len() > 1 { format!("{KEYS}{KEYS_TAB}") } else { KEYS.to_string() }
}

fn field(prompt: &'static str, shown: Shown<'static>) -> FieldView<'static> {
    FieldView { prompt, shown }
}

fn one(users: &[String], notice: Option<&Notice>, f: FieldView<'_>, msg: &str) -> Vec<Vec<Span>> {
    let keys = keys_for(users);
    rows(&View { title: TITLE, message: msg, users, chosen: 0, notice, body: Body::Field(f), keys: &keys }, COLUMNS)
}

fn alice() -> Vec<String> {
    vec!["alice".into()]
}

#[test]
fn rows_in_order_with_one_user() {
    let r = one(&alice(), None, field("Password: ", Shown::Dots(3)), "Install software");
    let t: Vec<String> = r.iter().map(|r| text(r)).collect();
    assert_eq!(t.len(), 6);
    assert_eq!(t[0], TITLE);
    assert_eq!(t[1], "Install software");
    assert_eq!(t[2], "alice");
    assert_eq!(t[3], "");
    assert_eq!(t[4], "Password: •••▏");
    assert_eq!(t[5], KEYS);
    assert_eq!(r[0], [span(TITLE, Tone::Title)]);
    assert_eq!(r[2], [span("alice", Tone::Text)]);
}

#[test]
fn several_users_bracket_the_chosen() {
    let users = vec!["alice".to_string(), "bob".to_string(), "carol".to_string()];
    let keys = keys_for(&users);
    let r = rows(
        &View {
            title: TITLE,
            message: "m",
            users: &users,
            chosen: 1,
            notice: None,
            body: Body::Field(field("", Shown::Dots(0))),
            keys: &keys,
        },
        COLUMNS,
    );
    assert_eq!(text(&r[2]), "alice [bob] carol");
    assert!(r[2].contains(&span("[bob]", Tone::Selected)));
    assert!(r[2].contains(&span("alice", Tone::Dim)));
    assert!(r[2].contains(&span("carol", Tone::Dim)));
}

#[test]
fn the_notice_row_is_kept_when_empty() {
    let n = Notice::Error("Authentication failed".into());
    let without = one(&alice(), None, field("", Shown::Dots(0)), "m");
    let with = one(&alice(), Some(&n), field("", Shown::Dots(0)), "m");
    assert_eq!(without.len(), with.len());
    assert!(without[3].iter().all(|s| s.text.is_empty()));
    assert_eq!(with[3], [span("Authentication failed", Tone::Error)]);
    let info = Notice::Info("touch the key".into());
    let r = one(&alice(), Some(&info), field("", Shown::Dots(0)), "m");
    assert_eq!(r[3], [span("touch the key", Tone::Dim)]);
}

#[test]
fn the_pam_prompt_is_dim_before_the_field() {
    let r = one(&alice(), None, field("Password: ", Shown::Dots(4)), "m");
    assert_eq!(r[4], [span("Password: ", Tone::Dim), span("••••", Tone::Text), span("▏", Tone::Text)]);
}

#[test]
fn visible_echo_shows_the_text() {
    let r = one(&alice(), None, field("Code: ", Shown::Text("123456")), "m");
    assert_eq!(text(&r[4]), "Code: 123456▏");
    assert!(r[4].contains(&span("123456", Tone::Text)));
}

#[test]
fn a_long_field_keeps_its_tail() {
    let r = one(&alice(), None, field("Password: ", Shown::Dots(200)), "m");
    assert!(width(&r[4]) <= COLUMNS as usize - 2);
    assert!(text(&r[4]).starts_with("Password: •"));
    assert!(text(&r[4]).ends_with("•▏"));
    let long = "0123456789".repeat(10);
    let long: &'static str = Box::leak(long.into_boxed_str());
    let r = one(&alice(), None, field("Code: ", Shown::Text(long)), "m");
    assert!(width(&r[4]) <= COLUMNS as usize - 2);
    assert!(text(&r[4]).ends_with("789▏"));
    assert!(text(&r[4]).starts_with("Code: ") && text(&r[4]).chars().count() < 100);
}

#[test]
fn long_wide_message_wraps_in_three_rows() {
    let msg = "漢".repeat(300);
    let inner = COLUMNS as usize - 2;
    let w = wrap(&msg, inner, MESSAGE_ROWS);
    assert_eq!(w.len(), 3);
    assert!(w.iter().all(|l| l.width() <= inner));
    assert!(w[2].ends_with('…'));
    let r = one(&alice(), None, field("", Shown::Dots(0)), &msg);
    assert_eq!(r.len(), 8);
}

#[test]
fn wrap_breaks_at_spaces_and_keeps_short_text() {
    assert_eq!(wrap("aaa bbb ccc", 7, 3), ["aaa bbb", "ccc"]);
    assert_eq!(wrap("short", 40, 3), ["short"]);
    assert_eq!(wrap("", 40, 3), [""]);
    assert_eq!(wrap("abcdefgh", 3, 5), ["abc", "def", "gh"]);
}

#[test]
fn no_row_is_wider_than_the_card() {
    let inner = COLUMNS as usize - 2;
    let n = Notice::Error("x".repeat(200));
    let users: Vec<String> = (0..20).map(|i| format!("user-number-{i}")).collect();
    let message = "漢字 mixed ascii and wide ".repeat(30);
    let prompt = "P".repeat(100);
    let keys = keys_for(&users);
    let r = rows(
        &View {
            title: TITLE,
            message: &message,
            users: &users,
            chosen: 19,
            notice: Some(&n),
            body: Body::Field(FieldView { prompt: &prompt, shown: Shown::Dots(300) }),
            keys: &keys,
        },
        COLUMNS,
    );
    for row in &r {
        assert!(width(row) <= inner, "{} wide: {}", width(row), text(row));
    }
}

fn users_of(names: &[&str], chosen: usize) -> Vec<Span> {
    let users: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    let keys = keys_for(&users);
    let r = rows(
        &View {
            title: TITLE,
            message: "m",
            users: &users,
            chosen,
            notice: None,
            body: Body::Field(field("", Shown::Dots(0))),
            keys: &keys,
        },
        COLUMNS,
    );
    r[2].iter().map(|s| span(&s.text, s.tone)).collect()
}

#[test]
fn users_row_scrolls_to_the_last_chosen_with_an_ellipsis_on_the_left() {
    let names: Vec<String> = (0..12).map(|i| format!("user-number-{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = users_of(&refs, 11);
    assert!(width(&row) <= COLUMNS as usize - 2);
    assert!(text(&row).starts_with('…'));
    assert!(!text(&row).ends_with('…'));
    assert!(row.contains(&span("[user-number-11]", Tone::Selected)));
}

#[test]
fn users_row_scrolls_to_a_middle_chosen_with_both_sides_cut() {
    let names: Vec<String> = (0..12).map(|i| format!("user-number-{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = users_of(&refs, 6);
    assert!(width(&row) <= COLUMNS as usize - 2);
    assert!(text(&row).starts_with('…') && text(&row).ends_with('…'));
    assert!(row.contains(&span("[user-number-6]", Tone::Selected)));
}

#[test]
fn users_row_chosen_first_cuts_only_the_right() {
    let row = users_of(&["a-long-name-one", "a-long-name-two", "a-long-name-three", "a-long-name-four"], 0);
    assert!(text(&row).starts_with("[a-long-name-one]"));
    assert!(text(&row).ends_with('…'));
    assert!(width(&row) <= COLUMNS as usize - 2);
}

#[test]
fn users_row_with_wide_names_never_passes_the_card() {
    let names: Vec<String> = (0..10).map(|i| format!("漢字漢字漢字{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    for chosen in 0..10 {
        let row = users_of(&refs, chosen);
        assert!(width(&row) <= COLUMNS as usize - 2, "{}", text(&row));
        assert!(text(&row).contains(&format!("[漢字漢字漢字{chosen}]")));
    }
}

#[test]
fn a_single_name_wider_than_the_row_is_cut_with_an_ellipsis() {
    let row = users_of(&[&"n".repeat(100), "other"], 0);
    assert!(width(&row) <= COLUMNS as usize - 2);
    assert!(text(&row).ends_with('…'));
    assert!(text(&row).starts_with("[n"));
}

#[test]
fn a_long_prompt_leaves_eight_columns_for_the_field() {
    let prompt = "p".repeat(60);
    let r = one(&alice(), None, FieldView { prompt: &prompt, shown: Shown::Dots(5) }, "m");
    let row = text(&r[4]);
    assert!(width(&r[4]) <= COLUMNS as usize - 2);
    assert!(row.contains('…'));
    assert!(row.ends_with("•••••▏"));
}

fn long_text(chars: usize) -> String {
    let mut text: String = "word ".repeat(chars / 5);
    text.insert(10, '\n');
    text.insert(200, '\n');
    text
}

#[test]
fn no_users_row_when_empty() {
    let with = one(&alice(), None, field("Password: ", Shown::Dots(1)), "m");
    let keys = KEYS;
    let r = rows(
        &View {
            title: TITLE,
            message: "m",
            users: &[],
            chosen: 0,
            notice: None,
            body: Body::Field(field("Password: ", Shown::Dots(1))),
            keys,
        },
        COLUMNS,
    );
    assert_eq!(r.len(), with.len() - 1);
    let t: Vec<String> = r.iter().map(|r| text(r)).collect();
    assert_eq!(t, [TITLE, "m", "", "Password: •▏", KEYS]);
}

#[test]
fn confirm_has_no_field_row() {
    let r = rows(
        &View { title: TITLE, message: "Allow it?", users: &[], chosen: 0, notice: None, body: Body::Confirm, keys: "⏎ OK  Esc Cancel" },
        COLUMNS,
    );
    assert!(r.iter().all(|row| !text(row).contains(CURSOR)));
    let t: Vec<String> = r.iter().map(|r| text(r)).collect();
    assert_eq!(t, [TITLE, "Allow it?", "", "⏎ OK  Esc Cancel"]);
}

#[test]
fn long_description_wraps_and_ends_with_ellipsis() {
    let msg = long_text(400);
    let r = rows(&View { title: TITLE, message: &msg, users: &[], chosen: 0, notice: None, body: Body::Confirm, keys: KEYS }, COLUMNS);
    let message: Vec<&Vec<Span>> = r[1..1 + MESSAGE_ROWS].iter().collect();
    assert_eq!(r.len(), 1 + MESSAGE_ROWS + 2);
    assert!(text(message[MESSAGE_ROWS - 1]).ends_with('…'));
    for row in &r {
        assert!(width(row) <= COLUMNS as usize - 2, "{}", text(row));
    }
}

#[test]
fn wrap_reads_only_the_first_bytes_of_a_huge_message() {
    // Three rows show; a megabyte description costs a few KB per key, and what lies past the cap is
    // never read: here only spaces come before it, so the card shows the cut mark alone.
    let msg = format!("{}late", " ".repeat(1 << 20));
    assert_eq!(wrap(&msg, 40, 3), ["…"]);
    // A cut inside a multi-byte character keeps the text whole.
    let wide = "é".repeat(MESSAGE_MAX_BYTES);
    let w = wrap(&wide, 40, 3);
    assert_eq!(w.len(), 3);
    assert!(w[2].ends_with('…'));
}

fn picture_view<'a>(picture: Option<&'a Picture>, pairs: &'a [(&'static str, String)], message: &'a str) -> View<'a> {
    View {
        title: "Wi-Fi QR code",
        message,
        users: &[],
        chosen: 0,
        notice: None,
        body: Body::Picture(PictureView { picture, pairs }),
        keys: "Esc close",
    }
}

fn texts(rows: &[Vec<Span>]) -> Vec<String> {
    rows.iter().map(|r| text(r)).collect()
}

#[test]
fn picture_rows_order() {
    let pic = Picture::new(1, [true].into_iter()).unwrap();
    let pairs = [("Network", "Maison-Test".to_string()), ("Password", "fake-pass-1234".to_string())];
    let view = picture_view(Some(&pic), &pairs, "");
    assert_eq!(texts(&rows(&view, COLUMNS)), ["Wi-Fi QR code", "Network   Maison-Test", "Password  fake-pass-1234", "Esc close"]);
    assert_eq!(picture_after(&view), Some(0));
    assert_eq!(picture_after(&picture_view(None, &pairs, "Could not read the password")), None);
    let refusal = picture_view(None, &[], "Not connected to a Wi-Fi network");
    assert_eq!(texts(&rows(&refusal, COLUMNS)), ["Wi-Fi QR code", "Not connected to a Wi-Fi network", "Esc close"]);
    let open = picture_view(Some(&pic), &pairs[..1], "Open network, no password");
    assert_eq!(texts(&rows(&open, COLUMNS)), ["Wi-Fi QR code", "Network  Maison-Test", "Open network, no password", "Esc close"]);
}

#[test]
fn a_wide_password_wraps_by_width_never_cut() {
    let pic = Picture::new(1, [true].into_iter()).unwrap();
    let value: String = "漢字パスワード😀".chars().cycle().take(40).collect();
    let pairs = [("Network", "Maison-Test".to_string()), ("Password", value.clone())];
    let out = rows(&picture_view(Some(&pic), &pairs, ""), COLUMNS);
    let inner = usize::from(COLUMNS) - 2;
    let lines = texts(&out);
    let at = lines.iter().position(|l| l.starts_with("Password  ")).expect("the password row");
    let mut joined = String::new();
    for (i, line) in lines[at..lines.len() - 1].iter().enumerate() {
        assert!(line.width() <= inner, "{line:?} fits");
        assert!(!line.contains('…'), "never cut");
        let (pad, rest) = line.split_at(10);
        assert!(if i == 0 { pad == "Password  " } else { pad.trim().is_empty() }, "continuations are indented: {pad:?}");
        joined.push_str(rest);
    }
    assert_eq!(joined, value, "every character, in order");
    assert!(lines.len() - at > 2, "it took several rows");
}

/// A wrapped password is built in rows that never regrow: a regrowth would leave an unwiped copy of
/// the fragment behind.
#[test]
fn hard_wrap_rows_are_allocated_once() {
    let secret = "correct horse battery staple";
    for row in hard_wrap(secret, 7) {
        assert!(row.capacity() >= secret.len(), "a row that can regrow");
    }
}

#[test]
fn plain_drops_mnemonic_marks_and_keeps_doubled_ones() {
    assert_eq!(plain("_OK"), "OK");
    assert_eq!(plain("Save__as _now"), "Save_as now");
    assert_eq!(plain("plain"), "plain");
}
