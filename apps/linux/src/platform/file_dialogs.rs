//! Native Linux file & folder pickers via `gtk::FileDialog` (XDG FileChooser Portal).

use std::path::{Path, PathBuf};

use gtk::prelude::*;
use gtk::{gio, FileDialog, FileFilter};

/// Present a native folder picker dialog (delegates to XDG FileChooser Portal on Wayland).
pub fn pick_output_folder<W, F>(parent: &W, initial_dir: &str, on_selected: F)
where
    W: IsA<gtk::Window>,
    F: Fn(PathBuf) + 'static,
{
    let dialog = FileDialog::builder()
        .title("Choose Output Folder")
        .accept_label("Select")
        .modal(true)
        .build();

    let initial_dir = Path::new(initial_dir.trim());
    if initial_dir.is_dir() {
        dialog.set_initial_folder(Some(&gio::File::for_path(initial_dir)));
    }

    dialog.select_folder(Some(parent), gio::Cancellable::NONE, move |result| {
        if let Ok(file) = result {
            if let Some(path) = file.path() {
                on_selected(path);
            }
        }
    });
}

/// Present a native file picker for Netscape `cookies.txt` files.
pub fn pick_cookie_file<W, F>(parent: &W, on_selected: F)
where
    W: IsA<gtk::Window>,
    F: Fn(PathBuf) + 'static,
{
    let txt_filter = FileFilter::new();
    txt_filter.set_name(Some("Netscape Cookie Files (*.txt)"));
    txt_filter.add_pattern("*.txt");
    txt_filter.add_mime_type("text/plain");

    let all_filter = FileFilter::new();
    all_filter.set_name(Some("All Files"));
    all_filter.add_pattern("*");

    let filters = gio::ListStore::new::<FileFilter>();
    filters.append(&txt_filter);
    filters.append(&all_filter);

    let dialog = FileDialog::builder()
        .title("Select Netscape cookies.txt File")
        .accept_label("Select")
        .modal(true)
        .filters(&filters)
        .default_filter(&txt_filter)
        .build();

    dialog.open(Some(parent), gio::Cancellable::NONE, move |result| {
        if let Ok(file) = result {
            if let Some(path) = file.path() {
                on_selected(path);
            }
        }
    });
}
