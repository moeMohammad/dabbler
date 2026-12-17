//! Native Linux pure-GTK4 DE-adaptive desktop frontend for Dabbler.
//!
//! Pure-Rust UI presentation, DE detection, and state logic lives in [`state`] so it can be
//! unit-tested on any platform without GTK headers, while the GTK4 UI layers (`app`, `ui`,
//! `platform`, `state::bridge`, `state::store`) compile behind the default `gui` feature.

pub mod state;

#[cfg(feature = "gui")]
pub mod app;
#[cfg(feature = "gui")]
pub mod platform;
#[cfg(feature = "gui")]
pub mod ui;

/// Register the compiled GResource bundle (Blueprint `.ui`, `style.css`, and SVG icons).
#[cfg(feature = "gui")]
pub fn register_resources() {
    use std::sync::Once;
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        let resource_bytes = gtk::glib::Bytes::from_static(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/resources.gresource"
        )));
        let resource = gtk::gio::Resource::from_data(&resource_bytes)
            .expect("Failed to load compiled GResource");
        gtk::gio::resources_register(&resource);
    });
}
