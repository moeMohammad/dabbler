//! One Preferences setting: a title, an optional subtitle, and the control at the end of the row.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use crate::ui::label_drop_down;

mod imp {
    use super::*;

    #[derive(Default, glib::Properties)]
    #[properties(wrapper_type = super::PrefsRow)]
    pub struct PrefsRow {
        #[property(name = "title", type = String, set = Self::set_title)]
        title: gtk::Label,
        #[property(name = "subtitle", type = String, set = Self::set_subtitle)]
        subtitle: gtk::Label,
        #[property(name = "suffix", type = gtk::Widget, set = Self::set_suffix)]
        content: gtk::Box,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PrefsRow {
        const NAME: &'static str = "DabblerPrefsRow";
        type Type = super::PrefsRow;
        type ParentType = gtk::ListBoxRow;
    }

    #[glib::derived_properties]
    impl ObjectImpl for PrefsRow {
        fn constructed(&self) {
            self.parent_constructed();

            self.title.set_xalign(0.0);
            self.title.add_css_class("prefs-row-title");
            self.subtitle.set_xalign(0.0);
            self.subtitle.set_wrap(true);
            self.subtitle.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            self.subtitle.set_visible(false);
            self.subtitle.add_css_class("prefs-row-subtitle");

            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            text.set_hexpand(true);
            text.set_valign(gtk::Align::Center);
            text.append(&self.title);
            text.append(&self.subtitle);
            self.content.set_spacing(12);
            self.content.append(&text);

            // Tab goes straight to the control.
            let row = self.obj();
            row.set_activatable(false);
            row.set_selectable(false);
            row.set_focusable(false);
            row.add_css_class("prefs-row");
            row.set_child(Some(&self.content));
        }
    }

    impl WidgetImpl for PrefsRow {}
    impl ListBoxRowImpl for PrefsRow {}

    impl PrefsRow {
        fn set_title(&self, title: String) {
            self.title.set_label(&title);
        }

        fn set_subtitle(&self, subtitle: String) {
            self.subtitle.set_label(&subtitle);
            self.subtitle.set_visible(true);
        }

        /// Adds the control and names it after the title for screen readers.
        fn set_suffix(&self, suffix: gtk::Widget) {
            suffix.set_valign(gtk::Align::Center);
            self.content.append(&suffix);
            if let Some(dropdown) = suffix.downcast_ref::<gtk::DropDown>() {
                label_drop_down(dropdown, &self.title);
            } else {
                suffix.update_relation(&[gtk::accessible::Relation::LabelledBy(&[self
                    .title
                    .upcast_ref()])]);
            }
        }
    }
}

glib::wrapper! {
    pub struct PrefsRow(ObjectSubclass<imp::PrefsRow>)
        @extends gtk::ListBoxRow, gtk::Widget,
        @implements gtk::Accessible, gtk::Actionable, gtk::Buildable, gtk::ConstraintTarget;
}
