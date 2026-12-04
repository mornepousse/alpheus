# targetReport: what the layer changes on top of a host configuration to reach the state after the
# bump, each change tagged "already there" (the host has it), "added by the VM layer" (the owner's
# to-do list) or "absent" (the host lacks the piece the change would touch).
# `base` is the host's own configuration, `layered` the same with the layer.
{ base, layered, pkgs }:
let
  inherit (pkgs) lib;

  normal = lib.attrNames (lib.filterAttrs (_: u: u.isNormalUser) base.users.users);
  user = if normal == [ ] then null else lib.head normal;
  hm = cfg: if user != null && cfg ? home-manager then cfg.home-manager.users.${user} or null else null;
  packagesOf = cfg: cfg.environment.systemPackages ++ (if hm cfg != null then (hm cfg).home.packages else [ ]);
  find = cfg: name: lib.findFirst (p: lib.getName p == name) null (packagesOf cfg);
  textOf = p: if p == null then "" else builtins.unsafeDiscardStringContext (p.text or "");
  hypridleConf = cfg:
    let h = hm cfg; in
    if h != null && h.home.file ? ".config/hypr/hypridle.conf" then h.home.file.".config/hypr/hypridle.conf".text or "" else null;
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

  entry = change: present: done:
    {
      inherit change;
      status =
        if !present then "absent"
        else if done base then "already there"
        else "added by the VM layer";
    };

  restoreText = textOf (find base "restore-wallpaper");
  entries = [
    (entry "security.pam.services.alpheus-lock" true (c: c.security.pam.services ? alpheus-lock))
    (entry "alpheus-lock on the PATH" true (c: find c "alpheus-lock" != null))
    (entry "shell-ctl lock runs alpheus-lock" (find base "shell-ctl" != null)
      (c: lib.hasInfix "lock)" (textOf (find c "shell-ctl"))))
    (entry "hypridle lock_cmd = shell-ctl lock" (hypridleConf base != null)
      (c: lib.hasInfix "lock_cmd = shell-ctl lock" (hypridleConf c)))
    (entry "alpheus-polkit installed and enabled" true
      (c: (c.systemd.user.services.alpheus-polkit.wantedBy or [ ]) != [ ]))
    (entry "polkit-gnome user service removed" (polkitGnome base != null)
      (c: (polkitGnome c).Install.WantedBy or [ ] == [ ]))
    (entry "swaybg / restore-wallpaper not started" (find base "restore-wallpaper" != null)
      (c: !(lib.hasInfix "swaybg" (textOf (find c "restore-wallpaper")))))
    (entry "launcher.toml [wallpaper] dir (without it there is no background once swaybg goes)" true
      (c: lib.hasInfix "[wallpaper]" (launcherToml c)))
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
    "a launcher.toml [wallpaper] with a folder holding a solid test image and its colour, remembered as the last pick"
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
