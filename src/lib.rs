//! wl-copyfile — copy a file to the Wayland clipboard in several representations
//! at once, so any application can paste it in the form it understands.
//!
//! A single clipboard selection is offered as:
//!   * the file's own media type (e.g. `image/png`) — pastes as an image into
//!     chats and editors;
//!   * the file's path as `text/plain` (and the usual text aliases) — pastes as
//!     a path into terminals and CLIs;
//!   * `text/uri-list` plus the GNOME/KDE file-manager formats — pastes as the
//!     actual file into Nautilus/Dolphin;
//!   * any further format given with `--also MIME=FILE`, e.g. `text/html` next
//!     to a plain text.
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
//!   * [`notify`] — the optional desktop notification, through `notify-send`;
//!   * this root — the IO orchestration that wires those together.

mod cli;
mod notify;
mod platform;
mod sources;

pub use cli::Cli;

use std::io::Read;
use std::path::Path;

use wl_clipboard_rs::copy::{ClipboardType, Options, ServeRequests};

/// Boxed error so the binary can bubble up I/O and clipboard errors uniformly.
/// A typed error enum would be ceremony for a tool whose only error consumer is
/// `main`, which prints the message and exits non-zero.
pub type BoxError = Box<dyn std::error::Error>;

/// Copy `cli.file` to the clipboard according to `cli`.
///
/// This is the impure shell: it reads the file (or standard input) and the
/// `--also` files, resolves the media type and the absolute path, asks
/// [`sources::build_sources`] (pure) to assemble the payloads, configures the
/// clipboard, and then either serves in the foreground or hands off to
/// [`platform::fork_into_background`].
pub fn run(cli: Cli) -> Result<(), BoxError> {
    let from_stdin = cli.file.as_os_str() == "-";
    let bytes = if from_stdin {
        let mut buffer = Vec::new();
        std::io::stdin()
            .read_to_end(&mut buffer)
            .map_err(|e| format!("standard input: {e}"))?;
        buffer
    } else {
        read(&cli.file)?
    };

    // The media type the file's bytes are served under. Standard input has no
    // extension to go by; text is what is piped in nearly always.
    let media_type = match cli.mime_type {
        Some(t) => t,
        None if from_stdin => "text/plain".to_string(),
        None => sources::detect_mime(&cli.file).to_string(),
    };

    let mut named = vec![media_type.as_str()];
    named.extend(cli.also.iter().map(|(mime, _)| mime.as_str()));
    if let Some(mime) = sources::first_duplicate(&named) {
        return Err(format!("{mime} is given twice; one format can carry one payload").into());
    }
    let mut formats: Vec<String> = named.iter().map(|mime| mime.to_string()).collect();

    let mut also = Vec::with_capacity(cli.also.len());
    for (mime, file) in &cli.also {
        also.push((mime.clone(), read(file)?));
    }

    // Resolve to an absolute path here (the one IO step in path handling) so
    // build_sources itself stays pure and unit-testable. Fall back to the given
    // path if it cannot be resolved — the file was already read successfully.
    let include_path = !cli.no_path && !from_stdin;
    let abs = std::fs::canonicalize(&cli.file).unwrap_or_else(|_| cli.file.clone());
    let sources = sources::build_sources(&abs, bytes, media_type, also, include_path);
    if include_path {
        formats.push("path".to_string());
    }

    // Always prepare in the foreground (the library asserts it) and fork
    // ourselves, exactly like wl-copy, so the clipboard keeps being served after
    // this process hands control back to the shell.
    let mut opts = Options::new();
    opts.foreground(true)
        .trim_newline(cli.trim_newline)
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

    let what = if from_stdin {
        "standard input".to_string()
    } else {
        cli.file.display().to_string()
    };
    if cli.verbose {
        eprintln!("wl-copyfile: copied {what} as {}", formats.join(", "));
    }

    // The selection is ours from here on, so this is the moment to say so. A
    // notification that cannot be shown is reported but does not undo the copy.
    if let Some(text) = &cli.notify {
        let what = match text.as_str() {
            "" if from_stdin => what.clone(),
            "" => cli
                .file
                .file_name()
                .map_or(what.clone(), |name| name.to_string_lossy().into_owned()),
            text => text.to_string(),
        };
        if let Err(e) = notify::send(&what) {
            eprintln!("wl-copyfile: copied, but could not show the notification: {e}");
        }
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

/// Read a file, naming it in the error.
fn read(file: &Path) -> Result<Vec<u8>, BoxError> {
    std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()).into())
}
