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

use gtk::prelude::*;
use gtk::{accessible, Accessible, Builder, DropDown, Stack, Widget};

/// Name `dropdown` "<title> <selected value>" for screen readers. GTK names a dropdown after its
/// value alone, and `labelled-by` in Blueprint would replace that name, which before GTK 4.22 is the
/// only place the value is exposed.
fn label_drop_down(builder: &Builder, dropdown: &DropDown, title_id: &str) {
    let title: gtk::Label = builder
        .object(title_id)
        .unwrap_or_else(|| panic!("template missing `{title_id}`"));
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
