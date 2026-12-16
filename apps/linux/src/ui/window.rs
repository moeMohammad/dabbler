//! Main `AdwApplicationWindow` orchestrator wiring the Quiet Workbench Blueprint template,
//! logo-free pinned header bar, collapsible `AdwOverlaySplitView` Downloads sidebar,
//! theme/high-contrast/reduced-motion CSS classes (`adw::StyleManager`), drag-and-drop URL
//! capture (`gtk::DropTarget`), keyboard actions, toasts, notifications, and sub-panels.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use downloader_core::{DownloadTarget, ThemePreference};
use gtk::{
    accessible, gdk, gio, glib, Builder, Button, DropTarget, Label, Settings, Spinner, ToggleButton,
};

use crate::platform::notifications::notify_job_finished;
use crate::state::model::{
    extract_dropped_url, theme_icon_name, theme_tooltip, UiModel, RESOURCE_PREFIX,
};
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
        let downloads_split_view: adw::OverlaySplitView = builder
            .object("downloads_split_view")
            .expect("window.ui missing `downloads_split_view`");
        let sidebar_toggle_button: ToggleButton = builder
            .object("sidebar_toggle_button")
            .expect("window.ui missing `sidebar_toggle_button`");
        let sidebar_active_count_label: Label = builder
            .object("sidebar_active_count_label")
            .expect("window.ui missing `sidebar_active_count_label`");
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
        let preferences_button: Button = builder
            .object("preferences_button")
            .expect("window.ui missing `preferences_button`");

        sidebar_toggle_button
            .update_property(&[accessible::Property::Label("Toggle Downloads Sidebar")]);
        preferences_button.update_property(&[accessible::Property::Label("Preferences")]);

        // Keep GTK 4.14-safe `.theme-dark`/`.theme-light`, `.high-contrast`, and `.reduced-motion`
        // classes synchronized with `adw::StyleManager` and GTK settings.
        let style_manager = adw::StyleManager::default();
        sync_window_appearance_classes(&window, &style_manager);
        {
            let window_weak = window.downgrade();
            let theme_button = theme_button.clone();
            style_manager.connect_dark_notify(move |mgr| {
                if let Some(win) = window_weak.upgrade() {
                    sync_window_appearance_classes(&win, mgr);
                }
                // `System` preference follows the OS live, so keep the sun/moon in step.
                sync_theme_button(&theme_button, mgr.is_dark());
            });
        }
        {
            let window_weak = window.downgrade();
            style_manager.connect_high_contrast_notify(move |mgr| {
                if let Some(win) = window_weak.upgrade() {
                    sync_window_appearance_classes(&win, mgr);
                }
            });
        }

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

        let syncing_sidebar = Rc::new(Cell::new(false));

        // Bidirectional sync between `sidebar_toggle_button`, `downloads_split_view`, and store.
        {
            let store = Rc::clone(&store);
            let syncing_sidebar = Rc::clone(&syncing_sidebar);
            sidebar_toggle_button.connect_toggled(move |btn| {
                if !syncing_sidebar.get() {
                    store.set_downloads_sidebar_open(btn.is_active());
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing_sidebar = Rc::clone(&syncing_sidebar);
            downloads_split_view.connect_show_sidebar_notify(move |split| {
                if !syncing_sidebar.get() {
                    store.set_downloads_sidebar_open(split.shows_sidebar());
                }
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
                store.toggle_theme(adw::StyleManager::default().is_dark());
            });
        }

        // Wire sub-panel controllers from the shared Blueprint builder.
        let hero = HeroCardController::new(&builder, &window, Rc::clone(&store));
        let advanced_cookies = AdvancedCookiesController::new(&builder, &window, Rc::clone(&store));
        let status = StatusCardController::new(&builder, &window, Rc::clone(&store));
        let queue = QueueSectionController::new(&builder, &window, Rc::clone(&store));
        let activity_log = ActivityLogController::new(&builder, Rc::clone(&store));

        // Drag-and-drop URL capture anywhere on the main window.
        install_url_drop_target(&window, Rc::clone(&store), Rc::clone(&hero));

        // Subscribe header bar, collapsible sidebar & native theme manager to store updates.
        {
            let window_ref = window.clone();
            let downloads_split_view = downloads_split_view.clone();
            let sidebar_toggle_button = sidebar_toggle_button.clone();
            let sidebar_active_count_label = sidebar_active_count_label.clone();
            let tool_status_button = tool_status_button.clone();
            let tool_status_dot = tool_status_dot.clone();
            let tool_status_spinner = tool_status_spinner.clone();
            let tool_status_label = tool_status_label.clone();
            let theme_button = theme_button.clone();
            let syncing_sidebar = Rc::clone(&syncing_sidebar);

            store.subscribe(move |model| {
                syncing_sidebar.set(true);
                sync_header_and_theme(
                    model,
                    &window_ref,
                    &downloads_split_view,
                    &sidebar_toggle_button,
                    &sidebar_active_count_label,
                    &tool_status_button,
                    &tool_status_dot,
                    &tool_status_spinner,
                    &tool_status_label,
                    &theme_button,
                );
                syncing_sidebar.set(false);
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

fn sync_theme_button(theme_button: &Button, effective_is_dark: bool) {
    let tip = theme_tooltip(effective_is_dark);
    theme_button.set_icon_name(theme_icon_name(effective_is_dark));
    theme_button.set_tooltip_text(Some(tip));
    theme_button.update_property(&[accessible::Property::Label(tip)]);
}

fn sync_window_appearance_classes(
    window: &adw::ApplicationWindow,
    style_manager: &adw::StyleManager,
) {
    if style_manager.is_dark() {
        window.remove_css_class("theme-light");
        window.add_css_class("theme-dark");
    } else {
        window.remove_css_class("theme-dark");
        window.add_css_class("theme-light");
    }

    if style_manager.is_high_contrast() {
        window.add_css_class("high-contrast");
    } else {
        window.remove_css_class("high-contrast");
    }

    let animations_enabled = Settings::default()
        .map(|s| s.is_gtk_enable_animations())
        .unwrap_or(true);
    if animations_enabled {
        window.remove_css_class("reduced-motion");
    } else {
        window.add_css_class("reduced-motion");
    }
}

fn install_url_drop_target(
    window: &adw::ApplicationWindow,
    store: Rc<DownloaderStore>,
    hero: Rc<HeroCardController>,
) {
    let drop_target = DropTarget::new(glib::Type::STRING, gdk::DragAction::COPY);

    {
        let window_ref = window.clone();
        drop_target.connect_enter(move |_, _, _| {
            window_ref.add_css_class("drop-active");
            gdk::DragAction::COPY
        });
    }

    {
        let window_ref = window.clone();
        drop_target.connect_leave(move |_| {
            window_ref.remove_css_class("drop-active");
        });
    }

    {
        let window_ref = window.clone();
        drop_target.connect_drop(move |_, value, _, _| {
            window_ref.remove_css_class("drop-active");
            if let Ok(raw) = value.get::<String>() {
                if let Some(url) = extract_dropped_url(&raw) {
                    store.set_url(url);
                    hero.focus_url_entry();
                    return true;
                }
            }
            false
        });
    }

    window.add_controller(drop_target);
}

#[allow(clippy::too_many_arguments)]
fn sync_header_and_theme(
    model: &UiModel,
    window: &adw::ApplicationWindow,
    downloads_split_view: &adw::OverlaySplitView,
    sidebar_toggle_button: &ToggleButton,
    sidebar_active_count_label: &Label,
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
    sync_window_appearance_classes(window, &style_manager);

    sync_theme_button(theme_button, style_manager.is_dark());

    // 2. Toggleable Downloads sidebar + quiet closed-sidebar active count.
    if downloads_split_view.shows_sidebar() != model.downloads_sidebar_open {
        downloads_split_view.set_show_sidebar(model.downloads_sidebar_open);
    }
    if sidebar_toggle_button.is_active() != model.downloads_sidebar_open {
        sidebar_toggle_button.set_active(model.downloads_sidebar_open);
    }
    let show_active_count = model.show_closed_sidebar_active_badge();
    sidebar_active_count_label.set_visible(show_active_count);
    if show_active_count {
        sidebar_active_count_label.set_label(&model.active_and_queued_count().to_string());
    }

    // 3. Quiet Tool Readiness indicator — hidden at rest (`Ready` / `Checking`), shown only
    //    for `Updating` or `Degraded`/`Missing` (`Tools Issue`).
    let show_tool_status = model.show_tool_status_in_header();
    tool_status_button.set_visible(show_tool_status);

    let chip = model.tool_chip_view();
    tool_status_label.set_label(chip.short_label);
    tool_status_button.set_tooltip_text(Some(&chip.tooltip));
    tool_status_button.update_property(&[accessible::Property::Label(&chip.label)]);

    for class_name in [
        "tool-status-checking",
        "tool-status-ready",
        "tool-status-updating",
        "tool-status-issue",
    ] {
        tool_status_button.remove_css_class(class_name);
    }
    tool_status_button.add_css_class(chip.css_class);

    tool_status_spinner.set_visible(show_tool_status && chip.spinning);
    tool_status_spinner.set_spinning(show_tool_status && chip.spinning);
    tool_status_dot.set_visible(show_tool_status && !chip.spinning);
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

    // Ctrl+Shift+D: Toggle Downloads sidebar.
    {
        let store = Rc::clone(&store);
        let action = gio::SimpleAction::new("toggle-downloads-sidebar", None);
        action.connect_activate(move |_, _| {
            store.toggle_downloads_sidebar();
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
