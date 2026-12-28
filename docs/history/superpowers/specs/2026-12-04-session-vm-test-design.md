# A VM test of the owner's session before a bump: design

Date: 2026-12-04. Status: approved by the owner in conversation; this document writes it down.

## Intent

Since v0.4.1, which the owner's NixOS configuration pins, `main` has gained a native polkit agent
(`alpheus-polkit`), a wallpaper drawn by the daemon (swaybg goes), the CPU spike fixes, and the lock
screen `alpheus-lock` (lock-v2, merged as `4bc1ce2d`). The owner wants proof, before bumping the
`alpheus` input of his configuration, that the update cannot shut him out of his own machine:

- a session that never unlocks (the lock refuses the right password, or dies and leaves nothing
  usable);
- a polkit password prompt that does not appear or does not accept the right password, so nothing
  that needs root can be done any more.

Those failures live in the assembly with the system (real PAM, the system polkit daemon and its
setuid helper, Mango, the user's services), which the existing suites never touch: the headless
harness is sway with private buses, and the lock tests use `alpheus-lock-fake`, never PAM. Only a
machine that boots the real configuration can show them.

## Goals

1. An automated NixOS VM test that boots the owner's real **x230t** configuration with `alpheus`
   replaced by the revision under test, drives the session and fails on any shut-out scenario.
2. The same build, started as an interactive VM, so the owner can look and try by hand.
3. Rerunnable before every future bump with one command.

## Non-goals

- Rendering on real hardware, GPU sessions, DisplayLink, NVIDIA, the P16 configuration.
- Measuring memory or CPU: the `memory` and `cpu` suites do that.
- Changing the owner's configuration. The VM layer applies changes on top of it; what the owner must
  later copy into `nixos-config` is reported, never written there.

## Anti-goals

- A private path, user name, password, host name or secret of the owner in this repository.
- A test that passes because the VM layer quietly fixes what the real configuration gets wrong (every change the layer makes is printed; see "What the VM layer changes").
- Any of this running on the owner's live session or machine: it runs in QEMU only, evaluated on the P16,
  run there or on pc-simu (KVM).

## Constraints

- The repository is meant to become public (private today); the owner's configuration is private. The configuration is an input
  supplied at run time, never referenced by path in the repository.
- AGENTS.md: never edit the owner's system configuration; never call a session tool for real
  (inside the VM guest is fine: it is a disposable machine, not the user's session).
- Lightness: nothing of this enters a package or the daemon. It is a test-only flake.
- `nixos-config` uses agenix secrets the VM cannot decrypt (no host key), disko with LUKS on the
  x230t, greetd with tuigreet on the x230t (autologin is the P16's), Mango as the session, hypridle and hyprlock, polkit-gnome as
  a user service.
- The x230t is AZERTY: `console.keyMap = "fr"` and xkb `layout = "fr"` forced in
  `hosts/x230t/default.nix` (the `us` of `console.nix` is only a default). The test types in that
  layout.

## Approaches considered

- **A. An automated NixOS test** (`pkgs.testers.runNixOSTest` or `nixosTest`) booting the real host
  configuration with a VM layer. Repeatable, covers exactly the shut-out fear. Costs
  real work; the main technical risk is Mango under software rendering in QEMU.
- **B. An interactive VM** (`nixos-rebuild build-vm` style) of the same configuration. Almost free,
  manual, not repeatable.
- **C. A reversible try on the x230t** (`nixos-rebuild test`, ssh and a TTY as escape hatch). Real
  hardware, free; rejected because the x230t is not on the owner's network.

**Chosen by the owner: A, then B** on the same build.

Where it lives, also chosen by the owner: **in alpheus, generic** (`tests/vm/`), with the host
configuration as an input, rather than in `nixos-config` (would need the owner to apply it) or in a
loose local flake (versioned nowhere). The scenario is useful to any NixOS user of alpheus.

## The design, as decided

### Shape

A separate flake at `tests/vm/flake.nix` (its own `flake.lock`, so the root flake gains no input)
with two inputs:

- `host`: a flake exposing `nixosConfigurations.<name>`; a placeholder by default, supplied with
  `--override-input host path:<the owner's config>`. The configuration name is a parameter
  defaulting to `x230t`.
- `alpheus`: the alpheus revision under test, defaulting to the parent repository
  (`path:../..`), overridable to any revision.

The `host` input's own `alpheus` input is made to follow the one under test, so the configuration
is built against the revision being validated. Mae's `flake.lock` is not touched.

Two outputs:

- `checks.x86_64-linux.session` — the automated test (A).
- `packages.x86_64-linux.interactive` (or the test's `driverInteractive`) — the same machine in a
  QEMU window (B).

The commands go into `tests/vm/README.md` and the Commands list of `AGENTS.md`.

**Where it runs (builder's call, recorded):** the host flake cannot be evaluated on pc-simu alone (it
has `git+file:///home/mae/Projects/...` and private `git+ssh` inputs that only the P16 resolves).
Evaluation happens on the P16; the VM runs there (KVM) or is built and run on pc-simu as a remote
builder. The P16's live session is never touched: the VM is a QEMU guest.

### What the VM layer changes: the target state

The test validates the configuration **as it will be after the bump** (owner's decision): when the
test passes, the owner copies the layer's "target" changes into `nixos-config` and switches. The
layer is a NixOS module (plus a Home Manager override for the user, whose name is a run-time
parameter) added on top of the host configuration. It has two parts, kept apart in the code and in
what the test prints at start.

**VM-only changes** (needed because it is a VM; never copied to `nixos-config`):

1. **Boot and disks:** the VM's own disk instead of disko/LUKS (`virtualisation` options).
2. **Secrets:** services that need agenix secrets (WireGuard, the local LLM MCP, the infra modules)
   are disabled; the user gets a fixed test password (not the owner's).
3. **Graphics:** a virtual GPU QEMU and wlroots agree on (virtio-gpu or bochs), software rendering
   for Mango if needed.
4. **Test data:** a `[wallpaper] dir` with a fictional test image, so the drawn background is
   exercised.

**Target changes** (the owner's to-do list for `nixos-config`, printed in full at the start of every
run and written to a file in the test's output; a change the configuration already has is listed as
"already there"):

1. **Lock**, as `docs/features/lock.md` § "Wiring, for the owner" lists it:
   `security.pam.services.alpheus-lock = {}`, the `alpheus-lock` package on the `PATH`, a
   `shell-ctl lock` subcommand (today's `home/scripts/shell-ctl.sh` has none) that runs
   `alpheus-lock`, and hypridle's `lock_cmd = shell-ctl lock` in its Home Manager file
   (`before_sleep_cmd = loginctl lock-session` unchanged).
2. **polkit:** `alpheus-polkit` installed and its user unit enabled; the `polkit-gnome` user service
   removed.
3. **Wallpaper:** `swaybg` no longer started (`restore-wallpaper` and the package), the daemon draws
   it.

What the layer must **not** change: PAM stacks other than adding the `alpheus-lock` service, the
polkit daemon's configuration and rules, hypridle's other settings, the compositor's configuration.
Those are what the test is for, and the owner's switch keeps them as they are.

### The scenario (A)

Each step takes a screenshot (QEMU) and fails with a fixed message naming the step.

1. **Session up:** the machine reaches the graphical session (the test logs in through tuigreet,
   then Mango starts), `alpheus-demon` runs, a bar layer surface is mapped.
2. **One polkit agent:** exactly one authentication agent is registered for the session. If
   `polkit-gnome` and `alpheus-polkit` both run, the test fails and says the configuration must drop
   one (the owner removes it; the test never does).
3. **One wallpaper:** no swaybg / wbg / swww process beside the daemon's background layer.
4. **Lock, wrong then right:** lock through `shell-ctl lock` (the path every trigger takes) and
   through `loginctl lock-session` (hypridle's path). A wrong password leaves it locked; the right one
   unlocks.
5. **Twenty failures:** twenty wrong passwords in a row, then the right one still unlocks (no
   faillock surprise).
6. **Layout and Caps Lock:** the password is typed in the configuration's layout, and with Caps Lock
   on the right password is refused then accepted once Caps Lock is off.
7. **Fail closed:** `kill -9` of `alpheus-lock` while locked; the session must stay locked
   (compositor still shows no unlocked content), then recovery from a TTY (log in on a VT, restart
   the lock or unlock the session) brings the session back.
8. **polkit, right then wrong:** `pkexec true` from the session; the prompt appears; the right
   password succeeds (exit 0); a second run with a wrong password fails cleanly (non-zero exit, the
   prompt closes, the session stays usable).

### Steps kept only if QEMU supports them well

The builder tries them and, if they are flaky in QEMU, moves them to the manual checklist of B:

- a monitor added or removed while locked (QEMU multi-head): every output stays covered;
- suspend and resume while locked, including whether the installed hypridle needs
  `inhibit_sleep = 3`.

### The interactive VM (B)

The same machine, started in a window, with a short checklist in the README: the steps above by
hand, plus the look of the bar, the prompt and the lock, and the two optional steps if they were
moved there.

## Left to the builder

- `runNixOSTest` vs `nixosTest`, how the test reaches the guest's Wayland session (the test driver's
  `send_chars`/`send_key` through QEMU, `wtype` inside the guest, or both) and how it detects
  "locked" and "unlocked" reliably (process state plus a screenshot or a layer-surface query).
- The exact list of agenix-dependent modules to disable, found by building the host in the VM layer.
- How to make the `host` input's `alpheus` follow the input under test (`inputs.host.inputs.alpheus.follows`
  or an override at run time).
- Timeouts generous enough for pc-simu without hiding a hang.

## Cost

Test-only, outside every package: no runtime cost. The run costs a VM boot on pc-simu (a few minutes);
heavy, run at `nice -n 19` like the other suites.
