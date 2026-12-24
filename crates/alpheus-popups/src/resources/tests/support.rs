//! What the resources popup's tests share: rows read back and rings built from samples.

use crate::resources::series::series;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_config::modules::resources::resource_item::ResourceItem;
use alpheus_sources::resources::{history::History, readings::Resources, sample::Sample};

/// The text of each row, without its trailing blanks.
pub(super) fn row_texts(b: &Boxed) -> Vec<String> {
    b.rows.iter().map(|g| g.text().trim_end().to_string()).collect()
}

/// A `Resources` that has been given `samples`, oldest first (so its ring and its latest sample
/// are those).
pub(super) fn resources_with_history(samples: &[Sample]) -> Resources {
    let mut r = Resources::default();
    for s in samples {
        r.push(*s);
    }
    r
}

/// A ring holding the one sample `s`.
pub(super) fn history_of_one(s: Sample) -> History {
    resources_with_history(&[s]).history
}

/// The newest point of the item's first series, for a ring holding only `s`.
pub(super) fn newest_point_of(item: ResourceItem, s: Sample) -> Option<u16> {
    *series(item, 0, &history_of_one(s))[0].last().expect("a series is never empty")
}
