//! The command-line interface.
//!
//! This `clap` command is the single source of truth: the `wl-copyfile` binary
//! parses it, and the build-time `wl-copyfile-gen-assets` helper renders the man
//! page and shell completions from the very same definition (via
//! [`clap::CommandFactory`]), so `--help`, the man page and the completions can
//! never drift apart.

use std::path::PathBuf;

use clap::Parser;

/// Copy a file to the Wayland clipboard in multiple representations at once.
///
/// By default the file is offered both as its own media type (so it pastes as an
/// image into chats and editors) and as its filesystem path (so it pastes as a
/// path into terminals and CLIs), plus text/uri-list and the GNOME/KDE
/// file-manager formats (so it pastes as the file itself into a file manager).
/// The receiving application picks whichever form it understands.
///
/// Like wl-copy, the process forks and keeps serving paste requests in the
/// background until the selection is replaced; pass --foreground to stay
/// attached.
#[derive(Parser, Debug)]
#[command(name = "wl-copyfile", version, about, long_about = None)]
pub struct Cli {
    /// File to copy to the clipboard.
    #[arg(value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    pub file: PathBuf,

    /// Override the media type of the file (autodetected from the extension
    /// otherwise, e.g. image/png). Note: forcing a text type (e.g. text/plain)
    /// makes the file's own contents — not its path — the pasted text.
    #[arg(short = 't', long = "type", value_name = "MIME")]
    pub mime_type: Option<String>,

    /// Offer only the file's media type; skip the path, uri-list and
    /// file-manager representations.
    #[arg(long = "no-path")]
    pub no_path: bool,

    /// Use the "primary" selection instead of the regular clipboard.
    #[arg(short = 'p', long = "primary")]
    pub primary: bool,

    /// Stay in the foreground serving paste requests instead of forking into the
    /// background.
    #[arg(short = 'f', long = "foreground")]
    pub foreground: bool,

    /// Serve a single paste request, then exit (clears the clipboard after the
    /// first paste).
    #[arg(short = 'o', long = "paste-once")]
    pub paste_once: bool,

    /// Print what was copied to stderr.
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,
}
