use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs, io,
    path::{Component, Path, PathBuf},
};
use tauri::{AppHandle, Manager};

use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::Repository;
use crate::registry::{Registry, RegistryState};

/// A path proven to lie inside a registered Worktree. Only `confine` makes one.
#[derive(Debug, Clone)]
pub struct Confined {
    project: PathBuf,
    worktree: PathBuf,
    relative: PathBuf,
    path: PathBuf,
}

impl Confined {
    /// The Project's Main worktree, as the Registry lists it.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// As the Registry lists it.
    pub fn worktree(&self) -> &Path {
        &self.worktree
    }

    /// Relative to the Worktree, symlinks resolved; empty for the Worktree itself.
    pub fn relative(&self) -> &Path {
        &self.relative
    }

    /// Canonical and absolute.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Confines `path` (relative to `worktree`; empty for the Worktree itself) to `worktree`,
/// which must be a Worktree of a registered Project, else `notRegistered`. `..`, an absolute
/// path, a symlink resolving outside and anything under `.git` fail as `outsideWorktree`. The
/// path need not exist: a missing tail is kept as given below its nearest existing folder.
/// `folderMissing` when the Worktree itself is gone.
pub fn confine(app: &AppHandle, worktree: &Path, path: &Path) -> CoreResult<Confined> {
    within(&app.state::<RegistryState>().current(), worktree, path)
}

/// Every file git lists for `worktree` (`Repository::files`), confined as by `confine`. A file
/// a symlink takes out of the Worktree or into `.git`, a broken symlink and a second path to
/// the same file are left out, not errors.
#[expect(dead_code, reason = "search, the next mission, scans with it")]
pub fn listed(app: &AppHandle, worktree: &Path) -> CoreResult<Vec<Confined>> {
    listed_in(&app.state::<RegistryState>().current(), worktree)
}

fn listed_in(registry: &Registry, worktree: &Path) -> CoreResult<Vec<Confined>> {
    let (project, root) = rooted(registry, worktree)?;
    let files = Repository::discover(&project)?.files(worktree)?;
    // Each folder is resolved once; a file only when it is a symlink itself.
    let mut folders: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    let mut seen = HashSet::new();
    let mut listed = Vec::new();
    for file in files {
        let (Some(name), Some(folder)) = (file.file_name(), file.parent()) else {
            continue;
        };
        let resolved = folders
            .entry(folder.to_owned())
            .or_insert_with(|| canonical(&root.join(folder)).ok());
        let Some(resolved) = resolved else {
            continue;
        };
        let mut path = resolved.join(name);
        if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_symlink()) {
            let Ok(target) = fs::canonicalize(&path) else {
                continue;
            };
            path = target;
        }
        let Ok(relative) = path.strip_prefix(&root) else {
            continue;
        };
        if relative.components().any(|c| c.as_os_str() == ".git") || seen.contains(&path) {
            continue;
        }
        seen.insert(path.clone());
        listed.push(Confined {
            project: project.clone(),
            worktree: worktree.to_owned(),
            relative: relative.to_owned(),
            path,
        });
    }
    Ok(listed)
}

/// The owning Project's Main worktree and the canonical root of `worktree`.
fn rooted(registry: &Registry, worktree: &Path) -> CoreResult<(PathBuf, PathBuf)> {
    let project = registry.owner_of(worktree).ok_or_else(|| {
        CoreError::new(
            CoreErrorKind::NotRegistered,
            format!(
                "{} is not a Worktree of a registered Project",
                worktree.display()
            ),
        )
    })?;
    let root = fs::canonicalize(worktree).map_err(|error| CoreError::at_folder(error, worktree))?;
    Ok((project.path.clone(), root))
}

fn within(registry: &Registry, worktree: &Path, path: &Path) -> CoreResult<Confined> {
    let (project, root) = rooted(registry, worktree)?;
    let outside = || {
        CoreError::new(
            CoreErrorKind::OutsideWorktree,
            format!("{} is outside {}", path.display(), worktree.display()),
        )
    };
    if !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(outside());
    }
    let canonical = canonical(&root.join(path))?;
    let relative = canonical.strip_prefix(&root).map_err(|_| outside())?;
    if relative.components().any(|c| c.as_os_str() == ".git") {
        return Err(outside());
    }
    Ok(Confined {
        project,
        worktree: worktree.to_owned(),
        relative: relative.to_owned(),
        path: canonical,
    })
}

/// Resolves the nearest existing ancestor, so a symlinked parent of a missing file still
/// counts.
fn canonical(path: &Path) -> io::Result<PathBuf> {
    let mut missing: Vec<OsString> = Vec::new();
    let mut existing = path;
    loop {
        match fs::canonicalize(existing) {
            Ok(found) => return Ok(missing.iter().rev().fold(found, |p, name| p.join(name))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
                    return Err(error);
                };
                missing.push(name.to_owned());
                existing = parent;
            }
            Err(error) => return Err(error),
        }
    }
}

/// A Registry holding `worktree` as the Main worktree of its own Project.
#[cfg(test)]
pub(super) fn registry_of(worktree: &Path) -> Registry {
    let path = worktree.to_str().unwrap();
    Registry::of(&[(path, &[path])])
}

/// `path` confined to `worktree`, registered as above: what the reads are handed.
#[cfg(test)]
pub(super) fn confined_in(worktree: &Path, path: &str) -> Confined {
    within(&registry_of(worktree), worktree, Path::new(path)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};
    use std::os::unix::fs::symlink;

    fn refused(result: CoreResult<Confined>) -> CoreErrorKind {
        match result {
            Ok(confined) => panic!("confined to {}", confined.path().display()),
            Err(error) => error.kind,
        }
    }

    #[test]
    fn a_path_leaving_the_worktree_or_reaching_into_git_is_refused_and_a_missing_one_confines() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(app.join("docs")).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::create_dir_all(temp.0.join("outside")).unwrap();
        fs::write(temp.0.join("outside/secret"), "").unwrap();
        symlink(temp.0.join("outside"), app.join("out")).unwrap();
        let registry = registry_of(&app);

        for path in [
            "../outside/secret",
            "docs/../../outside",
            "/etc/hosts",
            "out/secret",
        ] {
            let kind = refused(within(&registry, &app, Path::new(path)));
            assert!(
                matches!(kind, CoreErrorKind::OutsideWorktree),
                "{path}: {kind:?}"
            );
        }
        for path in [".git/config", ".git", "docs/../.git/HEAD"] {
            let kind = refused(within(&registry, &app, Path::new(path)));
            assert!(
                matches!(kind, CoreErrorKind::OutsideWorktree),
                "{path}: {kind:?}"
            );
        }

        let other = temp.0.join("outside");
        let kind = refused(within(&registry, &other, Path::new("secret")));
        assert!(matches!(kind, CoreErrorKind::NotRegistered), "{kind:?}");

        let missing = within(&registry, &app, Path::new("docs/new/plan.md")).unwrap();
        assert_eq!(missing.relative(), Path::new("docs/new/plan.md"));
        assert_eq!(missing.path(), app.join("docs/new/plan.md"));
    }

    #[test]
    fn a_listing_keeps_gits_files_once_and_drops_symlinks_leaving_the_worktree() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(app.join("src")).unwrap();
        fs::create_dir_all(temp.0.join("outside")).unwrap();
        fs::write(temp.0.join("outside/secret"), "").unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join(".gitignore"), "dist/\n").unwrap();
        fs::create_dir_all(app.join("dist")).unwrap();
        fs::write(app.join("dist/out.js"), "").unwrap();
        fs::write(app.join("src/a.rs"), "").unwrap();
        fs::write(app.join("tracked gone.md"), "").unwrap();
        git(&app, &["add", "."]);
        fs::remove_file(app.join("tracked gone.md")).unwrap();
        symlink(temp.0.join("outside/secret"), app.join("leak")).unwrap();
        symlink("src/a.rs", app.join("alias.rs")).unwrap();
        symlink("missing", app.join("broken")).unwrap();

        let listed = listed_in(&registry_of(&app), &app).unwrap();

        let relative: Vec<_> = listed.iter().map(|file| file.relative()).collect();
        assert_eq!(
            relative,
            [
                Path::new(".gitignore"),
                Path::new("src/a.rs"),
                Path::new("tracked gone.md"),
            ]
        );
        assert_eq!(listed[1].path(), app.join("src/a.rs"));
    }
}
