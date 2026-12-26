//! Main `gtk::ApplicationWindow` orchestrator wiring the Quiet Workbench Blueprint template,
//! DE-adaptive window chrome (GNOME CSD `HeaderBar` vs KDE/XFCE/Cinnamon/Tiling SSD toolbar),
//! pure-GTK4 responsive inline/overlay Downloads sidebar, `ClampBin` max-width centering,
//! XDG Portal appearance & accent sync, transient toast pill, drag-and-drop URL capture,
//! keyboard shortcuts, desktop notifications, and sub-panels.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use downloader_core::{DownloadTarget, JobState};
use gtk::prelude::*;
use gtk::{
    accessible, gdk, gio, glib, AccessibleAnnouncementPriority, Application, ApplicationWindow,
    Builder, Button, DropTarget, EventControllerKey, GestureClick, HeaderBar, Label, Revealer,
    ScrolledWindow, Spinner, ToggleButton,
};

use crate::platform::desktop::{apply_appearance_classes, AppearanceMonitor};
use crate::platform::notifications::notify_job_finished;
use crate::state::desktop::{
    auto_sidebar_open_on_width_change, should_use_overlay_sidebar, DesktopEnvironment,
};
use crate::state::model::{
    extract_dropped_url, finished_job_announcement, theme_icon_name, theme_tooltip, UiModel,
    RESOURCE_PREFIX,
};
use crate::state::store::DownloaderStore;
use crate::ui::activity_log::ActivityLogController;
use crate::ui::advanced_cookies::wire_advanced_cookies;
use crate::ui::clamp_bin::ClampBin;
use crate::ui::hero_card::HeroCardController;
use crate::ui::preferences_dialog::present_preferences_dialog;
use crate::ui::queue_section::wire_queue_section;
use crate::ui::status_card::wire_status_card;
use crate::ui::update_banner::build_update_banner;
use crate::ui::{attach_header_bar, required, switch_css_class};

pub struct MainWindowController {
    window: ApplicationWindow,
}

/// Manages the responsive pure-GTK4 Downloads sidebar: inline side-by-side at widths `>= 820px`,
/// or a dismissible right overlay drawer with dimmed backdrop at widths `< 820px`.
struct SidebarHost {
    inline_revealer: Revealer,
    overlay_layer: gtk::Box,
    overlay_backdrop: gtk::Box,
    overlay_revealer: Revealer,
    queue_rail: gtk::Box,
    is_open: Cell<bool>,
    is_overlay: Cell<bool>,
    reduced_motion: Cell<bool>,
}

impl SidebarHost {
    fn sync(&self, open: bool, overlay: bool, reduced_motion: bool) {
        self.is_open.set(open);
        self.is_overlay.set(overlay);
        self.reduced_motion.set(reduced_motion);

        let duration = if reduced_motion { 0 } else { 150 };
        self.inline_revealer.set_transition_duration(duration);
        self.overlay_revealer.set_transition_duration(duration);

        if overlay {
            // Move `queue_rail` into overlay revealer if currently mounted inline.
            if self.inline_revealer.child().is_some() {
                self.inline_revealer.set_reveal_child(false);
                self.inline_revealer.set_child(gtk::Widget::NONE);
            }
            if self.overlay_revealer.child().is_none() {
                self.overlay_revealer.set_child(Some(&self.queue_rail));
            }
            if open {
                self.overlay_layer.set_can_target(true);
                self.overlay_backdrop.set_can_target(true);
                self.overlay_backdrop.remove_css_class("backdrop-hidden");
                self.overlay_layer.set_visible(true);
                self.overlay_revealer.set_reveal_child(true);
            } else {
                // Immediately release pointer targeting so the capture form is clickable during slide-out.
                self.overlay_layer.set_can_target(false);
                self.overlay_backdrop.set_can_target(false);
                self.overlay_backdrop.add_css_class("backdrop-hidden");
                self.overlay_revealer.set_reveal_child(false);
                if reduced_motion
                    || !self.overlay_revealer.is_child_revealed()
                    || !self.overlay_revealer.is_mapped()
                {
                    self.overlay_layer.set_visible(false);
                }
            }
        } else {
            // Move `queue_rail` into inline revealer if currently mounted in overlay.
            if self.overlay_revealer.child().is_some() {
                self.overlay_revealer.set_reveal_child(false);
                self.overlay_revealer.set_child(gtk::Widget::NONE);
            }
            self.overlay_layer.set_can_target(false);
            self.overlay_backdrop.set_can_target(false);
            self.overlay_layer.set_visible(false);
            if self.inline_revealer.child().is_none() {
                self.inline_revealer.set_child(Some(&self.queue_rail));
            }
            self.inline_revealer.set_reveal_child(open);
        }
    }

    fn set_open(&self, open: bool) {
        self.sync(open, self.is_overlay.get(), self.reduced_motion.get());
    }

    fn set_overlay_mode(&self, overlay: bool) {
        if self.is_overlay.get() != overlay {
            self.sync(self.is_open.get(), overlay, self.reduced_motion.get());
        }
    }

    fn set_reduced_motion(&self, reduced: bool) {
        if self.reduced_motion.get() != reduced {
            self.sync(self.is_open.get(), self.is_overlay.get(), reduced);
        }
    }

    fn dismiss_if_overlay(&self, store: &DownloaderStore, user_toggled: &Cell<bool>) {
        if self.is_overlay.get() && self.is_open.get() {
            user_toggled.set(true);
            store.set_downloads_sidebar_open(false);
        }
    }
}

/// Configure DE-adaptive window chrome: the header bar (see [`attach_header_bar`]) and the
/// `"Dabbler"` brand label, which is hidden where an OS titlebar already shows the name.
pub fn configure_window_chrome(
    window: &ApplicationWindow,
    window_root_box: &gtk::Box,
    header_bar: &HeaderBar,
    brand_title_label: &Label,
    de: DesktopEnvironment,
) {
    attach_header_bar(window, window_root_box, header_bar, de);
    brand_title_label.set_visible(de.show_window_brand_title());
}

impl MainWindowController {
    pub fn new(
        app: &Application,
        store: Rc<DownloaderStore>,
        appearance: Rc<AppearanceMonitor>,
    ) -> Rc<Self> {
        let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));

        let window: ApplicationWindow = required(&builder, "main_window");
        window.set_application(Some(app));

        let window_root_box: gtk::Box = required(&builder, "window_root_box");
        let header_bar: HeaderBar = required(&builder, "header_bar");
        let brand_title_label: Label = required(&builder, "brand_title_label");
        let left_pane_scroll: ScrolledWindow = required(&builder, "left_pane_scroll");
        let left_stage: gtk::Box = required(&builder, "left_stage");
        let inline_sidebar_revealer: Revealer = required(&builder, "inline_sidebar_revealer");
        let overlay_drawer_layer: gtk::Box = required(&builder, "overlay_drawer_layer");
        let overlay_backdrop: gtk::Box = required(&builder, "overlay_backdrop");
        let overlay_sidebar_revealer: Revealer = required(&builder, "overlay_sidebar_revealer");
        let queue_rail: gtk::Box = required(&builder, "queue_rail");
        let toast_revealer: Revealer = required(&builder, "toast_revealer");
        let toast_label: Label = required(&builder, "toast_label");
        let sidebar_toggle_button: ToggleButton = required(&builder, "sidebar_toggle_button");
        let sidebar_active_count_label: Label = required(&builder, "sidebar_active_count_label");
        let tool_status_button: Button = required(&builder, "tool_status_button");
        let tool_status_dot: gtk::Box = required(&builder, "tool_status_dot");
        let tool_status_spinner: Spinner = required(&builder, "tool_status_spinner");
        let tool_status_label: Label = required(&builder, "tool_status_label");
        let theme_button: Button = required(&builder, "theme_button");
        let preferences_button: Button = required(&builder, "preferences_button");

        // 1. Center the main capture/status/log stage to at most 660px using pure-GTK4 ClampBin.
        left_pane_scroll.set_child(gtk::Widget::NONE);
        let clamp = ClampBin::new(660);
        clamp.set_child(Some(&left_stage));
        left_pane_scroll.set_child(Some(&clamp));

        // 2. Configure DE-adaptive window chrome (GNOME CSD vs KDE/Traditional/Tiling SSD).
        configure_window_chrome(
            &window,
            &window_root_box,
            &header_bar,
            &brand_title_label,
            appearance.desktop_env(),
        );

        sidebar_toggle_button
            .update_property(&[accessible::Property::Label("Toggle Downloads Sidebar")]);
        preferences_button.update_property(&[accessible::Property::Label("Preferences")]);

        // 3. Responsive inline / overlay Downloads sidebar host.
        let initial_overlay = should_use_overlay_sidebar(window.default_width());
        let sidebar_host = Rc::new(SidebarHost {
            inline_revealer: inline_sidebar_revealer,
            overlay_layer: overlay_drawer_layer,
            overlay_backdrop: overlay_backdrop.clone(),
            overlay_revealer: overlay_sidebar_revealer,
            queue_rail,
            is_open: Cell::new(false),
            is_overlay: Cell::new(initial_overlay),
            reduced_motion: Cell::new(appearance.state().reduced_motion),
        });
        sidebar_host.sync(false, initial_overlay, appearance.state().reduced_motion);

        // Hide the overlay backdrop layer once the overlay slide-out finishes.
        {
            let host = Rc::clone(&sidebar_host);
            sidebar_host
                .overlay_revealer
                .connect_child_revealed_notify(move |rev| {
                    if !rev.is_child_revealed() && !rev.reveals_child() {
                        host.overlay_layer.set_visible(false);
                    }
                });
        }

        let user_toggled_sidebar = Rc::new(Cell::new(false));
        let last_layout_width: Rc<Cell<Option<i32>>> = Rc::new(Cell::new(None));
        let layout_idle_scheduled: Rc<Cell<bool>> = Rc::new(Cell::new(false));

        // Clicking anywhere on the dimmed backdrop dismisses the narrow-window overlay sidebar.
        {
            let store = Rc::clone(&store);
            let user_toggled = Rc::clone(&user_toggled_sidebar);
            let click = GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.connect_pressed(move |_, _, _, _| {
                user_toggled.set(true);
                store.set_downloads_sidebar_open(false);
            });
            overlay_backdrop.add_controller(click);
        }

        // Loading a history item into the capture bar dismisses the narrow overlay drawer so the
        // loaded URL and Download button are immediately visible and clickable.
        {
            let host = Rc::clone(&sidebar_host);
            let store_weak = Rc::downgrade(&store);
            let user_toggled = Rc::clone(&user_toggled_sidebar);
            store.set_dismiss_overlay_handler(move || {
                if let Some(store) = store_weak.upgrade() {
                    host.dismiss_if_overlay(&store, &user_toggled);
                }
            });
        }

        // Pressing Escape dismisses the overlay sidebar when open.
        {
            let store = Rc::clone(&store);
            let host = Rc::clone(&sidebar_host);
            let user_toggled = Rc::clone(&user_toggled_sidebar);
            let key_ctrl = EventControllerKey::new();
            key_ctrl.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape && host.is_open.get() && host.is_overlay.get() {
                    user_toggled.set(true);
                    store.set_downloads_sidebar_open(false);
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            window.add_controller(key_ctrl);
        }

        // Track window width changes via `GdkSurface::layout` to switch between inline
        // (`>= 820px`) and overlay (`< 820px`) sidebar modes and auto-open/auto-collapse across
        // the breakpoint (deferred to idle so reparenting never occurs mid-layout). The surface
        // is wider than the window by the CSD shadows, so the breakpoint uses the window's width.
        {
            let host = Rc::clone(&sidebar_host);
            let store = Rc::clone(&store);
            let user_toggled = Rc::clone(&user_toggled_sidebar);
            let last_width = Rc::clone(&last_layout_width);
            let scheduled = Rc::clone(&layout_idle_scheduled);
            window.connect_realize(move |win| {
                if let Some(surface) = win.surface() {
                    let win = win.downgrade();
                    let host = Rc::clone(&host);
                    let store = Rc::clone(&store);
                    let user_toggled = Rc::clone(&user_toggled);
                    let last_width = Rc::clone(&last_width);
                    let scheduled = Rc::clone(&scheduled);
                    surface.connect_layout(move |_, _, _| {
                        if scheduled.replace(true) {
                            return;
                        }
                        let win = win.clone();
                        let host = Rc::clone(&host);
                        let store = Rc::clone(&store);
                        let user_toggled = Rc::clone(&user_toggled);
                        let last_width = Rc::clone(&last_width);
                        let scheduled = Rc::clone(&scheduled);
                        glib::idle_add_local_once(move || {
                            scheduled.set(false);
                            let Some(w) = win.upgrade().map(|win| win.width()).filter(|w| *w > 0)
                            else {
                                return;
                            };
                            let prev = last_width.replace(Some(w));
                            let overlay = should_use_overlay_sidebar(w);
                            if let Some(auto_open) =
                                auto_sidebar_open_on_width_change(prev, w, user_toggled.get())
                            {
                                host.sync(auto_open, overlay, host.reduced_motion.get());
                                store.set_downloads_sidebar_open(auto_open);
                            } else {
                                host.set_overlay_mode(overlay);
                            }
                        });
                    });
                }
            });
        }

        // 4. Sync DE classes, Light/Dark, High Contrast, Reduced Motion & theme toggle icon.
        {
            let window_weak = window.downgrade();
            let theme_button = theme_button.clone();
            let host = Rc::clone(&sidebar_host);
            let toast_revealer = toast_revealer.clone();
            appearance.subscribe_while(move |state| {
                let Some(win) = window_weak.upgrade() else {
                    return false;
                };
                apply_appearance_classes(&win, state);
                sync_theme_button(&theme_button, state.is_dark);
                host.set_reduced_motion(state.reduced_motion);
                toast_revealer.set_transition_duration(if state.reduced_motion { 0 } else { 150 });
                true
            });
        }

        // 5. Pure-GTK4 transient toast pill (`toast_revealer` + 3s auto-hide timer).
        {
            let generation = Rc::new(Cell::new(0u64));
            store.set_toast_handler(move |message| {
                let next_gen = generation.get().wrapping_add(1);
                generation.set(next_gen);
                toast_label.set_label(message);
                toast_revealer.set_reveal_child(true);

                let rev = toast_revealer.clone();
                let gen_ref = Rc::clone(&generation);
                glib::timeout_add_local_once(Duration::from_secs(3), move || {
                    if gen_ref.get() == next_gen {
                        rev.set_reveal_child(false);
                    }
                });
            });
        }

        // 6. Orca announcements for every finished download, and desktop notifications when it
        // finishes in the background.
        {
            let app = app.clone();
            let window = window.clone();
            // Not announced on the window: without an accessibility bus, GTK crashes on that.
            let announcer: Label = required(&builder, "status_phase_label");
            store.set_notification_handler(move |job| {
                let priority = if job.state == JobState::Failed {
                    AccessibleAnnouncementPriority::High
                } else {
                    AccessibleAnnouncementPriority::Medium
                };
                announcer.announce(&finished_job_announcement(job), priority);
                notify_job_finished(&app, &window, job);
            });
        }

        let syncing_sidebar = Rc::new(Cell::new(false));

        {
            let store = Rc::clone(&store);
            let syncing_sidebar = Rc::clone(&syncing_sidebar);
            let user_toggled = Rc::clone(&user_toggled_sidebar);
            sidebar_toggle_button.connect_toggled(move |btn| {
                if !syncing_sidebar.get() {
                    user_toggled.set(true);
                    store.set_downloads_sidebar_open(btn.is_active());
                }
            });
        }

        {
            let window = window.clone();
            let store = Rc::clone(&store);
            let appearance = Rc::clone(&appearance);
            tool_status_button.connect_clicked(move |_| {
                present_preferences_dialog(&window, Rc::clone(&store), &appearance, true);
            });
        }

        {
            let store = Rc::clone(&store);
            let appearance = Rc::clone(&appearance);
            theme_button.connect_clicked(move |_| {
                store.toggle_theme(appearance.state().is_dark);
            });
        }

        // Wire sub-panel controllers from the shared Blueprint builder.
        let hero =
            HeroCardController::new(&builder, &window, Rc::clone(&store), Rc::clone(&appearance));
        wire_advanced_cookies(&builder, &window, Rc::clone(&store));
        wire_status_card(&builder, &window, Rc::clone(&store), Rc::clone(&appearance));
        wire_queue_section(&builder, &window, Rc::clone(&store), Rc::clone(&appearance));
        let activity_log = ActivityLogController::new(&builder, Rc::clone(&store), &appearance);
        // Self-update banner above the capture area (docs/specs/APP_UPDATES.md §5).
        left_stage.prepend(&build_update_banner(
            &window,
            Rc::clone(&store),
            Rc::clone(&appearance),
        ));

        // Drag-and-drop URL capture anywhere on the main window.
        install_url_drop_target(
            &window,
            Rc::clone(&store),
            Rc::clone(&hero),
            Rc::clone(&sidebar_host),
            Rc::clone(&user_toggled_sidebar),
        );

        // Subscribe header bar, collapsible sidebar & theme preference to store updates.
        {
            let appearance = Rc::clone(&appearance);
            let window_ref = window.clone();
            let sidebar_host = Rc::clone(&sidebar_host);

            store.subscribe(move |model| {
                syncing_sidebar.set(true);
                sync_header(
                    model,
                    &window_ref,
                    &appearance,
                    &sidebar_host,
                    &sidebar_toggle_button,
                    &sidebar_active_count_label,
                    &tool_status_button,
                    &tool_status_dot,
                    &tool_status_spinner,
                    &tool_status_label,
                );
                syncing_sidebar.set(false);
            });
        }

        // Register window-scoped actions bound to accelerators in `app.rs`.
        register_window_actions(
            &window,
            app,
            Rc::clone(&store),
            Rc::clone(&appearance),
            Rc::clone(&hero),
            Rc::clone(&activity_log),
            Rc::clone(&sidebar_host),
            Rc::clone(&user_toggled_sidebar),
        );

        Rc::new(Self { window })
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn window(&self) -> &ApplicationWindow {
        &self.window
    }
}

fn sync_theme_button(theme_button: &Button, effective_is_dark: bool) {
    let tip = theme_tooltip(effective_is_dark);
    theme_button.set_icon_name(theme_icon_name(effective_is_dark));
    theme_button.set_tooltip_text(Some(tip));
    theme_button.update_property(&[accessible::Property::Label(tip)]);
}

fn install_url_drop_target(
    window: &ApplicationWindow,
    store: Rc<DownloaderStore>,
    hero: Rc<HeroCardController>,
    sidebar_host: Rc<SidebarHost>,
    user_toggled_sidebar: Rc<Cell<bool>>,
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
                    sidebar_host.dismiss_if_overlay(&store, &user_toggled_sidebar);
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
fn sync_header(
    model: &UiModel,
    window: &ApplicationWindow,
    appearance: &Rc<AppearanceMonitor>,
    sidebar_host: &Rc<SidebarHost>,
    sidebar_toggle_button: &ToggleButton,
    sidebar_active_count_label: &Label,
    tool_status_button: &Button,
    tool_status_dot: &gtk::Box,
    tool_status_spinner: &Spinner,
    tool_status_label: &Label,
) {
    appearance.set_theme_preference(model.settings.theme);

    // Toggleable Downloads sidebar + quiet closed-sidebar active count.
    let current_width = window.width();
    if current_width > 0 {
        sidebar_host.set_overlay_mode(should_use_overlay_sidebar(current_width));
    }
    sidebar_host.set_open(model.downloads_sidebar_open);
    sidebar_toggle_button.set_active(model.downloads_sidebar_open);
    let show_active_count = model.show_closed_sidebar_active_badge();
    sidebar_active_count_label.set_visible(show_active_count);
    if show_active_count {
        sidebar_active_count_label.set_label(&model.active_and_queued_count().to_string());
    }

    // Quiet Tool Readiness indicator — hidden at rest (`Ready` / `Checking`), shown only
    // for `Updating` or `Degraded`/`Missing` (`Tools Issue`).
    let show_tool_status = model.show_tool_status_in_header();
    tool_status_button.set_visible(show_tool_status);

    let chip = model.tool_chip_view();
    tool_status_label.set_label(chip.short_label);
    tool_status_button.set_tooltip_text(Some(&chip.tooltip));
    tool_status_button.update_property(&[accessible::Property::Label(&chip.label)]);

    switch_css_class(
        tool_status_button,
        &[
            "tool-status-checking",
            "tool-status-ready",
            "tool-status-updating",
            "tool-status-issue",
        ],
        chip.css_class,
    );

    tool_status_spinner.set_visible(show_tool_status && chip.spinning);
    tool_status_spinner.set_spinning(show_tool_status && chip.spinning);
    tool_status_dot.set_visible(show_tool_status && !chip.spinning);
}

#[allow(clippy::too_many_arguments)]
fn register_window_actions(
    window: &ApplicationWindow,
    app: &Application,
    store: Rc<DownloaderStore>,
    appearance: Rc<AppearanceMonitor>,
    hero: Rc<HeroCardController>,
    activity_log: Rc<ActivityLogController>,
    sidebar_host: Rc<SidebarHost>,
    user_toggled_sidebar: Rc<Cell<bool>>,
) {
    {
        let hero = Rc::clone(&hero);
        let store = Rc::clone(&store);
        let host = Rc::clone(&sidebar_host);
        let user_toggled = Rc::clone(&user_toggled_sidebar);
        add_action(window, "focus-url", move || {
            host.dismiss_if_overlay(&store, &user_toggled);
            hero.focus_url_entry();
        });
    }
    {
        let hero = Rc::clone(&hero);
        let store = Rc::clone(&store);
        let host = Rc::clone(&sidebar_host);
        let user_toggled = Rc::clone(&user_toggled_sidebar);
        add_action(window, "paste-url", move || {
            host.dismiss_if_overlay(&store, &user_toggled);
            hero.paste_from_clipboard();
        });
    }
    add_action(window, "choose-folder", move || hero.open_folder_picker());
    for (name, target) in [
        ("tab-youtube", DownloadTarget::YouTube),
        ("tab-instagram", DownloadTarget::Instagram),
    ] {
        let store = Rc::clone(&store);
        let host = Rc::clone(&sidebar_host);
        let user_toggled = Rc::clone(&user_toggled_sidebar);
        add_action(window, name, move || {
            host.dismiss_if_overlay(&store, &user_toggled);
            store.set_target(target);
        });
    }
    {
        let store = Rc::clone(&store);
        add_action(window, "toggle-downloads-sidebar", move || {
            user_toggled_sidebar.set(true);
            store.toggle_downloads_sidebar();
        });
    }
    add_action(window, "toggle-log", move || activity_log.toggle_expanded());
    {
        let window_ref = window.clone();
        let store = Rc::clone(&store);
        add_action(window, "preferences", move || {
            present_preferences_dialog(&window_ref, Rc::clone(&store), &appearance, false);
        });
    }
    add_action(window, "cancel-active", move || {
        store.cancel_active_download()
    });

    // Triggers `Application::shutdown`, which stops running downloads.
    let app = app.clone();
    add_action(window, "quit", move || app.quit());
}

fn add_action(window: &ApplicationWindow, name: &str, run: impl Fn() + 'static) {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| run());
    window.add_action(&action);
}
