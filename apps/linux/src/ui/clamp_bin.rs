//! Pure-GTK4 centered max-width container replacing `Adw.Clamp`.
//!
//! Constrains its single child to at most `maximum_size` logical pixels wide (default `660px`)
//! and centers it horizontally when the parent viewport is wider.

use std::cell::{Cell, RefCell};

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;

    pub struct ClampBin {
        pub(super) max_width: Cell<i32>,
        pub(super) child: RefCell<Option<gtk::Widget>>,
    }

    impl Default for ClampBin {
        fn default() -> Self {
            Self {
                max_width: Cell::new(660),
                child: RefCell::new(None),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ClampBin {
        const NAME: &'static str = "DabblerClampBin";
        type Type = super::ClampBin;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for ClampBin {
        fn dispose(&self) {
            if let Some(child) = self.child.borrow_mut().take() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for ClampBin {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let guard = self.child.borrow();
            let Some(child) = guard.as_ref() else {
                return (0, 0, -1, -1);
            };
            if !child.should_layout() {
                return (0, 0, -1, -1);
            }

            let max_w = self.max_width.get().max(1);
            match orientation {
                gtk::Orientation::Horizontal => {
                    let (min, nat, min_b, nat_b) = child.measure(orientation, for_size);
                    (min, nat.min(max_w).max(min), min_b, nat_b)
                }
                gtk::Orientation::Vertical => {
                    let clamped_for = if for_size > 0 {
                        for_size.min(max_w)
                    } else {
                        for_size
                    };
                    child.measure(orientation, clamped_for)
                }
                _ => child.measure(orientation, for_size),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let guard = self.child.borrow();
            let Some(child) = guard.as_ref() else {
                return;
            };
            if !child.should_layout() {
                return;
            }

            let max_w = self.max_width.get().max(1);
            let (min_w, _, _, _) = child.measure(gtk::Orientation::Horizontal, height);
            let child_w = width.min(max_w).max(min_w).min(width).max(0);
            let x = ((width - child_w) / 2).max(0);
            child.size_allocate(&gtk::Allocation::new(x, 0, child_w, height), baseline);
        }
    }
}

glib::wrapper! {
    pub struct ClampBin(ObjectSubclass<imp::ClampBin>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ClampBin {
    pub fn new(max_width: i32) -> Self {
        let obj: Self = glib::Object::new();
        obj.imp().max_width.set(max_width.max(1));
        obj
    }

    pub fn set_child(&self, child: Option<&impl IsA<gtk::Widget>>) {
        if let Some(prev) = self.imp().child.borrow_mut().take() {
            prev.unparent();
        }
        if let Some(w) = child {
            let widget: gtk::Widget = w.clone().upcast();
            widget.set_parent(self);
            *self.imp().child.borrow_mut() = Some(widget);
        }
        self.queue_resize();
    }
}
