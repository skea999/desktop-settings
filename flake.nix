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
      # flake.lock pins nixpkgs, but nixpkgs' rustc does not match
      # rust-toolchain.toml's 1.89.0. Exact toolchain pinning would require a
      # rust-overlay input in flake.lock; the container remains the 1.89.0 pin.
      pkgs = import nixpkgs {inherit system;};
      inherit (pkgs) lib;
      src = lib.cleanSourceWith {
        src = ./.;
        # Match the release source archive and .gitignore: keep local
        # agent/skill tooling, upstream references, and secret/temp material
        # out of the Nix source derivation.
        filter = path: _type: let
          name = baseNameOf (toString path);
          rel = lib.removePrefix (toString ./. + "/") (toString path);
          parts = lib.splitString "/" rel;
          toolingDirs = [".agents" ".agent-memory" ".opencode"];
          toolingFiles = [
            ".opencode-agents-version"
            "opencode.json"
            "skills-lock.json"
          ];
          excludedNames = [
            ".git"
            ".direnv"
            ".aws"
            ".ssh"
            ".idea"
            ".claude"
            ".continue"
            "artifacts"
            "references"
            "target"
            "result"
            "node_modules"
            "logs"
            "tmp"
            "temp"
            ".tmp"
            "dist"
            "build"
            "secrets.json"
            "credentials.json"
            ".netrc"
            "id_rsa"
            "id_ed25519"
            "npm-debug.log"
            "yarn-error.log"
            ".DS_Store"
            "Thumbs.db"
          ];
          excludedSuffixes = [
            ".pem"
            ".key"
            ".p12"
            ".pfx"
            ".kdbx"
            ".secret"
            ".log"
            ".swp"
            ".swo"
            ".tmp"
            ".bak"
            ".prof"
            ".profraw"
            ".profdata"
            ".pprof"
            ".cpuprofile"
            ".heapprofile"
            ".heapsnapshot"
            ".tsbuildinfo"
            ".rs.bk"
          ];
          docsCoverage = rel == "docs/coverage" || lib.hasPrefix "docs/coverage/" rel;
        in
          !(builtins.elem name excludedNames)
          && !(lib.hasPrefix ".env" name)
          && !(lib.hasPrefix "perf.data" name)
          && !(lib.hasPrefix "callgrind.out." name)
          && !(builtins.elem rel toolingFiles)
          && !(builtins.any (part: builtins.elem part toolingDirs) parts)
          && !(builtins.any (suffix: lib.hasSuffix suffix name) excludedSuffixes)
          && !(builtins.elem "coverage" parts && !docsCoverage)
          && !(lib.hasPrefix "result-" name);
      };
      desktop-settings = pkgs.rustPlatform.buildRustPackage {
        pname = "desktop-settings";
        version = "0.68.0";
        inherit src;

        cargoLock = {
          lockFile = ./Cargo.lock;
          outputHashes = {
            "iced-headerbar-0.1.2" = "sha256-sR4b2LdDKz7KYQGh86Z5lFMx5sDIuMhYOolNA5DL2FI=";
          };
        };
        cargoBuildFlags = ["--workspace" "--locked"];
        cargoTestFlags = ["--workspace" "--all-targets" "--locked"];

        nativeBuildInputs = [pkgs.nodejs pkgs.pkg-config];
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
          mkdir -p $out/bin $out/libexec $out/etc/desktop-settings $out/share/applications \
            $out/share/icons/hicolor/scalable/apps \
            $out/share/man/man1 \
            $out/share/polkit-1/actions \
            $out/share/doc/desktop-settings
          cargo metadata --locked --offline --format-version 1 \
            | node scripts/render-third-party-notices.js "$TMPDIR/THIRD-PARTY-NOTICES.md"
          for bin in desktop-settings dsctl ashell-validate veila-validate stasis-validate raffi-validate greetd-validate; do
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
          install -m644 man/dsctl.1 \
            $out/share/man/man1/dsctl.1
          install -m644 assets/org.desktop-settings.policy \
            $out/share/polkit-1/actions/
          install -m644 assets/desktop-settings-config.yaml \
            $out/etc/desktop-settings/config.yaml
          install -m644 README.md LICENSE NOTICE UPSTREAM.toml \
            "$TMPDIR/THIRD-PARTY-NOTICES.md" \
            $out/share/doc/desktop-settings/
          # The /usr/libexec/desktop-settings-privileged helper and
          # /usr/share/polkit-1/actions policy remain administrator wiring steps.
          runHook postInstall
        '';

        doInstallCheck = true;
        installCheckPhase = ''
          runHook preInstallCheck
          "$out/bin/dsctl" --version
          "$out/bin/ashell-validate" --version
          "$out/bin/veila-validate" --version
          "$out/bin/stasis-validate" --version
          "$out/bin/raffi-validate" --version
          "$out/bin/greetd-validate" --version
          runHook postInstallCheck
        '';

        meta = {
          description = "Daemon-free configuration editor for ashell and Niri";
          homepage = "https://github.com/skea999/desktop-settings";
          license = [lib.licenses.gpl3Plus lib.licenses.gpl3Only];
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
