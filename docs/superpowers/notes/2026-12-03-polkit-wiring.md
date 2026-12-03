# What the owner sets for the polkit agent

For the owner, 2026-12-03. alpheus does not edit the NixOS configuration repository: the change is
yours to make (`AGENTS.md`). Polkit accepts one agent per session, so the old one stops first.

## 1. The package and the unit

The flake package `alpheus-polkit` holds both binaries and `share/systemd/user/alpheus-polkit.service`
(its `ExecStart` is the store path). Add it to the packages that provide user units:

```nix
environment.systemPackages = [ inputs.alpheus.packages.${pkgs.system}.alpheus-polkit ];
systemd.packages = [ inputs.alpheus.packages.${pkgs.system}.alpheus-polkit ];
```

Use whichever of the two lines matches how alpheus's other user units are installed in nixos-config;
`systemd.packages` makes the unit known to the user manager.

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

## 4. What to check by hand

- `systemctl --user status alpheus-polkit` is active, and `ps -o rss,nlwp -C alpheus-polkit` shows one
  thread.
- `pkexec true` from a terminal shows the card; `Esc` cancels.
- The design's acceptance, on the X230t: the resident's `Anonymous:` and `Pss:` in
  `/proc/<pid>/smaps_rollup` against polkit-gnome's (7.2 MiB and 17.3 MiB), and the time from the
  request to the visible card (under 150 ms).
