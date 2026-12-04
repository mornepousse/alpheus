# What a VM needs that the real machine does not: never copied to the host configuration.
{ config, lib, pkgs, options, vmTest, ... }:
let
  inherit (vmTest) user;
in
{
  # The VM's own disk, not the host's disko layout (LUKS).
  config = lib.mkMerge [
    # optionalAttrs, not mkIf: a false mkIf still defines an option a host without disko lacks.
    (lib.optionalAttrs (options ? disko) { disko.enableConfig = lib.mkForce false; })
    {
      virtualisation = {
        memorySize = 4096;
        cores = 4;
        qemu.options = [ "-vga none" "-device virtio-vga" ];
      };

      # Software rendering for the compositor.
      environment.sessionVariables = {
        WLR_RENDERER = lib.mkForce "pixman";
        WLR_NO_HARDWARE_CURSORS = "1";
      };

      # No host key in the VM: the secrets cannot decrypt, the units that need them are cut.
      networking.wireguard.interfaces = lib.mkForce { };
      age.identityPaths = lib.mkForce [ ];

      # A fixed test password, never the owner's.
      users.users.${user} = {
        password = lib.mkForce vmTest.password;
        hashedPassword = lib.mkForce null;
        hashedPasswordFile = lib.mkForce null;
        initialHashedPassword = lib.mkForce null;
        initialPassword = lib.mkForce null;
      };

      # Test data: the daemon's wallpaper on a solid canary colour and a folder holding the same
      # image, remembered as the last pick, so the lock steps can tell content from its absence.
      home-manager.users.${user} = { lib, ... }: {
        home.activation.vmTestWallpaper = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
          # Dotfiles that point at a checkout outside the store (mkOutOfStoreSymlink) dangle in the VM:
          # each becomes a copy of the same file in the host flake's source, found by dropping
          # leading path components of the link's target until the rest exists there.
          src=${vmTest.hostSource}
          ${pkgs.findutils}/bin/find -L "$HOME/.config" -type l | while read -r link; do
            rest="$(${pkgs.coreutils}/bin/readlink -m "$link")"
            rest="''${rest#/}"
            while [ -n "$rest" ]; do
              if [ -e "$src/$rest" ]; then
                { ${pkgs.coreutils}/bin/cp -rL --remove-destination "$src/$rest" "$link" \
                  && ${pkgs.coreutils}/bin/chmod -R u+w "$link"; } || echo "vm-test: dotfile copy failed"
                break
              fi
              case "$rest" in */*) rest="''${rest#*/}" ;; *) break ;; esac
            done
          done
          conf="$HOME/.config/alpheus"
          f="$conf/launcher.toml"
          mkdir -p "$conf"
          if [ -L "$f" ]; then cp --remove-destination "$(readlink -f "$f")" "$f"; fi
          [ -e "$f" ] || : > "$f"
          chmod u+w "$f"
          section='[wallpaper]
          dir = "${vmTest.wallpaperDir}"
          color = "${vmTest.canary}"'
          if grep -q '^\[wallpaper\]' "$f"; then
            awk -v s="$section" '
              /^\[wallpaper\]/ { print s; skip = 1; next }
              /^\[/ { skip = 0 }
              !skip { print }
            ' "$f" > "$f.new" && mv "$f.new" "$f"
          else
            printf '\n%s\n' "$section" >> "$f"
          fi
          state="''${XDG_STATE_HOME:-$HOME/.local/state}/alpheus"
          mkdir -p "$state"
          ( umask 077; printf 'canary.png\n' > "$state/wallpaper" )
        '';
      };
    }
  ];
}
