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
      ./layer/target.nix
      {
        _module.args.vmTest = {
          user = "tester";
          alpheusPkgs = alpheus.packages.${system};
          hostConfig = base.config;
        };
      }
    ];
  };
  reportOf = base: report { base = base.config; layered = (layered base).config; inherit pkgs; };
  status = r: change: (lib.findFirst (e: e.change == change) { status = "missing entry"; } r.entries).status;

  withLock = reportOf (stub { security.pam.services.alpheus-lock = { }; });
  bare = reportOf (stub { });
  withScripts = reportOf (stub {
    environment.systemPackages = [
      (pkgs.writeShellScriptBin "shell-ctl" "case $1 in lock) echo lock;; esac")
      (pkgs.writeShellScriptBin "restore-wallpaper" "swaybg -c '#000000' & ${pkgs.matugen}/bin/matugen")
    ];
  });
  withOldScripts = reportOf (stub {
    environment.systemPackages = [ (pkgs.writeShellScriptBin "shell-ctl" "echo hi") ];
  });

  pam = "security.pam.services.alpheus-lock";
  lock = "shell-ctl lock runs alpheus-lock";
  setter = "swaybg / restore-wallpaper not started";
  expectations = [
    { name = "a stub with the PAM service reports it already there"; ok = status withLock pam == "already there"; }
    { name = "a stub without it reports it added by the layer"; ok = status bare pam == "added by the VM layer"; }
    { name = "no shell-ctl reports shell-ctl lock absent"; ok = status bare lock == "absent"; }
    { name = "a shell-ctl with a lock subcommand is already there"; ok = status withScripts lock == "already there"; }
    { name = "a shell-ctl without one is added by the layer"; ok = status withOldScripts lock == "added by the VM layer"; }
    { name = "a restore-wallpaper starting swaybg is added by the layer"; ok = status withScripts setter == "added by the VM layer"; }
    { name = "no restore-wallpaper reports the setter absent"; ok = status bare setter == "absent"; }
    { name = "no hypridle reports its lock_cmd absent"; ok = status bare "hypridle lock_cmd = shell-ctl lock" == "absent"; }
    { name = "no polkit-gnome reports its removal absent"; ok = status bare "polkit-gnome user service removed" == "absent"; }
    { name = "a restore-wallpaper running matugen warns"; ok = withScripts.warnings != [ ] && bare.warnings == [ ]; }
  ];
  failures = map (e: e.name) (lib.filter (e: !e.ok) expectations);
in
pkgs.runCommand "report-test" { } (
  if failures == [ ] then "touch $out"
  else ''
    echo "report test failed:"
    printf '  %s\n' ${lib.escapeShellArgs failures}
    exit 1
  ''
)
