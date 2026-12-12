//! Thread-safe bridge forwarding `downloader-core` push events onto GTK's main loop.

use std::sync::Arc;

use downloader_core::{DownloaderEvent, EventListener};
use gtk::glib;

/// `EventListener` implementation that pushes events from `downloader-core`'s Tokio runtime
/// into an `async_channel` without blocking worker threads.
pub struct ChannelEventListener {
    tx: async_channel::Sender<DownloaderEvent>,
}

impl ChannelEventListener {
    pub fn pair() -> (Arc<Self>, async_channel::Receiver<DownloaderEvent>) {
        let (tx, rx) = async_channel::unbounded();
        (Arc::new(Self { tx }), rx)
    }
}

impl EventListener for ChannelEventListener {
    fn on_event(&self, event: DownloaderEvent) {
        let _ = self.tx.send_blocking(event);
    }
}

/// Attach a `glib::MainContext` local task that drains `DownloaderEvent`s on GTK's main thread.
pub fn spawn_event_loop<F>(rx: async_channel::Receiver<DownloaderEvent>, on_event: F)
where
    F: Fn(DownloaderEvent) + 'static,
{
    glib::MainContext::default().spawn_local(async move {
        while let Ok(event) = rx.recv().await {
            on_event(event);
        }
    });
}
