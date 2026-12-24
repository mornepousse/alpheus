use alpheus_launcher_kit::symbols::line::Line;
use alpheus_launcher_kit::symbols::lookup::rows;
use alpheus_launcher_kit::symbols::set::Set;

/// The Nerd table's English lines, as the tables' own tests read them.
const EN: Set = Set::Nerd;

fn parsed(set: Set) -> Vec<Line<'static>> {
    rows(set).map(|(_, en, _)| en).collect()
}

/// The ids the generator drops for a code point are aliases of the kept row: `:nf bathtub` and
/// `:nf euro` find the rows whose kept ids are `nf-fa-s15` and `nf-fa-eur`.
#[test]
fn a_dropped_id_is_found_as_an_alias() {
    use crate::matching::ranker::Ranker;
    use crate::matching::source::Source;
    use std::collections::HashMap;
    for (needle, kept, alias) in [("nf bathtub", "nf-fa-s15", "nf-fa-bathtub"), ("nf euro", "nf-fa-eur", "nf-fa-euro")] {
        let line = parsed(EN).into_iter().find(|l| l.name == kept).unwrap_or_else(|| panic!("{kept} is no row"));
        assert!(line.keywords.split('|').any(|k| k == alias), "{kept} lacks {alias}: {line:?}");
        let hits = Ranker::new().rank_symbols(needle, 20, true, &HashMap::new());
        let found = hits.iter().any(
            |h| matches!(h.source, Source::Symbol(r) if alpheus_launcher_kit::symbols::lookup::shown(r).is_some_and(|l| l.name == kept)),
        );
        assert!(found, "{needle:?} does not list {kept}");
    }
}
