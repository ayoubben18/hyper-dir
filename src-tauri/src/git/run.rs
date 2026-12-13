//! The one place that spawns `git`.

use std::{
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::error::{CoreError, CoreErrorKind, CoreResult};

const TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `git -C <folder> <args>` read-only and non-interactively, and returns its stdout.
pub fn git(folder: &Path, args: &[&str]) -> CoreResult<Vec<u8>> {
    let mut child = Command::new("git")
        .arg("--no-pager")
        .arg("-C")
        .arg(folder)
        .args(args)
        // An inherited GIT_DIR or GIT_WORK_TREE would point every run at one repository.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => git_missing(),
            _ => error.into(),
        })?;

    // Drained on their own threads so a full pipe never blocks git while we wait on it.
    let stdout = drain(child.stdout.take().unwrap());
    let stderr = drain(child.stderr.take().unwrap());

    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CoreError::new(
                CoreErrorKind::GitFailed,
                format!(
                    "git {} timed out after {}s",
                    args.join(" "),
                    TIMEOUT.as_secs()
                ),
            ));
        }
        thread::sleep(Duration::from_millis(5));
    };

    let stdout = stdout.join().unwrap();
    let stderr = String::from_utf8_lossy(&stderr.join().unwrap())
        .trim()
        .to_string();
    if status.success() {
        return Ok(stdout);
    }
    // Without the Command Line Tools, macOS's /usr/bin/git shim runs but fails through xcrun.
    if stderr.starts_with("xcrun: error:") {
        return Err(git_missing());
    }
    if stderr.contains("not a git repository") {
        return Err(CoreError::new(
            CoreErrorKind::NotARepository,
            format!("{} is not inside a git repository", folder.display()),
        ));
    }
    Err(CoreError::new(CoreErrorKind::GitFailed, stderr))
}

fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

fn git_missing() -> CoreError {
    CoreError::new(
        CoreErrorKind::GitMissing,
        "git is not installed. Install the Xcode Command Line Tools: xcode-select --install",
    )
}
