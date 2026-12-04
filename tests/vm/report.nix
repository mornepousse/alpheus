# targetReport: what the layer changes on top of a host configuration to reach the state after the
# bump, each change tagged "already there" (the host has it), "added by the VM layer" (the owner's
# to-do list), "not applied by the layer" (the layer could not make it) or "absent" (the host lacks
# the piece the change would touch).
# `base` is the host's own configuration, `layered` the same with the layer.
{ base, layered, pkgs, user }:
let
  inherit (pkgs) lib;

  hm = cfg: if user != null && cfg ? home-manager then cfg.home-manager.users.${user} or null else null;
  packagesOf = cfg: cfg.environment.systemPackages ++ (if hm cfg != null then (hm cfg).home.packages else [ ]);
  # The package that wins the profile: among same-named ones, the lowest priority number (hiPrio).
  find = cfg: name:
    let matches = lib.sort (a: b: (a.meta.priority or 5) < (b.meta.priority or 5)) (lib.filter (p: lib.getName p == name) (packagesOf cfg));
    in if matches == [ ] then null else lib.head matches;
  textOf = p: if p == null then "" else builtins.unsafeDiscardStringContext (p.text or "");
  hypridleConf = cfg:
    let
      h = hm cfg;
      keys = if h == null then [ ] else lib.filter (k: h.home.file ? ${k}) [ ".config/hypr/hypridle.conf" "${h.xdg.configHome}/hypr/hypridle.conf" ];
    in
    if keys == [ ] then null else h.home.file.${lib.head keys}.text or "";
  polkitGnome = cfg: let h = hm cfg; in if h == null then null else h.systemd.user.services.polkit-gnome-authentication-agent-1 or null;
  launcherToml = cfg:
    let
      h = hm cfg;
      f = if h == null then null else h.xdg.configFile."alpheus/launcher.toml" or null;
      read = builtins.tryEval (
        if f == null then ""
        else if (f.text or null) != null then f.text
        else builtins.readFile f.source
      );
    in
    if read.success then read.value else "";

  execStart = cfg: let h = hm cfg; in if h == null then null else h.systemd.user.services.hypridle.Service.ExecStart or null;

  entry = change: present: done:
    {
      inherit change;
      status =
        if !present then "absent"
        else if done base then "already there"
        else if done layered then "added by the VM layer"
        else "not applied by the layer";
    };

  restoreText = textOf (find base "restore-wallpaper");
  entries = [
    (entry "security.pam.services.alpheus-lock" true (c: c.security.pam.services ? alpheus-lock))
    (entry "alpheus-lock on the PATH" true (c: find c "alpheus-lock" != null))
    (entry "shell-ctl lock runs alpheus-lock" (find base "shell-ctl" != null)
      (c: lib.hasInfix "alpheus-lock" (textOf (find c "shell-ctl"))))
    (entry "hypridle lock_cmd = shell-ctl lock" (hypridleConf base != null)
      # The layer leaves the file alone and points the service at a rewritten copy.
      (c: lib.hasInfix "lock_cmd = shell-ctl lock" (hypridleConf c) || execStart c != execStart base))
    (entry "alpheus-polkit installed and enabled" true
      (c: (c.systemd.user.services.alpheus-polkit.wantedBy or [ ]) != [ ]))
    (entry "polkit-gnome user service removed" (polkitGnome base != null)
      (c: (polkitGnome c).Install.WantedBy or [ ] == [ ]))
    (entry "restore-wallpaper no longer starts swaybg (it must still run shell-ctl reload-bar, which starts the bar)" (find base "restore-wallpaper" != null)
      (c: !(lib.hasInfix "swaybg" (textOf (find c "restore-wallpaper")))))
    (entry "launcher.toml [wallpaper] dir (without it there is no background once swaybg goes)" true
      # The layer writes it from an activation step, which is not in the file set.
      (c: lib.hasInfix "[wallpaper]" (launcherToml c) || (hm c != null && (hm c).home.activation ? vmTestWallpaper)))
  ];
  # What the layer cannot keep of a host script that did more than start a setter.
  warnings = lib.optional (lib.hasInfix "matugen" restoreText)
    "restore-wallpaper also generated the theme colours; without it the static fallback colours apply";

  # Changes a VM needs and a real machine does not: never copied to the host configuration.
  vmOnly = [
    "the VM's own disk instead of the host's disk layout (disko is turned off when present)"
    "4096 MB of memory, 4 cores, a virtio GPU, software rendering for the compositor (WLR_RENDERER=pixman)"
    "no WireGuard interface and no secret identity: services that read a secret may fail"
    "a fixed test password for the user, not the real one"
    "the host's dotfiles that link to a checkout outside the store become copies of the host flake's files"
    "a launcher.toml [wallpaper] with a folder holding a solid test image and its colour, remembered as the last pick (the whole [wallpaper] section is replaced, other keys in it are dropped)"
  ];

  line = e: "${e.status}: ${e.change}";
  text = ''
    Target changes (to copy into the host configuration):
    ${lib.concatMapStringsSep "\n" (e: "  " + line e) entries}
    ${lib.concatMapStringsSep "\n" (w: "  warning: " + w) warnings}

    VM-only changes (never copied):
    ${lib.concatMapStringsSep "\n" (v: "  " + v) vmOnly}
  '';
in
{
  inherit entries warnings text;
  vmText = lib.concatMapStringsSep "\n" (v: v) vmOnly + "\n";
  targetText = lib.concatMapStringsSep "\n" line entries + "\n" + lib.concatMapStringsSep "\n" (w: "warning: " + w) warnings + "\n";
  json = pkgs.writeText "target-changes.json" (builtins.toJSON { inherit entries warnings; });
}
