use super::*;

#[test]
fn a_grown_sentence_is_cut_again() {
    let sentence = format!("{} git {}", "mot".repeat(30), "fin".repeat(20));
    let lexicon = Lexicon::parse(&format!("git = {}\n", "grandmot ".repeat(500)));
    let pieces = prepare(&sentence, Some(&lexicon));
    assert!(pieces.len() > 1);
    assert!(pieces.iter().all(|p| p.len() <= alpheus_common::exec::MAX_INPUT), "{:?}", pieces.iter().map(String::len).collect::<Vec<_>>());
}

#[test]
fn without_a_lexicon_prepare_is_splitting() {
    assert_eq!(prepare("Une phrase assez longue pour rester seule.", None), ["Une phrase assez longue pour rester seule."]);
}
