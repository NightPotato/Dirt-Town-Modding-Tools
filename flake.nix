{
  description = "Dirt Town Vehicle Studio: build a Dirt Town vehicle mod from a Blender model and edit it in a desktop app";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      libs = with pkgs; [ webkitgtk_4_1 gtk3 libsoup_3 glib cairo pango gdk-pixbuf atk harfbuzz openssl librsvg glib-networking ];
    in {
      devShells.${system}.default = pkgs.mkShell {
        packages = [ pkgs.cargo pkgs.rustc pkgs.gcc pkgs.pkg-config pkgs.blender pkgs.jq pkgs.cargo-tauri pkgs.wrapGAppsHook3 ] ++ libs;
        shellHook = ''
          export GIO_EXTRA_MODULES="${pkgs.glib-networking}/lib/gio/modules"
          export XDG_DATA_DIRS="${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}:${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}:$XDG_DATA_DIRS"
        '';
      };
      # CLI/browser-mode binaries (no window): static Linux and a Windows .exe
      packages.${system} = let
        mk = p: p.rustPlatform.buildRustPackage { pname = "dt-studio"; version = "0.1.0"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; buildNoDefaultFeatures = true; };
      in { windows-cli = mk pkgs.pkgsCross.mingwW64; linux-static-cli = mk pkgs.pkgsStatic;
        windows-gui = (pkgs.pkgsCross.mingwW64.rustPlatform.buildRustPackage { pname = "dt-studio-gui"; version = "0.1.0"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; }); };
    };
}
