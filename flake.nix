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
      # nixos-25.11 has cargo-zigbuild 0.20, which hands rustc's
      # -Wl,--fix-cortex-a53-843419 to zig for aarch64; zig rejects it.
      # 0.25 filters it out.
      cargo-zigbuild = pkgs.rustPlatform.buildRustPackage rec {
        pname = "cargo-zigbuild";
        version = "0.25.0";
        src = pkgs.fetchCrate {
          inherit pname version;
          hash = "sha256-n26dPLcUD653Z5gbGYNxCHuQe/5HiFx3uTpJ08iXn1M=";
        };
        cargoLock.lockFile = "${src}/Cargo.lock";
        doCheck = false;
      };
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
          packages = [
            cargo-zigbuild
            pkgs.zig
            pkgs.nfpm
            pkgs.nsis
            pkgs.zip
            pkgs.curl
            pkgs.crane
          ];
        };
      };
    };
}
