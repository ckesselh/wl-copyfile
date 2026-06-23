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

use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use clap::Parser;
use wl_clipboard_rs::copy::{ClipboardType, MimeSource, MimeType, Options, ServeRequests, Source};

/// Boxed error so the binary can bubble up I/O and clipboard errors uniformly.
pub type BoxError = Box<dyn std::error::Error>;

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
    /// otherwise, e.g. image/png).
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

/// Copy `cli.file` to the clipboard according to `cli`.
pub fn run(cli: Cli) -> Result<(), BoxError> {
    let bytes = std::fs::read(&cli.file).map_err(|e| format!("{}: {e}", cli.file.display()))?;

    // The media type served to image/binary consumers.
    let media_type = match &cli.mime_type {
        Some(t) => t.clone(),
        None => detect_mime(&cli.file).to_string(),
    };

    let sources = build_sources(&cli, bytes, &media_type);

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

    // Fork so the parent returns to the shell while a child keeps serving paste
    // requests. SAFETY: prepare_copy_multi spawns no threads, so doing work in
    // the child after the fork is safe — this mirrors wl-clipboard's own wl-copy.
    match unsafe { libc::fork() } {
        -1 => Err(std::io::Error::last_os_error().into()),
        0 => {
            detach_stdio();
            let _ = prepared.serve();
            std::process::exit(0);
        }
        _ => Ok(()),
    }
}

/// Assemble the per-MIME payloads served from the single selection.
///
/// Ordering matters for exactly one reason: wl-clipboard-rs clones the *first*
/// text-ish source's bytes onto the extra text aliases (text/plain;charset=utf-8,
/// STRING, UTF8_STRING, TEXT). The bare path must therefore be the first
/// text-ish source — ahead of text/uri-list, which is also text-ish — or
/// terminals would paste a `file://` URI instead of a clean path.
fn build_sources(cli: &Cli, bytes: Vec<u8>, media_type: &str) -> Vec<MimeSource> {
    let mut sources = Vec::with_capacity(5);

    // 1. The file's own bytes under its media type. For images this is not
    //    text-ish, so it never competes for the text fallback below.
    sources.push(MimeSource {
        source: Source::Bytes(bytes.into_boxed_slice()),
        mime_type: MimeType::Specific(media_type.to_string()),
    });

    if cli.no_path {
        return sources;
    }

    // Canonicalize so the path and URI are absolute and unambiguous; fall back
    // to the given path if the file cannot be resolved (it was already read).
    let abs = std::fs::canonicalize(&cli.file).unwrap_or_else(|_| cli.file.clone());
    let path_str = abs.to_string_lossy().into_owned();
    let uri = format!("file://{}", encode_path(&abs));

    // 2. Bare path as the generic text payload (no trailing newline, or a
    //    terminal submits the line on paste). This becomes the text fallback.
    sources.push(MimeSource {
        source: Source::Bytes(path_str.into_bytes().into_boxed_slice()),
        mime_type: MimeType::Text,
    });

    // 3. text/uri-list: one file:// URI, CRLF-terminated per RFC 2483.
    sources.push(MimeSource {
        source: Source::Bytes(format!("{uri}\r\n").into_bytes().into_boxed_slice()),
        mime_type: MimeType::Specific("text/uri-list".into()),
    });

    // 4. GNOME file-manager paste ("copy\n<uri>") — Nautilus copies the file in.
    sources.push(MimeSource {
        source: Source::Bytes(format!("copy\n{uri}").into_bytes().into_boxed_slice()),
        mime_type: MimeType::Specific("x-special/gnome-copied-files".into()),
    });

    // 5. KDE companion flag ("0" = copy, not cut) — Dolphin pastes the file.
    sources.push(MimeSource {
        source: Source::Bytes(b"0".to_vec().into_boxed_slice()),
        mime_type: MimeType::Specific("application/x-kde-cutselection".into()),
    });

    sources
}

/// Detach stdin/stdout to /dev/null in the forked child so the tool does not
/// hang a pipeline (e.g. `wl-copyfile shot.png | cat`). stderr is left intact so
/// serve errors can still surface. Mirrors wl-copy.
fn detach_stdio() {
    use std::fs::OpenOptions;
    if let Ok(dev_null) = OpenOptions::new().read(true).write(true).open("/dev/null") {
        let fd = dev_null.as_raw_fd();
        // dup2 makes 0/1 independent copies, so dropping `dev_null` afterwards is
        // fine — its original fd closes but 0/1 keep referring to /dev/null.
        unsafe {
            libc::dup2(fd, 0);
            libc::dup2(fd, 1);
        }
    }
}

/// Guess a file's media type from its extension. Unknown extensions fall back to
/// `application/octet-stream`, which keeps the primary source non-text-ish so the
/// bare-path text fallback stays reliable.
fn detect_mime(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("tif" | "tiff") => "image/tiff",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// Percent-encode a filesystem path for use in a `file://` URI, keeping the path
/// separators and the RFC 3986 "unreserved" set literal.
fn encode_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_image_types() {
        assert_eq!(detect_mime(Path::new("a.png")), "image/png");
        assert_eq!(detect_mime(Path::new("A.JPG")), "image/jpeg");
        assert_eq!(detect_mime(Path::new("x.jpeg")), "image/jpeg");
        assert_eq!(detect_mime(Path::new("x.webp")), "image/webp");
        assert_eq!(detect_mime(Path::new("x.svg")), "image/svg+xml");
    }

    #[test]
    fn unknown_extension_is_octet_stream() {
        assert_eq!(
            detect_mime(Path::new("notes.xyz")),
            "application/octet-stream"
        );
        assert_eq!(detect_mime(Path::new("noext")), "application/octet-stream");
    }

    #[test]
    fn encodes_spaces_and_specials_but_keeps_slashes() {
        assert_eq!(encode_path(Path::new("/tmp/a b.png")), "/tmp/a%20b.png");
        assert_eq!(encode_path(Path::new("/x/y.png")), "/x/y.png");
        assert_eq!(encode_path(Path::new("/a#b?.png")), "/a%23b%3F.png");
    }
}
