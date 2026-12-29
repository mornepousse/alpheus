//! Tests of the calendar's rows, with their snapshots.

use crate::calendar::{
    locale::MONDAY,
    popup::Calendar,
    tests::support::{SUNDAY, TODAY, snapshot},
};

#[test]
fn october_2026_with_monday_first_puts_the_1st_under_thursday() {
    let rows = Calendar::new(&TODAY, MONDAY, false).render();
    assert_eq!(rows.len(), 8, "title, weekdays, five weeks (October 2026 needs no sixth), the keys");
    assert!(rows.iter().all(|g| g.width() == 20));
    assert_eq!(rows[0].text(), "    October 2026    ");
    assert_eq!(rows[1].text(), "Mo Tu We Th Fr Sa Su");
    assert_eq!(rows[2].text(), "          1  2  3  4", "1 October 2026 is a Thursday");
    assert_eq!(rows[3].text(), " 5  6  7  8  9 10 11");
    assert_eq!(&rows[3].styles()[..3], "AA.", "today inverted, its two cells");
    assert_eq!(rows[6].text(), "26 27 28 29 30 31   ", "the last week");
    insta::assert_snapshot!("october_2026_monday_first", snapshot(&rows));
}

#[test]
fn the_calendar_names_its_keys_on_its_last_row() {
    let c = Calendar::new(&TODAY, MONDAY, false);
    let rows = c.render();
    let last = rows.last().expect("rows");
    assert_eq!(last.text().trim(), "← → month");
    assert!(last.styles().trim_matches('.').chars().all(|s| s == 'm'), "dim: {}", last.styles());
    let wide = Calendar::new(&TODAY, MONDAY, true).render();
    assert_eq!(wide.last().expect("rows").text().trim(), "← → month", "with week numbers too");
}

#[test]
fn october_2026_with_sunday_first_puts_the_1st_under_thursday() {
    let rows = Calendar::new(&TODAY, SUNDAY, false).render();
    assert_eq!(rows[1].text(), "Su Mo Tu We Th Fr Sa");
    assert_eq!(rows[2].text(), "             1  2  3");
    assert_eq!(rows[3].text(), " 4  5  6  7  8  9 10");
    insta::assert_snapshot!("october_2026_sunday_first", snapshot(&rows));
}

#[test]
fn week_numbers_show_the_iso_week_of_each_rows_monday() {
    let c = Calendar::new(&TODAY, MONDAY, true);
    assert_eq!(c.size(), (23, 8));
    let rows = c.render();
    assert_eq!(rows[1].text(), "   Mo Tu We Th Fr Sa Su");
    assert_eq!(rows[2].text(), "40           1  2  3  4");
    assert_eq!(&rows[2].styles()[..2], "mm", "muted");
    assert_eq!(rows[6].text(), "44 26 27 28 29 30 31   ");
    assert_eq!(rows.len(), 8, "no week row without a day of the month, then the keys");
    // Sunday first: the row of Sunday 4 October shows the week of Monday 5 (41).
    let rows = Calendar::new(&TODAY, SUNDAY, true).render();
    assert_eq!(rows[2].text(), "40              1  2  3");
    assert_eq!(rows[3].text(), "41  4  5  6  7  8  9 10");
    insta::assert_snapshot!("week_numbers_column", snapshot(&Calendar::new(&TODAY, MONDAY, true).render()));
}

#[test]
fn today_is_inverted_only_in_its_own_month() {
    let mut c = Calendar::new(&TODAY, MONDAY, false);
    let inverted = |c: &Calendar| c.render().iter().map(|g| g.styles().matches('A').count()).sum::<usize>();
    assert_eq!(inverted(&c), 2);
    assert!(c.scroll(12));
    assert_eq!((c.shown.year, c.shown.month), (2027, 10));
    assert_eq!(inverted(&c), 0, "the 5th of October 2027 is not today");
    assert!(c.scroll(-11));
    assert_eq!(inverted(&c), 0, "November 2026 neither");
    assert!(c.scroll(-1));
    assert_eq!(inverted(&c), 2);
    insta::assert_snapshot!(
        "today_inverted_only_in_its_month",
        snapshot(&{
            let mut next = Calendar::new(&TODAY, MONDAY, false);
            next.scroll(1);
            next.render()
        })
    );
}

/// The height follows the shown month: 4 weeks (February 2027 starts on a Monday, Monday first),
/// 5 (October 2026), 6 (August 2026); `size` and `render` agree, whatever the first day.
#[test]
fn the_height_follows_the_weeks_of_the_month() {
    for (months, first_day, weeks) in [(4, MONDAY, 4), (4, SUNDAY, 5), (0, MONDAY, 5), (0, SUNDAY, 5), (-2, MONDAY, 6), (-2, SUNDAY, 6)] {
        let mut c = Calendar::new(&TODAY, first_day, true);
        c.scroll(months);
        assert_eq!(c.size().1, 3 + weeks, "{months:+} months, first day {first_day}");
        assert_eq!(c.render().len(), usize::from(c.size().1), "render and size agree");
    }
    let mut feb = Calendar::new(&TODAY, MONDAY, false);
    feb.scroll(4);
    let rows = feb.render();
    assert_eq!(rows[0].text(), "   February 2027    ");
    assert_eq!(rows[5].text(), "22 23 24 25 26 27 28", "the fourth and last week");
    assert_eq!(rows.len(), 7, "title, weekdays, four weeks, the keys");
    insta::assert_snapshot!("february_2027_four_weeks", snapshot(&rows));
}

#[test]
fn a_month_that_spans_six_weeks_has_six_rows() {
    // August 2026: Saturday the 1st, 31 days, Monday first: six week rows.
    let mut c = Calendar::new(&TODAY, MONDAY, true);
    c.scroll(-2);
    let rows = c.render();
    assert_eq!(rows[0].text(), "      August 2026      ");
    assert_eq!(rows[2].text(), "31                 1  2", "1 August 2026: ISO week 31");
    assert_eq!(rows.len(), 9, "title, weekdays, six weeks, the keys");
    assert_eq!(rows[7].text(), "36 31                  ", "Monday the 31st, alone on the sixth row");
    insta::assert_snapshot!("a_month_spanning_six_weeks", snapshot(&rows));
}

#[test]
fn render_normalises_out_of_range_fields() {
    // `shown.month` and `first_day` are public fields: a caller setting
    // them directly to something out of the documented range must not
    // make render() panic (MONTHS index, u8 overflow in the rotation
    // arithmetic).
    let mut c = Calendar::new(&TODAY, MONDAY, false);
    c.shown.month = 0;
    c.first_day = 255;
    c.render();
    c.shown.month = 13;
    c.first_day = 200;
    c.render();
}
