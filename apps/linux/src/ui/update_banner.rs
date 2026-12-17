//! Dabbler self-update banner (`docs/specs/APP_UPDATES.md` §5) shown at the top of the main
//! stage. Content and actions come from the pure presenter in `state::app_update`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{
    gio, Align, ApplicationWindow, Button, Label, Orientation, ProgressBar, Revealer, Spinner,
};

use crate::state::app_update::{update_banner, BannerAction, UpdateBanner};
use crate::state::store::DownloaderStore;

pub struct UpdateBannerController {
    revealer: Revealer,
}

struct Widgets {
    card: gtk::Box,
    message: Label,
    progress: ProgressBar,
    spinner: Spinner,
    actions_box: gtk::Box,
    close_button: Button,
    last_actions: RefCell<Vec<BannerAction>>,
}

/// Open a URL in the default browser via the portal-aware `GtkUriLauncher`.
pub fn open_url(window: &ApplicationWindow, url: &str) {
    gtk::UriLauncher::new(url).launch(Some(window), None::<&gio::Cancellable>, |_| {});
}

impl UpdateBannerController {
    pub fn new(window: &ApplicationWindow, store: Rc<DownloaderStore>) -> Rc<Self> {
        // One slim row: message (+ thin progress bar while downloading), compact actions, ✕.
        let card = gtk::Box::new(Orientation::Horizontal, 4);
        card.add_css_class("update-banner");

        let text_col = gtk::Box::new(Orientation::Vertical, 4);
        text_col.set_hexpand(true);
        text_col.set_valign(Align::Center);
        let message = Label::new(None);
        message.set_xalign(0.0);
        message.set_ellipsize(gtk::pango::EllipsizeMode::End);
        message.add_css_class("update-banner-message");
        let progress = ProgressBar::new();
        progress.add_css_class("update-banner-progress");
        progress.set_visible(false);
        text_col.append(&message);
        text_col.append(&progress);

        let spinner = Spinner::new();
        spinner.set_valign(Align::Center);
        spinner.set_visible(false);

        let actions_box = gtk::Box::new(Orientation::Horizontal, 2);
        actions_box.set_valign(Align::Center);

        let close_button = Button::from_icon_name("window-close-symbolic");
        close_button.add_css_class("flat");
        close_button.add_css_class("update-banner-close");
        close_button.set_valign(Align::Center);
        close_button.set_tooltip_text(Some("Hide until next launch"));

        card.append(&text_col);
        card.append(&spinner);
        card.append(&actions_box);
        card.append(&close_button);

        let revealer = Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        revealer.set_child(Some(&card));
        revealer.set_reveal_child(false);

        {
            let store = Rc::clone(&store);
            close_button.connect_clicked(move |_| store.dismiss_update_banner());
        }

        let widgets = Rc::new(Widgets {
            card,
            message,
            progress,
            spinner,
            actions_box,
            close_button,
            last_actions: RefCell::new(Vec::new()),
        });

        {
            let widgets = Rc::clone(&widgets);
            let revealer = revealer.clone();
            let window = window.clone();
            let store_weak = Rc::downgrade(&store);
            store.subscribe(move |model| {
                let banner = update_banner(
                    &model.app_update,
                    model.update_dismissed_version.as_deref(),
                    model.update_inline_error.as_deref(),
                );
                match banner {
                    Some(banner) => {
                        if let Some(store) = store_weak.upgrade() {
                            apply_banner(&widgets, &banner, &window, &store);
                        }
                        revealer.set_reveal_child(true);
                    }
                    None => revealer.set_reveal_child(false),
                }
            });
        }

        Rc::new(Self { revealer })
    }

    pub fn widget(&self) -> &Revealer {
        &self.revealer
    }
}

fn apply_banner(
    w: &Widgets,
    banner: &UpdateBanner,
    window: &ApplicationWindow,
    store: &Rc<DownloaderStore>,
) {
    w.message.set_label(&banner.message);
    w.message.set_tooltip_text(banner.tooltip.as_deref());
    if banner.is_error {
        w.card.add_css_class("update-banner-error");
    } else {
        w.card.remove_css_class("update-banner-error");
    }

    match banner.progress {
        Some(Some(fraction)) => {
            w.progress.set_visible(true);
            w.progress.set_fraction(fraction);
        }
        Some(None) => {
            w.progress.set_visible(true);
            w.progress.pulse();
        }
        None => w.progress.set_visible(false),
    }
    let show_spinner = banner.busy && banner.progress.is_none();
    w.spinner.set_visible(show_spinner);
    w.spinner.set_spinning(show_spinner);
    w.close_button.set_visible(banner.dismissible);

    // Rebuild buttons only when the action set changes (progress ticks arrive ~5x/second).
    if *w.last_actions.borrow() == banner.actions {
        return;
    }
    *w.last_actions.borrow_mut() = banner.actions.clone();
    while let Some(child) = w.actions_box.first_child() {
        w.actions_box.remove(&child);
    }
    for action in &banner.actions {
        let button = Button::with_label(action.label());
        button.add_css_class(if action.is_primary() {
            "matte-cta-sm"
        } else {
            "quiet-text-btn"
        });
        let store = Rc::clone(store);
        let window = window.clone();
        let action = *action;
        button.connect_clicked(move |_| match action {
            BannerAction::UpdateNow | BannerAction::Retry => store.download_app_update(),
            BannerAction::RestartToUpdate => store.install_app_update(),
            BannerAction::SkipVersion => store.skip_app_update_version(),
            BannerAction::Download
            | BannerAction::DownloadManually
            | BannerAction::ReleaseNotes => {
                if let Some(url) = store.update_release_url() {
                    open_url(&window, &url);
                }
            }
        });
        w.actions_box.append(&button);
    }
}
