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
            Integration::Hd => install_hd(&places)?,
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
            Integration::Hd => uninstall_hd(&places)?,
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

fn install_hd(places: &Places) -> CoreResult<()> {
    let status = refuse_elsewhere(hd_status(&places.hd_link, &places.hd_script), HD_LINK)?;
    if status == IntegrationStatus::Installed {
        return Ok(());
    }
    let folder = places.hd_link.parent().expect("the hd link is in a folder");
    // `ln` without `-f`: anything that appeared since the check makes it fail, never replaced.
    as_admin(
        r#"do shell script "/bin/mkdir -p " & quoted form of item 1 of argv & " && /bin/ln -s " & quoted form of item 2 of argv & " " & quoted form of item 3 of argv with administrator privileges"#,
        &[
            folder.as_os_str(),
            places.hd_script.as_os_str(),
            places.hd_link.as_os_str(),
        ],
    )
}

fn uninstall_hd(places: &Places) -> CoreResult<()> {
    match refuse_elsewhere(hd_status(&places.hd_link, &places.hd_script), HD_LINK)? {
        IntegrationStatus::Installed => as_admin(
            r#"do shell script "/bin/rm " & quoted form of item 1 of argv with administrator privileges"#,
            &[places.hd_link.as_os_str()],
        ),
        _ => Ok(()),
    }
}

/// Runs one AppleScript statement inside `on run argv`, the paths passed as `osascript`
/// arguments, so none is ever part of the script's source.
fn as_admin(statement: &str, argv: &[&OsStr]) -> CoreResult<()> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv", "-e", statement, "-e", "end run"])
        .args(argv)
        .output()?;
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
