//! `FrameBatch`, the switches' draws coalesced into one per frame.

/// The switches' draws, coalesced: a state's answer marks the box and asks one frame callback, and
/// the box is drawn then, once for every answer adopted meanwhile.
#[derive(Debug, Default)]
pub(super) struct FrameBatch {
    asked: bool,
    dirty: bool,
}

impl FrameBatch {
    /// A change to show. True: no frame is pending, one is to be asked.
    pub(super) fn changed(&mut self) -> bool {
        self.dirty = true;
        !std::mem::replace(&mut self.asked, true)
    }

    /// The asked frame came. True: a change still waits to be drawn.
    pub(super) fn frame(&mut self) -> bool {
        self.asked = false;
        std::mem::take(&mut self.dirty)
    }

    /// The box was rendered, whatever asked for it: every change so far is in it.
    pub(super) fn drawn(&mut self) {
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::FrameBatch;

    #[test]
    fn the_panel_is_drawn_once_for_the_answers_of_a_batch() {
        let mut batch = FrameBatch::default();
        let asked = (0..16).filter(|_| batch.changed()).count();
        assert_eq!(asked, 1, "one frame callback for sixteen answers");
        assert!(batch.frame(), "the frame draws them");
        assert!(!batch.frame(), "and nothing is left");
    }

    #[test]
    fn an_answer_after_the_frame_asks_another() {
        let mut batch = FrameBatch::default();
        assert!(batch.changed());
        assert!(batch.frame());
        assert!(batch.changed(), "the last frame is over");
        assert!(batch.frame());
    }

    #[test]
    fn a_draw_for_another_reason_leaves_the_frame_nothing_to_do() {
        let mut batch = FrameBatch::default();
        assert!(batch.changed());
        batch.drawn(); // a key press redrew the box first
        assert!(!batch.frame(), "already on screen");
    }
}
