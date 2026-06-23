//! wl-copyfile — copy a file to the Wayland clipboard in several representations
//! at once, so any application can paste it in the form it understands.
//!
//! A single clipboard selection is offered as:
//!   * the file's own media type (e.g. `image/png`) — pastes as an image into
//!     chats and editors;
//!   * the file's path as `text/plain` (and the usual text aliases) — pastes as
//!     a path into terminals and CLIs;
//!   * `text/uri-list` plus the GNOME/KDE file-manager formats — pastes as the
//!     actual file into Nautilus/Dolphin.
//!
//! The receiving application chooses whichever representation it wants; the data
//! source serves a *different* payload per MIME type from one selection. The
//! heavy lifting (the wlroots data-control protocol, the per-MIME send loop) is
//! provided by [`wl_clipboard_rs`]; this crate is the small CLI on top.
//!
//! Module layout (a deliberately light split for a tool this size):
//!   * [`cli`] — the clap command, the single source of truth for `--help`, the
//!     man page and shell completions;
//!   * [`sources`] — the *pure* logic: MIME detection, path encoding and the
//!     order-sensitive assembly of the per-MIME payloads (fully unit-tested);
//!   * [`platform`] — the *only* place `unsafe`/`libc` live: the fork(2)/dup2(2)
//!     backgrounding, behind safe-signature functions with `# Safety` docs;
//!   * this root — the IO orchestration that wires those three together.

mod cli;
mod platform;
mod sources;

pub use cli::Cli;

use wl_clipboard_rs::copy::{ClipboardType, Options, ServeRequests};

/// Boxed error so the binary can bubble up I/O and clipboard errors uniformly.
/// A typed error enum would be ceremony for a tool whose only error consumer is
/// `main`, which prints the message and exits non-zero.
pub type BoxError = Box<dyn std::error::Error>;

/// Copy `cli.file` to the clipboard according to `cli`.
///
/// This is the impure shell: it reads the file, resolves the media type and the
/// absolute path, asks [`sources::build_sources`] (pure) to assemble the
/// payloads, configures the clipboard, and then either serves in the foreground
/// or hands off to [`platform::fork_into_background`].
pub fn run(cli: Cli) -> Result<(), BoxError> {
    let bytes = std::fs::read(&cli.file).map_err(|e| format!("{}: {e}", cli.file.display()))?;

    // The media type served to image/binary consumers.
    let media_type = match cli.mime_type {
        Some(t) => t,
        None => sources::detect_mime(&cli.file).to_string(),
    };

    // Resolve to an absolute path here (the one IO step in path handling) so
    // build_sources itself stays pure and unit-testable. Fall back to the given
    // path if it cannot be resolved — the file was already read successfully.
    let abs = std::fs::canonicalize(&cli.file).unwrap_or_else(|_| cli.file.clone());
    let sources = sources::build_sources(&abs, bytes, media_type.clone(), !cli.no_path);

    // Always prepare in the foreground (the library asserts it) and fork
    // ourselves, exactly like wl-copy, so the clipboard keeps being served after
    // this process hands control back to the shell.
    let mut opts = Options::new();
    opts.foreground(true)
        .clipboard(if cli.primary {
            ClipboardType::Primary
        } else {
            ClipboardType::Regular
        })
        .serve_requests(if cli.paste_once {
            ServeRequests::Only(1)
        } else {
            ServeRequests::Unlimited
        });

    let prepared = opts.prepare_copy_multi(sources)?;

    if cli.verbose {
        eprintln!("wl-copyfile: copied {} as {media_type}", cli.file.display());
    }

    if cli.foreground {
        prepared.serve()?;
        return Ok(());
    }

    // Background: fork, the child keeps serving while the parent returns to the
    // shell. The unsafe syscalls live entirely in `platform`.
    platform::fork_into_background(move || prepared.serve())?;
    Ok(())
}
