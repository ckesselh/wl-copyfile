# Changelog

All notable changes to wl-copyfile are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-01

The selection can now carry formats of the caller's choosing, which makes
wl-copyfile usable for text as well: one copy that pastes formatted into a mail
editor and plain into a terminal.

### Added

- `--also MIME=FILE` (repeatable) offers the contents of further files under
  further MIME types from the same selection, e.g. `text/html` next to
  `text/plain`.
- `-` as the file reads the data from standard input, offered as `text/plain`
  unless `--type` says otherwise.
- `-n` / `--trim-newline` drops one trailing newline from the text formats, like
  `wl-copy -n`.
- `--notify[=TEXT]` shows a desktop notification through `notify-send` once the
  data is on the clipboard, with the sound hint `message-new-instant`.

### Changed

- Plain text is now always the first text format, so it is what the text aliases
  (`text/plain;charset=utf-8`, `STRING`, `UTF8_STRING`, `TEXT`) carry. Before,
  a file copied with a text type other than `text/plain` (e.g. `--type
  text/html`) gave its path as `text/plain` but its contents under the aliases.
- `--verbose` lists all formats that were offered.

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
