{
  description = "Dirt Town Mod Suite: build a Dirt Town vehicle mod from a Blender model and edit it in a desktop app";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      # the native (egui) window: X11/Wayland, keyboard and OpenGL are loaded at run time
      nativeLibs = with pkgs; [ libxkbcommon wayland libGL vulkan-loader mesa (pkgs.libx11 or pkgs.xorg.libX11) (pkgs.libxcursor or pkgs.xorg.libXcursor) (pkgs.libxrandr or pkgs.xorg.libXrandr) (pkgs.libxi or pkgs.xorg.libXi) (pkgs.libxcb or pkgs.xorg.libxcb) ];
      libs = with pkgs; [ webkitgtk_4_1 gtk3 libsoup_3 glib cairo pango gdk-pixbuf atk harfbuzz openssl librsvg glib-networking ];
    in {
      devShells.${system}.default = pkgs.mkShell {
        # uv, python3 and a C/C++ compiler with make are what a full export needs: the developers' mod_walk.py (scipy, numpy) and
        # mod_coarse.py (meshoptimizer, built from source) run through uv. mod_build.py runs inside Blender's own Python.
        packages = [ pkgs.cargo pkgs.rustc pkgs.gcc pkgs.gnumake pkgs.pkg-config pkgs.blender pkgs.jq pkgs.cargo-tauri pkgs.wrapGAppsHook3 pkgs.uv pkgs.python313 pkgs.xvfb-run (pkgs.xorg-server or pkgs.xorg.xorgserver) pkgs.imagemagick (pkgs.xwininfo or pkgs.xorg.xwininfo) pkgs.mesa-demos pkgs.xdotool ] ++ libs ++ nativeLibs;
        shellHook = ''
          # uv uses this shell's Python instead of downloading one (a downloaded interpreter does not run on NixOS)
          export UV_PYTHON_DOWNLOADS=never UV_PYTHON="${pkgs.python313}/bin/python3"
          # the prebuilt numpy / scipy wheels uv fetches need the C++ runtime, which NixOS does not put on the default library path
          export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath nativeLibs}:${pkgs.stdenv.cc.cc.lib}/lib:${pkgs.zlib}/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
          # the developers' tools (mod_build.py, mod_walk.py, mod_coarse.py): the editor finds this folder by itself when it is set
          export GIO_EXTRA_MODULES="${pkgs.glib-networking}/lib/gio/modules"
          export XDG_DATA_DIRS="${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}:${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}:$XDG_DATA_DIRS"
        '';
      };
      # CLI/browser-mode binaries (no window): static Linux and a Windows .exe
      packages.${system} = let
        mk = p: p.rustPlatform.buildRustPackage { pname = "dt-studio"; version = "0.2.0"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; buildNoDefaultFeatures = true; };
      in { windows-cli = mk pkgs.pkgsCross.mingwW64; linux-static-cli = mk pkgs.pkgsStatic;
        windows-gui = (pkgs.pkgsCross.mingwW64.rustPlatform.buildRustPackage { pname = "dt-studio-gui"; version = "0.2.0"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; });
        # the egui desktop program for Windows: no WebView2 and no DLL beside it, OpenGL comes with Windows
        windows-native = pkgs.pkgsCross.mingwW64.rustPlatform.buildRustPackage { pname = "dt-studio-native"; version = "0.2.1"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; buildNoDefaultFeatures = true; buildFeatures = [ "native" ]; }; };
    };
}
