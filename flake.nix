{
  description = "Dirt Town Mod Suite: build a Dirt Town vehicle mod from a Blender model and edit it in a desktop app";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      # the native (egui) window: X11/Wayland, keyboard and OpenGL are loaded at run time
      nativeLibs = with pkgs; [ udev libxkbcommon wayland libGL vulkan-loader mesa (pkgs.libx11 or pkgs.xorg.libX11) (pkgs.libxcursor or pkgs.xorg.libXcursor) (pkgs.libxrandr or pkgs.xorg.libXrandr) (pkgs.libxi or pkgs.xorg.libXi) (pkgs.libxcb or pkgs.xorg.libxcb) ];
    in {
      devShells.${system}.default = pkgs.mkShell {
        # uv, python3 and a C/C++ compiler with make are what a full export needs: the developers' mod_walk.py (scipy, numpy) and
        # mod_coarse.py (meshoptimizer, built from source) run through uv. mod_build.py runs inside Blender's own Python.
        packages = [ pkgs.cargo pkgs.rustc pkgs.gcc pkgs.gnumake pkgs.pkg-config pkgs.blender pkgs.jq pkgs.uv pkgs.python313 pkgs.udev pkgs.xvfb-run (pkgs.xorg-server or pkgs.xorg.xorgserver) pkgs.imagemagick (pkgs.xwininfo or pkgs.xorg.xwininfo) pkgs.mesa-demos pkgs.xdotool ] ++ nativeLibs;
        shellHook = ''
          # uv uses this shell's Python instead of downloading one (a downloaded interpreter does not run on NixOS)
          export UV_PYTHON_DOWNLOADS=never UV_PYTHON="${pkgs.python313}/bin/python3"
          # the prebuilt numpy / scipy wheels uv fetches need the C++ runtime, which NixOS does not put on the default library path
          export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath nativeLibs}:${pkgs.stdenv.cc.cc.lib}/lib:${pkgs.zlib}/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        '';
      };
      # CLI/browser-mode binaries (no window): static Linux and a Windows .exe
      packages.${system} = let
        # the far copy's simplifier is C++: link the C++ runtime into the program so a Windows machine needs no libstdc++-6.dll beside it
        static = '' export CXXSTDLIB="static=stdc++"; export RUSTFLAGS="$RUSTFLAGS -L native=${pkgs.pkgsCross.mingwW64.stdenv.cc.cc}/x86_64-w64-mingw32/lib -C link-arg=${pkgs.pkgsCross.mingwW64.windows.mcfgthreads}/lib/libmcfgthread.a -C link-arg=-lntdll -C link-arg=-lkernel32 -C link-arg=-lssp -C link-arg=-ladvapi32 -C link-arg=-lmsvcrt"; export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="$CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS -L native=${pkgs.pkgsCross.mingwW64.stdenv.cc.cc}/x86_64-w64-mingw32/lib -C link-arg=${pkgs.pkgsCross.mingwW64.windows.mcfgthreads}/lib/libmcfgthread.a -C link-arg=-lntdll -C link-arg=-lkernel32 -C link-arg=-lssp -C link-arg=-ladvapi32 -C link-arg=-lmsvcrt" '';
        mk = p: p.rustPlatform.buildRustPackage { pname = "dt-studio-cli"; version = "0.3.2"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; buildNoDefaultFeatures = true; preBuild = static;
      };
      in { windows-cli = mk pkgs.pkgsCross.mingwW64; linux-static-cli = mk pkgs.pkgsStatic;
        windows-native = pkgs.pkgsCross.mingwW64.rustPlatform.buildRustPackage { pname = "dt-studio"; version = "0.3.2"; src = ./.; cargoLock.lockFile = ./Cargo.lock; doCheck = false; preBuild = static; }; };
    };
}
