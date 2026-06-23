# Changelog

All notable changes to wl-copyfile are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-06-24

First public release: a small companion to `wl-clipboard` that copies a *file*
to the Wayland clipboard under several MIME types at once, so a single copy
pastes as an image in chat apps, as a path in terminals and AI CLIs, and as the
file itself in a file manager — the receiving application picks the form it
understands.

### Added

- Copy a file to the Wayland clipboard under multiple MIME types from one
  selection: the file's media type (e.g. `image/png`), its path as `text/plain`
  (plus the `text/plain;charset=utf-8` / `STRING` / `UTF8_STRING` / `TEXT`
  aliases), a `file://` URI as `text/uri-list`, and the GNOME/KDE file-manager
  copy formats (`x-special/gnome-copied-files`, `application/x-kde-cutselection`).
- Media-type autodetection from the file extension, overridable with `--type`.
- Backgrounding like `wl-copy` (fork + serve), with `--foreground` to stay
  attached and `--paste-once` to clear after a single paste.
- Regular or `--primary` selection; `--no-path` for an image-only copy.
- A man page and bash/zsh/fish completions generated from the single `clap`
  command definition, and a Nix flake (package + overlay).
