pub mod activity_log;
pub mod advanced_cookies;
pub mod clamp_bin;
pub mod hero_card;
pub mod preferences_dialog;
pub mod progress_indicator;
pub mod queue_section;
pub mod status_card;
pub mod update_banner;
pub mod window;

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{
    accessible, glib, Accessible, Builder, DropDown, HeaderBar, Stack, ToggleButton, Widget,
};

use crate::state::desktop::DesktopEnvironment;
use crate::state::store::DownloaderStore;

/// The template object `id`.
#[track_caller]
fn required<T: IsA<glib::Object>>(builder: &Builder, id: &str) -> T {
    builder
        .object(id)
        .unwrap_or_else(|| panic!("template missing `{id}`"))
}

/// Call `select` when the user, not a store update (`syncing`), switches `button` on.
fn connect_segment(
    button: &ToggleButton,
    store: &Rc<DownloaderStore>,
    syncing: &Rc<Cell<bool>>,
    select: impl Fn(&DownloaderStore) + 'static,
) {
    let store = Rc::clone(store);
    let syncing = Rc::clone(syncing);
    button.connect_toggled(move |btn| {
        if !syncing.get() && btn.is_active() {
            select(&store);
        }
    });
}

/// Place a template's `header_bar`, which starts inside `root_box` without window buttons.
///
/// - **GNOME**: becomes the window's CSD titlebar, with window buttons.
/// - **KDE Plasma / XFCE / Cinnamon / Tiling / Other**: stays inside the window as a slim
///   `.ssd-toolbar`, so the compositor or window manager draws its own titlebar (or none).
fn attach_header_bar(
    window: &impl IsA<gtk::Window>,
    root_box: &gtk::Box,
    header_bar: &HeaderBar,
    de: DesktopEnvironment,
) {
    if de.use_csd() {
        root_box.remove(header_bar);
        header_bar.set_show_title_buttons(true);
        window.set_titlebar(Some(header_bar));
    } else {
        header_bar.add_css_class("ssd-toolbar");
    }
}

/// Make `widget` carry `active` and none of the other `classes`.
fn switch_css_class(widget: &impl IsA<Widget>, classes: &[&str], active: &str) {
    for class in classes.iter().filter(|class| **class != active) {
        widget.remove_css_class(class);
    }
    widget.add_css_class(active);
}

/// Name `dropdown` "<title> <selected value>" for screen readers. GTK names a dropdown after its
/// value alone, and `labelled-by` in Blueprint would replace that name, which before GTK 4.22 is the
/// only place the value is exposed.
fn label_drop_down(builder: &Builder, dropdown: &DropDown, title_id: &str) {
    let title: gtk::Label = required(builder, title_id);
    let value = selected_item_widget(dropdown.upcast_ref());
    let mut names: Vec<&Accessible> = vec![title.upcast_ref()];
    names.extend(
        value
            .as_ref()
            .map(|widget| widget.upcast_ref::<Accessible>()),
    );
    dropdown.update_relation(&[accessible::Relation::LabelledBy(&names)]);
}

/// The `item` page of the stack inside GTK's dropdown button.
fn selected_item_widget(widget: &Widget) -> Option<Widget> {
    if let Some(stack) = widget.downcast_ref::<Stack>() {
        return stack.child_by_name("item");
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(found) = selected_item_widget(&next) {
            return Some(found);
        }
        child = next.next_sibling();
    }
    None
}
