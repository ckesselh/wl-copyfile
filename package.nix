{
  lib,
  rustPlatform,
  pkg-config,
  installShellFiles,
  libnotify,
  wayland,
}:

# wl-copyfile: copy a file to the Wayland clipboard in several representations at
# once (its media type, its path, and the file itself), so any app can paste it
# in the form it understands. A thin CLI over wl-clipboard-rs' multi-MIME copy.
rustPlatform.buildRustPackage {
  pname = "wl-copyfile";
  version = "0.2.0";

  src = ./.;

  # Use cargoHash (fetchCargoVendor), not cargoLock.lockFile (importCargoLock):
  # crates.io 403s nixpkgs' default fetchurl UA, and only fetchCargoVendor sends
  # an allowed UA. Regenerate on dependency changes: set this to lib.fakeHash,
  # build, then copy the printed hash back here.
  cargoHash = "sha256-yAdZfsIwzCCKEN4X9lb1NGUzgbpC1ZbGmkgY1oMBnVA=";

  nativeBuildInputs = [
    pkg-config # locates libwayland-client for wl-clipboard-rs (wayland-sys)
    installShellFiles # provides installManPage / installShellCompletion
  ];

  buildInputs = [
    wayland # libwayland-client, linked by wl-clipboard-rs
  ];

  # `--notify` runs notify-send. Its path is compiled in, so the option works
  # wherever the package is installed, without a wrapper around the binary.
  env.WL_COPYFILE_NOTIFY_SEND = lib.getExe' libnotify "notify-send";

  # Generate the man page + bash/zsh/fish completions from the single clap
  # command (via the build-only wl-copyfile-gen-assets helper), install them,
  # then delete the helper so only `wl-copyfile` ships. Runs after the bins are
  # in $out, so the helper is available to execute.
  postInstall = ''
    assets="$(mktemp -d)"
    "$out/bin/wl-copyfile-gen-assets" "$assets"

    installManPage "$assets/wl-copyfile.1"
    installShellCompletion \
      --bash "$assets/wl-copyfile.bash" \
      --zsh "$assets/_wl-copyfile" \
      --fish "$assets/wl-copyfile.fish"

    rm -f "$out/bin/wl-copyfile-gen-assets"
    rm -rf "$assets"
  '';

  meta = {
    description = "Copy a file to the Wayland clipboard as an image, a path, and a file at once";
    longDescription = ''
      wl-copyfile copies a file to the Wayland clipboard and offers it under
      several MIME types from a single selection, so the receiving application
      can paste whichever representation it understands: the file's own media
      type (e.g. image/png) for chats and editors, the file's path as text for
      terminals and CLIs, and text/uri-list plus the GNOME/KDE file-manager
      formats for Nautilus/Dolphin. Further formats can be added to the same
      selection (--also), e.g. text/html next to a plain text, and a desktop
      notification can confirm the copy (--notify). Like wl-copy it forks and keeps serving paste
      requests in the background. Built on wl-clipboard-rs' multi-MIME copy.
    '';
    homepage = "https://github.com/ckesselh/wl-copyfile";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "wl-copyfile";
  };
}
