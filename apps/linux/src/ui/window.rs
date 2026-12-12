//! Main `AdwApplicationWindow` orchestrator wiring the Blueprint template, header bar,
//! theme sync (`adw::StyleManager`), keyboard actions, toasts, notifications, and sub-panels.

use std::rc::Rc;

use adw::prelude::*;
use downloader_core::{DownloadTarget, ThemePreference};
use gtk::{gio, Builder, Button, Label, Spinner};

use crate::platform::notifications::notify_job_finished;
use crate::state::model::{theme_icon_name, theme_tooltip, UiModel, RESOURCE_PREFIX};
use crate::state::store::DownloaderStore;
use crate::ui::activity_log::ActivityLogController;
use crate::ui::advanced_cookies::AdvancedCookiesController;
use crate::ui::hero_card::HeroCardController;
use crate::ui::preferences_dialog::present_preferences_dialog;
use crate::ui::queue_section::QueueSectionController;
use crate::ui::status_card::StatusCardController;

pub struct MainWindowController {
    window: adw::ApplicationWindow,
    _hero: Rc<HeroCardController>,
    _advanced_cookies: Rc<AdvancedCookiesController>,
    _status: Rc<StatusCardController>,
    _queue: Rc<QueueSectionController>,
    _activity_log: Rc<ActivityLogController>,
}

impl MainWindowController {
    pub fn new(app: &adw::Application, store: Rc<DownloaderStore>) -> Rc<Self> {
        let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));

        let window: adw::ApplicationWindow = builder
            .object("main_window")
            .expect("window.ui missing `main_window`");
        window.set_application(Some(app));

        let toast_overlay: adw::ToastOverlay = builder
            .object("toast_overlay")
            .expect("window.ui missing `toast_overlay`");
        let tool_status_button: Button = builder
            .object("tool_status_button")
            .expect("window.ui missing `tool_status_button`");
        let tool_status_dot: gtk::Box = builder
            .object("tool_status_dot")
            .expect("window.ui missing `tool_status_dot`");
        let tool_status_spinner: Spinner = builder
            .object("tool_status_spinner")
            .expect("window.ui missing `tool_status_spinner`");
        let tool_status_label: Label = builder
            .object("tool_status_label")
            .expect("window.ui missing `tool_status_label`");
        let theme_button: Button = builder
            .object("theme_button")
            .expect("window.ui missing `theme_button`");

        // Toast notifications via `AdwToastOverlay`.
        {
            let toast_overlay = toast_overlay.clone();
            store.set_toast_handler(move |message| {
                let toast = adw::Toast::new(message);
                toast.set_timeout(3);
                toast_overlay.add_toast(toast);
            });
        }

        // Desktop notifications when a download completes or fails in background.
        {
            let app = app.clone();
            let window = window.clone();
            store.set_notification_handler(move |job| {
                notify_job_finished(&app, &window, job);
            });
        }

        // Header bar interactions.
        {
            let window = window.clone();
            let store = Rc::clone(&store);
            tool_status_button.connect_clicked(move |_| {
                present_preferences_dialog(&window, Rc::clone(&store), Some("tools"));
            });
        }

        {
            let store = Rc::clone(&store);
            theme_button.connect_clicked(move |_| {
                store.cycle_theme();
            });
        }

        // Wire sub-panel controllers from the shared Blueprint builder.
        let hero = HeroCardController::new(&builder, &window, Rc::clone(&store));
        let advanced_cookies = AdvancedCookiesController::new(&builder, &window, Rc::clone(&store));
        let status = StatusCardController::new(&builder, &window, Rc::clone(&store));
        let queue = QueueSectionController::new(&builder, &window, Rc::clone(&store));
        let activity_log = ActivityLogController::new(&builder, Rc::clone(&store));

        // Subscribe header bar & native theme manager to store updates.
        {
            let tool_status_button = tool_status_button.clone();
            let tool_status_dot = tool_status_dot.clone();
            let tool_status_spinner = tool_status_spinner.clone();
            let tool_status_label = tool_status_label.clone();
            let theme_button = theme_button.clone();

            store.subscribe(move |model| {
                sync_header_and_theme(
                    model,
                    &tool_status_button,
                    &tool_status_dot,
                    &tool_status_spinner,
                    &tool_status_label,
                    &theme_button,
                );
            });
        }

        // Register window-scoped actions bound to accelerators in `app.rs`.
        register_window_actions(
            &window,
            app,
            Rc::clone(&store),
            Rc::clone(&hero),
            Rc::clone(&activity_log),
        );

        Rc::new(Self {
            window,
            _hero: hero,
            _advanced_cookies: advanced_cookies,
            _status: status,
            _queue: queue,
            _activity_log: activity_log,
        })
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn window(&self) -> &adw::ApplicationWindow {
        &self.window
    }
}

fn sync_header_and_theme(
    model: &UiModel,
    tool_status_button: &Button,
    tool_status_dot: &gtk::Box,
    tool_status_spinner: &Spinner,
    tool_status_label: &Label,
    theme_button: &Button,
) {
    // 1. Native Libadwaita color scheme sync (`System` / `Light` / `Dark`).
    let style_manager = adw::StyleManager::default();
    let scheme = match model.settings.theme {
        ThemePreference::System => adw::ColorScheme::Default,
        ThemePreference::Light => adw::ColorScheme::ForceLight,
        ThemePreference::Dark => adw::ColorScheme::ForceDark,
    };
    if style_manager.color_scheme() != scheme {
        style_manager.set_color_scheme(scheme);
    }

    theme_button.set_icon_name(theme_icon_name(model.settings.theme));
    theme_button.set_tooltip_text(Some(theme_tooltip(model.settings.theme)));

    // 2. Tool readiness chip.
    let chip = model.tool_chip_view();
    tool_status_label.set_label(&chip.label);
    tool_status_button.set_tooltip_text(Some(&chip.tooltip));

    for class_name in [
        "tool-chip-checking",
        "tool-chip-ready",
        "tool-chip-updating",
        "tool-chip-issue",
    ] {
        tool_status_button.remove_css_class(class_name);
    }
    tool_status_button.add_css_class(chip.css_class);

    tool_status_spinner.set_visible(chip.spinning);
    tool_status_spinner.set_spinning(chip.spinning);
    tool_status_dot.set_visible(!chip.spinning);
}

fn register_window_actions(
    window: &adw::ApplicationWindow,
    app: &adw::Application,
    store: Rc<DownloaderStore>,
    hero: Rc<HeroCardController>,
    activity_log: Rc<ActivityLogController>,
) {
    // Ctrl+L: Focus URL input.
    {
        let hero = Rc::clone(&hero);
        let action = gio::SimpleAction::new("focus-url", None);
        action.connect_activate(move |_, _| {
            hero.focus_url_entry();
        });
        window.add_action(&action);
    }

    // Ctrl+Shift+V: Paste clipboard text into URL input & focus.
    {
        let hero = Rc::clone(&hero);
        let action = gio::SimpleAction::new("paste-url", None);
        action.connect_activate(move |_, _| {
            hero.paste_from_clipboard();
        });
        window.add_action(&action);
    }

    // Ctrl+1: Switch to YouTube tab.
    {
        let store = Rc::clone(&store);
        let action = gio::SimpleAction::new("tab-youtube", None);
        action.connect_activate(move |_, _| {
            store.set_target(DownloadTarget::YouTube);
        });
        window.add_action(&action);
    }

    // Ctrl+2: Switch to Instagram tab.
    {
        let store = Rc::clone(&store);
        let action = gio::SimpleAction::new("tab-instagram", None);
        action.connect_activate(move |_, _| {
            store.set_target(DownloadTarget::Instagram);
        });
        window.add_action(&action);
    }

    // Ctrl+O: Choose output folder.
    {
        let hero = Rc::clone(&hero);
        let action = gio::SimpleAction::new("choose-folder", None);
        action.connect_activate(move |_, _| {
            hero.open_folder_picker();
        });
        window.add_action(&action);
    }

    // Ctrl+Shift+L: Toggle Activity Log.
    {
        let activity_log = Rc::clone(&activity_log);
        let action = gio::SimpleAction::new("toggle-log", None);
        action.connect_activate(move |_, _| {
            activity_log.toggle_expanded();
        });
        window.add_action(&action);
    }

    // Ctrl+,: Open Preferences dialog.
    {
        let window_ref = window.clone();
        let store = Rc::clone(&store);
        let action = gio::SimpleAction::new("preferences", None);
        action.connect_activate(move |_, _| {
            present_preferences_dialog(&window_ref, Rc::clone(&store), Some("general"));
        });
        window.add_action(&action);
    }

    // Ctrl+.: Cancel active download.
    {
        let store = Rc::clone(&store);
        let action = gio::SimpleAction::new("cancel-active", None);
        action.connect_activate(move |_, _| {
            store.cancel_active_download();
        });
        window.add_action(&action);
    }

    // Ctrl+Q: Quit application cleanly (triggers `Application::shutdown`).
    {
        let app = app.clone();
        let action = gio::SimpleAction::new("quit", None);
        action.connect_activate(move |_, _| {
            app.quit();
        });
        window.add_action(&action);
    }
}
