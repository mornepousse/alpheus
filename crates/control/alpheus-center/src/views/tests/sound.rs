//! The Sound tab's whole screen at 80 by 24, as a snapshot.

use crate::app::center::testing::ready_app;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use std::time::Instant;

#[test]
fn the_sound_tab_at_80_by_24_matches_its_snapshot() {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    insta::assert_snapshot!("sound_tab", draw(&a, 80, 24).0.join("\n"));
}

/// A muted input reads `muted` after its percentage, in the rows and in the rail.
#[test]
fn a_muted_input_says_so() {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    a.data.audio = crate::state::loadable::Loadable::Ready({
        let mut s = a.data.audio.ready().unwrap().clone();
        s.sources[0].volume.muted = true;
        s
    });
    for (w, h, name) in [(80, 24, "sound_tab_muted_input"), (100, 28, "sound_tab_muted_input_rail")] {
        let all = draw(&a, w, h).0.join("\n");
        assert_eq!(all.matches("muted").count(), 1, "{w}x{h}:\n{all}");
        insta::assert_snapshot!(name, all);
    }
}
