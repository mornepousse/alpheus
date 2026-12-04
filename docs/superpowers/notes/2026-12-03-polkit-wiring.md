# What the owner sets for the polkit agent

For the owner, 2026-12-03. alpheus does not edit the NixOS configuration repository: the change is
yours to make (`AGENTS.md`). Polkit accepts one agent per session, so the old one stops first.

## 1. The package and the unit

The flake package `alpheus-polkit` holds both binaries and `lib/systemd/user/alpheus-polkit.service`
(its `ExecStart` is the store path). `systemd.packages` is required: it is what puts the unit in the
user manager's unit path. `environment.systemPackages` is optional, only to put the binaries on PATH.

```nix
systemd.packages = [ inputs.alpheus.packages.${pkgs.system}.alpheus-polkit ];
# optional, for PATH only:
environment.systemPackages = [ inputs.alpheus.packages.${pkgs.system}.alpheus-polkit ];
```

## 2. Stop polkit-gnome's agent

Remove (or set to `false`) whatever starts it. With the usual snippet:

```nix
# remove
systemd.user.services.polkit-gnome-authentication-agent-1 = { ... };
```

A one-off switch without a rebuild: `systemctl --user disable --now polkit-gnome-authentication-agent-1`.

## 3. Enable the unit under `graphical-session.target`

The unit file carries `WantedBy=graphical-session.target`, but NixOS needs it enabled explicitly:

```nix
systemd.user.services.alpheus-polkit = {
  wantedBy = [ "graphical-session.target" ];
};
```

(Nothing else: `PartOf`, `After` and `Restart` come from the unit; exit 3 is not restarted.)

## 4. The session must hand the display to the user manager

The unit needs `WAYLAND_DISPLAY` in the user manager and `graphical-session.target` reached. In the
compositor's startup, before that target starts: `systemctl --user import-environment WAYLAND_DISPLAY`
(or `dbus-update-activation-environment --systemd WAYLAND_DISPLAY`). Without it the resident never
starts, or exits 3 and is not restarted. An old agent launched from the compositor's autostart is
removed there, not with `systemctl`.

## 5. What to check by hand

- `systemctl --user status alpheus-polkit` is active, and `ps -o rss,nlwp -C alpheus-polkit` shows one
  thread.
- `pkexec true` from a terminal shows the card; `Esc` cancels.
- One successful authentication end to end: real PAM, real helper, the right password, `pkexec true`
  runs.
- One wrong password, then the right one: the card says so, stays up, and the second try succeeds.
- `Tab` to another identity, if the machine has one (several admin users), and an answer for it.
- The first prompt after a fresh boot, polkitd not yet started (the resident must activate it:
  `systemctl status polkit` before the first `pkexec`, then the card appears and the unit never
  reached its start limit).
- The design's acceptance, on the X230t: the resident's `Anonymous:` and `Pss:` in
  `/proc/<pid>/smaps_rollup` against polkit-gnome's (7.2 MiB and 17.3 MiB), and the time from the
  request to the visible card (under 150 ms).
