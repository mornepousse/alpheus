# The session VM test

A NixOS VM test of a real host configuration, with alpheus replaced by the revision in this checkout.
It boots the host's own configuration (plus a thin VM layer), logs in, and drives the session: lock,
prompt, bar, polkit. Nothing here touches a live session: the guest is QEMU.

Design: `docs/history/superpowers/specs/2026-12-04-session-vm-test-design.md`.

## What it proves

1. the target changes report is printed first (what the host configuration would change, below);
2. `session up`: the compositor, the bar, the shell come up;
3. `one polkit agent`: one polkit agent runs, not two;
4. `one wallpaper`: no separate wallpaper setter runs (`swaybg`, `wbg`, `swww-daemon`): the daemon draws it;
5. `lock via shell-ctl`;
6. `lock via loginctl`;
7. `layout`: the session and the console use the same keyboard layout (the password steps type through it);
8. `twenty failures`: twenty wrong passwords do not unlock it;
9. `caps lock`: caps lock makes the right password a wrong one;
10. `fail closed`: the screen stays closed when the locker dies, and a TTY recovers it;
11. `polkit`: the right password, then a wrong one.

Two steps are not automated and are on the manual checklist below, because the VM cannot run them:

- hotplug while locked: a `virtio-vga` head is enabled only by a display front end (no QEMU monitor
  command does it), and forcing the connector on from the guest (`status` in sysfs) sends no hotplug
  uevent, so the compositor never sees the head;
- suspend while locked: after `system_wakeup` the guest's root shell never answers again, the
  `user.slice` thaw times out and the screen stays black, so nothing can be checked.

## Commands

`<host>` is the host flake (a directory with `nixosConfigurations`). It is given at run time and never
written into this repository.

```sh
tests/vm/run.sh <host> [--name x230t] [--on <ssh host>] [--out <dir>]   # the test
tests/vm/run.sh <host> --interactive                                    # build the interactive VM
```

`run.sh` always passes `--no-write-lock-file` (the host's `flake.lock` and `tests/vm/flake.lock` stay
unchanged), runs at `nice -n 19`, and copies the screenshots and reports into `--out` (default a fresh
`mktemp -d`, never under `tests/vm/`). The report starts with `target-changes.txt`.

`--alpheus path:<copy>` replaces the checkout under test, see the cost below.

### Where it runs

The host flake usually cannot be evaluated on a build machine alone: it has inputs only the owner's
laptop resolves. So evaluate on the laptop and build and run on the builder:

```sh
tests/vm/run.sh <host> --on <builder>     # --eval-store auto --store ssh-ng://<builder>
```

The VM needs KVM on the machine that runs it.

### What it costs

- The scenario takes about 2 to 3 minutes once built.
- `alpheus` is `path:../..`, so any edit under `tests/vm` changes the source and rebuilds all of
  alpheus (about 8 minutes). To iterate on the scripts, copy the repository once and point at it:
  `--alpheus path:<copy>`; edit the scripts in the checkout, not the copy.

## The interactive VM

`--interactive` builds `legacyPackages.x86_64-linux.interactiveFor.<name>` (for the default host,
also `packages.x86_64-linux.interactive`): the same machine as a QEMU window, to
look and try by hand. Run `result/bin/run-*-vm` (the printed store path). Log in as the host's user;
the VM layer's test password is in `lib.nix`.

## The two lists

The report prints two lists:

- **target changes**: what the VM layer changes that would also be right on the real machine (for
  example a unit the session needs). The owner applies these to the host by hand: they are notes, never
  edits. Each line carries a status: *already there* (the host has it), *added by the VM layer* (the
  host lacks it and the layer supplies it: copy it), *not applied by the layer* (the host has the
  piece but the layer could not change it: do it by hand), *absent* (the host has no such piece, so
  nothing to change). polkit-gnome is found only as a Home Manager user service: a host that
  declares it as a NixOS `systemd.user.services` gets *absent*, though the `one polkit agent` step
  still fails on two agents;
- **VM only**: what exists only to make the machine boot as a guest (the VM's own disk, memory and
  GPU, no WireGuard or secrets, a known password, copied dotfiles, a canary wallpaper). The report
  prints the full list; it is kept in `layer/vm-only.nix` and `report.nix`.

## Facts to keep in mind

- `[wallpaper]` lives in `launcher.toml`, not `bar.toml`.
- In the owner's host, `restore-wallpaper` must keep running `shell-ctl reload-bar`: that is what starts
  the bar.

## Manual checklist (in the interactive VM)

Every scenario step by hand, then what a script cannot judge:

- [ ] session up: bar visible, nothing doubled or cut at the edges;
- [ ] one polkit agent (`pgrep -c` on the agent), and `pkexec true` shows one prompt;
- [ ] one wallpaper, no flash of another colour while the bar starts;
- [ ] lock with the key bind, then with `loginctl lock-session`;
- [ ] the layout: type the password with the host's layout;
- [ ] twenty wrong passwords: still locked, no slowdown that looks stuck;
- [ ] caps lock shown in the lock, and gone once off;
- [ ] kill the locker (from a VT, `Ctrl+Alt+F2`, run `kill -9 $(pidof alpheus-lock)`): the screen stays
  closed; from the VT, start `alpheus-lock` again with the session's `WAYLAND_DISPLAY` to recover;
- [ ] polkit: the right password accepts, a wrong one shows the error and asks again;
- [ ] the look: the bar, the prompt card and the lock screen read well, margins equal on every side;
- On the real machine (x230t), because the VM cannot run them:
  - [ ] hotplug while locked: plug a second monitor while locked; it shows the lock, never the
    desktop, and the right password unlocks both;
  - [ ] suspend while locked: lock, `systemctl suspend`, wake with the lid or power key; the lock is
    on screen first, takes keys, and the right password unlocks;
  - [ ] suspend unlocked: `systemctl suspend`, wake; the lock is already up and no desktop frame shows
    on resume (the host's hypridle has no `inhibit_sleep`, so
    `before_sleep_cmd = loginctl lock-session` races the sleep).
