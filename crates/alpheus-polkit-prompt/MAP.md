# alpheus-polkit-prompt: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs             The authentication card of alpheus-polkit: the helper's line protocol and the identities
  main.rs            The prompt's program: the request on stdin, the exit status says how it went
  log.rs             The prompt's one log line: a fixed word on stderr, written by `alpheus_card::log` under this program's name
  card/              The card: who may authenticate, its words, its driver and the program around it
    accounts.rs      `Accounts`, the account database the identities are resolved against
    identities.rs    The user names a request may authenticate as, from polkit's identities
    labels.rs        The polkit card's own words: the title and the key hints, which `alpheus-card` takes as text
    system.rs        `System`, the machine's accounts, read through libc
    polkit/          The prompt program's driver: one request in, the card shown, the helper's answer out
      app.rs         The program around the driver: the request read from stdin, the card connected, its turn asked
  helper/            `polkit-agent-helper-1`: its lines, the answer it reads, one run of it, and the conversation over its runs
    conversation.rs  Which helper session is current, and what a readable helper means for it
    event.rs         `Event`, what the conversation tells the card
    line.rs          The line protocol of polkit's authentication helper, as libpolkit-agent speaks it
    line_buffer.rs   `LineBuffer`, the helper's output joined into lines, bounded
    response.rs      The answer written to the helper: one line, never longer than the helper reads
    session.rs       One conversation with polkit's authentication helper, over its socket or as a setuid child
```
