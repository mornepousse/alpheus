# alpheus-pinentry: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs         alpheus-pinentry: the pinentry gpg-agent starts for a PIN or a passphrase, drawn with the shared alpheus card
  main.rs        The pinentry gpg-agent starts (`pinentry-program`): Assuan on stdio, the card on screen
  log.rs         The pinentry's one log line: a fixed word on stderr, written by `alpheus_card::log` under this program's name
  card/          The card a line of gpg-agent asks for: its words, its driver and the program around it
    labels.rs    The card's words: its title, its prompt and its key hints, from gpg-agent's texts or the defaults
    pinentry/    The pinentry program: serves gpg-agent's lines and shows the card when one asks for it
      app.rs     The program around the driver: gpg-agent's lines served, the card asked, its turn, its deadline and its grace
  protocol/      gpg-agent's side: the Assuan grammar, the line reader and the session's state
    assuan.rs    Assuan's line format, the protocol gpg-agent speaks to a pinentry
    card_ask.rs  `CardAsk`, the card a line asks for
    got.rs       `Got`, what the line reader has for the session
    lines.rs     `Lines`, gpg-agent's lines as they come, bounded
    session.rs   What gpg-agent has said so far in one pinentry run, and what each of its lines asks for
    step.rs      `Step`, what the program does with a line
    texts.rs     `Texts`, gpg-agent's texts for the next card
```
