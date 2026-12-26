{
  inputs.nixpkgs.url = "https://releases.nixos.org/nixpkgs/nixpkgs-27.05pre1144026.1e69be93f906/nixexprs.tar.zst";
  outputs = { self, nixpkgs }:
    let each = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" "x86_64-darwin" ];
    in {
      packages = each (system: let pkgs = nixpkgs.legacyPackages.${system}; in rec {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "showrunner";
          version = (builtins.fromTOML (builtins.readFile ./crates/showrunner/Cargo.toml)).package.version;
          src = self;
          SHOWRUNNER_REVISION = self.rev or (nixpkgs.lib.removeSuffix "-dirty" (self.dirtyRev or ""));
          SHOWRUNNER_DIRTY = if self ? rev then "false" else if self ? dirtyRev then "true" else "";

          cargoLock.lockFile = ./Cargo.lock;
        };
        mcp = default.overrideAttrs (_: { cargoBuildFeatures = [ "mcp" ]; cargoCheckFeatures = [ "mcp" ]; });
      });
      devShells = each (system: let pkgs = nixpkgs.legacyPackages.${system}; in {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc clippy rustfmt gnumake ];
        };
      });
    };
}
