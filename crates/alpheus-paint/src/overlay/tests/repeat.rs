use crate::overlay::repeat::bind_if_keyboard;

#[test]
fn a_seat_without_a_keyboard_is_refused_before_anything_is_bound() {
    let bound = std::cell::Cell::new(0);
    let bind = || {
        bound.set(bound.get() + 1);
        Ok(())
    };
    assert!(bind_if_keyboard(Some(false), bind).is_err());
    assert_eq!(bound.get(), 0, "the bind (and its Compose parse) ran for a seat with no keyboard");
    assert!(bind_if_keyboard(Some(true), bind).is_ok());
    assert!(bind_if_keyboard(None, bind).is_ok(), "an unknown seat is still tried");
    assert_eq!(bound.get(), 2);
}
