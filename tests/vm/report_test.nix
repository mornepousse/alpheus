# The report against stub configurations (no host data): the same change reads "already there"
# when the stub has it, "added by the VM layer" when the layer brings it, "absent" when the stub
# lacks the piece the change would touch.
{ pkgs, nixpkgs, alpheus }:
let
  inherit (pkgs) lib;
  report = import ./report.nix;
  system = "x86_64-linux";

  stub = extra: nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [
      {
        boot.isContainer = true;
        system.stateVersion = "26.05";
        users.users.tester.isNormalUser = true;
      }
      extra
    ];
  };
  layered = base: base.extendModules {
    modules = [
      # The layer's Home Manager parts are `mkIf`s on an option a stub without Home Manager lacks.
      { options.home-manager.users = lib.mkOption { type = lib.types.raw; default = { }; }; }
      ./layer/target.nix
    ];
    # Not `_module.args`: the layer reads it while its own structure is built.
    specialArgs.vmTest = {
      user = "tester";
      alpheusPkgs = alpheus.packages.${system};
      hostConfig = base.config;
    };
  };
  reportOf = base: report { base = base.config; layered = (layered base).config; inherit pkgs; user = "tester"; };
  status = r: change: (lib.findFirst (e: e.change == change) { status = "missing entry"; } r.entries).status;

  withLock = reportOf (stub { security.pam.services.alpheus-lock = { }; });
  bare = reportOf (stub { });
  withScripts = reportOf (stub {
    environment.systemPackages = [
      (pkgs.writeShellScriptBin "shell-ctl" "case $1 in lock) exec alpheus-lock;; esac")
      (pkgs.writeShellScriptBin "restore-wallpaper" "swaybg -c '#000000' & ${pkgs.matugen}/bin/matugen")
    ];
  });
  withOldScripts = reportOf (stub {
    environment.systemPackages = [ (pkgs.writeShellScriptBin "shell-ctl" "echo hi") ];
  });

  # The same report on a layer that changed nothing: every change the host lacks cannot be applied.
  unlayered = base: report { base = base.config; layered = base.config; inherit pkgs; user = "tester"; };
  withOldScriptsNoLayer = unlayered (stub {
    environment.systemPackages = [ (pkgs.writeShellScriptBin "shell-ctl" "echo hi") ];
  });
  scriptWith = body: stub { environment.systemPackages = [ (pkgs.writeShellScriptBin "shell-ctl" body) ]; };
  withUnlock = reportOf (scriptWith "case $1 in unlock) echo unlock;; esac");
  withHyprlock = reportOf (scriptWith "case $1 in lock) hyprlock;; esac");

  # Plain attribute sets standing in for the evaluated Home Manager parts the report reads.
  hmCfg = { files ? { }, configFile ? { }, services ? { } }: {
    environment.systemPackages = [ ];
    security.pam.services = { };
    systemd.user.services = { };
    home-manager.users.tester = {
      home = { packages = [ ]; file = files; };
      xdg = { configHome = "/cfg"; inherit configFile; };
      systemd.user.services = services;
    };
  };
  hmReport = base: layered: report { inherit base layered pkgs; user = "tester"; };
  idle = text: { text = text; };
  idleLine = "hypridle lock_cmd = shell-ctl lock";
  hyprlockIdle = "lock_cmd = pidof hyprlock || hyprlock";
  hyprlockHm = hmCfg { files.".config/hypr/hypridle.conf" = idle hyprlockIdle; };
  shellCtlIdle = hmCfg { files.".config/hypr/hypridle.conf" = idle "lock_cmd = shell-ctl lock"; };
  rekeyedIdle = hmCfg { files."/cfg/hypr/hypridle.conf" = idle hyprlockIdle; };
  polkitOn = { Install.WantedBy = [ "graphical-session.target" ]; };
  polkitOff = { Install.WantedBy = [ ]; };
  polkitHmOn = hmCfg { services.polkit-gnome-authentication-agent-1 = polkitOn; };
  polkitHmOff = hmCfg { services.polkit-gnome-authentication-agent-1 = polkitOff; };
  polkitLine = "polkit-gnome user service removed";

  pam = "security.pam.services.alpheus-lock";
  lock = "shell-ctl lock runs alpheus-lock";
  setter = "restore-wallpaper no longer starts swaybg (it must still run shell-ctl reload-bar, which starts the bar)";
  expectations = [
    { name = "a stub with the PAM service reports it already there"; ok = status withLock pam == "already there"; }
    { name = "a stub without it reports it added by the layer"; ok = status bare pam == "added by the VM layer"; }
    { name = "no shell-ctl reports shell-ctl lock absent"; ok = status bare lock == "absent"; }
    { name = "a shell-ctl with a lock subcommand is already there"; ok = status withScripts lock == "already there"; }
    { name = "a shell-ctl without one is added by the layer"; ok = status withOldScripts lock == "added by the VM layer"; }
    { name = "a change the layer cannot apply is reported so"; ok = status withOldScriptsNoLayer lock == "not applied by the layer"; }
    { name = "a shell-ctl with only unlock is added by the layer"; ok = status withUnlock lock == "added by the VM layer"; }
    { name = "a shell-ctl running hyprlock for lock is added by the layer"; ok = status withHyprlock lock == "added by the VM layer"; }
    { name = "a restore-wallpaper starting swaybg is added by the layer"; ok = status withScripts setter == "added by the VM layer"; }
    { name = "no restore-wallpaper reports the setter absent"; ok = status bare setter == "absent"; }
    { name = "no hypridle reports its lock_cmd absent"; ok = status bare "hypridle lock_cmd = shell-ctl lock" == "absent"; }
    { name = "no polkit-gnome reports its removal absent"; ok = status bare "polkit-gnome user service removed" == "absent"; }
    { name = "a restore-wallpaper running matugen warns"; ok = withScripts.warnings != [ ] && bare.warnings == [ ]; }
  ];
  hmExpectations = [
    { name = "a hypridle with the shell-ctl lock_cmd is already there"; ok = status (hmReport shellCtlIdle shellCtlIdle) idleLine == "already there"; }
    { name = "a hypridle with the hyprlock lock_cmd is added by the layer"; ok = status (hmReport hyprlockHm shellCtlIdle) idleLine == "added by the VM layer"; }
    { name = "a hypridle the layer left alone is not applied"; ok = status (hmReport hyprlockHm hyprlockHm) idleLine == "not applied by the layer"; }
    { name = "a hypridle re-keyed under the XDG config home is found"; ok = status (hmReport rekeyedIdle rekeyedIdle) idleLine == "not applied by the layer"; }
    { name = "a polkit-gnome service already off is already there"; ok = status (hmReport polkitHmOff polkitHmOff) polkitLine == "already there"; }
    { name = "a polkit-gnome service the layer turns off is added"; ok = status (hmReport polkitHmOn polkitHmOff) polkitLine == "added by the VM layer"; }
  ];
  failures = map (e: e.name) (lib.filter (e: !e.ok) (expectations ++ hmExpectations));
in
pkgs.runCommand "report-test" { } (
  if failures == [ ] then "touch $out"
  else ''
    echo "report test failed:"
    printf '  %s\n' ${lib.escapeShellArgs failures}
    exit 1
  ''
)
