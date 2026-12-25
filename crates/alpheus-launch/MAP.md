# alpheus-launch: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs             alpheus-launch — the bridge to the launcher that lives inside `alpheus-demon` (docs/features/launcher.md)
  main.rs            The `alpheus-launch` binary: the arguments parsed, one request sent, its answer the exit code
  args/              What was typed: the command line read into an `Invocation`, and the usage text
    end_arg.rs       `EndArg`, how a timed `--dnd on` ends as typed, and the two options that give it
    invocation.rs    `Invocation`, what one command line asks for, and the request it sends
    options.rs       The options that take a value: each checked as it is read, the words of a closed list among them
    parse.rs         The command line into an `Invocation`: the modes and the options around them, checked together
    timer.rs         The words after `--timer`: a duration as typed, or one of the timer's verbs
    usage.rs         The usage text of `alpheus-launch --help`
  client/            The request sent on the socket and its answer turned into the output and the exit code
    client_error.rs  `ClientError`, why an exchange with the daemon failed, and the exchange that tells it
    reply.rs         What the daemon's reply means for the person: the output and the exit code
    run.rs           The whole program: the arguments parsed, standard input read, one request sent, its answer the exit code
    too_old.rs       The refusals of a daemon older than this program: told apart from its other errors, and said naming the option
```
