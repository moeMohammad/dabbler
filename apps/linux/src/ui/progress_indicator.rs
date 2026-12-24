//! Progress bar driver shared by the transfer area and the Downloads rows: exact fractions when
//! progress is measurable, a pulse when it is not, and a static bar under Reduced Motion.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, ProgressBar};

use crate::platform::desktop::AppearanceMonitor;

const PULSE_INTERVAL: Duration = Duration::from_millis(120);
/// Resting fill shown instead of the pulse when motion is reduced.
const STATIC_INDETERMINATE_FRACTION: f64 = 0.25;

pub struct ProgressIndicator {
    bar: ProgressBar,
    appearance: Rc<AppearanceMonitor>,
    pulse_source: Rc<RefCell<Option<glib::SourceId>>>,
}

impl ProgressIndicator {
    pub fn new(bar: ProgressBar, appearance: Rc<AppearanceMonitor>) -> Self {
        Self {
            bar,
            appearance,
            pulse_source: Rc::default(),
        }
    }

    pub fn bar(&self) -> &ProgressBar {
        &self.bar
    }

    /// Show `fraction` (`0.0..=1.0`), or indeterminate progress when it is `None`.
    pub fn set(&self, fraction: Option<f64>) {
        if fraction.is_none() && !self.appearance.state().reduced_motion {
            self.start_pulse();
            return;
        }
        self.stop_pulse();
        self.bar
            .set_fraction(fraction.unwrap_or(STATIC_INDETERMINATE_FRACTION));
    }

    fn start_pulse(&self) {
        if self.pulse_source.borrow().is_some() {
            return;
        }
        self.bar.pulse();
        let bar = self.bar.downgrade();
        let appearance = Rc::clone(&self.appearance);
        let slot = Rc::clone(&self.pulse_source);
        let source = glib::timeout_add_local(PULSE_INTERVAL, move || {
            let Some(bar) = bar.upgrade() else {
                slot.take();
                return glib::ControlFlow::Break;
            };
            // Reduced Motion can be switched on while a download is running.
            if appearance.state().reduced_motion {
                bar.set_fraction(STATIC_INDETERMINATE_FRACTION);
                slot.take();
                return glib::ControlFlow::Break;
            }
            bar.pulse();
            glib::ControlFlow::Continue
        });
        self.pulse_source.replace(Some(source));
    }

    fn stop_pulse(&self) {
        if let Some(source) = self.pulse_source.take() {
            source.remove();
        }
    }
}

impl Drop for ProgressIndicator {
    fn drop(&mut self) {
        self.stop_pulse();
    }
}
