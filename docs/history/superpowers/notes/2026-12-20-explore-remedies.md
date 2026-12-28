# Exploring the existing: the remedies

Step 3 of `docs/superpowers/specs/2026-12-20-explore-existing-design.md`. The four grids, read at
`906412cc` (v0.4.11): `2026-12-20-explore-speed.md`, `-recovery.md`, `-change-cost.md`,
`-install.md`. Their weak and broken rows grouped into remedies, by value for the owner and for a
stranger. Nothing here is decided: the owner picks.

## Ordered by value

| # | Remedy | Rows it answers | Cost class | What it changes |
|---|---|---|---|---|
| E1 | **The daemon survives a panic.** Catch an unwinding panic around the loop's `dispatch` (`startup.rs:755`) and restart in place with the existing `exec_self`, at most once a minute; past that, exit as today | recovery: a panic outside the guarded surfaces (main loop, resources reader, quick panel, popups, bubbles, OSD) ends the daemon, and the compositor autostart `install.md` recommends never restarts it | static | the bar, notifications and every bound key come back by themselves instead of vanishing until the next login |
| E2 | **`settings.toml` is never lost.** An unreadable file raises a `config_errors` bubble and is not written over; the write goes through a temporary file, `fsync`, then rename; keys this version does not know are kept | recovery: unreadable file overwritten at the first change in the center (`features/settings/mod.rs:118`); a crash leaves it empty; a rollback drops newer keys | static | the saved settings survive a typo, a crash and a downgrade |
| E3 | **`install.md` says the truth.** The download block follows the version (it still says `v=0.4.7`, and the site serves it); a check in `site/check.sh` or the release procedure fails when it lags; the Mod+Escape lock bind says the lock is built from source with its PAM file; an Upgrade and an Uninstall section; a fallback bind for when the daemon is down | install: broken rows 1 and 2; upgrade and uninstall undocumented; `alpheus-launch` with no daemon exits 3 silently | config | a stranger installs the current version and does not bind a missing program |
| E4 | **Merges never land red.** Put `typos` and `node` in the dev shell, and one script (`tests/pre-merge.sh`) that runs the CI's policy, fmt, clippy and the site tests; the merge procedure runs it before every push to `main` | change cost: 15 of the last 30 runs on `main` failed, 10 of them real faults (typos, fmt, a comment rule, the site manifest) that CI saw only after the merge; 7 in policy, which cannot run locally today | ci | `main` stays green; no follow-up fix commit after a merge |
| E5 | **The packages carry what the daemon needs to start.** Ship the two fonts the flake already bundles (or Recommend them), Suggest `upower` and `polkitd`; the CI's package test starts the daemon headless once | install: no font recommended and the daemon does not start without a monospace one; CI only runs `ldd` and `alpheus-launch --help` | config, ci | a stranger's first start draws a bar instead of exiting |
| E6 | **The control center draws as soon as its data arrives.** Wake the TUI's turn when a reader sends, instead of waiting out the 100 ms `TURN` (`alpheus-center/src/app/run.rs:297`) | speed: the only weak row; screen settles at ~136 ms on pc-simu, likely over 400 ms on the X230t | static | Super+A feels instant on the potato; no new timer |
| E7 | **A polkit card dies with its resident.** Set the parent-death signal when the prompt starts (`alpheus-polkit/src/prompt.rs:28`) | recovery: an orphaned card keeps the keyboard until Escape | static | no stuck card after a crash |
| E8 | **Silent failures said once.** Mod+A without a terminal (foot) raises a bubble instead of logging "opened"; a missing Nerd Font raises the same `config_errors` bubble as a bad `bar.toml`; `pw-dump` without PipeWire backs off to an hour instead of 30 s forever | install: weak rows on foot, Nerd Font (icon-only modules draw blank), 2,880 attempts a day | static, resident (less) | a stranger learns what is missing; one wake-up an hour instead of 120 |
| E9 | **Tests that do not flake.** One minute-guard helper shared by both suites (three copies today), the 12 unguarded wake-up tests moved onto it, `wallpaper::hot_plugged_output_gets_the_wallpaper` fixed | change cost: 6 of the 15 failures were wake-up counts on a loaded runner | test | fewer red runs that are nobody's fault |
| E10 | **A shorter nix job.** Run `nix build` only on tags and the release, since `distro` tests everything on each push; or build the dependencies once in a derivation the five packages share (touches `flake.lock` if done with crane: owner's call) | change cost: 27 min of 37, five derivations recompiling every dependency with fat LTO | ci | CI answers in about 11 minutes instead of 27 |

## Left as rows only

- Test gaps where the code looks right (an output unplugged under the quick panel or the notepad, a
  scale change with the launcher open, a private system bus restarted at the same address).
- A failed display-profile save leaves `displays.toml.tmp`.
- `alpheus-lock` and `alpheus-wifi-qr` not shipped in the packages (a packaging choice; the lock
  needs a PAM service file).
- Workspaces on river and labwc show a permanent "–"; `wm-set` defaults fail at the first click.
- 20 production files within 5% of the 800-line ceiling; the long-function list at 41 (93 on
  2026-12-11).
- The X230t's figures for the speed grid, pending until it is reachable.
