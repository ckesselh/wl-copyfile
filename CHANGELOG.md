# Changelog

All notable changes to wl-copyfile are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-06-23

Initial release.

### Added

- Copy a file to the Wayland clipboard under multiple MIME types from a single
  selection: the file's media type (e.g. `image/png`), its path as `text/plain`
  (plus the usual text aliases), a `file://` URI as `text/uri-list`, and the
  GNOME/KDE file-manager copy formats. The receiving application picks whichever
  representation it understands.
- Media-type autodetection from the file extension, overridable with
  `--type`.
- Backgrounding like `wl-copy` (fork + serve), with `--foreground` and
  `--paste-once`.
- Regular or `--primary` selection; `--no-path` for image-only.
- Man page and bash/zsh/fish completions generated from the single `clap`
  command definition.
