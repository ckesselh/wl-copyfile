{
  description = "wl-copyfile — copy a file to the Wayland clipboard as an image, a path, and a file at once";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: rec {
        wl-copyfile = pkgs.callPackage ./package.nix { };
        default = wl-copyfile;
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          # Build/link deps for wl-clipboard-rs plus the Rust toolchain and the
          # asset generators used by `task docs`.
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.wayland ];
          packages = [
            pkgs.cargo
            pkgs.rustc
            pkgs.rust-analyzer
            pkgs.clippy
            pkgs.rustfmt
            pkgs.go-task
          ];
        };
      });

      overlays.default = final: _prev: {
        wl-copyfile = final.callPackage ./package.nix { };
      };
    };
}
