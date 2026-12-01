# wl-copyfile

Copy a file to the **Wayland clipboard** in several representations at once, so
*any* application can paste it in the form it understands — the same copy pastes
as an **image** in a chat app, as a **path** in a terminal, and as the **file
itself** in a file manager.

```console
$ wl-copyfile ~/Pictures/shot.png
# now paste:
#   Slack / WhatsApp Web / an editor   -> the image
#   a terminal, an AI CLI, a text box  -> /home/you/Pictures/shot.png
#   Nautilus / Dolphin                 -> the file, copied in
```

It is a small companion to [`wl-clipboard`](https://github.com/bugaevc/wl-clipboard):
`wl-copy` puts *one* thing on the clipboard; `wl-copyfile` puts a file there
under *many* MIME types from a single selection, and lets the receiver choose.

## Why

`wl-copy < shot.png` only advertises `image/png`. Paste it into Slack and you get
the image; paste it into a terminal (or a terminal-based AI CLI) and you get
**nothing** — the terminal asks the clipboard for text, the clipboard only has
an image, so the paste is empty.

`wl-copyfile` fixes that by serving different bytes per MIME type from one
clipboard selection:

| Consumer | Asks for | Gets |
| --- | --- | --- |
| Slack, WhatsApp Web, Chromium, Firefox, GIMP | `image/png` | the image |
| kitty / VTE terminals, AI CLIs, text fields | `text/plain` | the file's path |
| Nautilus, Dolphin | `text/uri-list`, `x-special/gnome-copied-files`, `application/x-kde-cutselection` | the file (a copy) |

The data source advertises all of them; each app picks by its own preference, so
the right thing happens everywhere without you choosing a format up front.

## Features

- One copy, many representations — image **and** path **and** file, from a single
  selection.
- Media type autodetected from the extension (`image/png`, `image/jpeg`,
  `image/webp`, `application/pdf`, …) or forced with `--type`.
- Backgrounds itself like `wl-copy` (forks and keeps serving paste requests);
  `--foreground` to stay attached, `--paste-once` to clear after one paste.
- Regular or `--primary` selection.
- Works with any file, not just images (the path / uri-list / file-manager
  representations always apply).
- Further formats of your choosing in the same selection (`--also`): a text as
  `text/plain` **and** `text/html`, so a mail editor pastes it formatted and a
  terminal pastes it plain.
- Reads from standard input (`-`), and can confirm the copy with a desktop
  notification (`--notify`).
- Polished `--help`, a man page, and bash/zsh/fish completions — all generated
  from one source.

## Install

### With Nix (flakes)

```console
$ nix run github:ckesselh/wl-copyfile -- ~/Pictures/shot.png
```

Or add the flake as an input and use the overlay (`overlays.default` exposes
`pkgs.wl-copyfile`):

```nix
{
  inputs.wl-copyfile.url = "github:ckesselh/wl-copyfile";
  # then, in your package set:
  #   overlays = [ wl-copyfile.overlays.default ];
  #   environment.systemPackages = [ pkgs.wl-copyfile ];   # or home.packages
}
```

### From source

Needs a Rust toolchain, `pkg-config`, and `libwayland-client` development files.

```console
$ cargo build --release
$ install -Dm755 target/release/wl-copyfile ~/.local/bin/wl-copyfile
```

## Usage

```console
$ wl-copyfile FILE [OPTIONS]
```

```console
# copy a screenshot — paste it anywhere
$ wl-copyfile ~/Pictures/shot.png

# image only, no path/uri-list representations
$ wl-copyfile --no-path logo.png

# force the media type
$ wl-copyfile --type image/webp frame

# stay in the foreground (e.g. to see it serve, or under a supervisor)
$ wl-copyfile --foreground shot.png

# put it on the primary selection (middle-click paste)
$ wl-copyfile --primary shot.png

# a text in two formats: formatted where HTML is understood, plain elsewhere
$ wl-copyfile --no-path --type text/plain reply.txt --also text/html=reply.html

# text from a pipe, without the trailing newline, confirmed by a notification
$ echo 'git push --force-with-lease' | wl-copyfile -n - --notify='The push command'
```

### Options

| Flag | Meaning |
| --- | --- |
| `-t`, `--type <MIME>` | Override the autodetected media type. |
| `--no-path` | Offer only the media type; skip path / uri-list / file-manager forms. |
| `--also <MIME=FILE>` | Offer FILE's contents under MIME as well. Repeatable. |
| `-n`, `--trim-newline` | Drop one trailing newline from the text formats. |
| `--notify[=TEXT]` | Show a desktop notification once copied; TEXT says what it was. |
| `-p`, `--primary` | Use the primary selection instead of the regular clipboard. |
| `-f`, `--foreground` | Stay in the foreground instead of forking. |
| `-o`, `--paste-once` | Serve a single paste, then exit. |
| `-v`, `--verbose` | Print what was copied. |

`FILE` may be `-` for standard input, which is offered as `text/plain` (or as
`--type`) and has no path representations.

See `man wl-copyfile` for the full reference.

### Several formats (`--also`)

Each `--also MIME=FILE` adds one more format to the selection, served from that
file. Whatever order the formats are given in, `text/plain` is what terminals
and text fields get: it also backs the `text/plain;charset=utf-8`, `STRING`,
`UTF8_STRING` and `TEXT` aliases. A `text/plain` given this way takes the place
of the file's path as the pasted text; the path stays available as
`text/uri-list`. Naming one type twice is an error.

### Notification (`--notify`)

`--notify` shows "Copied to clipboard" with the file name, sent
with `notify-send` under the application name `wl-copyfile`. Give the text
after an equals sign (`--notify='Reply to Anna'`) to say what was copied in
your own words. If the notification cannot be shown, the copy still stands and
a warning goes to stderr.

The notification asks for the sound `message-new-instant`. Daemons with sound
support play it. [mako](https://github.com/emersion/mako) has none, but can run
a player for this application's notifications:

```ini
[app-name=wl-copyfile]
on-notify=exec pw-play /usr/share/sounds/freedesktop/stereo/message-new-instant.oga
```

## How it works

Wayland's clipboard lets a data source advertise multiple MIME types and answer
each paste with whatever bytes it likes. `wl-copyfile` advertises, from one
selection:

- the file's bytes under its media type (`image/png`, …);
- the absolute **path** as `text/plain` (plus the `text/plain;charset=utf-8`,
  `STRING`, `UTF8_STRING`, `TEXT` aliases) — a bare path, no `file://`, no
  trailing newline, so it pastes cleanly into a terminal;
- a `file://` URI as `text/uri-list` (CRLF-terminated, per RFC 2483);
- `x-special/gnome-copied-files` and `application/x-kde-cutselection` so GTK/Qt
  file managers paste the file itself;
- the contents of every `--also` file under the type given for it.

The protocol work — talking `zwlr_data_control_manager_v1`, the per-MIME send
loop, daemonizing — is handled by
[`wl-clipboard-rs`](https://github.com/YaLTeR/wl-clipboard-rs); `wl-copyfile`
assembles the representations and forks to keep serving them.

## Limitations

- Wayland only, and the compositor must support `wlr-data-control`
  (`zwlr_data_control_manager_v1`) — wlroots compositors (Hyprland, Sway, …).
  `--primary` additionally needs data-control v2+.
- A handful of apps with custom paste handlers may prefer the text path over the
  image; the named chat/editor apps prefer the image in practice.
- The clipboard is served by the backgrounded process: it lives until the
  selection is replaced (normal `wl-copy` behaviour).

## Development

```console
$ task          # list tasks
$ task build
$ task test
$ task check    # fmt-check + clippy + test + man-page drift
$ task docs     # regenerate man/wl-copyfile.1 from the clap command
$ task nix-build
```

The CLI is defined once as a `clap` struct in `src/lib.rs`; `--help`, the man
page, and the shell completions are all generated from it, so they cannot drift.

## License

MIT — see [LICENSE](LICENSE).

This is an independent tool and is not affiliated with the `wl-clipboard`
project.
