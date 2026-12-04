# mkSession: the host's own NixOS evaluation, extended with the VM layer, as the node of a NixOS test.
{ pkgs, nixpkgs, host, alpheus, name }:
let
  inherit (pkgs) lib;
  hostSystem = host.nixosConfigurations.${name};

  # Values the layer and the script share, read from the host's own configuration (not the final
  # one: the layer defines Home Manager users, which would feed back into `users.users`).
  vmTest =
    let
      cfg = hostSystem.config;
      normal = lib.filterAttrs (_: u: u.isNormalUser) cfg.users.users;
      names = lib.attrNames normal;
      user =
        if names == [ ] then throw "the VM test needs a normal user in the host configuration, found none"
        else if lib.length names > 1 then throw "the VM test needs exactly one normal user, found ${toString (lib.length names)}"
        else lib.head names;
    in
    {
      inherit user;
      password = "azqwm2";
      wrongPassword = "azqwm3";
      layout = lib.head (lib.splitString "," cfg.services.xserver.xkb.layout);
      # The console's keymap family (`fr-bepo` is `fr`); a console that follows the xkb settings has the same layout.
      # A path or an unusual `keyMap` name gives a family that is no layout: the "layout" step then fails safe, with "layouts differ".
      consoleLayout = if cfg.console.useXkbConfig then lib.head (lib.splitString "," cfg.services.xserver.xkb.layout) else lib.head (lib.splitString "-" cfg.console.keyMap);
      canary = "#12ab34";
    };

  # Handed to the node's evaluation as `specialArgs`, not `_module.args`: the layer reads them while
  # its own structure is built, and the report reads the evaluated node.
  layerArgs = vmTest // {
    wallpaperDir = pkgs.runCommand "canary-wallpaper" { nativeBuildInputs = [ pkgs.imagemagick ]; } ''
      mkdir -p $out
      magick -size 1920x1080 xc:'#12ab34' $out/canary.png
    '';
    alpheusPkgs = alpheus.packages.${pkgs.stdenv.hostPlatform.system};
    hostSource = host.outPath;
    hostConfig = hostSystem.config;
  };

  header = v: rep: ''
    TARGET_CHANGES = ${builtins.toJSON rep.targetText}
    VM_CHANGES = ${builtins.toJSON rep.vmText}
    USER = ${builtins.toJSON v.user}
    PASSWORD = ${builtins.toJSON v.password}
    WRONG_PASSWORD = ${builtins.toJSON v.wrongPassword}
    LAYOUT = ${builtins.toJSON v.layout}
    CONSOLE_LAYOUT = ${builtins.toJSON v.consoleLayout}
    CANARY_RGB = (0x12, 0xab, 0x34)
  '';
in
pkgs.testers.runNixOSTest ({ config, lib, ... }:
let
  # What the test framework puts under every node (nixos/lib/testing/nodes.nix), added to the
  # host's own evaluation instead of a fresh one.
  nodeModules = [
    "${nixpkgs}/nixos/modules/virtualisation/qemu-vm.nix"
    "${nixpkgs}/nixos/lib/testing/nixos-test-base.nix"
    config.extraBaseModules
    config.extraBaseNodeModules
    config.nodeDefaults
    config.defaults
    {
      key = "nodes";
      _module.args = {
        inherit (config) containers;
        nodes = config.nodesCompat;
      };
    }
    {
      key = "base-qemu";
      virtualisation.qemu = { inherit (config.qemu) package forceAccel; };
      virtualisation.host.pkgs = config.hostPkgs;
    }
  ];
in
{
  name = "session";
  node.type = (hostSystem.extendModules { modules = nodeModules; specialArgs.vmTest = layerArgs; }).type;
  # The node keeps the host configuration's own nixpkgs settings (overlays, unfree), not the test's read-only pkgs.
  node.pkgs = lib.mkForce null;
  extraPythonPackages = p: [ p.pillow ];

  nodes.machine.imports = [ ./layer/vm-only.nix ./layer/target.nix ];

  testScript =
    header vmTest (import ./report.nix { base = hostSystem.config; layered = config.nodesCompat.machine; inherit pkgs; inherit (vmTest) user; })
    + builtins.readFile ./keyboard.py
    + builtins.readFile ./session.py
    + builtins.readFile ./scenario.py;
})
