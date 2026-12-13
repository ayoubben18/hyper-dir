//! The one place that spawns `git`.

use std::{
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::error::{CoreError, CoreErrorKind, CoreResult};

const TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `git -C <folder> <args>` read-only and non-interactively, and returns its stdout.
pub fn git(folder: &Path, args: &[&str]) -> CoreResult<Vec<u8>> {
    run(folder, &repository_filters_off(folder)?, args, None)
}

/// Like `git`, for a query read from stdin: writes `input` there, and takes exit code 1
/// (nothing matched, as `check-ignore` reports it) as an answer, not a failure.
pub fn query(folder: &Path, args: &[&str], input: Vec<u8>) -> CoreResult<Vec<u8>> {
    run(folder, &repository_filters_off(folder)?, args, Some(input))
}

/// `-c` overrides that switch off every filter driver the repository's own config (local or
/// worktree scope, includes too) defines: `status` and `diff` run a file's clean filter when
/// they re-read it, so a driver from a folder's `.git/config` would run a command. Drivers
/// from the user's global or system config stay on (Git LFS installs one there).
fn repository_filters_off(folder: &Path) -> CoreResult<Vec<String>> {
    let listed = run(
        folder,
        &[],
        &[
            "config",
            "--show-scope",
            "--name-only",
            "--get-regexp",
            r"^filter\.",
        ],
        Some(Vec::new()),
    )?;
    Ok(String::from_utf8_lossy(&listed)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(scope, _)| matches!(*scope, "local" | "worktree"))
        .filter_map(|(_, key)| match key.rsplit_once('.')?.1 {
            "clean" | "smudge" | "process" => Some(format!("{key}=")),
            "required" => Some(format!("{key}=false")),
            _ => None,
        })
        .flat_map(|setting| ["-c".to_string(), setting])
        .collect())
}

fn run(
    folder: &Path,
    config: &[String],
    args: &[&str],
    input: Option<Vec<u8>>,
) -> CoreResult<Vec<u8>> {
    let is_query = input.is_some();
    let mut child = Command::new("git")
        .arg("--no-pager")
        // A repository's config must never run a command: fsmonitor would on every index read.
        .args(["-c", "core.fsmonitor=false"])
        .args(config)
        .arg("-C")
        .arg(folder)
        .args(args)
        // An inherited GIT_DIR or GIT_WORK_TREE would point every run at one repository.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(if is_query {
            Stdio::piped()
        } else {
            Stdio::null()
        })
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
    if let Some(input) = input {
        let mut stdin = child.stdin.take().unwrap();
        // Written on its own thread so the timeout still holds if git stops reading; dropping
        // `stdin` afterwards closes it, which ends the query.
        thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
    }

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
    if status.success() || (is_query && status.code() == Some(1)) {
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
