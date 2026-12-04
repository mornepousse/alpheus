# The state the host configuration should reach after the bump (lock, polkit agent, wallpaper):
# the owner copies these changes into the host configuration. Each applies only when the host has
# the piece it changes; report.nix says which were already there, which are added, which are absent.
{ config, lib, pkgs, vmTest, ... }:
let
  inherit (vmTest) user alpheusPkgs hostConfig;
  hm = if hostConfig ? home-manager then hostConfig.home-manager.users.${user} or null else null;
  # Home Manager holds the user's packages only when the host's configuration has the user in it.
  hasHm = hm != null;
  packagesOf = hostConfig.environment.systemPackages ++ (if hm != null then hm.home.packages else [ ]);
  find = name: lib.findFirst (p: lib.getName p == name) null packagesOf;
  shellCtl = find "shell-ctl";
  restoreWallpaper = find "restore-wallpaper";
  # Home Manager keys the file ".config/hypr/hypridle.conf" (home.file) or, for xdg.configFile and
  # services.hypridle, under the absolute XDG config home.
  hypridleKeys = if hm == null then [ ] else lib.filter (k: hm.home.file ? ${k}) [ ".config/hypr/hypridle.conf" "${hm.xdg.configHome}/hypr/hypridle.conf" ];
  hypridleText = if hypridleKeys == [ ] then null else hm.home.file.${lib.head hypridleKeys}.text or null;
  hypridleHyprlock = "lock_cmd = pidof hyprlock || hyprlock";

  # Where a wrapper must live to shadow the host's script: the same profile.
  installed = pkgs': if hasHm then { home-manager.users.${user}.home.packages = pkgs'; } else { environment.systemPackages = pkgs'; };

  # `shell-ctl lock` runs alpheus-lock; every other subcommand is the host's own script.
  shellCtlLock = pkgs.writeShellScriptBin "shell-ctl" ''
    if [ "''${1:-}" = lock ]; then exec ${alpheusPkgs.alpheus-lock}/bin/alpheus-lock; fi
    exec ${shellCtl}/bin/shell-ctl "$@"
  '';
  # No setter any more (the daemon draws the wallpaper), but it still has to start the bar.
  restoreWallpaperBar = pkgs.writeShellScriptBin "restore-wallpaper" ''
    ${lib.optionalString (shellCtl != null) "exec ${shellCtl}/bin/shell-ctl reload-bar"}
    exit 0
  '';
in
{
  config = lib.mkMerge [
    {
      security.pam.services.alpheus-lock = { };
      systemd.packages = [ alpheusPkgs.alpheus-polkit ];
      systemd.user.services.alpheus-polkit.wantedBy = [ "graphical-session.target" ];
    }
    (installed [ alpheusPkgs.alpheus-lock alpheusPkgs.alpheus-polkit ])
    (lib.mkIf (shellCtl != null) (installed [ (lib.hiPrio shellCtlLock) ]))
    (lib.mkIf (restoreWallpaper != null) (installed [ (lib.hiPrio restoreWallpaperBar) ]))
    (lib.mkIf (hm != null && hm.systemd.user.services ? polkit-gnome-authentication-agent-1) {
      home-manager.users.${user}.systemd.user.services.polkit-gnome-authentication-agent-1.Install.WantedBy = lib.mkForce [ ];
    })
    (lib.mkIf (hypridleText != null && lib.hasInfix hypridleHyprlock hypridleText && hm.systemd.user.services ? hypridle) {
      home-manager.users.${user}.systemd.user.services.hypridle.Service.ExecStart = lib.mkForce
        "${hm.services.hypridle.package}/bin/hypridle -c ${pkgs.writeText "hypridle.conf" (lib.replaceStrings [ hypridleHyprlock ] [ "lock_cmd = shell-ctl lock" ] hypridleText)}";
    })
  ];
}
