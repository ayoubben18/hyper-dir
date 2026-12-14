//! Content classification: what a file's bytes are (text, image, binary or too large) and the
//! limits that decide it. Shared by a Worktree's files and git blobs, so both read the same way.
//! Classifies bytes only; it never reads a file.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use specta::Type;
use std::path::Path;

/// Text over this many bytes is not read.
pub const TEXT_LIMIT: u64 = 10 * 1024 * 1024;
/// Text over this many bytes is shown uncoloured.
pub const PLAIN_LIMIT: u64 = 1024 * 1024;
/// Images over this many bytes are not read.
const IMAGE_LIMIT: u64 = 20 * 1024 * 1024;
/// A NUL byte this early marks a file binary.
const BINARY_PROBE: usize = 8 * 1024;

/// Sizes are in bytes.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FileContent {
    /// `lossy`: the file was not valid UTF-8 and was decoded with replacement characters.
    /// `plain`: too large to colour.
    Text {
        text: String,
        lossy: bool,
        plain: bool,
    },
    /// The file's bytes, for a `data:` URL.
    Image {
        mime: String,
        base64: String,
    },
    Binary {
        size: f64,
    },
    TooLarge {
        size: f64,
    },
    /// Gone from disk (the Worktree itself is still there).
    Missing,
}

/// The most bytes `classify` reads for a file called `name`: 20 MB for an image, 10 MB
/// otherwise. A caller that knows the size up front checks it here to skip reading.
pub fn limit(name: &Path) -> u64 {
    if image_mime(name).is_some() {
        IMAGE_LIMIT
    } else {
        TEXT_LIMIT
    }
}

/// What the bytes of a file called `name` are; the image MIME comes from `name`'s extension.
/// Bytes over `limit(name)` are `tooLarge`.
pub fn classify(name: &Path, bytes: Vec<u8>) -> FileContent {
    let size = bytes.len() as u64;
    if size > limit(name) {
        return FileContent::TooLarge { size: size as f64 };
    }
    if let Some(mime) = image_mime(name) {
        return FileContent::Image {
            mime: mime.to_owned(),
            base64: STANDARD.encode(bytes),
        };
    }
    if binary(&bytes) {
        return FileContent::Binary { size: size as f64 };
    }
    let plain = size > PLAIN_LIMIT;
    match String::from_utf8(bytes) {
        Ok(text) => FileContent::Text {
            text,
            lossy: false,
            plain,
        },
        Err(error) => FileContent::Text {
            text: String::from_utf8_lossy(error.as_bytes()).into_owned(),
            lossy: true,
            plain,
        },
    }
}

/// The lines of a text, as git counts them: a last line without a newline counts.
pub fn line_count(bytes: &[u8]) -> u32 {
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count();
    let unterminated = bytes.last().is_some_and(|last| *last != b'\n');
    (newlines + usize::from(unterminated)) as u32
}

/// A NUL byte in the first 8 KB.
pub fn binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(BINARY_PROBE)].contains(&0)
}

fn image_mime(name: &Path) -> Option<&'static str> {
    let extension = name.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_back(bytes: &[u8], name: &str) -> FileContent {
        classify(Path::new(name), bytes.to_vec())
    }

    #[test]
    fn a_file_reads_as_text_lossy_text_plain_text_binary_or_an_image_by_its_bytes() {
        let FileContent::Text { text, lossy, plain } = read_back("héllo\n".as_bytes(), "a.rs")
        else {
            panic!("not text");
        };
        assert_eq!((text.as_str(), lossy, plain), ("héllo\n", false, false));

        let FileContent::Text { text, lossy, .. } = read_back(b"a\xffb", "latin.txt") else {
            panic!("not text");
        };
        assert_eq!((text.as_str(), lossy), ("a\u{fffd}b", true));

        let large = vec![b'a'; PLAIN_LIMIT as usize + 1];
        let FileContent::Text { plain, .. } = read_back(&large, "big.txt") else {
            panic!("not text");
        };
        assert!(plain);

        let mut nul_late = vec![b'a'; BINARY_PROBE + 10];
        nul_late[BINARY_PROBE + 5] = 0;
        assert!(matches!(
            read_back(&nul_late, "late.txt"),
            FileContent::Text { .. }
        ));
        assert!(matches!(
            read_back(b"PK\x03\x04\0\0", "a.zip"),
            FileContent::Binary { size: 6.0 }
        ));

        let FileContent::Image { mime, base64 } = read_back(b"\x89PNG", "logo.PNG") else {
            panic!("not an image");
        };
        assert_eq!((mime.as_str(), base64.as_str()), ("image/png", "iVBORw=="));
    }
}
