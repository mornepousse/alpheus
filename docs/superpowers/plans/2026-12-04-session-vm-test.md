# A VM test of the owner's session: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (in
> batches, as AGENTS.md § Token economy says) to implement this plan. Steps use checkbox
> (`- [ ]`) syntax for tracking.

**Goal:** a separate flake under `tests/vm/` that boots a user's real NixOS host configuration in
QEMU with alpheus replaced by the revision under test, drives the session, and fails on any way the
update could shut the user out (lock, polkit); the same machine also starts in a window by hand.

**Architecture:** `tests/vm/flake.nix` takes two inputs, `host` (a flake with
`nixosConfigurations`, a placeholder by default) and `alpheus` (`path:../..`), and makes
`host/alpheus` follow the revision under test. Each host configuration is extended with two NixOS
modules kept apart, `vm-only.nix` and `target.nix`, and handed to `runNixOSTest` as the node's type,
so the test machine *is* the host configuration plus the layer. The Python scenario is three files
concatenated (`keyboard.py`, `session.py`, `scenario.py`) after a header of values computed in Nix.

**Tech Stack:** Nix flakes (Nix 2.34), nixpkgs `testers.runNixOSTest` from the host's own nixpkgs,
the NixOS test driver (Python, QEMU, Pillow), Home Manager options of the host's user.

**Spec:** `docs/superpowers/specs/2026-12-04-session-vm-test-design.md`

## Global Constraints

- No private path, user name, password, host name (other than the default parameter `x230t` the
  spec fixes) or secret of the owner anywhere under `tests/vm/`, in `tests/vm/flake.lock`, in a
  commit message or a log line. The host configuration is an input given at run time only.
- Every run passes `--no-write-lock-file`: an override of `host` never reaches `tests/vm/flake.lock`.
- `tests/vm/flake.lock` is committed once, locking only the placeholder and public inputs (the spec
  gives the test flake its own lock; this is the approved exception to "never commit
  `flake.lock`"). The root `flake.lock` is never touched.
- The owner's `nixos-config` and its `flake.lock` are read, never written.
- The root flake gains no input and no output; nothing of `tests/vm/` enters a package.
- Nothing runs on the live session: QEMU guests only, evaluated on the P16, built and run there or
  on pc-simu (`--eval-store auto --store ssh-ng://<host>`), at `nice -n 19`.
- The layer never touches PAM stacks other than adding `alpheus-lock`, the polkit daemon's
  configuration or rules, hypridle's other settings, or the compositor's configuration.
- Each scenario step takes a QEMU screenshot named after it and fails with a fixed message naming
  the step.
- The fixed test password is `azqwm2`, the wrong one `azqwm3` (letters and a digit placed
  differently on AZERTY and QWERTY: a layout mistake cannot pass).
- English everywhere in the repository; commits `type(scope): …` with the session's trailers.

## Technical choices made here (the spec left them to the builder)

- **`runNixOSTest` with `node.type` replaced.** `nixos/lib/testing/nodes.nix` evaluates every node
  as `types.lazyAttrsOf config.node.type`, an internal option that is not read-only. The plan sets
  `node.type = (host.nixosConfigurations.<name>.extendModules { modules = [ qemu-vm.nix
  nixos-test-base.nix <nodes args module> ]; }).type`, so the node is the host's own evaluation
  (its `specialArgs`, overlays, Home Manager) plus the test base; `nodes.machine` then only imports
  the layer. Task 2 proves it; if it fails, the fallback is a hand-built driver over
  `extendModules … .config.system.build.vm` (same layer, same scenario) and the task says so.
- **The user is found, not named:** the layer takes the single `isNormalUser` of
  `users.users`; zero or several is an evaluation error naming the problem.
- **Driving the session:** keys through QEMU (`send_key`), translated for the guest's layout by
  `keyboard.py`; commands in the session through `systemd-run --user -M <user>@ --wait --pipe`
  (the user manager has `WAYLAND_DISPLAY` imported); root commands through `machine.succeed`.
- **Locked and unlocked:** the wallpaper is a generated solid `#12ab34` PNG (the canary). Unlocked:
  the canary covers most of the screen; locked: it covers none of it (the lock paints `bar_bg`,
  one 1x1 buffer). Measured with Pillow on the step's screenshot, plus `pgrep -x alpheus-lock`.
- **agenix:** no host key in the VM, so secrets do not decrypt. The layer empties
  `networking.wireguard.interfaces` and sets `age.identityPaths = [ ]`; other units that read a
  secret may fail, are listed in the VM-only part of the report, and are never asserted on.
- **Interactive (B):** `packages.x86_64-linux.interactive` is the test node's own
  `system.build.vm` (`checks.…session.nodes.machine.system.build.vm`): literally the same machine.
- **Overriding the user's own files without recursion:** the layer never redefines an option from
  its own value. hypridle gets `ExecStart = hypridle -c <rewritten copy>` (the copy is
  `replaceStrings` over `home.file.".config/hypr/hypridle.conf".text`); `shell-ctl` and
  `restore-wallpaper` are shadowed with `lib.hiPrio` wrappers; `launcher.toml` gets its `[wallpaper]`
  section from a Home Manager activation step after `linkGeneration` (VM-only).

## Review Focus

1. **The owner's path leaks into the repository** through a written `flake.lock` or a pasted
   command: the guardrail test of Task 1 and `--no-write-lock-file` in `run.sh` (Task 9).
2. **A green run that proves nothing:** the canary heuristic passes because the screenshot is black
   (Mango not drawing, wrong VGA). Task 2's "session up" asserts the canary is *present* before any
   lock step trusts its absence.
3. **A step that hangs instead of failing** (tuigreet never shows, pkexec waits for an agent that
   never comes): every wait has an explicit timeout (Task 4 `TIMEOUTS`) and fails with the step's
   message.
4. **The layer hides a real gap:** a target change already in the configuration is reported as
   "already there", one the layer adds as "added by the VM layer"; Task 3 tests both branches with
   a stub configuration.
5. **A host without one of the owner's pieces** (no `shell-ctl`, no hypridle, no polkit-gnome, a
   `us` layout): the layer skips what is absent and the report says "absent"; Task 3's stub
   configurations cover it, `keyboard.py` covers `us` and `fr` and refuses others by name.

---

## Batches

- [x] Lot 1 : skeleton, boot, target layer (Tasks 1–3)
- [x] Lot 2 : the lock (Tasks 4–6)
- [ ] Lot 3 : polkit, optional steps, the operator's surface (Tasks 7–9)

---

## Lot 1 — skeleton, boot, target layer

### Task 1: the flake skeleton, the keyboard map, the guardrail

**Files:**
- Create: `tests/vm/flake.nix`, `tests/vm/placeholder/flake.nix`, `tests/vm/keyboard.py`,
  `tests/vm/keyboard_test.py`, `tests/vm/flake.lock` (generated)
- Modify: `crates/alpheus-daemon/tests/guardrails.rs`

**Interfaces:**
- Produces: inputs `host` (default `path:./placeholder`), `alpheus` (`path:../..`,
  `inputs.nixpkgs.follows = "host/nixpkgs"`), `nixpkgs.follows = "host/nixpkgs"`,
  `host.inputs.alpheus.follows = "alpheus"`. Outputs: `checks.x86_64-linux.keyboard`, and
  `checks.x86_64-linux.session` / `packages.x86_64-linux.interactive` only when
  `host ? nixosConfigurations` (filled by Task 2).
- Produces: `keyboard.py` → `keys_for(text: str, layout: str) -> list[str]` (QEMU key names, e.g.
  `"shift-2"`), raises `ValueError("unsupported layout: <layout>")` for anything but `us` and `fr`.
- The placeholder flake has inputs `nixpkgs` (nixos-unstable) and `alpheus` (`path:../../..`) and no
  `nixosConfigurations`.

- [ ] **Step 1: Write the failing tests**

`tests/vm/keyboard_test.py` (plain asserts, run by `python3 -I`):

```python
assert keys_for("azqwm2", "us") == ["a", "z", "q", "w", "m", "2"]
assert keys_for("azqwm2", "fr") == ["q", "w", "a", "z", "semicolon", "shift-2"]
assert keys_for("AZ", "fr") == ["shift-q", "shift-w"]
try: keys_for("a", "de"); raise SystemExit("de accepted")
except ValueError as e: assert "unsupported layout: de" in str(e)
```

`guardrails.rs`: `the_vm_test_carries_no_private_path` — every file under `tests/vm/` (walked with
`std::fs`) contains none of `/home/`, `git+ssh`, `git+file`, `ssh://`, `.age"`; and
`tests/vm/flake.lock` has no node whose `locked.type` is `git` with a `file` URL or `path` with an
absolute `path`.

- [ ] **Step 2: Run them, see them fail**

Run: `python3 -I tests/vm/keyboard_test.py` → `ModuleNotFoundError`/`NameError`;
`nix develop -c cargo test -q -p alpheus-daemon --test guardrails the_vm_test` → fails (no
`tests/vm`).

- [ ] **Step 3: Implement `keys_for` and the two flakes**

`keys_for` maps the characters `a–z`, `A–Z`, `0–9`, `-`, `space` for `us` and `fr` (AZERTY: a↔q,
z↔w, m on `semicolon`, digits with `shift-`). `checks.keyboard` is a `runCommand` running
`python3 -I` on `keyboard.py` concatenated with `keyboard_test.py`. Generate `flake.lock` with
`nix flake lock ./tests/vm` (placeholder only).

- [ ] **Step 4: Run them, see them pass; prove they bite**

`nix build ./tests/vm#checks.x86_64-linux.keyboard` and the guardrail test pass. Mutations: swap
`a`/`q` in the `fr` table → the check fails; add a `/home/x` comment to `tests/vm/flake.nix` → the
guardrail fails. Revert both.

- [ ] **Step 5: Commit** — `test(vm): a flake skeleton for the session VM test`

### Task 2: the VM-only layer and "session up"

**Files:**
- Create: `tests/vm/lib.nix`, `tests/vm/layer/vm-only.nix`, `tests/vm/session.py` (first helpers),
  `tests/vm/scenario.py`
- Modify: `tests/vm/flake.nix`

**Interfaces:**
- Consumes: `keys_for` (Task 1).
- Produces: `lib.nix` → `mkSession { pkgs, nixpkgs, host, alpheus, name } -> test` (a
  `runNixOSTest` result); `flake.nix` exposes `legacyPackages.x86_64-linux.sessionFor.<name>` for
  every `host.nixosConfigurations` and `checks.…session = sessionFor.x230t`.
- Produces: the module argument `vmTest` passed to both layers:
  `{ user: str; password = "azqwm2"; wrongPassword = "azqwm3"; layout: str; canary = "#12ab34";
  wallpaperDir: path; alpheusPkgs: attrs }` (`layout` from `services.xserver.xkb.layout`, first
  entry).
- Produces: the script header (Python globals) `USER`, `PASSWORD`, `WRONG_PASSWORD`, `LAYOUT`,
  `CANARY_RGB = (0x12, 0xab, 0x34)`, `UID`.
- Produces: `session.py` → `step(name: str)` (context manager: screenshot `name`, on exception
  raise `Exception(f"step '{name}' failed: …")`), `type_text(text: str)` (via `keys_for(text,
  LAYOUT)`), `canary_fraction(shot: str, box: tuple[float,float,float,float]) -> float`.

- [ ] **Step 1: Write the failing scenario step**

`scenario.py`, step `session up`: wait for tuigreet on tty1 (`wait_until_tty_matches("1",
"Username")`), `type_text(USER)` + `ret`, `type_text(PASSWORD)` + `ret`; then
`wait_until_succeeds(f"pgrep -u {USER} -x alpheus-demon")`; then on a screenshot
`canary_fraction(shot, (0, 0.2, 1, 1)) > 0.9` (wallpaper drawn below the bar) and
`canary_fraction(shot, (0, 0, 1, 0.03)) < 0.5` (the bar covers the top edge).

- [ ] **Step 2: Run it, see it fail for the right reason**

Run: `nice -n 19 nix build ./tests/vm#checks.x86_64-linux.session --no-write-lock-file
--override-input host path:<config> -L` → evaluation fails (no `session` yet), then, once
`mkSession` exists without the layer, boot fails on disko/LUKS.

- [ ] **Step 3: Implement `mkSession` and `vm-only.nix`**

`node.type` as in "Technical choices"; `hostPkgs` and `extraPythonPackages = p: [ p.pillow ]`.
`vm-only.nix` sets, each with `lib.mkForce` where the host defines it:
`disko.enableConfig = false` (when the option exists), `virtualisation.{memorySize = 4096; cores =
4; qemu.options = [ "-vga none" "-device virtio-vga" ];}`, `WLR_RENDERER = "pixman"` and
`WLR_NO_HARDWARE_CURSORS = "1"` in `environment.sessionVariables`,
`networking.wireguard.interfaces = { }`, `age.identityPaths = [ ]`,
`users.users.${user}.{password = vmTest.password; hashedPassword = null; hashedPasswordFile =
null; initialHashedPassword = null;}`, the canary image (`runCommand` with ImageMagick:
`magick -size 1920x1080 xc:'#12ab34' $out/canary.png`) as `wallpaperDir`, and a Home Manager
activation entry after `linkGeneration` that replaces the `launcher.toml` symlink with a copy holding
`[wallpaper]\ndir = "<wallpaperDir>"` (replacing the whole `[wallpaper]` section if there is one). Boot
until it reaches the session; record the units that fail (`systemctl --failed`) in the VM-only
report list (Task 3 prints it).

- [ ] **Step 4: Run it, see it pass; prove it bites**

Same command → `session up` passes, screenshot in `result/`. Mutation: drop the `[wallpaper]`
activation entry → `canary_fraction … > 0.9` fails with "step 'session up' failed". Revert.

- [ ] **Step 5: Commit** — `test(vm): boot the host configuration and reach the session`

### Task 3: the target layer, the report, one agent, one wallpaper

**Files:**
- Create: `tests/vm/layer/target.nix`, `tests/vm/report.nix`, `tests/vm/report_test.nix`
- Modify: `tests/vm/lib.nix`, `tests/vm/scenario.py`, `tests/vm/flake.nix`

**Interfaces:**
- Consumes: `vmTest` (Task 2).
- Produces: `report.nix` → `targetReport { base, layered, pkgs } -> { text: str; json: drv }`;
  each entry `{ change: str; status: "already there" | "added by the VM layer" | "absent" }` for:
  `security.pam.services.alpheus-lock`; `alpheus-lock` on the PATH; `shell-ctl lock`; hypridle
  `lock_cmd = shell-ctl lock`; `alpheus-polkit` installed and enabled; polkit-gnome user service
  removed; `swaybg`/`restore-wallpaper` not started; `[wallpaper] dir` in `launcher.toml` (owner's
  decision, 2026-12-04: without it there is no background once swaybg goes). When the host's
  `restore-wallpaper` runs `matugen`, the report adds a warning line: "restore-wallpaper also
  generated the theme colours; without it the static fallback colours apply" (owner's decision:
  warn, do not change the test). A second list
  holds the VM-only changes. The scenario prints both first and writes them to
  `$out/target-changes.txt` and `$out/vm-changes.txt`.

- [ ] **Step 1: Write the failing tests**

`report_test.nix` (a `checks.x86_64-linux.report` evaluated against two stub `nixosSystem`s built
inside the test, no owner data): a stub with `security.pam.services.alpheus-lock = { }` reports
that entry "already there"; a stub without it reports "added by the VM layer"; a stub with no
`shell-ctl` reports "absent" for `shell-ctl lock`. Scenario steps `one polkit agent` (exactly one
of `polkit-gnome-authentication-agent-1`, `alpheus-polkit` running for `USER`, and, when
polkitd logs its registrations (it does not at its default level, so there is no "Registered" line
to require), they balance to one; else fail with
"two polkit agents: the configuration must drop one") and `one wallpaper` (no `swaybg`, `wbg`,
`swww-daemon` process).

- [ ] **Step 2: Run them, see them fail**

`nix build ./tests/vm#checks.x86_64-linux.report` → missing file. Session check → `one polkit
agent` fails (polkit-gnome and nothing else, or both).

- [ ] **Step 3: Implement `target.nix` and `report.nix`**

`target.nix`: `security.pam.services.alpheus-lock = { }`; `alpheus-lock` and `alpheus-polkit` in
the user's `home.packages`; `systemd.user.services.alpheus-polkit` from the package's unit
(`wantedBy = [ "graphical-session.target" ]`); `polkit-gnome-authentication-agent-1` disabled when
defined; a `lib.hiPrio` `shell-ctl` that runs `alpheus-lock` for `lock` and execs the original
(found in `home.packages` by name) otherwise; a `lib.hiPrio` `restore-wallpaper` that exits 0;
hypridle `ExecStart` on the rewritten config (`pidof hyprlock || hyprlock` → `shell-ctl lock`).
Each piece only when the host has what it changes.

- [ ] **Step 4: Run them, see them pass; prove they bite**

Report check and the three session steps pass. Mutation: stop disabling polkit-gnome → `one
polkit agent` fails with its message. Revert.

- [ ] **Step 5: Commit** — `test(vm): apply the target changes and report them`

---

## Lot 2 — the lock

### Task 4: lock and unlock, both paths

**Files:**
- Modify: `tests/vm/session.py`, `tests/vm/scenario.py`

**Interfaces:**
- Produces: `TIMEOUTS = {"login": 300, "lock": 30, "unlock": 30, "pkexec": 60}` (seconds);
  `in_session(cmd: str) -> str` (`systemd-run --user -M {USER}@ --wait --pipe --collect`);
  `wait_locked(step: str)` (`alpheus-lock` alive and `canary_fraction(full screen) < 0.01`);
  `wait_unlocked(step: str)` (no `alpheus-lock` and canary `> 0.9` below the bar);
  `enter_password(pw: str)` (`type_text` + `ret`).

- [ ] **Step 1: Write the failing steps** — `lock via shell-ctl`: `in_session("shell-ctl lock")`
  in the background, `wait_locked`, `enter_password(WRONG_PASSWORD)`, still locked after 5 s,
  `enter_password(PASSWORD)`, `wait_unlocked`. `lock via loginctl`: the same with
  `loginctl lock-session <session id of USER>` as root.
- [ ] **Step 2: Run, see them fail** (helpers missing).
- [ ] **Step 3: Implement the helpers.**
- [ ] **Step 4: Run, see them pass; mutation:** remove `security.pam.services.alpheus-lock` from
  `target.nix` → `lock via shell-ctl` fails at the right password ("step 'lock via shell-ctl'
  failed"). Revert.
- [ ] **Step 5: Commit** — `test(vm): lock and unlock through shell-ctl and loginctl`

### Task 5: twenty failures, layout and Caps Lock

**Files:** Modify: `tests/vm/scenario.py`

- [ ] **Step 1: Write the failing steps** — `twenty failures`: lock, 20 × `enter_password(
  WRONG_PASSWORD)` (each waits for the field to clear, ≤ `TIMEOUTS["unlock"]`), then the right one
  unlocks. `caps lock`: lock, `send_key("caps_lock")`, right password → still locked, `caps_lock`
  again, right password → unlocked. The layout is exercised by every `enter_password` (Task 1's
  map); this step also asserts `LAYOUT` equals the configuration's console keymap family
  (`fr`↔`fr`, `us`↔`us`), else fails "console and Wayland layouts differ".
- [ ] **Step 2: Run, see the caps step fail** before it toggles back (prove the check reads the
  state).
- [ ] **Step 3: Complete the steps.**
- [ ] **Step 4: Run, pass; mutation:** set `LAYOUT = "us"` in the header on an `fr` host → `lock via
  shell-ctl` never unlocks. Revert.
- [ ] **Step 5: Commit** — `test(vm): twenty failures and Caps Lock on the lock`

### Task 6: fail closed, recovery from a TTY

**Files:** Modify: `tests/vm/session.py`, `tests/vm/scenario.py`

**Interfaces:**
- Produces: `tty_login(vt: int)` (`send_key(f"ctrl-alt-f{vt}")`, wait for `login:`, type `USER`
  and `PASSWORD`).

- [ ] **Step 1: Write the failing step** — `fail closed`: lock, `kill -9` the `alpheus-lock` PID,
  then for 10 s every screenshot has canary `< 0.01` ("session unlocked after the locker died");
  then `tty_login(2)`, run `WAYLAND_DISPLAY=<the session's> XDG_RUNTIME_DIR=/run/user/{UID}
  alpheus-lock &`, `send_key("ctrl-alt-f1")`, `enter_password(PASSWORD)`, `wait_unlocked`. If Mango
  refuses the new locker (it exits 2), fail with "recovery: the compositor refuses a new locker".
- [ ] **Step 2: Run, see it fail** (helper missing).
- [ ] **Step 3: Implement `tty_login`.** The session's VT and `WAYLAND_DISPLAY` are read from
  `loginctl show-session` and `/run/user/{UID}`, not assumed.
- [ ] **Step 4: Run, pass; mutation:** skip the `kill -9` → the step's "locker died" premise check
  (`pgrep` must be empty after the kill) fails. Revert.
- [ ] **Step 5: Commit** — `test(vm): the session stays locked when the locker dies`

---

## Lot 3 — polkit, optional steps, the operator's surface

### Task 7: polkit, right then wrong

**Files:** Modify: `tests/vm/scenario.py`

- [ ] **Step 1: Write the failing step** — `polkit`: `in_session("pkexec true; echo rc=$?")` in the
  background; the prompt appears (canary drops in the screen's centre, `alpheus-polkit-prompt`
  runs); `enter_password(PASSWORD)` → output `rc=0` within `TIMEOUTS["pkexec"]`. Again with
  `WRONG_PASSWORD` (three tries if the prompt asks again, then Escape) → `rc` non-zero, no
  `alpheus-polkit-prompt` left, and `in_session("true")` still succeeds.
- [ ] **Step 2: Run, see it fail.** If `pkexec` from the user manager finds no agent (no session
  subject), switch to spawning through the compositor and say so in the commit body.
- [ ] **Step 3: Complete the step.**
- [ ] **Step 4: Run, pass; mutations:** mask `alpheus-polkit`
  (`systemd.user.services.alpheus-polkit.enable = false` in `target.nix`) → `one polkit agent`
  fails; for `polkit`, type the wrong password in the right phase → it fails. Revert.
- [ ] **Step 5: Commit** — `test(vm): pkexec through the polkit agent`

### Task 8: the optional steps, kept or moved

**Files:** Modify: `tests/vm/scenario.py`, `tests/vm/layer/vm-only.nix`; README checklist in
Task 9.

- [ ] **Step 1:** `hotplug while locked`: `virtio-vga` with `max_outputs=2`, enable the second
  head from the QEMU monitor while locked; both heads canary `< 0.01`.
- [ ] **Step 2:** `suspend while locked`: `systemctl suspend` as root, `send_monitor_command(
  "system_wakeup")`, still locked, right password unlocks; note whether hypridle needed
  `inhibit_sleep = 3`.
- [ ] **Step 3:** run each five times; a step that fails once without a code reason moves to the
  manual checklist (removed from `scenario.py`), and the commit body says which and why.
- [ ] **Step 4: Commit** — `test(vm): hotplug and suspend while locked` (or `docs(vm): …` if both
  moved).

### Task 9: run.sh, the interactive VM, the docs

**Files:**
- Create: `tests/vm/run.sh`, `tests/vm/README.md`
- Modify: `tests/vm/flake.nix`, `AGENTS.md` (Commands), `docs/features/lock.md` and
  `docs/features/polkit.md` (one line each pointing to `tests/vm/README.md`)

**Interfaces:**
- Produces: `run.sh <host flake path> [--name <config>] [--alpheus <flake ref>] [--on <ssh host>]
  [--interactive]`; always `--no-write-lock-file`, `nice -n 19`, `-L`; `--on` adds
  `--eval-store auto --store ssh-ng://<host>`; on success prints `result/target-changes.txt`.
  `packages.x86_64-linux.interactive` (and `interactiveFor.<name>`) = the session node's
  `system.build.vm`.

- [ ] **Step 1: Failing check:** `bash -n tests/vm/run.sh` and `run.sh` with no argument exits 2
  with a usage line; `run.sh /nonexistent` exits 2 "no flake at <path>".
- [ ] **Step 2: Implement `run.sh` and the `interactive` outputs.**
- [ ] **Step 3: README:** what it proves, the commands, where it runs (P16 eval, pc-simu run), the
  VM-only and target lists explained, the manual checklist (every scenario step by hand, the look of
  the bar, prompt and lock, plus any step Task 8 moved). AGENTS.md Commands gets the `run.sh` line.
- [ ] **Step 4: Verify:** a full `run.sh` on the owner's configuration (P16 eval, `--on pc-simu`)
  passes; `git status` shows `tests/vm/flake.lock` unchanged; the guardrail test passes.
- [ ] **Step 5: Commit** — `docs(vm): run the session VM test and its interactive machine`
