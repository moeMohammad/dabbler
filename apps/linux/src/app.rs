//! `gtk::Application` lifecycle shell: GResource CSS/icons, DE & XDG Portal appearance monitor,
//! keyboard accelerators, `DownloaderService` bootstrap, and graceful `Application::shutdown` hook.

use std::cell::RefCell;
use std::rc::Rc;

use downloader_core::DownloaderService;
use gtk::prelude::*;
use gtk::{gdk, glib, Application, CssProvider, IconTheme};

use crate::platform::desktop::AppearanceMonitor;
use crate::state::bridge::{spawn_event_loop, ChannelEventListener};
use crate::state::model::{detect_bundled_bin_dir, APP_ID, RESOURCE_PREFIX};
use crate::state::store::DownloaderStore;
use crate::ui::window::MainWindowController;

pub struct UniversalDownloaderApp {
    app: Application,
}

impl UniversalDownloaderApp {
    pub fn new() -> Self {
        let app = Application::builder().application_id(APP_ID).build();

        let store_holder: Rc<RefCell<Option<Rc<DownloaderStore>>>> = Rc::new(RefCell::new(None));
        let appearance_holder: Rc<RefCell<Option<Rc<AppearanceMonitor>>>> =
            Rc::new(RefCell::new(None));
        let window_holder: Rc<RefCell<Option<Rc<MainWindowController>>>> =
            Rc::new(RefCell::new(None));

        // Load CSS, symbolic icon paths, and global keyboard accelerators on startup.
        app.connect_startup(|app| {
            load_styles_and_icons();
            install_accelerators(app);
        });

        // Build or re-present the main window on activate.
        {
            let store_holder = Rc::clone(&store_holder);
            let appearance_holder = Rc::clone(&appearance_holder);
            let window_holder = Rc::clone(&window_holder);
            app.connect_activate(move |app| {
                if let Some(existing) = window_holder.borrow().as_ref() {
                    existing.present();
                    return;
                }

                let appearance = {
                    let mut guard = appearance_holder.borrow_mut();
                    if let Some(existing) = guard.as_ref() {
                        Rc::clone(existing)
                    } else {
                        let mon = AppearanceMonitor::new();
                        *guard = Some(Rc::clone(&mon));
                        mon
                    }
                };

                let store = {
                    let mut guard = store_holder.borrow_mut();
                    if let Some(existing) = guard.as_ref() {
                        Rc::clone(existing)
                    } else {
                        let (listener, rx) = ChannelEventListener::pair();
                        let bundled_bin_dir = detect_bundled_bin_dir();
                        let service = DownloaderService::new(bundled_bin_dir, Some(listener))
                            .expect("Failed to initialize DownloaderService");
                        let store = DownloaderStore::new(service);
                        let store_for_loop = Rc::clone(&store);
                        spawn_event_loop(rx, move |event| {
                            store_for_loop.handle_event(event);
                        });
                        *guard = Some(Rc::clone(&store));
                        store
                    }
                };

                let controller = MainWindowController::new(app, Rc::clone(&store), appearance);
                controller.present();
                *window_holder.borrow_mut() = Some(controller);
            });
        }

        // Cleanly cancel active download process groups, remove staging dirs, and flush SQLite WAL.
        {
            let store_holder = Rc::clone(&store_holder);
            app.connect_shutdown(move |_| {
                if let Some(store) = store_holder.borrow().as_ref() {
                    store.shutdown();
                }
            });
        }

        Self { app }
    }

    pub fn run(&self) -> glib::ExitCode {
        self.app.run()
    }
}

impl Default for UniversalDownloaderApp {
    fn default() -> Self {
        Self::new()
    }
}

fn load_styles_and_icons() {
    let Some(display) = gdk::Display::default() else {
        return;
    };

    let provider = CssProvider::new();
    provider.load_from_resource(&format!("{RESOURCE_PREFIX}/style.css"));
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let icon_theme = IconTheme::for_display(&display);
    // GTK treats resource paths as hicolor roots: they must directly contain the size dirs
    // (`scalable/actions/...`), so point at `icons/hicolor`, not `icons`.
    icon_theme.add_resource_path(&format!("{RESOURCE_PREFIX}/icons/hicolor"));
}

fn install_accelerators(app: &Application) {
    // Matches `docs/specs/UI_UX_SPEC.md` §6 (Linux / Windows shortcuts).
    app.set_accels_for_action("win.focus-url", &["<Primary>l"]);
    app.set_accels_for_action("win.paste-url", &["<Primary><Shift>v"]);
    app.set_accels_for_action("win.tab-youtube", &["<Primary>1"]);
    app.set_accels_for_action("win.tab-instagram", &["<Primary>2"]);
    app.set_accels_for_action("win.choose-folder", &["<Primary>o"]);
    app.set_accels_for_action("win.toggle-downloads-sidebar", &["<Primary><Shift>d"]);
    app.set_accels_for_action("win.toggle-log", &["<Primary><Shift>l"]);
    app.set_accels_for_action("win.preferences", &["<Primary>comma"]);
    app.set_accels_for_action("win.cancel-active", &["<Primary>period"]);
    app.set_accels_for_action("win.quit", &["<Primary>q"]);
}
