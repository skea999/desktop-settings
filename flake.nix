{
  description = "Daemon-free settings GUI for ashell and Niri";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = {
    self,
    nixpkgs,
    flake-utils,
  }:
    flake-utils.lib.eachSystem ["x86_64-linux" "aarch64-linux"] (system: let
      pkgs = import nixpkgs {inherit system;};
      inherit (pkgs) lib;
      src = lib.cleanSourceWith {
        src = ./.;
        # Match the release source archive: keep local agent/skill tooling and
        # upstream reference checkouts out of the Nix source derivation.
        filter = path: _type: let
          name = baseNameOf (toString path);
          rel = lib.removePrefix (toString ./. + "/") (toString path);
          parts = lib.splitString "/" rel;
          toolingDirs = [ ".agents" ".agent-memory" ".opencode" ];
          toolingFiles = [
            ".opencode-agents-version"
            "opencode.json"
            "skills-lock.json"
          ];
        in
          !(builtins.elem name [
            ".git"
            ".direnv"
            "artifacts"
            "references"
            "target"
            "result"
          ])
          && !(builtins.elem rel toolingFiles)
          && !(builtins.any (part: builtins.elem part toolingDirs) parts)
          && !(lib.hasPrefix "result-" name);
      };
      desktop-settings = pkgs.rustPlatform.buildRustPackage {
        pname = "desktop-settings";
        version = "0.64.0";
        inherit src;

        cargoLock.lockFile = ./Cargo.lock;
        cargoBuildFlags = ["--workspace" "--locked"];
        cargoTestFlags = ["--workspace" "--all-targets" "--locked"];

        nativeBuildInputs = [pkgs.pkg-config];
        buildInputs = [
          pkgs.libGL
          pkgs.libxkbcommon
          pkgs.vulkan-loader
          pkgs.wayland
        ];
        nativeCheckInputs = [pkgs.coreutils pkgs.gawk pkgs.gnugrep];

        preCheck = ''
          patchShebangs tests/desktop-settings-core/fixtures/fake-bin
          patchShebangs tests/desktop-settings-cli/fixtures/fake-bin
        '';

        installPhase = ''
          runHook preInstall
          mkdir -p $out/bin $out/libexec $out/share/applications \
            $out/share/icons/hicolor/scalable/apps \
            $out/share/polkit-1/actions \
            $out/share/doc/desktop-settings
          for bin in desktop-settings dsctl ashell-validate; do
            path=$(find target -type f -path "*/release/$bin" | head -1)
            if [ -z "$path" ]; then
              echo "missing release binary: $bin" >&2
              exit 1
            fi
            install -m755 "$path" "$out/bin/$bin"
          done
          install -m755 "$out/bin/dsctl" \
            "$out/libexec/desktop-settings-privileged"
          install -m644 assets/desktop-settings.desktop \
            $out/share/applications/
          install -m644 assets/desktop-settings.svg \
            $out/share/icons/hicolor/scalable/apps/desktop-settings.svg
          install -m644 assets/org.desktop-settings.policy \
            $out/share/polkit-1/actions/
          install -m644 README.md LICENSE NOTICE UPSTREAM.toml \
            $out/share/doc/desktop-settings/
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
      checks.desktop-settings = self.packages.${system}.desktop-settings;
      devShells.default = pkgs.mkShell {
        inputsFrom = [desktop-settings];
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
