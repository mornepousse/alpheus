# alpheus-polkit: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs          The resident authentication agent of alpheus: it registers with polkitd and starts the prompt
  main.rs         The resident's program: the exit status says why it ended (0 asked to stop, 1 restart me, 3 not here)
  log.rs          The resident's one log line: a fixed word on stderr
  polkitd/        What is spoken with polkitd: the registration, and the agent's dispatch of its calls
    agent.rs      The agent's dispatch: polkitd's calls in, effects out
    effect.rs     `Effect`, what the loop must do after a call or an exit
    register.rs   Registering with polkitd: which session to register for, the calls, and what a failure means
  process/        The processes: the resident and its loop, and the prompt child it starts for each request
    prompt/       The prompt child: started, watched, stopped and reaped
      outcome.rs  `PromptOutcome`, how the prompt ended, read from its exit status
    resident/     The resident's loop: one `poll` on the bus, the signalfd and the prompt's pidfd, no timeout
      poll.rs     The resident's loop: one `poll` with no timeout, and what each wake does
```
