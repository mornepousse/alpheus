# nmtui colors: a readable palette for newt tools

Date: 2026-12-01. Status: approved by the owner.

## Intent

The control center opens `nmtui` (Network tab, Wi-Fi `More…` through the managed window) and
`nmtui-edit` (`Edit connections`, VPN `More…`). Their features are fine; their look is not: newt's
default palette paints a flat blue root, a light grey window, a red title and a salmon selection
with light text, hard to read on the owner's terminal (foot, Catppuccin Mocha palette). The goal is
that these tools open readable, in the terminal's own colors, with nothing to configure.

## Goals

- Every tool the control center launches gets `NEWT_COLORS` set to the palette below, unless the
  user already set `NEWT_COLORS` or `NEWT_COLORS_FILE`.
- Zero cost while no tool is open: a constant string, no file, no config key.

## Non-goals

- The exact RGB colors of `theme.toml` (newt/S-Lang RGB support unverified; the terminal palette
  was tested and accepted).
- nmtui's fixed-size, centred dialogs.
- A custom `[quick] wifi_more` / `vpn_more` argv (for example `["foot", "-e", "nmtui"]`): the bar
  runs it as given, without the palette. Documented, not handled.

## Anti-goals

- Overriding a palette the user set themselves.
- A new dependency, thread, file or config key.

## Approaches considered

1. **Theme nmtui through `NEWT_COLORS` (chosen).** A few lines; keeps every nmtui feature; colors
   follow the terminal palette.
2. **Switch the default to another TUI.** Surveyed 2026-12-01: impala (well maintained, iwd only,
   conflicts with NetworkManager), wlctl (NetworkManager fork of impala, one main maintainer, last
   commit 2026-08-30, adds nothing over what alpheus already has), Gazelle (inactive since
   2026-04), nm-tui (Go, no users). Rejected: none is both maintained and better.
3. **Native Wi-Fi and VPN editing in the Network tab.** Fixes layout too, but a large project for
   what is a color problem. Rejected for now.

## Design

- In `crates/alpheus-center/src/external_tools.rs`, `ProcessLauncher::run` adds the palette to the
  child's environment (`Command::env`) when neither `NEWT_COLORS` nor `NEWT_COLORS_FILE` is present
  in alpheus's own environment. The decision is a small pure function (environment in, optional
  variable out) so it can be tested without launching anything.
- The environment is read by `app/run.rs` (`launcher`, through the existing `process_env`), which
  hands the decision to `ProcessLauncher`: the guardrail
  `nothing_but_the_real_entry_point_reads_the_process_environment` allows environment reads only
  there, so `external_tools.rs` reads none (changed during implementation; the plan had
  `ProcessLauncher::run` read it).
- It applies to every launched tool: only newt programs read the variable; wiremix, bluetui and
  systemd actions ignore it.
- newt ignores `NEWT_COLORS_FILE` whenever `NEWT_COLORS` is defined, even empty (`newt.c`,
  `newtInit`). A set-but-empty `NEWT_COLORS` therefore counts as "the user set it" and is left alone.

### The palette (validated by the owner on foot, Catppuccin Mocha)

Terminal color names, so it follows the terminal's palette; `default` keeps the terminal's
background. Every active or selected element is dark text on blue.

```
root=white,default;window=white,default;border=blue,default;shadow=default,default;
title=brightblue,default;button=white,gray;actbutton=black,blue;compactbutton=white,default;
checkbox=white,default;actcheckbox=black,blue;entry=white,black;disentry=gray,default;
label=white,default;listbox=white,default;actlistbox=black,blue;sellistbox=black,blue;
actsellistbox=black,blue;textbox=white,default;acttextbox=black,blue;helpline=gray,default;
roottext=gray,default;emptyscale=,black;fullscale=,blue
```

(Wrapped here for reading; in code it is one string with no whitespace.)

Facts found on the way: newt splits the variable on `;:\n\r\t ` and silently drops a malformed
entry, so a stray newline or space breaks an entry without error. A list row is drawn with one of
`listbox`, `actlistbox`, `sellistbox`, `actsellistbox` (`listbox.c`); nmtui's own lists are
plain newt listboxes (`nmt-newt-listbox.c`).

## Tests (written first, each proved to bite by a mutation)

- The palette is added when neither variable is set.
- It is not added when `NEWT_COLORS` is set, including set to an empty string.
- It is not added when `NEWT_COLORS_FILE` is set.
- The palette constant contains no whitespace, and every entry is `name=fg,bg` with a name newt
  knows.
- Session safety: tests use the pure function or the existing `FakeLauncher`; nothing runs
  `nmtui`.

## Docs to update

- `docs/features/` page of the control center (or the network page): the palette, how to override
  it, the `wifi_more` caveat.
- `CHANGELOG.md`.

## Left to the builder

- The exact name and place of the pure function and the constant.
- Whether the palette constant lives next to the launcher or in `alpheus-common`.
