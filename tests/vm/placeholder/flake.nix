{
  description = "Placeholder for the host input of the session VM test: no nixosConfigurations.";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    alpheus.url = "path:../../..";
  };

  outputs = _: { };
}
