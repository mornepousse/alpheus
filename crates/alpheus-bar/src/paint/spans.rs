//! `Spans`, the runs of columns a frame draws again, and the runs it skips around them.

/// Most runs of changed columns; more become one, from the first to the last.
pub(super) const MAX_SPANS: usize = 8;

/// Most runs of columns whose glyphs are not drawn: around and between the changed ones.
pub(super) const MAX_SKIPPED: usize = MAX_SPANS + 1;

/// Sorted, disjoint [start, end) runs of columns, at most `MAX_SKIPPED`.
#[derive(Clone, Copy, Default)]
pub(super) struct Spans {
    runs: [(u16, u16); MAX_SKIPPED],
    len: usize,
}

impl Spans {
    pub(super) fn as_slice(&self) -> &[(u16, u16)] {
        &self.runs[..self.len]
    }

    /// Adds [start, end), clamped to `columns`, merged with the runs it touches.
    pub(super) fn add(&mut self, start: u16, end: u16, columns: u16) {
        let (mut start, mut end) = (start.min(columns), end.min(columns));
        if start >= end {
            return;
        }
        let first = self.as_slice().iter().take_while(|r| r.1 < start).count();
        let past = first + self.as_slice()[first..].iter().take_while(|r| r.0 <= end).count();
        if past > first {
            (start, end) = (start.min(self.runs[first].0), end.max(self.runs[past - 1].1));
        } else if self.len == MAX_SPANS {
            let all = (start.min(self.runs[0].0), end.max(self.runs[self.len - 1].1));
            (self.runs[0], self.len) = (all, 1);
            return;
        }
        self.runs.copy_within(past..self.len, first + 1);
        self.runs[first] = (start, end);
        self.len = self.len + 1 - (past - first);
    }

    /// The columns outside every run widened by `margin`.
    pub(super) fn skipped(&self, margin: u16, columns: u16) -> Spans {
        let mut drawn = Spans::default();
        for &(start, end) in self.as_slice() {
            drawn.add(start.saturating_sub(margin), end.saturating_add(margin), columns);
        }
        let mut out = Spans::default();
        let mut at = 0;
        for &(start, end) in drawn.as_slice().iter().chain([&(columns, columns)]) {
            if at < start {
                (out.runs[out.len], out.len) = ((at, start), out.len + 1);
            }
            at = end;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_merge_clamp_and_stay_few() {
        let mut s = Spans::default();
        s.add(0, 3, 40);
        s.add(2, 6, 40);
        assert_eq!(s.as_slice(), [(0, 6)]);
        s.add(30, 45, 40);
        assert_eq!(s.as_slice(), [(0, 6), (30, 40)]);
        for k in 0..20 {
            s.add(8 + 2 * k, 9 + 2 * k, 60);
        }
        assert!(s.as_slice().len() <= MAX_SPANS);
        assert_eq!(s.as_slice().first().map(|x| x.0), Some(0));
    }

    #[test]
    fn only_the_glyphs_near_a_span_are_drawn() {
        let mut s = Spans::default();
        s.add(10, 13, 60);
        s.add(30, 31, 60);
        let hidden: Vec<(u16, u16)> = s.skipped(2, 60).as_slice().to_vec();
        assert_eq!(hidden, [(0, 8), (15, 28), (33, 60)]);
    }
}
