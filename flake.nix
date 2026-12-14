{
  description = "stich";
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";
    rust-overlay.url = "github:oxalica/rust-overlay";
  };
  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      pkgs = import nixpkgs {
        system = "x86_64-linux";
        overlays = [ rust-overlay.overlays.default ];
      };
      rust = pkgs.rust-bin.stable.latest.default.override {
        extensions = [
          "rust-src"
          "rust-analyzer"
        ];
        targets = [
          "wasm32-unknown-unknown"
          "aarch64-unknown-linux-gnu"
          "x86_64-pc-windows-gnu"
        ];
      };
      runtimeLibs = with pkgs; [
        wayland
        libxkbcommon
        xorg.libX11
        xorg.libXcursor
        xorg.libXi
        xorg.libXrandr
      ];
      runtimePath = pkgs.lib.makeLibraryPath runtimeLibs;
      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      devShell = pkgs.mkShell {
        packages = [
          rust
          pkgs.just
          pkgs.jq
          pkgs.cargo-nextest
          pkgs.lilypond
          pkgs.python3Packages.fonttools
        ];
        LD_LIBRARY_PATH = runtimePath;
      };
    in
    {
      packages.x86_64-linux.default = pkgs.rustPlatform.buildRustPackage {
        pname = "stich";
        version = cargoToml.workspace.package.version;
        src = ./.;
        cargoLock = {
          lockFile = ./Cargo.lock;
          outputHashes = builtins.fromJSON (builtins.readFile ./outputHashes.json);
        };
        postFixup = ''
          patchelf --add-rpath ${runtimePath} $out/bin/stich
        '';
        postInstall = ''
          install -Dm644 packaging/stich.desktop -t "$out/share/applications"
        '';
      };
      devShells.x86_64-linux = {
        default = devShell;
        # What scripts/release.sh needs on top: cross builds and packaging.
        ci = pkgs.mkShell {
          inputsFrom = [ devShell ];
          packages = with pkgs; [
            cargo-zigbuild
            zig
            nfpm
            nsis
            zip
            curl
          ];
        };
      };
    };
}
