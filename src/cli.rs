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
/// With --also the same selection carries further formats of your choosing,
/// e.g. a text as text/plain and as text/html, so a mail editor pastes it
/// formatted and a terminal pastes it plain.
///
/// Like wl-copy, the process forks and keeps serving paste requests in the
/// background until the selection is replaced; pass --foreground to stay
/// attached.
#[derive(Parser, Debug)]
#[command(name = "wl-copyfile", version, about, long_about = None)]
pub struct Cli {
    /// File to copy to the clipboard, or `-` to read the data from standard
    /// input. Standard input has no path, so it is offered as text/plain
    /// (or as --type) only.
    #[arg(value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    pub file: PathBuf,

    /// Offer the contents of FILE under MIME as well, from the same selection.
    /// Repeatable. Plain text (text/plain) is always what terminals and text
    /// fields get, whichever order the formats are given in; a text/plain
    /// given here replaces the file's path as the pasted text.
    #[arg(long = "also", value_name = "MIME=FILE", value_parser = parse_also)]
    pub also: Vec<(String, PathBuf)>,

    /// Override the media type of the file (autodetected from the extension
    /// otherwise, e.g. image/png). Note: forcing a text type (e.g. text/plain)
    /// makes the file's own contents — not its path — the pasted text.
    #[arg(short = 't', long = "type", value_name = "MIME")]
    pub mime_type: Option<String>,

    /// Offer only the file's media type; skip the path, uri-list and
    /// file-manager representations.
    #[arg(long = "no-path")]
    pub no_path: bool,

    /// Drop one trailing newline from the text formats, so a pasted command
    /// does not run by itself.
    #[arg(short = 'n', long = "trim-newline")]
    pub trim_newline: bool,

    /// Show a desktop notification once the data is on the clipboard, with
    /// TEXT as the description of what was copied (default: the file name).
    /// Sent with notify-send; the notification asks for the sound
    /// `message-new-instant`, which notification daemons with sound support
    /// play.
    #[arg(
        long = "notify",
        value_name = "TEXT",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = ""
    )]
    pub notify: Option<String>,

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

/// Parse one `--also MIME=FILE` value, split at the first `=`. A media type
/// with parameters (`text/html;charset=utf-8`) therefore cannot be given; the
/// charset variants of plain text are offered automatically.
fn parse_also(value: &str) -> Result<(String, PathBuf), String> {
    match value.split_once('=') {
        Some((mime, file)) if mime.contains('/') && !file.is_empty() => {
            Ok((mime.to_string(), PathBuf::from(file)))
        }
        _ => Err(format!("expected MIME=FILE, got `{value}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn also_splits_at_the_first_equals_sign() {
        assert_eq!(
            parse_also("text/html=out/a=b.html"),
            Ok(("text/html".to_string(), PathBuf::from("out/a=b.html")))
        );
    }

    #[test]
    fn also_rejects_values_without_type_or_file() {
        assert!(parse_also("text/html").is_err());
        assert!(parse_also("text/html=").is_err());
        assert!(parse_also("html=a.html").is_err());
    }

    #[test]
    fn notify_takes_its_text_only_after_an_equals_sign() {
        let cli = Cli::parse_from(["wl-copyfile", "--notify", "shot.png"]);
        assert_eq!(cli.notify.as_deref(), Some(""));
        assert_eq!(cli.file, PathBuf::from("shot.png"));

        let cli = Cli::parse_from(["wl-copyfile", "--notify=Reply to Anna", "a.txt"]);
        assert_eq!(cli.notify.as_deref(), Some("Reply to Anna"));

        let cli = Cli::parse_from(["wl-copyfile", "a.txt"]);
        assert_eq!(cli.notify, None);
    }
}
