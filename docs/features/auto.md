# Automatic behaviours

Opt-in behaviours of the desktop, each switched on by its own key of the `[auto]` table of
`bar.toml`. A key that is left out costs nothing: no source, no watch, no timer, no wake-up. The
keys and their bounds are in [Configuration](../configuration.md#auto).

What alpheus did is kept in memory only: a restart forgets it. What you did by hand is never undone,
and what you undid is never redone.
