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

fn content(path: &Path) -> io::Result<FileContent> {
    let size = fs::metadata(path)?.len();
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
    if bytes[..bytes.len().min(BINARY_PROBE)].contains(&0) {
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
