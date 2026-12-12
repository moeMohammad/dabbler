//! "Reveal in Files" integration via `org.freedesktop.FileManager1` (`ShowItems` for existing
//! files, `ShowFolders` when falling back to `output_dir`), with graceful fallback to
//! `gtk::FileLauncher`.

use std::path::Path;

use gtk::prelude::*;
use gtk::{gio, glib, FileLauncher};

use crate::state::model::{path_to_file_uri, resolve_reveal_target, RevealTarget};

/// Highlight `primary_file` in the user's native Linux file manager when it still exists on disk,
/// or fall back cleanly to opening `output_dir` if the file was moved/deleted (per
/// `docs/specs/SETTINGS_AND_STORAGE.md` §3.2).
pub fn reveal_in_file_manager(
    parent: Option<gtk::Window>,
    primary_file: Option<&Path>,
    output_dir: &Path,
) {
    let Some(target) = resolve_reveal_target(primary_file, output_dir, |p| p.exists()) else {
        return;
    };

    glib::MainContext::default().spawn_local(async move {
        let (method, path) = match &target {
            RevealTarget::File(p) => ("ShowItems", p.as_path()),
            RevealTarget::Folder(p) => ("ShowFolders", p.as_path()),
        };

        let uri = path_to_file_uri(path);
        if try_dbus_file_manager(method, &uri).await.is_ok() {
            return;
        }
        fallback_file_launcher(parent.as_ref(), &target);
    });
}

async fn try_dbus_file_manager(method: &str, uri: &str) -> Result<(), glib::Error> {
    let proxy = gio::DBusProxy::for_bus_future(
        gio::BusType::Session,
        gio::DBusProxyFlags::NONE,
        None,
        "org.freedesktop.FileManager1",
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1",
    )
    .await?;

    let uris = vec![uri.to_string()];
    let params = (uris, "").to_variant();

    let _reply = proxy
        .call_future(method, Some(&params), gio::DBusCallFlags::NONE, 5_000)
        .await?;

    Ok(())
}

fn fallback_file_launcher(parent: Option<&gtk::Window>, target: &RevealTarget) {
    match target {
        RevealTarget::File(path) => {
            let file = gio::File::for_path(path);
            let launcher = FileLauncher::new(Some(&file));
            launcher.open_containing_folder(parent, gio::Cancellable::NONE, |res| {
                if let Err(err) = res {
                    tracing::warn!("FileLauncher::open_containing_folder failed: {err}");
                }
            });
        }
        RevealTarget::Folder(dir) => {
            let file = gio::File::for_path(dir);
            let launcher = FileLauncher::new(Some(&file));
            launcher.launch(parent, gio::Cancellable::NONE, |res| {
                if let Err(err) = res {
                    tracing::warn!("FileLauncher::launch failed: {err}");
                }
            });
        }
    }
}
