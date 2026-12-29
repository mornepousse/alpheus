use crate::overlay::redraw::{Redraw, plan_configure, plan_redraw, pool_size};

#[test]
fn redraw_resizes_on_a_new_size_and_waits_for_the_first_configure() {
    assert_eq!(plan_redraw((495, 330), (495, 330), true), Redraw::Draw);
    assert_eq!(plan_redraw((495, 330), (495, 330), false), Redraw::Wait, "never draw before the first configure");
    assert_eq!(plan_redraw((495, 330), (496, 330), true), Redraw::Resize(496, 330), "a scale change rounds the box anew");
    assert_eq!(plan_redraw((495, 330), (495, 154), false), Redraw::Resize(495, 154), "a size change is sent even before configure");
}

#[test]
fn a_configure_with_another_size_is_obeyed() {
    assert_eq!(plan_configure((495, 330), (495, 330)), None, "the size asked: nothing to change");
    assert_eq!(plan_configure((495, 330), (0, 0)), None, "0 × 0: the client's choice, i.e. what it asked");
    assert_eq!(plan_configure((800, 330), (640, 330)), Some((640, 330)), "a smaller output than the one the box was sized for");
    assert_eq!(plan_configure((495, 330), (640, 0)), Some((640, 330)), "a 0 dimension keeps what was asked");
}

#[test]
fn pool_size_carries_two_frames_and_a_scrim_share_per_output() {
    assert_eq!(pool_size(1024, 0), 2048, "no scrim at all: just the two box buffers");
    assert_eq!(pool_size(1024, 3), 2048 + 192, "one 64-byte share per output's scrim");
    // SlotPool rounds every slot up to 64 bytes: a frame that is not a multiple of 64 must be
    // counted rounded, or the second buffer does not fit and the pool doubles.
    assert_eq!(pool_size(1000, 1), 2 * 1024 + 64);
}
