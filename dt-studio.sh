#!/usr/bin/env bash
# Linux launcher: builds (first time) and runs the desktop app inside the nix dev shell, which provides webkit2gtk and GTK.
# On other distributions install webkit2gtk-4.1 + GTK3 and run `cargo run --release` instead.
cd "$(dirname "$0")" && exec nix develop --command bash -c 'export WEBKIT_DISABLE_DMABUF_RENDERER=1; cargo run --release -- "$@"' _ "$@"
