{
  description = "Daemon-free settings GUI for ashell and Niri";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachSystem [ "x86_64-linux" "aarch64-linux" ] (system:
      let
        pkgs = import nixpkgs { inherit system; };
        lib = pkgs.lib;
        src = lib.cleanSourceWith {
          src = ./.;
          filter = path: type:
            let
              name = baseNameOf (toString path);
            in
            !(builtins.elem name [
              ".git"
              ".direnv"
              "artifacts"
              "references"
              "target"
              "result"
            ]) && !(lib.hasPrefix "result-" name);
        };
        desktop-settings = pkgs.rustPlatform.buildRustPackage {
          pname = "desktop-settings";
          version = "0.1.0";
          inherit src;

          cargoLock.lockFile = ./Cargo.lock;
          cargoBuildFlags = [ "--workspace" "--locked" ];
          cargoTestFlags = [ "--workspace" "--all-targets" "--locked" ];

          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [
            pkgs.libGL
            pkgs.libxkbcommon
            pkgs.vulkan-loader
            pkgs.wayland
          ];
          nativeCheckInputs = [ pkgs.coreutils ];

          preCheck = ''
            patchShebangs tests/desktop-settings-core/fixtures/fake-bin
            patchShebangs tests/desktop-settings-cli/fixtures/fake-bin
          '';

          installPhase = ''
            runHook preInstall
            mkdir -p $out/bin $out/share/applications \
              $out/share/icons/hicolor/scalable/apps
            install -m755 target/release/desktop-settings $out/bin/
            install -m755 target/release/dsctl $out/bin/
            install -m755 target/release/ashell-validate $out/bin/
            install -m644 assets/desktop-settings.desktop \
              $out/share/applications/
            install -m644 assets/desktop-settings.svg \
              $out/share/icons/hicolor/scalable/apps/desktop-settings.svg
            runHook postInstall
          '';

          meta = {
            description = "Daemon-free configuration editor for ashell and Niri";
            homepage = "https://github.com/skea999/desktop-settings";
            license = lib.licenses.gpl3Plus;
            mainProgram = "desktop-settings";
            platforms = lib.platforms.linux;
          };
        };
      in {
        packages.default = desktop-settings;
        packages.desktop-settings = desktop-settings;
        checks.desktop-settings = desktop-settings;
        devShells.default = pkgs.mkShell {
          inputsFrom = [ desktop-settings ];
          packages = [
            pkgs.alejandra
            pkgs.cargo
            pkgs.clippy
            pkgs.deadnix
            pkgs.rustc
            pkgs.rustfmt
            pkgs.statix
          ];
        };
      });
}
