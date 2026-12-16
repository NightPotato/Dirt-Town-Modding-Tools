# The CI runner

Releases are built by `.github/workflows/release.yml` on **a machine you run yourself** (a GitHub self-hosted runner), so GitHub's build minutes are never used.
Nothing builds on a normal push or pull request. A release is built only when a commit lands on `main` with `[ci-build]` in its message (a merge commit
counts: put it in the merge message). The version is `Cargo.toml`'s; raise it in that commit. The release `vX.Y.Z` it publishes carries the program for Linux
(plain and AppImage) and Windows, the command-line builds, and `SHA256SUMS`, which the in-program updater verifies.

## What the runner machine needs

| Need | Why |
|---|---|
| Linux x86-64, a few GB of disk | the build is a full Rust compile of the program |
| **Docker** (the runner's user in the `docker` group) | the Linux program is built in an `ubuntu:22.04` container so it links against an old glibc and runs on most distributions. Cargo's downloads and the toolchain are kept in two named volumes (`dt-ci-cargo`, `dt-ci-rustup`), so later builds are fast. |
| **Nix** with flakes | the Windows programs are cross-built (`nix build .#windows-native .#windows-cli`) and `gh` publishes the release (`nix shell nixpkgs#gh`). |
| Network access to `github.com`, `static.rust-lang.org`, `archive.ubuntu.com`, `cache.nixos.org` | downloads |

The Windows build needs no Windows machine, but nobody has run the result on Windows yet: try the first release there.

## Setting it up

1. On GitHub: the repository's **Settings → Actions → Runners → New self-hosted runner**, choose Linux x64, and follow the commands it shows (download, `./config.sh --url ... --token ...`). Keep the default labels (`self-hosted`, `linux`, `x64`): the workflow asks for exactly those.
2. Run it as a service so it survives a reboot: `sudo ./svc.sh install && sudo ./svc.sh start` (on NixOS use `services.github-runners.<name>` with `url`, `tokenFile`, `user`, and `extraPackages = [ pkgs.docker pkgs.nix pkgs.git ]`; enable `virtualisation.docker`).
3. Check it shows as **Idle** under Runners. Push a commit to `main` with `[ci-build]` in its message: the three jobs (`linux`, `windows`, `publish`) run in turn, because a runner does one job at a time.
4. Under the repository's **Settings → Actions → General**, set *Workflow permissions* to **Read and write** so `publish` can create the release.

## Safety

A self-hosted runner runs whatever a workflow tells it to, on your machine. This workflow only runs on pushes to `main`, which only you can make; do not
add triggers for pull requests, and keep **Actions → General → Fork pull request workflows** at *Require approval*. Run the runner as an ordinary user, not root.
The workflow's only secret is the automatic `GITHUB_TOKEN`.

## If it fails

* *"docker: permission denied"*: the runner's user is not in the `docker` group.
* *"nix: command not found"* in the `windows` or `publish` job: the service's `PATH` lacks Nix; add it to the runner's `.env` file (`PATH=...`) and restart the service.
* A step that installs packages fails in the container: look at the log of `tools and the window's libraries`; the libraries are those the window needs (X11, Wayland, OpenGL, libudev for gamepads).
* The release exists but lacks a file: run the workflow again with the same version; it uploads over the files that are there (`--clobber`).
* To build the Windows and static Linux command-line programs by hand without CI: `scripts/release.sh`.
