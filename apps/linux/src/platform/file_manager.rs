//! "Reveal in Files" integration via `org.freedesktop.FileManager1` (`ShowItems` for existing
//! files, `ShowFolders` when falling back to `output_dir`), with graceful fallback to
//! `gtk::FileLauncher`.

use std::path::Path;

use gtk::prelude::*;
use gtk::{gio, glib, FileLauncher};

use crate::state::model::{resolve_reveal_target, RevealTarget};

/// Highlight `primary_file` in the user's native Linux file manager when it still exists on disk,
/// or fall back cleanly to opening `output_dir` if the file was moved/deleted (per
/// `docs/specs/SETTINGS_AND_STORAGE.md` §3.2).
pub fn reveal_in_file_manager(parent: gtk::Window, primary_file: Option<&Path>, output_dir: &Path) {
    let Some(target) = resolve_reveal_target(primary_file, output_dir, |p| p.exists()) else {
        return;
    };

    glib::MainContext::default().spawn_local(async move {
        let (method, path) = match &target {
            RevealTarget::File(p) => ("ShowItems", p.as_path()),
            RevealTarget::Folder(p) => ("ShowFolders", p.as_path()),
        };

        if try_dbus_file_manager(method, path).await.is_ok() {
            return;
        }
        fallback_file_launcher(&parent, &target);
    });
}

async fn try_dbus_file_manager(method: &str, path: &Path) -> Result<(), glib::Error> {
    let uri = glib::filename_to_uri(path, None)?;
    let proxy = gio::DBusProxy::for_bus_future(
        gio::BusType::Session,
        gio::DBusProxyFlags::NONE,
        None,
        "org.freedesktop.FileManager1",
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1",
    )
    .await?;

    let params = (vec![uri.as_str()], "").to_variant();

    let _reply = proxy
        .call_future(method, Some(&params), gio::DBusCallFlags::NONE, 5_000)
        .await?;

    Ok(())
}

fn fallback_file_launcher(parent: &gtk::Window, target: &RevealTarget) {
    match target {
        RevealTarget::File(path) => {
            let file = gio::File::for_path(path);
            let launcher = FileLauncher::new(Some(&file));
            launcher.open_containing_folder(Some(parent), gio::Cancellable::NONE, |res| {
                if let Err(err) = res {
                    eprintln!("FileLauncher::open_containing_folder failed: {err}");
                }
            });
        }
        RevealTarget::Folder(dir) => {
            let file = gio::File::for_path(dir);
            let launcher = FileLauncher::new(Some(&file));
            launcher.launch(Some(parent), gio::Cancellable::NONE, |res| {
                if let Err(err) = res {
                    eprintln!("FileLauncher::launch failed: {err}");
                }
            });
        }
    }
}
