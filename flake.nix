{
  description = "ahk — an AutoHotkey interpreter written in Rust, with a desktop backend for driving a Linux machine";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs =
    {
      self,
      nixpkgs,
    }:
    let
      # Read the workspace version directly from Cargo.toml so the flake
      # never requires per-release version or binary hash updates.
      version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;

      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      # Opt-in SIMD baseline flags per architecture (`nix build .#ahk-simd`).
      simdFlags = {
        x86_64-linux = "-C target-cpu=x86-64-v3";
        aarch64-linux = "-C target-cpu=neoverse-n1";
        x86_64-darwin = "-C target-cpu=x86-64-v3";
        aarch64-darwin = "-C target-cpu=apple-m1";
      };

      mkAhk =
        {
          pkgs,
          pname,
          extraRustFlags ? null,
          descriptionSuffix ? "",
        }:
        pkgs.rustPlatform.buildRustPackage (
          {
            inherit pname version;

            src = self;
            cargoLock.lockFile = ./Cargo.lock;

            cargoBuildFlags = [
              "-p"
              "ahk-cli"
            ];
            doCheck = false;

            postInstall = ''
              mkdir -p "$out/bin/helper" "$out/share/doc/ahk" "$out/share/licenses/ahk"
              install -m644 README.md "$out/share/doc/ahk/README.md"
              install -m644 LICENSE "$out/share/licenses/ahk/LICENSE"
              install -m644 LICENSE-COMMERCIAL "$out/share/licenses/ahk/LICENSE-COMMERCIAL"
            ''
            + pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
              install -m755 crates/ahk-box/helper/ahk-gui.py "$out/bin/helper/ahk-gui.py"
              install -m755 crates/ahk-box/helper/ahk-tray.py "$out/bin/helper/ahk-tray.py"
              if [ -d resources/icons/hicolor ]; then
                mkdir -p "$out/share/icons"
                cp -r resources/icons/hicolor "$out/share/icons/hicolor"
              fi
              if [ -f resources/desktop/ahk.desktop ]; then
                mkdir -p "$out/share/applications"
                install -m644 resources/desktop/ahk.desktop "$out/share/applications/ahk.desktop"
              fi
            ''
            + pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isDarwin ''
              install -m755 crates/ahk-box/helper/ahk-gui-mac.py "$out/bin/helper/ahk-gui-mac.py"
            '';

            meta = with pkgs.lib; {
              description = "An AutoHotkey interpreter written in Rust, with a desktop backend for driving a Linux machine${descriptionSuffix}";
              longDescription = ''
                ahk is an AutoHotkey interpreter written in Rust: a lexer, an
                AST, a parser, a runtime, the built-in names and the class
                library of the dialect of v2.0.34, plus a keyboard, a pointer,
                screen captures, files, windows and hotkeys.

                The dialect is v1 or v2. The v2 is the default and the v1 lives
                behind a flag, and the v2 has two modes behind flags of their
                own: the mechanisms of the v2.1, and the extensions of
                KeySharp.

                  echo 'FileAppend "hello", "*"' | ahk

                Built from source so the flake requires no per-release archive digests.
              '';
              homepage = "https://github.com/danalec/ahk";
              changelog = "https://github.com/danalec/ahk/releases/tag/v${version}";
              license = licenses.asl20;
              mainProgram = "ahk";
              sourceProvenance = [ sourceTypes.fromSource ];
              platforms = platforms.unix;
            };
          }
          // pkgs.lib.optionalAttrs (extraRustFlags != null) {
            RUSTFLAGS = extraRustFlags;
          }
        );

      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          portable = mkAhk {
            inherit pkgs;
            pname = "ahk";
          };
          simd = mkAhk {
            inherit pkgs;
            pname = "ahk-simd";
            extraRustFlags = simdFlags.${pkgs.stdenv.hostPlatform.system};
            descriptionSuffix = " (SIMD build)";
          };
        in
        {
          ahk = portable;
          default = portable;
          ahk-simd = simd;
        }
      );

      apps = forAllSystems (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/bin/ahk";
          meta.description = "An AutoHotkey interpreter written in Rust, with a desktop backend for driving a Linux machine";
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            rustfmt
            rust-analyzer
            clippy
            cargo-nextest
            mold
            pkg-config
          ];
        };
      });

      checks = forAllSystems (
        pkgs:
        let
          ahk = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        in
        {
          smoke = pkgs.runCommand "ahk-smoke" { nativeBuildInputs = [ ahk ]; } ''
            export HOME=$TMPDIR
            echo 'FileAppend "hello from nix", "*"' | ahk | grep -q 'hello from nix'
            touch "$out"
          '';
        }
      );
    };
}
