//! Tests of `tools_named`: a tool is named unless its key turns it off.

use crate::request::tools::{Tools, tools_named};
use alpheus_common::exec::argv::Argv;
use alpheus_config::commands::captures_config::CapturesConfig;

#[test]
fn each_key_names_its_own_tool() {
    let none = CapturesConfig { annotate: None, ocr: None, record: None, ..CapturesConfig::default() };
    assert_eq!(tools_named(&none), Tools::default());

    let named = Some(Argv::fixed(&["example-tool"]));
    let one = |config: CapturesConfig| tools_named(&config);
    assert_eq!(one(CapturesConfig { annotate: named.clone(), ..none.clone() }), Tools { annotate: true, ..Tools::default() });
    assert_eq!(one(CapturesConfig { ocr: named.clone(), ..none.clone() }), Tools { ocr: true, ..Tools::default() });
    assert_eq!(one(CapturesConfig { record: named, ..none.clone() }), Tools { record: true, ..Tools::default() });
}
