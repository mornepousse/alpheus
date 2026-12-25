# alpheus-card: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs               The card the prompts of alpheus draw, one folder per role
  harden.rs            The card programs against dumps: the common hardening, one fixed word if it was refused
  log.rs               The card programs' one log line: a fixed word on stderr, after the program's name
  secret.rs            The card's password buffer: the common one, at the size polkit's helper reads
  card/                What the card says, row by row: its view, its spans of text and the picture it may hold
    body.rs            `Body`, what sits under the card's notice
    span.rs            `Span`, a piece of a row with its tone, and the wipe of the rows a card showed
    text.rs            The card's text cut to its columns: fitted, wrapped by display width, a label without its marks
    tone.rs            `Tone`, how a span of the card's text is inked
    users.rs           The row of the users who may answer, scrolled so the chosen one stays whole
    view.rs            What the prompt's card says, row by row, as spans of text with a tone
    picture/           `Picture`, a square grid of dark and light modules the card draws: a QR code, which is a secret
      picture_view.rs  `PictureView`, a picture card's body, and the rows of such a card
  input/               What the keys do to the password: a key, the field that reads it, the action it comes to
    action.rs          `Action`, what a key means once the field has read it
    key.rs             `Key`, a key as the card's field reads it
    field/             The card's input field: what the keys do to the password, the prompt text and the notice
      echo.rs          `Echo`, whether the field shows what is typed
      field_view.rs    `FieldView`, what the field lends to be drawn
      notice.rs        `Notice`, the one line the field shows above itself
      shown.rs         `Shown`, what the field draws of its answer
      stage.rs         `Stage`, where the entry of a new password is
  paint/               The card's pixels: the rows drawn in the theme's roles, and each tone's ink
    draw.rs            The card's pixels: a `popup_bg` surface, the rows' text in the theme's roles, the frame
    style.rs           What the card is drawn with: the font from bar.toml's `[font]`, the row height, the colour of each tone
  screen/              The card on screen: its turn among the prompts, the layer-shell loop that shows it, the driver behind it
    ask.rs             `Ask`, the answer to a program that asks for the card's turn
    body_kind.rs       `BodyKind`, the kind of card a view is
    driver.rs          `Driver`, the program behind a card
    keys.rs            The keys of a card: what a key is, what it means on each kind of card, and when Enter is held back
    next.rs            `Next`, what the shell does after a driver answered
    shell.rs           The card on screen: the Wayland half every prompt shares
    theme.rs           The card's fonts and colours, read from the user's configuration
    turn.rs            The turn of a card: one card on screen across alpheus, taken with an exclusive `flock`
    unavailable.rs     `Unavailable`, why no card can be shown
```
