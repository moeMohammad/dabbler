#[cfg(feature = "gui")]
fn main() -> gtk::glib::ExitCode {
    universal_downloader_linux::register_resources();
    let app = universal_downloader_linux::app::UniversalDownloaderApp::new();
    app.run()
}

#[cfg(not(feature = "gui"))]
fn main() {
    eprintln!(
        "universal-downloader-linux was compiled without the `gui` feature (GTK4/Libadwaita). \
         Rebuild on Linux with default features enabled to launch the desktop UI."
    );
}
