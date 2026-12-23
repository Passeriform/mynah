{
  description = "mynah devShell";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    self,
    nixpkgs,
    fenix,
    ...
  }: let
    supportedSystems = [
      "x86_64-linux"
      "aarch64-linux"
      "x86_64-darwin"
      "aarch64-darwin"
    ];
  in {
    devShells = nixpkgs.lib.genAttrs supportedSystems (system: let
      profile = "rust";
      pkgs = import nixpkgs {inherit system;};
      toolchain = fenix.packages.${system}.stable.withComponents [
        "cargo"
        "clippy"
        "rust-src"
        "rustc"
        "rust-analyzer"
      ];
    in {
      default = pkgs.mkShell {
        packages =
          [toolchain]
          ++ (with pkgs; [
            alejandra
            statix
            deadnix
            nil
            nixd
            lldb
            libxkbcommon
          ]);

        shellHook = ''
          export VSCODE_PROFILE="${profile}";
          export RUSTC_ETC="${fenix.packages.${system}.stable.rustc}/lib/rustlib/etc"
        '';
      };
    });
  };
}
