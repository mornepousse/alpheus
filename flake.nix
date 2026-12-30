{
  description = "alpheus — a lightweight Wayland desktop shell: TUI control center, resident bar daemon and launcher bridge";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # Only the 4 DejaVu Sans Mono files (`pkgs.dejavu_fonts` bundles the whole
      # DejaVu family — Sans, Serif, Condensed… — which fontdb would pointlessly
      # have to inventory at every start): a light fallback font, loaded only
      # for the glyphs missing from JetBrainsMono Nerd Font Mono (✳, ◐◓◑◒… in
      # window titles).
      dejaVuSansMono = pkgs: pkgs.runCommand "alpheus-dejavu-sans-mono" { } ''
        mkdir -p $out
        for f in DejaVuSansMono DejaVuSansMono-Bold DejaVuSansMono-Oblique DejaVuSansMono-BoldOblique; do
          ln -s ${pkgs.dejavu_fonts}/share/fonts/truetype/$f.ttf $out/$f.ttf
        done
      '';
      # The daemon's default font and the fallback above, joined in a single
      # folder: `Fonts::from_dir` reads only one. The folder is fixed at compile
      # time (option_env!) and read by the tests. No wrapProgram: it would
      # rename the process (.alpheus-demon-wrapped) and `pkill -x alpheus-demon`
      # would no longer find it (the same trap as waybar).
      fontDir = pkgs: "${pkgs.symlinkJoin {
        name = "alpheus-fonts";
        paths = [
          "${pkgs.nerd-fonts.jetbrains-mono}/share/fonts/truetype/NerdFonts/JetBrainsMono"
          (dejaVuSansMono pkgs)
        ];
      }}";
      # crate: the Cargo package to build when its name differs from the package's (the daemon).
      # crates: the Cargo packages to build when a package holds several binaries (the polkit agent's two).
      # postInstall: shell run after the install, for what a package adds to its binaries (the polkit unit).
      # nativeBuildInputs / buildInputs: system libraries a package links
      # (the daemon's libxkbcommon); empty by default.
      # thirdParty: the package embeds third-party data (the daemon's emoji
      # table, Unicode License v3): its licence joins MIT and NOTICE is installed.
      paquet = pkgs: { pname, crate ? pname, crates ? [ crate ], tests, description, env ? { }, nativeBuildInputs ? [ ], buildInputs ? [ ], thirdParty ? false, postInstall ? "" }:
        pkgs.rustPlatform.buildRustPackage {
          inherit pname env nativeBuildInputs buildInputs;
          postInstall = pkgs.lib.optionalString thirdParty ''
            install -Dm644 NOTICE $out/share/doc/alpheus/NOTICE
          '' + postInstall;
          version = "0.4.13";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          # Workspace: one package per binary. Session tools are called by NAME
          # on the session's PATH; the build's tests launch none of them (fake
          # executor, fake sockets) and those that need sway are ignored.
          cargoBuildFlags = nixpkgs.lib.concatMap (c: [ "-p" c ]) crates;
          cargoTestFlags = nixpkgs.lib.concatMap (p: [ "-p" p ]) tests;
          meta = {
            inherit description;
            mainProgram = pname;
            license = [ pkgs.lib.licenses.mit ] ++ pkgs.lib.optional thirdParty pkgs.lib.licenses.unicode-30;
            platforms = pkgs.lib.platforms.linux;
          };
        };
    in
    {
      packages = forAll (pkgs: {
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.alpheus;
        alpheus = paquet pkgs {
          pname = "alpheus";
          tests = [ "alpheus" "alpheus-center" "alpheus-common" ];
          description = "Control center (sound, network, Bluetooth, power, displays, theme): a terminal program, run in the daemon's managed terminal window without one";
        };
        alpheus-demon = paquet pkgs {
          pname = "alpheus-demon";
          # The crate is alpheus-daemon; its binary (and so the package, the process) stays alpheus-demon.
          crate = "alpheus-daemon";
          # Two binaries: the daemon and the Wi-Fi QR card it starts from the Wi-Fi detail and the Tools menu.
          crates = [ "alpheus-daemon" "alpheus-wifi-qr" ];
          tests = [ "alpheus-daemon" "alpheus-paint" "alpheus-surface" "alpheus-wifi-qr" "alpheus-card" ];
          description = "alpheus resident daemon: the bar, launcher, notifications and OSD (layer-shell; Hyprland, Sway, Mango and niri)";
          env.ALPHEUS_POLICES = fontDir pkgs;
          thirdParty = true;
          # The system bus through dbus-rs: libdbus, found with pkg-config.
          # This nixpkgs' dbus; a NixOS configuration can make the alpheus input follow
          # the system's nixpkgs (inputs.nixpkgs.follows), so the daemon maps
          # the same libdbus store path as the rest of the session (shared pages).
          # libxkbcommon: the launcher's keyboard (sctk's "xkbcommon" feature), found through the same pkg-config.
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.dbus pkgs.libxkbcommon ];
        };
        alpheus-lock = paquet pkgs {
          pname = "alpheus-lock";
          tests = [ "alpheus-lock" "alpheus-surface" ];
          description = "alpheus's lock screen (ext-session-lock-v1, PAM in a forked child)";
          # The painting comes from alpheus-surface and alpheus-paint, compiled here with the fonts
          # directory (option_env!) and libxkbcommon (SCTK's keyboard); libpam for the
          # authentication child. The bar's crate, and so libdbus, is not part of this build.
          env.ALPHEUS_POLICES = fontDir pkgs;
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.libxkbcommon pkgs.pam ];
        };
        alpheus-launch = paquet pkgs {
          pname = "alpheus-launch";
          tests = [ "alpheus-launch" "alpheus-common" ];
          description = "Bridge to alpheus's launcher: toggle, close, dmenu-style menus";
          # The default workspace and focus command (a POSIX script; Nix patches its shebang).
          postInstall = ''
            install -Dm755 crates/shell/alpheus-launch/alpheus-wm $out/bin/alpheus-wm
          '';
        };
        alpheus-polkit = paquet pkgs {
          pname = "alpheus-polkit";
          # Two binaries: the resident agent and the prompt it starts per request.
          crates = [ "alpheus-polkit" "alpheus-polkit-prompt" ];
          tests = [ "alpheus-polkit" "alpheus-polkit-prompt" "alpheus-card" "alpheus-paint" ];
          description = "Polkit authentication agent: a resident on the system bus and a layer-shell prompt started per request";
          env.ALPHEUS_POLICES = fontDir pkgs;
          # libdbus for the resident, libxkbcommon for the prompt's keyboard (as the daemon).
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.dbus pkgs.libxkbcommon ];
          # The user unit, pointing at this store path; packages install it, never enable it.
          postInstall = ''
            install -d $out/lib/systemd/user
            substitute crates/guard/alpheus-polkit/alpheus-polkit.service \
              $out/lib/systemd/user/alpheus-polkit.service --subst-var-by bindir $out/bin
          '';
        };
        alpheus-pinentry = paquet pkgs {
          pname = "alpheus-pinentry";
          tests = [ "alpheus-pinentry" "alpheus-card" ];
          description = "A pinentry for gpg-agent drawn as alpheus's authentication card (layer-shell, Assuan on stdin and stdout)";
          env.ALPHEUS_POLICES = fontDir pkgs;
          # libxkbcommon for the card's keyboard (as the polkit prompt), found through pkg-config.
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.libxkbcommon ];
        };
        alpheus-keyring-prompt = paquet pkgs {
          pname = "alpheus-keyring-prompt";
          tests = [ "alpheus-keyring-prompt" "alpheus-card" ];
          description = "gcr's system prompter for gnome-keyring drawn as alpheus's authentication card, started by D-Bus";
          env.ALPHEUS_POLICES = fontDir pkgs;
          # libdbus for the session bus, libxkbcommon for the card's keyboard, through pkg-config.
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.dbus pkgs.libxkbcommon ];
          # The activation files of both gcr prompter names, pointing at this store path: in
          # services.dbus.packages in place of gcr's (the owner's wiring note says how).
          postInstall = ''
            install -d $out/share/dbus-1/services
            for name in SystemPrompter PrivatePrompter; do
              substitute crates/guard/alpheus-keyring-prompt/org.gnome.keyring.$name.service.in \
                $out/share/dbus-1/services/org.gnome.keyring.$name.service --subst-var-by bindir $out/bin
            done
          '';
        };
      });

      # `nix flake check`: the code must stay formatted (rustfmt.toml).
      checks = forAll (pkgs: {
        alpheus-polkit = self.packages.${pkgs.stdenv.hostPlatform.system}.alpheus-polkit;
        fmt = pkgs.runCommand "alpheus-fmt" { nativeBuildInputs = [ pkgs.cargo pkgs.rustfmt ]; } ''
          cd ${./.}
          cargo fmt --all --check
          touch $out
        '';
        # The locker builds and runs its tests (the package's checkPhase) under `nix flake check`.
        alpheus-lock = self.packages.${pkgs.stdenv.hostPlatform.system}.alpheus-lock;
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          # sway: the headless compositor of the daemon's ignored tests.
          # dbus: the private dbus-daemon of the daemon's ignored tests (never the session or the system bus).
          # pkg-config, dbus, libxkbcommon: libdbus and the launcher's keyboard, linked by the daemon.
          packages = [
            pkgs.cargo
            pkgs.rustc
            pkgs.clippy
            pkgs.rustfmt
            pkgs.rust-analyzer
            pkgs.sway
            pkgs.dbus
            pkgs.pkg-config
            pkgs.libxkbcommon
            # libpam: linked by alpheus-lock (the binding is never called in a test).
            pkgs.pam
            # wtype: virtual keyboard for the launcher's ignored end-to-end tests (headless sway only).
            pkgs.wtype
            # grim (test-only): reads the headless sway's pixels (wlr-screencopy) for the theme tests.
            pkgs.grim
            # wl-clipboard (test-only): `wl-copy` serves a fictional selection to the headless sway's seat for the notepad's paste test (through tests/common `wl_copy` only, never the session's compositor).
            pkgs.wl-clipboard
            # foot (test-only): the terminal of the managed control-center window's headless test; never a runtime dependency.
            pkgs.foot
            # swaybg (test-only): the setter the CPU suite compares the drawn wallpaper against in the headless sway; never in a package.
            pkgs.swaybg
            # perf (test-only): user-space profiling (-e cycles:u) of our own processes for the CPU spike hunt.
            pkgs.perf
          ];
          ALPHEUS_POLICES = fontDir pkgs;
        };
      });
    };
}
