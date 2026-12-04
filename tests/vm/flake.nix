{
  description = "A VM test of a NixOS host configuration with alpheus replaced by the revision under test";

  # `host` is a flake with `nixosConfigurations`, given at run time:
  #   --override-input host path:<config> --no-write-lock-file
  # The placeholder has none, so only the self-contained checks exist by default.
  inputs = {
    host.url = "path:./placeholder";
    alpheus.url = "path:../..";
    nixpkgs.follows = "host/nixpkgs";
    alpheus.inputs.nixpkgs.follows = "host/nixpkgs";
    host.inputs.alpheus.follows = "alpheus";
  };

  outputs = { self, host, alpheus, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      hasHost = host ? nixosConfigurations;
      sessionFor = nixpkgs.lib.mapAttrs
        (name: _: import ./lib.nix { inherit pkgs nixpkgs host alpheus name; })
        (host.nixosConfigurations or { });
      defaultHost = "x230t";
    in
    {
      legacyPackages.${system}.sessionFor = sessionFor;
      checks.${system} = {
        keyboard = pkgs.runCommand "keyboard-test" { nativeBuildInputs = [ pkgs.python3 ]; } ''
          cat ${./keyboard.py} ${./keyboard_test.py} > test.py
          python3 -I test.py
          touch $out
        '';
        report = import ./report_test.nix { inherit pkgs nixpkgs alpheus; };
      } // nixpkgs.lib.optionalAttrs (hasHost && sessionFor ? ${defaultHost}) {
        session = sessionFor.${defaultHost};
      };
    };
}
