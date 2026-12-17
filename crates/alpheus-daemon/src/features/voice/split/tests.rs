use super::*;

#[test]
fn ends_at_marks() {
    let p = sentences(
        "Le noyau démarre en deux secondes. Ensuite le réseau se connecte tout seul ! Est-ce fini ? Presque… Une dernière étape; puis la fin arrive.",
    );
    assert_eq!(
        p,
        [
            "Le noyau démarre en deux secondes.",
            "Ensuite le réseau se connecte tout seul !",
            // under 20 bytes, each joins the next
            "Est-ce fini ? Presque…",
            "Une dernière étape;",
            "puis la fin arrive.",
        ]
    );
}

#[test]
fn abbreviations_numbers_and_initials_do_not_end() {
    let p = sentences("M. Dupont lit la page p. 12 du manuel, etc. puis il compte 3.14 avec J. Martin, e.g. en silence.");
    assert_eq!(p.len(), 1, "{p:?}");
}

#[test]
fn lists_and_titles_end_at_the_line() {
    let p = sentences("Courses du samedi matin\n- du pain frais du matin\n- des pommes bien mûres\n");
    assert_eq!(p, ["Courses du samedi matin", "- du pain frais du matin", "- des pommes bien mûres"]);
}

#[test]
fn a_blank_line_ends_a_piece() {
    let p = sentences("Un premier paragraphe sans point final\n\nUn second paragraphe sans point non plus");
    assert_eq!(p.len(), 2);
}

#[test]
fn whitespace_collapses() {
    assert_eq!(sentences("Un\t\t texte   avec des  espaces partout."), ["Un texte avec des espaces partout."]);
}

#[test]
fn short_pieces_join_the_next() {
    let p = sentences("Oui. Le reste de la phrase est plus long que vingt octets.");
    assert_eq!(p.len(), 1);
    assert!(p[0].starts_with("Oui. Le reste"));
}

#[test]
fn long_pieces_are_cut_at_a_comma_else_a_space() {
    let words = "mot ".repeat(100);
    let with_comma = format!("{}, {}", words[..246].trim_end(), &words[..150]);
    let p = sentences(&with_comma);
    assert!(p.len() >= 2 && p.iter().all(|s| s.len() <= MAX_PIECE), "{p:?}");
    assert!(p[0].ends_with(','), "{:?}", p[0]);
    let long = "abcdefg ".repeat(50);
    let p = sentences(long.trim());
    assert!(p.len() >= 2 && p.iter().all(|s| s.len() <= MAX_PIECE));
    assert!(p.iter().all(|s| s.split(' ').all(|w| w == "abcdefg")), "a cut before a space, not inside a word");
}

#[test]
fn a_piece_with_no_space_is_cut_on_a_char_boundary() {
    let text = "é".repeat(200);
    let p = sentences(&text);
    assert!(p.len() >= 2 && p.iter().all(|s| s.len() <= MAX_PIECE));
    assert_eq!(p.concat(), text);
    let cut = cut(&text, MAX_PIECE);
    assert_eq!(cut.concat(), text);
    assert!(cut.iter().all(|s| s.len() <= MAX_PIECE));
}

#[test]
fn empty_text_has_no_piece() {
    assert!(sentences("").is_empty());
    assert!(sentences("  \n\n ").is_empty());
}

#[test]
fn a_line_wrapped_inside_a_sentence_joins_the_next() {
    let text = "La lecture découpe le texte en phrases avant de les\nenvoyer au moteur, et chaque phrase est lue sans im-\nportance pour la mise en page d'origine.";
    assert_eq!(
        sentences(text),
        [
            "La lecture découpe le texte en phrases avant de les envoyer au moteur, et chaque phrase est lue sans importance pour la mise en page d'origine."
        ],
        "a wrap is no break, and a hyphen that cut a word goes"
    );
}

#[test]
fn a_hyphen_before_a_capital_stays_and_joins() {
    assert_eq!(sentences("Une lettre écrite par Jean-\nPierre hier soir."), ["Une lettre écrite par Jean-Pierre hier soir."]);
}

#[test]
fn a_line_ending_on_a_comma_goes_on() {
    assert_eq!(
        sentences("Pour finir la lecture du jour,\nVoici la dernière phrase du texte."),
        ["Pour finir la lecture du jour, Voici la dernière phrase du texte."]
    );
}

#[test]
fn a_wrapped_list_item_joins_but_items_stay_apart() {
    let p = sentences("- du pain frais acheté chez le\n  boulanger du coin\n- des pommes bien mûres\n");
    assert_eq!(p, ["- du pain frais acheté chez le boulanger du coin", "- des pommes bien mûres"]);
}

#[test]
fn a_blank_line_is_never_crossed() {
    let p = sentences("Un premier paragraphe sans point final\n\nsuivi d'un second en minuscule");
    assert_eq!(p, ["Un premier paragraphe sans point final", "suivi d'un second en minuscule"]);
}
