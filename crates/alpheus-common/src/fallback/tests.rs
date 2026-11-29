use super::*;

#[test]
fn a_surface_that_cannot_open_falls_back_to_the_terminal_only_with_one() {
    assert_eq!(on_failure(true), Fallback::Terminal);
    assert_eq!(on_failure(false), Fallback::Message);
}
