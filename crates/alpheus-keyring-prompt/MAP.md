# alpheus-keyring-prompt: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                gcr's system prompter, so every gcr client asks for a password on the shared alpheus card
  main.rs               The program of gcr's system prompter, started by D-Bus on its two names
  log.rs                The keyring prompt's log lines: fixed words on stderr
  card/                 The card and the program around it: the keyring's card, its words and its driver
    before.rs           `Before`, what the program keeps before its first card
    effect.rs           `Effect`, what a step asks of the program, beyond the bus
    keyring.rs          `Keyring`, the prompter and its bus, kept to the bus contract
    labels.rs           The card's words: its title and its key hints, from the caller's properties or the defaults
    wire.rs             `Wire`, the bus as the program uses it; a fake in the tests
    app/                The keyring prompt program: serves gcr's calls, steps the prompter and shows the card
      settle.rs         The effects carried out on the loop: the card shown or hidden, its turn, its deadline, the idle exit
  prompt/               The prompter's state, kept apart from the bus and the card
    answer.rs           `Answer`, what the person answered on the card
    caller.rs           `Caller`, a prompt's callback: who asked, and the object it exports
    input.rs            `In`, one event the prompter is given
    kind.rs             `Kind`, what a prompt asks for: a password or a confirmation
    out.rs              `Out`, what the prompter asks to be written on the bus or done to the card
    prompter.rs         The state of gcr's prompter (`org.gnome.keyring.internal.Prompter`), pure: no bus, no card
    props.rs            The properties of one gcr prompt: what the caller sends and what the prompter sends back
    variant.rs          `Variant`, the values a prompt property takes
  wire/                 What goes over the session bus: the prompter's connection and the encrypted password exchange
    bus/                gcr's prompter on the session bus: the names, the object, the calls in and the replies out
      calls.rs          The messages the bus sends: the calls to the bus daemon and to a caller's callback, and an error reply
      connect_error.rs  `ConnectError`, why the bus could not be served
      decode.rs         A message read: a call decoded into what the prompter is given, an owner that vanished, a failed check
    exchange/           gcr's `sx-aes-1` secret exchange: the typed password reaches gnome-keyring encrypted
      base64.rs         Base64, standard alphabet, padded: the encoding of the key file's values
      hkdf.rs           HKDF-SHA256 with an empty salt and no info, into a wiped buffer
```
