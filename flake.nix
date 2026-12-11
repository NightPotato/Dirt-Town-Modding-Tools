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
        # uv, python3 and a C/C++ compiler with make are what a full export needs: the developers' mod_walk.py (scipy, numpy) and
        # mod_coarse.py (meshoptimizer, built from source) run through uv. mod_build.py runs inside Blender's own Python.
        packages = [ pkgs.cargo pkgs.rustc pkgs.gcc pkgs.gnumake pkgs.pkg-config pkgs.blender pkgs.jq pkgs.cargo-tauri pkgs.wrapGAppsHook3 pkgs.uv pkgs.python313 ] ++ libs;
        shellHook = ''
          # uv uses this shell's Python instead of downloading one (a downloaded interpreter does not run on NixOS)
          export UV_PYTHON_DOWNLOADS=never UV_PYTHON="${pkgs.python313}/bin/python3"
          # the prebuilt numpy / scipy wheels uv fetches need the C++ runtime, which NixOS does not put on the default library path
          export LD_LIBRARY_PATH="${pkgs.stdenv.cc.cc.lib}/lib:${pkgs.zlib}/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
          # the developers' tools (mod_build.py, mod_walk.py, mod_coarse.py): the editor finds this folder by itself when it is set
          [ -d "$PWD/../../Ref/official/format2/tools" ] && export DT_OFFICIAL_TOOLS="$(cd "$PWD/../../Ref/official/format2/tools" && pwd)"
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
