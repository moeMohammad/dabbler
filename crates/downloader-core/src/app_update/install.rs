//! Platform install strategies for Dabbler self-updates. Every subprocess is spawned with an
//! explicit argv (never through a shell).

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::models::AppUpdateInstallResult;

/// Where (and how) this running copy of Dabbler can be replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallTarget {
    /// macOS `.app` bundle in a writable, non-translocated folder.
    MacAppBundle { bundle: PathBuf },
    /// Windows install made by the Inno Setup installer (has `unins000.exe` beside the exe).
    WindowsInstaller,
    /// Linux AppImage at `$APPIMAGE` in a writable folder, with this process running from it.
    LinuxAppImage { appimage: PathBuf },
}

/// Detect how the current process was installed. `None` = notify-only (portable ZIP,
/// package-managed or source builds, read-only locations).
pub fn detect_install_target() -> Option<InstallTarget> {
    let exe = std::env::current_exe().ok()?;
    let exe = fs::canonicalize(&exe).unwrap_or(exe);
    let env_path = |key| std::env::var_os(key).map(PathBuf::from);
    detect_from(
        &exe,
        env_path("APPIMAGE").as_deref(),
        env_path("APPDIR").as_deref(),
    )
}

pub(crate) fn detect_from(
    exe: &Path,
    appimage_env: Option<&Path>,
    appdir_env: Option<&Path>,
) -> Option<InstallTarget> {
    if cfg!(target_os = "macos") {
        let bundle = exe
            .ancestors()
            .find(|p| p.extension().is_some_and(|ext| ext == "app"))?;
        if bundle.to_string_lossy().contains("/AppTranslocation/") {
            return None;
        }
        let parent = bundle.parent()?;
        if !dir_is_writable(parent) {
            return None;
        }
        return Some(InstallTarget::MacAppBundle {
            bundle: bundle.to_path_buf(),
        });
    }
    if cfg!(target_os = "windows") {
        if exe.parent()?.join("unins000.exe").is_file() {
            return Some(InstallTarget::WindowsInstaller);
        }
        return None;
    }
    if cfg!(target_os = "linux") {
        // A Dabbler started from another AppImage inherits that app's variables. Without this check
        // an update would overwrite the other app.
        if !exe.starts_with(fs::canonicalize(appdir_env?).ok()?) {
            return None;
        }
        let appimage = appimage_env?;
        if !appimage.is_file() {
            return None;
        }
        let parent = appimage.parent()?;
        if !dir_is_writable(parent) {
            return None;
        }
        return Some(InstallTarget::LinuxAppImage {
            appimage: appimage.to_path_buf(),
        });
    }
    None
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".dabbler-write-probe-{}", uuid::Uuid::new_v4()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub(crate) fn install_update(
    target: &InstallTarget,
    downloaded: &Path,
    work_dir: &Path,
) -> Result<AppUpdateInstallResult, CoreError> {
    match target {
        InstallTarget::LinuxAppImage { appimage } => {
            replace_file_atomically(downloaded, appimage)?;
            let _ = fs::remove_file(downloaded);
            Ok(AppUpdateInstallResult {
                relaunch_path: Some(appimage.to_string_lossy().into_owned()),
            })
        }
        InstallTarget::MacAppBundle { bundle } => {
            install_mac_bundle(downloaded, bundle, work_dir)?;
            Ok(AppUpdateInstallResult {
                relaunch_path: Some(bundle.to_string_lossy().into_owned()),
            })
        }
        InstallTarget::WindowsInstaller => {
            launch_windows_installer(downloaded)?;
            Ok(AppUpdateInstallResult {
                relaunch_path: None,
            })
        }
    }
}

/// Copy `src` beside `dest` (same filesystem), mark it executable, then rename over `dest`.
/// A running AppImage keeps its old inode mounted, so replacing it in place is safe.
pub(crate) fn replace_file_atomically(src: &Path, dest: &Path) -> Result<(), CoreError> {
    let parent = dest.parent().ok_or_else(|| {
        CoreError::AppUpdateFailed(format!("{} has no parent folder", dest.display()))
    })?;
    let name = dest.file_name().unwrap_or_default().to_string_lossy();
    let staged = parent.join(format!(".{name}.update-{}", uuid::Uuid::new_v4()));
    fs::copy(src, &staged).map_err(|err| {
        let _ = fs::remove_file(&staged);
        CoreError::AppUpdateFailed(format!(
            "Could not copy update into {}: {err}",
            parent.display()
        ))
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dest)
            .map(|m| m.permissions().mode() | 0o755)
            .unwrap_or(0o755);
        if let Err(err) = fs::set_permissions(&staged, fs::Permissions::from_mode(mode)) {
            let _ = fs::remove_file(&staged);
            return Err(CoreError::AppUpdateFailed(format!("chmod failed: {err}")));
        }
    }
    fs::rename(&staged, dest).map_err(|err| {
        let _ = fs::remove_file(&staged);
        CoreError::AppUpdateFailed(format!("Could not replace {}: {err}", dest.display()))
    })
}

#[cfg(target_os = "macos")]
fn run_tool(program: &str, args: &[&std::ffi::OsStr]) -> Result<(), CoreError> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|err| CoreError::AppUpdateFailed(format!("Could not run {program}: {err}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(CoreError::AppUpdateFailed(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

#[cfg(target_os = "macos")]
fn install_mac_bundle(dmg: &Path, bundle: &Path, work_dir: &Path) -> Result<(), CoreError> {
    use std::ffi::OsStr;

    struct Detach(PathBuf);
    impl Drop for Detach {
        fn drop(&mut self) {
            let detached = std::process::Command::new("/usr/bin/hdiutil")
                .args([
                    OsStr::new("detach"),
                    self.0.as_os_str(),
                    OsStr::new("-quiet"),
                ])
                .status()
                .is_ok_and(|s| s.success());
            if !detached {
                let _ = std::process::Command::new("/usr/bin/hdiutil")
                    .args([
                        OsStr::new("detach"),
                        self.0.as_os_str(),
                        OsStr::new("-force"),
                    ])
                    .status();
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    let parent = bundle.parent().ok_or_else(|| {
        CoreError::AppUpdateFailed(format!("{} has no parent folder", bundle.display()))
    })?;
    let bundle_name = bundle.file_name().unwrap_or_default().to_string_lossy();

    let mount = work_dir.join(format!("mnt-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&mount).map_err(|err| {
        CoreError::AppUpdateFailed(format!("Could not create mount point: {err}"))
    })?;
    run_tool(
        "/usr/bin/hdiutil",
        &[
            OsStr::new("attach"),
            dmg.as_os_str(),
            OsStr::new("-nobrowse"),
            OsStr::new("-readonly"),
            OsStr::new("-noautoopen"),
            OsStr::new("-noverify"),
            OsStr::new("-mountpoint"),
            mount.as_os_str(),
        ],
    )?;
    let _detach = Detach(mount.clone());

    let source_app = {
        let preferred = mount.join("Dabbler.app");
        if preferred.join("Contents").is_dir() {
            preferred
        } else {
            fs::read_dir(&mount)
                .map_err(|err| {
                    CoreError::AppUpdateFailed(format!("Could not read disk image: {err}"))
                })?
                .filter_map(Result::ok)
                .map(|e| e.path())
                .find(|p| p.extension().is_some_and(|e| e == "app") && p.join("Contents").is_dir())
                .ok_or_else(|| {
                    CoreError::AppUpdateFailed(
                        "The disk image does not contain Dabbler.app.".to_string(),
                    )
                })?
        }
    };

    let id = uuid::Uuid::new_v4();
    let staged = parent.join(format!(".{bundle_name}.update-{id}"));
    if let Err(err) = run_tool(
        "/usr/bin/ditto",
        &[source_app.as_os_str(), staged.as_os_str()],
    ) {
        let _ = fs::remove_dir_all(&staged);
        return Err(err);
    }
    if !staged.join("Contents/Info.plist").is_file() || !staged.join("Contents/MacOS").is_dir() {
        let _ = fs::remove_dir_all(&staged);
        return Err(CoreError::AppUpdateFailed(
            "Copied app bundle is incomplete.".to_string(),
        ));
    }
    // Files copied by Dabbler itself carry no quarantine flag; strip one defensively anyway.
    let _ = std::process::Command::new("/usr/bin/xattr")
        .args([
            OsStr::new("-dr"),
            OsStr::new("com.apple.quarantine"),
            staged.as_os_str(),
        ])
        .output();

    let old = parent.join(format!(".{bundle_name}.old-{id}"));
    fs::rename(bundle, &old).map_err(|err| {
        let _ = fs::remove_dir_all(&staged);
        CoreError::AppUpdateFailed(format!("Could not move the current app aside: {err}"))
    })?;
    if let Err(err) = fs::rename(&staged, bundle) {
        let _ = fs::rename(&old, bundle);
        let _ = fs::remove_dir_all(&staged);
        return Err(CoreError::AppUpdateFailed(format!(
            "Could not move the new app into place: {err}"
        )));
    }
    let _ = fs::remove_dir_all(&old);
    let _ = fs::remove_file(dmg);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn install_mac_bundle(_dmg: &Path, _bundle: &Path, _work_dir: &Path) -> Result<(), CoreError> {
    Err(CoreError::AppUpdateFailed(
        "macOS bundle install is only available on macOS.".to_string(),
    ))
}

#[cfg(target_os = "windows")]
fn launch_windows_installer(installer: &Path) -> Result<(), CoreError> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    // /SILENT shows only a progress window; /CLOSEAPPLICATIONS closes Dabbler if it is still
    // running; /update=1 makes the installer relaunch Dabbler (see UniversalDownloader.iss).
    std::process::Command::new(installer)
        .args([
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/update=1",
        ])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
        .map_err(|err| CoreError::AppUpdateFailed(format!("Could not start the installer: {err}")))
}

#[cfg(not(target_os = "windows"))]
fn launch_windows_installer(_installer: &Path) -> Result<(), CoreError> {
    Err(CoreError::AppUpdateFailed(
        "The Windows installer can only run on Windows.".to_string(),
    ))
}
