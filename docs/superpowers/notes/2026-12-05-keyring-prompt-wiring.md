# What the owner sets for the keyring prompt and the pinentry

For the owner, 2026-12-05. alpheus does not edit the NixOS configuration repository: the changes are
yours to make (`AGENTS.md`). The option names below were read in the nixpkgs your flake pins
(`nixos/modules/services/desktops/gnome/gnome-keyring.nix`, `.../gcr-ssh-agent.nix`,
`nixos/modules/programs/gnupg.nix`) and in your configuration; nothing was run on your session.

## 1. The packages

The flake package `alpheus-keyring-prompt` holds the program and the activation files
`share/dbus-1/services/org.gnome.keyring.SystemPrompter.service` and `...PrivatePrompter.service`
(their `Exec` is the store path). `alpheus-pinentry` holds the pinentry.

```nix
services.dbus.packages = [ inputs.alpheus.packages.${pkgs.stdenv.hostPlatform.system}.alpheus-keyring-prompt ];
programs.gnupg.agent.pinentryPackage = inputs.alpheus.packages.${pkgs.stdenv.hostPlatform.system}.alpheus-pinentry;
```

`pinentryPackage` replaces `pkgs.pinentry-gnome3` in `modules/apps/systeme/gnupg.nix`.
`alpheus-pinentry` has no `flavors` attribute, so the gnupg module stops adding gcr to
`services.dbus.packages` by itself (it does that only for a `gnome3` flavour).

## 2. Remove gcr's activation files

With activation files for one bus name in several directories, dbus-daemon takes the first
directory in `/etc/dbus-1/session.conf`; NixOS lists one directory per package in the order the
modules build `services.dbus.packages`, which is not something to count on, so gcr's must go. Two
options add `pkgs.gcr` (gcr 3, the one that ships `org.gnome.keyring.SystemPrompter.service` and
`PrivatePrompter.service`):

- `services.gnome.gnome-keyring.enable = true;` (`modules/socle/common.nix`): its module sets
  `services.dbus.packages = [ pkgs.gnome-keyring pkgs.gcr ]` unconditionally. You cannot remove one
  element of that list from another module, and you want to keep gnome-keyring (secrets, PAM, the
  wrapper).
- `programs.gnupg.agent` with a pinentry of the `gnome3` flavour (`pkgs.pinentry-gnome3`): gone with
  step 1.

So gcr itself loses the two files, through an overlay (the program `gcr-prompter` and the rest of
gcr stay, nothing else uses the files):

```nix
nixpkgs.overlays = [
  (final: prev: {
    gcr = prev.gcr.overrideAttrs (old: {
      postInstall = (old.postInstall or "") + ''
        rm -f $out/share/dbus-1/services/org.gnome.keyring.SystemPrompter.service \
              $out/share/dbus-1/services/org.gnome.keyring.PrivatePrompter.service
      '';
    });
  })
];
```

(An overlay rebuilds gcr and what depends on it. The alternative, `services.dbus.packages =
lib.mkForce [ ... ]`, replaces the whole list including dbus's own entries: not recommended.)

## 3. The duplicate SSH agent

`services.gnome.gcr-ssh-agent.enable` defaults to the value of `services.gnome.gnome-keyring.enable`,
so a `gcr-ssh-agent` user socket and service run beside gpg-agent, which already serves SSH
(`enableSSHSupport = true` in `gnupg.nix`, the card's authentication key):

```nix
services.gnome.gcr-ssh-agent.enable = false;
```

## 4. The session must hand its environment to the bus

D-Bus activation starts `alpheus-keyring-prompt` from the session bus's activation environment, and
the program needs `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` there. Without them it finds no compositor
and every prompt is answered "no", with only a fixed word in the journal (`no Wayland session`): gnome-keyring then refuses to unlock and a client sees a cancelled prompt.

Your `home/mango/session-start.sh` already runs
`dbus-update-activation-environment --systemd DISPLAY WAYLAND_DISPLAY ...` before
`mango-session.target`, which covers `WAYLAND_DISPLAY`. `XDG_RUNTIME_DIR` is normally already in the
user bus's environment (the user manager sets it); to make it certain, add it to both lists of that
script (`systemctl --user import-environment ...` and `dbus-update-activation-environment ...`), or
run once: `dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_RUNTIME_DIR`. A bus
started before the compositor needs this call once the compositor is up.

## 5. The lock fix lands with this branch

The shipped polkit prompt (on `main`) had the keyboard-under-lock problem: a card asked for while
the screen was locked took the keyboard, hidden under the lock, so the password typed for the lock
screen went to the card and the lock got no keys at all. It is fixed on this branch, in `alpheus-card` (commits
`eb414c47` and `324e3fb7`: the card takes the keyboard only once the compositor has presented it), so
the polkit prompt, the pinentry and the keyring prompt all get it when you take the branch.

## 6. What to check by hand after a switch

- `busctl --user status org.gnome.keyring.SystemPrompter` during a prompt: the `Comm` is
  `alpheus-keyring` (the name cut to 15 characters), not `gcr-prompter`. `Exe` stays empty: the
  program sets `PR_SET_DUMPABLE` 0, which hides its `/proc` links. The name is gone again about five
  seconds after the prompt (the program exits when idle).
- NixOS turns each package of `services.dbus.packages` into a `<servicedir>` entry of
  `/etc/dbus-1/session.conf`, so gcr's files are not under `/run/current-system/sw`. List every
  directory the bus searches and the prompter files in them:
  `for d in $(grep -o '<servicedir>[^<]*' /etc/dbus-1/session.conf | cut -d'>' -f2); do grep -l Prompter "$d"/*.service 2>/dev/null; done`
  prints alpheus's two files only, none from a `gcr-*` store path (also check
  `~/.local/share/dbus-1/services`, which `<standard_session_servicedirs/>` adds).
- The pinentry path: `grep pinentry-program ~/.gnupg/gpg-agent.conf /etc/gnupg/gpg-agent.conf` names
  `alpheus-pinentry`; `(echo GETPIN; sleep 60) | alpheus-pinentry` (on the session, no card
  needed) draws the card and `Esc` cancels. A bare `echo GETPIN |` would end at the end of stdin,
  before the card shows.
- `echo test > /tmp/t && gpg --clearsign /tmp/t` with the card in: the card asks for the PIN, the
  signature is made.
- Unlock: lock and unlock the keyring (`secret-tool lookup ...`, or a client such as the SMB mount)
  and see the card ask for the login password; a wrong one is refused and asked again on the same card.
- `ssh-add -L` still shows `cardno:...` and `echo $SSH_AUTH_SOCK` is gpg-agent's socket.
- The design's acceptance numbers (memory, binary size) are measured on the X230t, in a disposable
  session (`docs/history/superpowers/specs/2026-12-05-keyring-prompt-design.md`).
