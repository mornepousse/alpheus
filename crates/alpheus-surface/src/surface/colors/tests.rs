use super::*;

/// Ten distinct roles, so a colour mapped to the wrong one shows.
fn theme() -> Theme {
    let c = |i: u8| Color::Rgb(i * 20, 255 - i * 20, i * 7);
    Theme {
        bg: c(1),
        fg: c(2),
        muted: c(3),
        red: c(4),
        green: c(5),
        yellow: c(6),
        blue: c(7),
        purple: c(8),
        cyan: c(9),
        orange: c(10),
        ..Theme::default()
    }
}

fn of(c: Color) -> Rgb {
    let Color::Rgb(r, g, b) = c else { unreachable!() };
    Rgb(r, g, b)
}

#[test]
fn reset_follows_the_side() {
    let t = theme();
    assert_eq!(rgb(Color::Reset, Side::Fg, &t), of(t.fg));
    assert_eq!(rgb(Color::Reset, Side::Bg, &t), of(t.bg));
}

#[test]
fn rgb_is_kept() {
    assert_eq!(rgb(Color::Rgb(1, 2, 3), Side::Fg, &theme()), Rgb(1, 2, 3));
    assert_eq!(rgb(Color::Rgb(1, 2, 3), Side::Bg, &theme()), Rgb(1, 2, 3));
}

#[test]
fn every_named_colour_maps_to_its_theme_role() {
    let t = theme();
    let want = [
        (Color::Black, t.bg),
        (Color::Red, t.red),
        (Color::Green, t.green),
        (Color::Yellow, t.yellow),
        (Color::Blue, t.blue),
        (Color::Magenta, t.purple),
        (Color::Cyan, t.cyan),
        (Color::Gray, t.fg),
        (Color::DarkGray, t.muted),
        (Color::LightRed, t.red),
        (Color::LightGreen, t.green),
        (Color::LightYellow, t.yellow),
        (Color::LightBlue, t.blue),
        (Color::LightMagenta, t.purple),
        (Color::LightCyan, t.cyan),
        (Color::White, t.fg),
    ];
    for (named, role) in want {
        assert_eq!(rgb(named, Side::Fg, &t), of(role), "{named:?}");
    }
}

#[test]
fn indexed_low_matches_named() {
    let t = theme();
    let ansi = [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
    ];
    for (n, named) in ansi.into_iter().enumerate() {
        assert_eq!(rgb(Color::Indexed(n as u8), Side::Fg, &t), rgb(named, Side::Fg, &t), "index {n}");
    }
}

#[test]
fn indexed_cube_and_ramp() {
    let t = theme();
    assert_eq!(rgb(Color::Indexed(16), Side::Fg, &t), Rgb(0, 0, 0));
    assert_eq!(rgb(Color::Indexed(231), Side::Fg, &t), Rgb(255, 255, 255));
    assert_eq!(rgb(Color::Indexed(232), Side::Fg, &t), Rgb(8, 8, 8));
    assert_eq!(rgb(Color::Indexed(255), Side::Fg, &t), Rgb(238, 238, 238));
    assert_eq!(rgb(Color::Indexed(196), Side::Fg, &t), Rgb(255, 0, 0), "6x6x6: 196 is the cube's pure red");
    assert_eq!(rgb(Color::Indexed(21), Side::Fg, &t), Rgb(0, 0, 255), "blue is the last component");
    assert_eq!(rgb(Color::Indexed(46), Side::Fg, &t), Rgb(0, 255, 0), "green is the middle one");
    assert_eq!(rgb(Color::Indexed(59), Side::Fg, &t), Rgb(95, 95, 95), "the first step above 0 is 95");
}

#[test]
fn a_role_that_is_not_rgb_falls_back_to_the_default_theme() {
    let t = Theme { red: Color::Red, bg: Color::Reset, ..theme() };
    let d = Theme::default();
    assert_eq!(rgb(Color::Red, Side::Fg, &t), of(d.red));
    assert_eq!(rgb(Color::Reset, Side::Bg, &t), of(d.bg));
}

fn cell(fg: Color, bg: Color, modifier: Modifier) -> Cell {
    let mut c = Cell::new("x");
    c.set_fg(fg).set_bg(bg).modifier = modifier;
    c
}

#[test]
fn reversed_swaps_fg_and_bg() {
    let t = theme();
    let s = cell_style(&cell(Color::Rgb(1, 2, 3), Color::Rgb(9, 8, 7), Modifier::REVERSED), &t);
    assert_eq!((s.fg, s.bg), (Rgb(9, 8, 7), Rgb(1, 2, 3)));
    let plain = cell_style(&cell(Color::Rgb(1, 2, 3), Color::Rgb(9, 8, 7), Modifier::empty()), &t);
    assert_eq!((plain.fg, plain.bg), (Rgb(1, 2, 3), Rgb(9, 8, 7)));
}

#[test]
fn dim_mixes_fg_halfway_to_bg() {
    let t = theme();
    let s = cell_style(&cell(Color::Rgb(200, 100, 0), Color::Rgb(0, 100, 100), Modifier::DIM), &t);
    assert_eq!((s.fg, s.bg), (Rgb(100, 100, 50), Rgb(0, 100, 100)));
    // Reversed first, then dim: the dimmed colour is the one that was the background.
    let r = cell_style(&cell(Color::Rgb(200, 100, 0), Color::Rgb(0, 100, 100), Modifier::DIM | Modifier::REVERSED), &t);
    assert_eq!((r.fg, r.bg), (Rgb(100, 100, 50), Rgb(200, 100, 0)));
}

#[test]
fn bold_and_underline_carry_over() {
    let t = theme();
    let s = cell_style(&cell(Color::Reset, Color::Reset, Modifier::BOLD | Modifier::UNDERLINED), &t);
    assert!(s.bold && s.underline);
    let s = cell_style(&cell(Color::Reset, Color::Reset, Modifier::empty()), &t);
    assert!(!s.bold && !s.underline);
}

#[test]
fn the_border_is_the_bars_own() {
    let roles = Roles { fg_dim: Rgb(200, 100, 50), bar_bg: Rgb(10, 20, 30), ..Roles::default() };
    assert_eq!(border(&Theme::from(roles)), roles.border_over(roles.bar_bg));
    let d = Roles::default();
    assert_eq!(border(&Theme::default()), d.border_over(d.bar_bg));
}
