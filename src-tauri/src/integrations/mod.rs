//! The `hd` command and the Finder Quick Action, installed from Settings: `hd` as a symlink at
//! `/usr/local/bin/hd` to the bundled script (one macOS admin prompt), the Quick Action as a
//! copy of the bundled workflow in `~/Library/Services`. Neither install nor uninstall ever
//! touches an `hd` or a workflow that is not this app's.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::blocking::off_main;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::revision;

const HD_LINK: &str = "/usr/local/bin/hd";
const HD_SCRIPT: &str = "hd";
const WORKFLOW: &str = "Open in hyper-dir.workflow";
/// A key only this app's workflow carries in its `Info.plist`: what makes an installed
/// workflow ours, whatever version of the app copied it.
const WORKFLOW_MARKER: &str = "<key>HyperDirQuickAction</key>";

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Integrations {
    /// From `revision::next()` at the read.
    pub revision: u32,
    pub hd: IntegrationStatus,
    pub quick_action: IntegrationStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum IntegrationStatus {
    Installed,
    NotInstalled,
    /// Something not this app's is at the place: `target` is what an `hd` symlink points at,
    /// or the path itself (a file, or a workflow without this app's marker).
    Elsewhere {
        target: String,
    },
}

#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Integration {
    Hd,
    QuickAction,
}

/// Emitted to every Window after each install or uninstall.
#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct IntegrationsChanged(pub Integrations);

/// Where each integration lives and where its bundled copy is.
struct Places {
    hd_link: PathBuf,
    hd_script: PathBuf,
    workflow: PathBuf,
    bundled_workflow: PathBuf,
}

impl Places {
    fn of(app: &AppHandle) -> CoreResult<Self> {
        let resource = |name: &str| {
            app.path()
                .resolve(name, BaseDirectory::Resource)
                .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))
        };
        let home = app
            .path()
            .home_dir()
            .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))?;
        Ok(Self {
            hd_link: HD_LINK.into(),
            hd_script: resource(HD_SCRIPT)?,
            workflow: home.join("Library/Services").join(WORKFLOW),
            bundled_workflow: resource(WORKFLOW)?,
        })
    }

    fn read(&self) -> Integrations {
        Integrations {
            revision: revision::next(),
            hd: hd_status(&self.hd_link, &self.hd_script),
            quick_action: workflow_status(&self.workflow),
        }
    }
}

#[tauri::command]
pub async fn integrations_get(app: AppHandle) -> CoreResult<Integrations> {
    off_main(move || Ok(Places::of(&app)?.read())).await
}

/// Installs `integration`; installing one already installed puts a fresh copy in place.
/// Fails as `notOurs` when something not this app's is there (it is left alone),
/// `promptCancelled` when the admin prompt for `hd` is cancelled, `io` otherwise.
#[tauri::command]
pub async fn integrations_install(
    app: AppHandle,
    integration: Integration,
) -> CoreResult<Integrations> {
    off_main(move || {
        let places = Places::of(&app)?;
        match integration {
            Integration::Hd => run_admin(install_hd(&places)?)?,
            Integration::QuickAction => install_workflow(&places)?,
        }
        Ok(changed(&app, &places))
    })
    .await
}

/// Removes `integration` when it is this app's; nothing installed is a no-op. Fails as for
/// `integrations_install`.
#[tauri::command]
pub async fn integrations_uninstall(
    app: AppHandle,
    integration: Integration,
) -> CoreResult<Integrations> {
    off_main(move || {
        let places = Places::of(&app)?;
        match integration {
            Integration::Hd => run_admin(uninstall_hd(&places)?)?,
            Integration::QuickAction => uninstall_workflow(&places)?,
        }
        Ok(changed(&app, &places))
    })
    .await
}

fn changed(app: &AppHandle, places: &Places) -> Integrations {
    let next = places.read();
    // A Window that misses the event still reads the state on its next get.
    let _ = IntegrationsChanged(next.clone()).emit(app);
    next
}

fn hd_status(link: &Path, script: &Path) -> IntegrationStatus {
    let Ok(metadata) = link.symlink_metadata() else {
        return IntegrationStatus::NotInstalled;
    };
    if !metadata.is_symlink() {
        return elsewhere(link);
    }
    // Compared resolved, so a relative link or a symlinked app folder still counts as ours.
    match (fs::canonicalize(link), fs::canonicalize(script)) {
        (Ok(at), Ok(ours)) if at == ours => IntegrationStatus::Installed,
        _ => elsewhere(&fs::read_link(link).unwrap_or_else(|_| link.to_owned())),
    }
}

fn workflow_status(workflow: &Path) -> IntegrationStatus {
    if workflow.symlink_metadata().is_err() {
        return IntegrationStatus::NotInstalled;
    }
    if is_ours(workflow) {
        IntegrationStatus::Installed
    } else {
        elsewhere(workflow)
    }
}

fn is_ours(workflow: &Path) -> bool {
    !workflow.is_symlink()
        && fs::read_to_string(workflow.join("Contents/Info.plist"))
            .is_ok_and(|info| info.contains(WORKFLOW_MARKER))
}

fn elsewhere(target: &Path) -> IntegrationStatus {
    IntegrationStatus::Elsewhere {
        target: target.display().to_string(),
    }
}

fn refuse_elsewhere(status: IntegrationStatus, what: &str) -> CoreResult<IntegrationStatus> {
    match status {
        IntegrationStatus::Elsewhere { target } => Err(CoreError::new(
            CoreErrorKind::NotOurs,
            format!("{what} is not hyper-dir's ({target}); it was left alone"),
        )),
        status => Ok(status),
    }
}

/// The admin command that links `hd`, `None` when it is installed already.
fn install_hd(places: &Places) -> CoreResult<Option<Command>> {
    let status = refuse_elsewhere(hd_status(&places.hd_link, &places.hd_script), HD_LINK)?;
    if status == IntegrationStatus::Installed {
        return Ok(None);
    }
    let folder = places.hd_link.parent().expect("the hd link is in a folder");
    // `ln` without `-f`: anything that appeared since the check makes it fail, never replaced.
    Ok(Some(as_admin(
        r#"do shell script "/bin/mkdir -p " & quoted form of item 1 of argv & " && /bin/ln -s " & quoted form of item 2 of argv & " " & quoted form of item 3 of argv with administrator privileges"#,
        &[
            folder.as_os_str(),
            places.hd_script.as_os_str(),
            places.hd_link.as_os_str(),
        ],
    )))
}

/// The admin command that removes `hd`, `None` when it is not installed.
fn uninstall_hd(places: &Places) -> CoreResult<Option<Command>> {
    match refuse_elsewhere(hd_status(&places.hd_link, &places.hd_script), HD_LINK)? {
        IntegrationStatus::Installed => Ok(Some(as_admin(
            r#"do shell script "/bin/rm " & quoted form of item 1 of argv with administrator privileges"#,
            &[places.hd_link.as_os_str()],
        ))),
        _ => Ok(None),
    }
}

/// One AppleScript statement inside `on run argv`, the paths passed as `osascript`
/// arguments, so none is ever part of the script's source.
fn as_admin(statement: &str, argv: &[&OsStr]) -> Command {
    let mut command = Command::new("/usr/bin/osascript");
    command
        .args(["-e", "on run argv", "-e", statement, "-e", "end run"])
        .args(argv);
    command
}

/// Runs an `as_admin` command (one macOS admin prompt); `None` is nothing to do.
fn run_admin(command: Option<Command>) -> CoreResult<()> {
    let Some(mut command) = command else {
        return Ok(());
    };
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(admin_failure(stderr.trim()))
}

fn admin_failure(stderr: &str) -> CoreError {
    // osascript reports a cancelled prompt as "execution error: User canceled. (-128)".
    if stderr.ends_with("(-128)") {
        CoreError::new(
            CoreErrorKind::PromptCancelled,
            "The admin prompt was cancelled",
        )
    } else {
        CoreError::new(CoreErrorKind::Io, stderr)
    }
}

fn install_workflow(places: &Places) -> CoreResult<()> {
    let status = refuse_elsewhere(workflow_status(&places.workflow), "The Quick Action")?;
    if status == IntegrationStatus::Installed {
        fs::remove_dir_all(&places.workflow)?;
    }
    if let Some(services) = places.workflow.parent() {
        fs::create_dir_all(services)?;
    }
    // Created here, so a failed copy removes only what it made.
    fs::create_dir(&places.workflow)?;
    if let Err(error) = copy_contents(&places.bundled_workflow, &places.workflow) {
        let _ = fs::remove_dir_all(&places.workflow);
        return Err(error.into());
    }
    refresh_services();
    Ok(())
}

fn uninstall_workflow(places: &Places) -> CoreResult<()> {
    match refuse_elsewhere(workflow_status(&places.workflow), "The Quick Action")? {
        IntegrationStatus::Installed => {
            fs::remove_dir_all(&places.workflow)?;
            refresh_services();
            Ok(())
        }
        _ => Ok(()),
    }
}

fn copy_contents(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir(&target)?;
            copy_contents(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Asks macOS to rescan Services now rather than at its next login; it rescans on its own
/// otherwise, so a failure changes nothing.
fn refresh_services() {
    let _ = Command::new("/System/Library/CoreServices/pbs")
        .arg("-update")
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::TempDir;
    use std::os::unix::fs::symlink;

    /// The bundled script and workflow, and where they install, all under a temp folder.
    fn places(temp: &TempDir) -> Places {
        let bundle = temp.0.join("hyper-dir.app/Contents/Resources");
        let bundled_workflow = bundle.join(WORKFLOW);
        fs::create_dir_all(bundled_workflow.join("Contents")).unwrap();
        fs::write(
            bundled_workflow.join("Contents/Info.plist"),
            format!("<dict>{WORKFLOW_MARKER}<true/></dict>"),
        )
        .unwrap();
        fs::write(bundle.join(HD_SCRIPT), "#!/bin/sh\n").unwrap();
        let bin = temp.0.join("usr local's $(bin)");
        fs::create_dir_all(&bin).unwrap();
        Places {
            hd_link: bin.join("hd"),
            hd_script: bundle.join(HD_SCRIPT),
            workflow: temp.0.join("Library/Services").join(WORKFLOW),
            bundled_workflow,
        }
    }

    fn hd(places: &Places) -> IntegrationStatus {
        hd_status(&places.hd_link, &places.hd_script)
    }

    fn elsewhere_at(path: &Path) -> IntegrationStatus {
        IntegrationStatus::Elsewhere {
            target: path.display().to_string(),
        }
    }

    fn refused<T>(result: CoreResult<T>) -> bool {
        matches!(result, Err(error) if matches!(error.kind, CoreErrorKind::NotOurs))
    }

    /// The `-e` sources and the arguments after them, of an `as_admin` command.
    fn invocation(command: &Command) -> (Vec<String>, Vec<String>) {
        assert_eq!(command.get_program(), "/usr/bin/osascript");
        let args: Vec<String> = (command.get_args())
            .map(|arg| arg.to_str().unwrap().to_owned())
            .collect();
        let end = args.iter().position(|arg| arg == "end run").unwrap();
        let sources = (args[..=end].iter())
            .filter(|arg| *arg != "-e")
            .cloned()
            .collect();
        (sources, args[end + 1..].to_vec())
    }

    #[test]
    fn hd_reads_as_installed_only_when_it_links_to_this_apps_script() {
        let temp = TempDir::new();
        let places = places(&temp);
        assert_eq!(hd(&places), IntegrationStatus::NotInstalled);

        symlink(&places.hd_script, &places.hd_link).unwrap();
        assert_eq!(hd(&places), IntegrationStatus::Installed);
        fs::remove_file(&places.hd_link).unwrap();
        symlink("../hyper-dir.app/Contents/Resources/hd", &places.hd_link).unwrap();
        assert_eq!(hd(&places), IntegrationStatus::Installed);

        let foreign = temp.0.join("other-hd");
        fs::write(&foreign, "").unwrap();
        fs::remove_file(&places.hd_link).unwrap();
        symlink(&foreign, &places.hd_link).unwrap();
        assert_eq!(hd(&places), elsewhere_at(&foreign));

        fs::remove_file(&places.hd_link).unwrap();
        fs::write(&places.hd_link, "#!/bin/sh\n").unwrap();
        assert_eq!(hd(&places), elsewhere_at(&places.hd_link));
    }

    #[test]
    fn a_foreign_hd_is_never_installed_over_or_uninstalled() {
        let temp = TempDir::new();
        let places = places(&temp);
        let foreign = temp.0.join("other-hd");
        fs::write(&foreign, "").unwrap();
        symlink(&foreign, &places.hd_link).unwrap();

        assert!(refused(install_hd(&places)));
        assert!(refused(uninstall_hd(&places)));
        assert_eq!(fs::read_link(&places.hd_link).unwrap(), foreign);
    }

    #[test]
    fn the_admin_prompt_gets_the_paths_only_as_arguments_never_in_its_source() {
        let temp = TempDir::new();
        let places = places(&temp);
        let text = |path: &Path| path.to_str().unwrap().to_owned();

        let install = install_hd(&places)
            .unwrap()
            .expect("hd is not installed yet");
        let (sources, argv) = invocation(&install);
        assert_eq!(
            argv,
            [
                text(places.hd_link.parent().unwrap()),
                text(&places.hd_script),
                text(&places.hd_link)
            ]
        );
        assert!(
            sources
                .iter()
                .all(|source| !source.contains(&*temp.0.to_string_lossy()))
        );
        assert!(uninstall_hd(&places).unwrap().is_none());

        symlink(&places.hd_script, &places.hd_link).unwrap();
        assert!(install_hd(&places).unwrap().is_none());
        let uninstall = uninstall_hd(&places).unwrap().expect("hd is installed");
        let (sources, argv) = invocation(&uninstall);
        assert_eq!(argv, [text(&places.hd_link)]);
        assert!(
            sources
                .iter()
                .all(|source| !source.contains(&*temp.0.to_string_lossy()))
        );
    }

    #[test]
    fn a_quick_action_is_ours_only_with_the_marker_and_a_foreign_one_is_left_alone() {
        let temp = TempDir::new();
        let places = places(&temp);
        assert_eq!(
            workflow_status(&places.workflow),
            IntegrationStatus::NotInstalled
        );

        fs::create_dir_all(&places.workflow).unwrap();
        copy_contents(&places.bundled_workflow, &places.workflow).unwrap();
        assert_eq!(
            workflow_status(&places.workflow),
            IntegrationStatus::Installed
        );

        let info = places.workflow.join("Contents/Info.plist");
        fs::write(&info, "<dict><key>Someone</key></dict>").unwrap();
        assert_eq!(
            workflow_status(&places.workflow),
            elsewhere_at(&places.workflow)
        );
        assert!(refused(install_workflow(&places)));
        assert!(refused(uninstall_workflow(&places)));
        assert_eq!(
            fs::read_to_string(&info).unwrap(),
            "<dict><key>Someone</key></dict>"
        );
    }
}
