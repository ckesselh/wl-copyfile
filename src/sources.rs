//! Pure assembly of the per-MIME clipboard payloads, plus the MIME/path helpers.
//!
//! Everything here is deterministic and free of IO and syscalls, so it is fully
//! unit-testable without a Wayland socket or a fork — which matters, because the
//! ordering invariant in [`build_sources`] is the product's headline behaviour
//! and the easiest thing to break by accident.

use std::path::Path;

use wl_clipboard_rs::copy::{MimeSource, MimeType, Source};

/// The media type of plain text, the one terminals and text fields ask for.
const PLAIN: &str = "text/plain";

/// Assemble the per-MIME payloads served from the single clipboard selection.
///
/// `file` must already be resolved (absolute); `bytes` are the file's contents;
/// `media_type` is the type they are advertised under; `also` are further
/// formats the caller wants in the same selection, each with its bytes;
/// `include_path` toggles the path / uri-list / file-manager representations.
///
/// # Ordering invariant
///
/// The order of the returned `Vec` is load-bearing, for two reasons, both in
/// how wl-clipboard-rs builds the selection:
///
/// * It clones the *first* text-ish source's bytes onto the text aliases
///   (`text/plain;charset=utf-8`, `STRING`, `UTF8_STRING`, `TEXT`). Plain text
///   must therefore be the first text-ish source — ahead of `text/uri-list`
///   and of a `text/html` given with `--also`, which are *also* text-ish — or
///   terminals would paste a `file://` URI or raw HTML. So the plain-text
///   source is moved to the front, whichever order the formats came in.
/// * Of two sources with the same type it keeps the first. The `--also`
///   formats are therefore placed before the path representations, so a
///   format the caller names wins over the one derived from the path.
///
/// Which source is the plain text: a `text/plain` the caller gave (as
/// `media_type` or with `--also`) if there is one, otherwise the bare path. The
/// path is not added next to an explicit `text/plain`; it stays reachable via
/// `text/uri-list`.
pub(crate) fn build_sources(
    file: &Path,
    bytes: Vec<u8>,
    media_type: String,
    also: Vec<(String, Vec<u8>)>,
    include_path: bool,
) -> Vec<MimeSource> {
    let explicit_plain = media_type == PLAIN || also.iter().any(|(mime, _)| mime == PLAIN);
    let mut sources = Vec::with_capacity(5 + also.len());

    // 1. The file's own bytes under its media type.
    sources.push(MimeSource {
        source: Source::Bytes(bytes.into_boxed_slice()),
        mime_type: MimeType::Specific(media_type),
    });

    // 2. The further formats the caller asked for.
    for (mime, data) in also {
        sources.push(MimeSource {
            source: Source::Bytes(data.into_boxed_slice()),
            mime_type: MimeType::Specific(mime),
        });
    }

    if include_path {
        let path_str = file.to_string_lossy().into_owned();
        let uri = format!("file://{}", encode_path(file));

        // 3. Bare path as the generic text payload (no trailing newline, or a
        //    terminal submits the line on paste), unless the caller gave a
        //    plain text of their own.
        if !explicit_plain {
            sources.push(MimeSource {
                source: Source::Bytes(path_str.into_bytes().into_boxed_slice()),
                mime_type: MimeType::Text,
            });
        }

        // 4. text/uri-list: one file:// URI, CRLF-terminated per RFC 2483.
        sources.push(MimeSource {
            source: Source::Bytes(format!("{uri}\r\n").into_bytes().into_boxed_slice()),
            mime_type: MimeType::Specific("text/uri-list".into()),
        });

        // 5. GNOME file-manager paste ("copy\n<uri>") — Nautilus copies the file in.
        sources.push(MimeSource {
            source: Source::Bytes(format!("copy\n{uri}").into_bytes().into_boxed_slice()),
            mime_type: MimeType::Specific("x-special/gnome-copied-files".into()),
        });

        // 6. KDE companion flag ("0" = copy, not cut) — Dolphin pastes the file.
        sources.push(MimeSource {
            source: Source::Bytes(b"0".to_vec().into_boxed_slice()),
            mime_type: MimeType::Specific("application/x-kde-cutselection".into()),
        });
    }

    // Plain text first (see the ordering invariant). The sort is stable, so
    // everything else keeps its place.
    sources.sort_by_key(|source| !is_plain(&source.mime_type));
    sources
}

/// Whether a source is the plain text: the bare path (`MimeType::Text`) or a
/// `text/plain` the caller gave.
fn is_plain(mime_type: &MimeType) -> bool {
    match mime_type {
        MimeType::Text => true,
        MimeType::Specific(mime) => mime == PLAIN,
        _ => false,
    }
}

/// The first media type that occurs twice among the ones the caller named.
/// Two payloads for one type cannot both be served, so this is an error
/// rather than a silent pick.
pub(crate) fn first_duplicate<'a>(types: &[&'a str]) -> Option<&'a str> {
    types
        .iter()
        .enumerate()
        .find(|(i, mime)| types[..*i].contains(mime))
        .map(|(_, mime)| *mime)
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
            vec![],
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
            vec![],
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
            vec![],
            false,
        );
        assert_eq!(sources.len(), 1);
        assert!(index_of(&sources, "image/png").is_some());
        assert!(index_of_text(&sources).is_none());
    }

    /// The bytes of a source (all of ours are `Source::Bytes`).
    fn bytes_of(source: &MimeSource) -> &[u8] {
        match &source.source {
            Source::Bytes(bytes) => bytes,
            _ => panic!("expected Source::Bytes"),
        }
    }

    /// The other half of the invariant: a text/plain given with --also must
    /// come first even when the file itself is text-ish (text/html here), or
    /// the text aliases would carry the HTML and terminals would paste markup.
    #[test]
    fn plain_text_comes_first_whatever_order_it_was_given_in() {
        let sources = build_sources(
            Path::new("/tmp/reply.html"),
            b"<b>hi</b>".to_vec(),
            "text/html".into(),
            vec![("text/plain".into(), b"hi".to_vec())],
            false,
        );
        assert_eq!(index_of(&sources, "text/plain"), Some(0));
        assert_eq!(bytes_of(&sources[0]), b"hi");
        assert_eq!(index_of(&sources, "text/html"), Some(1));
    }

    #[test]
    fn bare_path_precedes_a_textish_also_format() {
        let sources = build_sources(
            Path::new("/tmp/shot.png"),
            vec![1, 2, 3],
            "image/png".into(),
            vec![("text/html".into(), b"<img>".to_vec())],
            true,
        );
        let text = index_of_text(&sources).expect("a MimeType::Text source");
        let html = index_of(&sources, "text/html").expect("a text/html source");
        assert!(text < html, "bare-path text must come before text/html");
    }

    #[test]
    fn an_explicit_plain_text_replaces_the_bare_path() {
        let sources = build_sources(
            Path::new("/tmp/shot.png"),
            vec![1, 2, 3],
            "image/png".into(),
            vec![("text/plain".into(), b"a caption".to_vec())],
            true,
        );
        assert!(index_of_text(&sources).is_none(), "no bare-path text");
        assert_eq!(index_of(&sources, "text/plain"), Some(0));
        assert!(index_of(&sources, "text/uri-list").is_some());
    }

    /// wl-clipboard-rs keeps the first of two sources with one type, so a
    /// format named with --also has to precede the one derived from the path.
    #[test]
    fn an_also_format_wins_over_the_same_path_representation() {
        let sources = build_sources(
            Path::new("/tmp/shot.png"),
            vec![1, 2, 3],
            "image/png".into(),
            vec![("text/uri-list".into(), b"file:///other\r\n".to_vec())],
            true,
        );
        let first = index_of(&sources, "text/uri-list").expect("a text/uri-list source");
        assert_eq!(bytes_of(&sources[first]), b"file:///other\r\n");
    }

    #[test]
    fn finds_a_type_named_twice() {
        assert_eq!(first_duplicate(&["text/plain", "text/html"]), None);
        assert_eq!(
            first_duplicate(&["text/plain", "text/html", "text/plain"]),
            Some("text/plain")
        );
    }
}
