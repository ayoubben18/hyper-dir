use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use specta::Type;
use std::{fs, io, path::Path};

use super::Confined;
use crate::error::CoreResult;
use crate::revision;

/// Text over this many bytes is not read.
const TEXT_LIMIT: u64 = 10 * 1024 * 1024;
/// Text over this many bytes is shown uncoloured.
const PLAIN_LIMIT: u64 = 1024 * 1024;
/// Images over this many bytes are not read.
const IMAGE_LIMIT: u64 = 20 * 1024 * 1024;
/// A NUL byte this early marks a file binary.
const BINARY_PROBE: usize = 8 * 1024;

#[derive(Debug, Clone, Serialize, Type)]
pub struct ReadFile {
    /// From `revision::next()`: the UI drops a read older than the one it holds.
    pub revision: u32,
    pub content: FileContent,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct FilesExist {
    /// From `revision::next()`, taken before the first check.
    pub revision: u32,
    /// One per path asked about, in order.
    pub exist: Vec<bool>,
}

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

pub fn read(file: &Confined) -> CoreResult<ReadFile> {
    // Taken before reading, so a read that started later always carries a newer one.
    let revision = revision::next();
    let content = match content(file.path()) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => FileContent::Missing,
        content => content?,
    };
    Ok(ReadFile { revision, content })
}

/// A file (not a folder) is there, symlinks followed.
pub fn exists(file: &Confined) -> bool {
    file.path().is_file()
}

/// The lines of a text file, as git counts them: a last line without a newline counts.
/// `None` for a binary file, one over the plain-text limit (~1 MB), a folder or one gone.
pub fn line_count(file: &Confined) -> Option<u32> {
    let metadata = fs::metadata(file.path()).ok()?;
    if !metadata.is_file() || metadata.len() > PLAIN_LIMIT {
        return None;
    }
    let bytes = fs::read(file.path()).ok()?;
    if binary(&bytes) {
        return None;
    }
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count();
    let unterminated = bytes.last().is_some_and(|last| *last != b'\n');
    Some((newlines + usize::from(unterminated)) as u32)
}

fn binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(BINARY_PROBE)].contains(&0)
}

fn content(path: &Path) -> io::Result<FileContent> {
    let metadata = fs::metadata(path)?;
    let size = metadata.len();
    // A FIFO or device would block `fs::read` forever.
    if !metadata.is_file() {
        return Ok(FileContent::Binary { size: size as f64 });
    }
    if let Some(mime) = image_mime(path) {
        if size > IMAGE_LIMIT {
            return Ok(FileContent::TooLarge { size: size as f64 });
        }
        return Ok(FileContent::Image {
            mime: mime.to_owned(),
            base64: STANDARD.encode(fs::read(path)?),
        });
    }
    if size > TEXT_LIMIT {
        return Ok(FileContent::TooLarge { size: size as f64 });
    }
    let bytes = fs::read(path)?;
    if binary(&bytes) {
        return Ok(FileContent::Binary { size: size as f64 });
    }
    let plain = bytes.len() as u64 > PLAIN_LIMIT;
    Ok(match String::from_utf8(bytes) {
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
    })
}

fn image_mime(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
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
    use crate::git::fixtures::TempDir;
    use crate::worktree_files::confine::confined_in;

    fn read_back(bytes: &[u8], name: &str) -> FileContent {
        let temp = TempDir::new();
        fs::write(temp.0.join(name), bytes).unwrap();
        read(&confined_in(&temp.0, name)).unwrap().content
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

    #[test]
    fn a_text_file_counts_its_lines_as_git_does_and_a_binary_or_large_one_has_no_count() {
        let temp = TempDir::new();
        let count = |name: &str, bytes: &[u8]| {
            fs::write(temp.0.join(name), bytes).unwrap();
            line_count(&confined_in(&temp.0, name))
        };
        assert_eq!(count("ended.txt", b"a\nb\n"), Some(2));
        assert_eq!(count("unended.txt", b"a\nb"), Some(2));
        assert_eq!(count("empty.txt", b""), Some(0));
        assert_eq!(count("bin", b"a\n\0b\n"), None);
        let large = [b"a\n".as_slice()]
            .repeat(PLAIN_LIMIT as usize / 2 + 1)
            .concat();
        assert_eq!(count("large.txt", &large), None);
    }

    #[test]
    fn a_file_over_the_text_limit_is_too_large_and_a_gone_one_is_missing() {
        let temp = TempDir::new();
        let huge = fs::File::create(temp.0.join("huge.log")).unwrap();
        huge.set_len(TEXT_LIMIT + 1).unwrap();

        let content = read(&confined_in(&temp.0, "huge.log")).unwrap().content;
        assert!(
            matches!(content, FileContent::TooLarge { size } if size == (TEXT_LIMIT + 1) as f64)
        );

        let content = read(&confined_in(&temp.0, "gone.md")).unwrap().content;
        assert!(matches!(content, FileContent::Missing));
    }
}
