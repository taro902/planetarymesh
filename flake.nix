{
  description = "PlanetaryMesh reproducible polyglot toolchain, formal verification suite, and WASM ThinLTO environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
        };
        rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;

        coreTools = with pkgs; [
          rustToolchain
          zig
          llvmPackages_20.llvm
          llvmPackages_20.clang
          llvmPackages_20.lld
          llvmPackages_20.mlir
          cmake
          ninja
          binaryen
          brotli
          wasm-tools
          wit-bindgen
          just
          nodejs_22
          pnpm_10
          python313
          pkg-config
          git
        ];

        formalTools = with pkgs; [
          coq
          elan
          proverif
          z3
          jdk21_headless
          tlaplusToolbox
        ];
      in
      {
        devShells = {
          default = pkgs.mkShell {
            name = "planetarymesh-dev";
            packages = coreTools;
            shellHook = ''
              export PM_BROTLI_BUDGET_BYTES=370688
              export PM_WASM_BUDGET_BYTES=352256
              export PM_SHIM_BUDGET_BYTES=18432
              export CARGO_TERM_COLOR=always
              export LLVM_SYS_201_PREFIX="${pkgs.llvmPackages_20.llvm.dev}"
              export MLIR_DIR="${pkgs.llvmPackages_20.mlir.dev}/lib/cmake/mlir"
            '';
          };

          formal = pkgs.mkShell {
            name = "planetarymesh-formal";
            packages = coreTools ++ formalTools;
            shellHook = ''
              export PM_FORMAL_GATE=1
              export Z3_BIN="${pkgs.z3}/bin/z3"
            '';
          };

          ci = pkgs.mkShell {
            name = "planetarymesh-ci";
            packages = coreTools ++ formalTools;
            shellHook = ''
              export CI=true
              export PM_BROTLI_BUDGET_BYTES=370688
              export PM_WASM_BUDGET_BYTES=352256
              export PM_SHIM_BUDGET_BYTES=18432
            '';
          };
        };
      }
    );
}