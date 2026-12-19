{ inputs, ... }:
{
  perSystem = { config, self', pkgs, lib, ... }: {
    devShells.default = pkgs.mkShell {
      name = "pm3-itso-shell";
      inputsFrom = [
        self'.devShells.rust
        config.pre-commit.devShell # See ./nix/modules/pre-commit.nix
      ];
      packages = with pkgs; [
        just
        nixd # Nix language server
        bacon
        pkgsCross.armv7l-hf-multiplatform.pkgsMusl.stdenv.cc
        pkgsCross.armv7l-hf-multiplatform.stdenv.cc
        patchelf
        SDL2
        pkg-config
        cmake
      ];
    };
  };
}
