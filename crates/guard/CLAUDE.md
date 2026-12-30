# guard: the security prompts

You are working on **guard**: the programs that ask for a secret or a yes, each a short-lived
layer-shell card, plus the polkit agent that starts one.

- Crates: `alpheus-lock` (lock screen, PAM), `alpheus-polkit` (the resident agent),
  `alpheus-polkit-prompt`, `alpheus-keyring-prompt`, `alpheus-pinentry`, `alpheus-wifi-qr` (the
  cards), `alpheus-card` (what the cards draw), `alpheus-polkit-request` (the request the agent
  hands its card), `alpheus-guard-tests` (end-to-end and guardrail tests only).
- May use: `crates/core/` only. Never the shell (`crates/shell/`) or the control center
  (`crates/control/`): the layer check (`cargo test -q -p alpheus-arch`) refuses it.
- A change that needs another group (a new helper in core, a shell behaviour) is not made here:
  say what it needs and stop.
- Secrets: a password lives in the card's `Secret` (mlocked, zeroed); it is never logged, never put
  on a command line, never in a fixture.
- Tests of a batch here: `nix develop -c cargo test -q -p alpheus-lock -p alpheus-polkit
  -p alpheus-polkit-prompt -p alpheus-keyring-prompt -p alpheus-pinentry -p alpheus-wifi-qr
  -p alpheus-card -p alpheus-polkit-request`; the headless and private-bus suites of
  `alpheus-guard-tests` once at the end, on the build machine.
- Feature pages: `docs/features/lock.md`, `polkit.md`, `keyring-prompt.md`, `network.md` (the
  Wi-Fi QR card).
