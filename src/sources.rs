//! Pure assembly of the per-MIME clipboard payloads, plus the MIME/path helpers.
//!
//! Everything here is deterministic and free of IO and syscalls, so it is fully
//! unit-testable without a Wayland socket or a fork — which matters, because the
//! ordering invariant in [`build_sources`] is the product's headline behaviour
//! and the easiest thing to break by accident.

use std::path::Path;

use wl_clipboard_rs::copy::{MimeSource, MimeType, Source};

/// Assemble the per-MIME payloads served from the single clipboard selection.
///
/// `file` must already be resolved (absolute); `bytes` are the file's contents;
/// `media_type` is the type advertised to image/binary consumers; `include_path`
/// toggles the path / uri-list / file-manager representations.
///
/// # Ordering invariant
///
/// The order of the returned `Vec` is load-bearing, for exactly one reason:
/// wl-clipboard-rs clones the *first* text-ish source's bytes onto the extra
/// text aliases (`text/plain;charset=utf-8`, `STRING`, `UTF8_STRING`, `TEXT`).
/// The bare path must therefore be the first text-ish source — ahead of
/// `text/uri-list`, which is *also* text-ish — or terminals would paste a
/// `file://` URI instead of a clean path. The `precedes` test below pins this.
///
/// One consequence: if `media_type` is itself text-ish (e.g. the caller forced
/// `--type text/plain`), the file-bytes source — pushed first — becomes the text
/// fallback, so the file's contents, not its path, are what pastes as text. That
/// is the intended reading of "treat this file as text"; the path is still
/// reachable via `text/uri-list`.
pub(crate) fn build_sources(
    file: &Path,
    bytes: Vec<u8>,
    media_type: String,
    include_path: bool,
) -> Vec<MimeSource> {
    let mut sources = Vec::with_capacity(5);

    // 1. The file's own bytes under its media type. For images this is not
    //    text-ish, so it never competes for the text fallback below.
    sources.push(MimeSource {
        source: Source::Bytes(bytes.into_boxed_slice()),
        mime_type: MimeType::Specific(media_type),
    });

    if !include_path {
        return sources;
    }

    let path_str = file.to_string_lossy().into_owned();
    let uri = format!("file://{}", encode_path(file));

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

/// Guess a file's media type from its extension. Unknown extensions fall back to
/// `application/octet-stream`, which keeps the primary source non-text-ish so the
/// bare-path text fallback stays reliable.
pub(crate) fn detect_mime(path: &Path) -> &'static str {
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

    /// Find the index of the source advertised under `mime` (a `Specific` type).
    fn index_of(sources: &[MimeSource], mime: &str) -> Option<usize> {
        sources
            .iter()
            .position(|s| matches!(&s.mime_type, MimeType::Specific(m) if m == mime))
    }

    /// Index of the `MimeType::Text` source (the bare-path text fallback).
    fn index_of_text(sources: &[MimeSource]) -> Option<usize> {
        sources
            .iter()
            .position(|s| matches!(s.mime_type, MimeType::Text))
    }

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

    /// The load-bearing invariant: the bare-path text source MUST precede the
    /// text/uri-list source, or wl-clipboard-rs maps the text aliases onto the
    /// file:// URI and terminals paste a URI instead of a clean path.
    #[test]
    fn bare_path_text_precedes_uri_list() {
        let sources = build_sources(
            Path::new("/tmp/shot.png"),
            vec![1, 2, 3],
            "image/png".into(),
            true,
        );
        let text = index_of_text(&sources).expect("a MimeType::Text source");
        let uri = index_of(&sources, "text/uri-list").expect("a text/uri-list source");
        assert!(text < uri, "bare-path text must come before text/uri-list");
    }

    #[test]
    fn full_set_offers_all_representations() {
        let sources = build_sources(
            Path::new("/tmp/shot.png"),
            vec![0u8; 4],
            "image/png".into(),
            true,
        );
        assert!(index_of(&sources, "image/png").is_some());
        assert!(index_of_text(&sources).is_some());
        assert!(index_of(&sources, "text/uri-list").is_some());
        assert!(index_of(&sources, "x-special/gnome-copied-files").is_some());
        assert!(index_of(&sources, "application/x-kde-cutselection").is_some());
    }

    #[test]
    fn no_path_offers_only_the_media_type() {
        let sources = build_sources(
            Path::new("/tmp/shot.png"),
            vec![0u8; 4],
            "image/png".into(),
            false,
        );
        assert_eq!(sources.len(), 1);
        assert!(index_of(&sources, "image/png").is_some());
        assert!(index_of_text(&sources).is_none());
    }
}
