use serde::Serialize;
use specta::Type;
use std::{fs, io, path::Path};

use super::Confined;
use crate::content::{self, FileContent, PLAIN_LIMIT, TEXT_LIMIT};
use crate::error::CoreResult;
use crate::revision;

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

/// A file opened for scanning, without reading it. Sizes are in bytes.
#[derive(Debug)]
pub enum Opened {
    File {
        file: fs::File,
        size: u64,
    },
    /// Over the text limit (10 MB).
    TooLarge,
    /// Gone from disk.
    Missing,
    /// Not a regular file (a folder, a FIFO), or the system refused it.
    Unreadable,
}

pub fn open(file: &Confined) -> Opened {
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound => Opened::Missing,
        _ => Opened::Unreadable,
    };
    let metadata = match fs::metadata(file.path()) {
        Ok(metadata) => metadata,
        Err(error) => return failed(error),
    };
    let size = metadata.len();
    // A FIFO or device would block the open forever.
    if !metadata.is_file() {
        return Opened::Unreadable;
    }
    if size > TEXT_LIMIT {
        return Opened::TooLarge;
    }
    match fs::File::open(file.path()) {
        Ok(file) => Opened::File { file, size },
        Err(error) => failed(error),
    }
}

pub fn read(file: &Confined) -> CoreResult<ReadFile> {
    // Taken before reading, so a read that started later always carries a newer one.
    let revision = revision::next();
    let content = match read_content(file.path()) {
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
    if content::binary(&bytes) {
        return None;
    }
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count();
    let unterminated = bytes.last().is_some_and(|last| *last != b'\n');
    Some((newlines + usize::from(unterminated)) as u32)
}

fn read_content(path: &Path) -> io::Result<FileContent> {
    let metadata = fs::metadata(path)?;
    let size = metadata.len();
    // A FIFO or device would block `fs::read` forever.
    if !metadata.is_file() {
        return Ok(FileContent::Binary { size: size as f64 });
    }
    if size > content::limit(path) {
        return Ok(FileContent::TooLarge { size: size as f64 });
    }
    Ok(content::classify(path, fs::read(path)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::TempDir;
    use crate::worktree_files::confine::confined_in;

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
    fn opening_gives_a_file_or_says_it_is_too_large_missing_or_not_a_file() {
        let temp = TempDir::new();
        fs::write(temp.0.join("a.txt"), "abc").unwrap();
        fs::create_dir(temp.0.join("folder")).unwrap();
        fs::File::create(temp.0.join("huge.log"))
            .unwrap()
            .set_len(TEXT_LIMIT + 1)
            .unwrap();
        let open_at = |path: &str| open(&confined_in(&temp.0, path));

        let Opened::File { mut file, size: 3 } = open_at("a.txt") else {
            panic!("not opened");
        };
        let mut text = String::new();
        io::Read::read_to_string(&mut file, &mut text).unwrap();
        assert_eq!(text, "abc");
        assert!(matches!(open_at("huge.log"), Opened::TooLarge));
        assert!(matches!(open_at("gone.txt"), Opened::Missing));
        assert!(matches!(open_at("folder"), Opened::Unreadable));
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
