//! Main-thread UI store bridging GTK4 widgets to `downloader_core::DownloaderService`.
//!
//! All domain operations delegate directly to `DownloaderService`; this store holds only UI
//! presentation state (`UiModel`) and notifies registered view callbacks on state transitions.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;
use std::sync::Arc;

use downloader_core::{
    AppSettings, AppUpdateState, BrowserKind, CookieConfig, CoreError, DownloadTarget,
    DownloaderEvent, DownloaderService, JobSnapshot, JobState, SidecarHealth, ThemePreference,
    VideoResolution, YouTubeMode,
};

use crate::state::app_update::state_info;
use crate::state::model::{
    detect_bundled_bin_dir, toggle_theme_preference, AdvancedCookieMode, QueueFilter, UiModel,
};

type StateListener = Box<dyn Fn(&UiModel) -> bool>;
type ToastHandler = Box<dyn Fn(&str)>;
type NotificationHandler = Box<dyn Fn(&JobSnapshot)>;
/// Quits the app after a successful self-update install, relaunching the given path afterwards.
type QuitForUpdateHandler = Box<dyn Fn(Option<String>)>;
type DismissOverlayHandler = Box<dyn Fn()>;

pub struct DownloaderStore {
    service: Arc<DownloaderService>,
    /// Shared so listeners can be handed the current model without copying it (see `notify_all`).
    model: RefCell<Rc<UiModel>>,
    listeners: RefCell<Vec<StateListener>>,
    toast_handler: RefCell<Option<ToastHandler>>,
    notification_handler: RefCell<Option<NotificationHandler>>,
    quit_for_update_handler: RefCell<Option<QuitForUpdateHandler>>,
    dismiss_overlay_handler: RefCell<Option<DismissOverlayHandler>>,
}

impl DownloaderStore {
    pub fn new(service: Arc<DownloaderService>) -> Rc<Self> {
        let mut settings = service.get_settings();

        // In local debug builds without bundled sidecars, permit system PATH binaries by default
        // per `docs/platforms/LINUX.md` §3 so developers can test immediately.
        if cfg!(debug_assertions)
            && !settings.allow_system_binaries
            && detect_bundled_bin_dir().is_none()
        {
            settings.allow_system_binaries = true;
            if let Ok(updated) = service.update_settings(settings.clone()) {
                settings = updated;
            }
        }

        let browsers = service.supported_browsers();
        let sidecar_status = service.get_sidecar_status();
        let jobs = service.list_jobs();
        let history = service.list_history(200).unwrap_or_default();

        let model = UiModel::new(settings, browsers, sidecar_status, jobs, history);

        Rc::new(Self {
            service,
            model: RefCell::new(Rc::new(model)),
            listeners: RefCell::new(Vec::new()),
            toast_handler: RefCell::new(None),
            notification_handler: RefCell::new(None),
            quit_for_update_handler: RefCell::new(None),
            dismiss_overlay_handler: RefCell::new(None),
        })
    }

    pub fn subscribe<F>(&self, callback: F)
    where
        F: Fn(&UiModel) + 'static,
    {
        self.subscribe_while(move |model| {
            callback(model);
            true
        });
    }

    /// Register a state listener that automatically unsubscribes once it returns `false`
    /// (used for transient dialogs such as `PreferencesDialog` so closed dialogs never leak).
    pub fn subscribe_while<F>(&self, callback: F)
    where
        F: Fn(&UiModel) -> bool + 'static,
    {
        let keep = {
            let model = self.model.borrow();
            callback(&model)
        };
        if keep {
            self.listeners.borrow_mut().push(Box::new(callback));
        }
    }

    pub fn set_toast_handler<F>(&self, handler: F)
    where
        F: Fn(&str) + 'static,
    {
        *self.toast_handler.borrow_mut() = Some(Box::new(handler));
    }

    pub fn set_notification_handler<F>(&self, handler: F)
    where
        F: Fn(&JobSnapshot) + 'static,
    {
        *self.notification_handler.borrow_mut() = Some(Box::new(handler));
    }

    pub fn set_quit_for_update_handler<F>(&self, handler: F)
    where
        F: Fn(Option<String>) + 'static,
    {
        *self.quit_for_update_handler.borrow_mut() = Some(Box::new(handler));
    }

    pub fn set_dismiss_overlay_handler<F>(&self, handler: F)
    where
        F: Fn() + 'static,
    {
        *self.dismiss_overlay_handler.borrow_mut() = Some(Box::new(handler));
    }

    pub fn snapshot(&self) -> UiModel {
        UiModel::clone(&self.model.borrow())
    }

    /// Mutable access to the model. Copies it only while a listener still holds the previous version.
    fn model_mut(&self) -> RefMut<'_, UiModel> {
        RefMut::map(self.model.borrow_mut(), Rc::make_mut)
    }

    /// Change the model, then show the change in every view.
    fn mutate(&self, change: impl FnOnce(&mut UiModel)) {
        change(&mut self.model_mut());
        self.notify_all();
    }

    pub fn emit_toast(&self, message: &str) {
        if let Some(handler) = self.toast_handler.borrow().as_ref() {
            handler(message);
        }
    }

    fn notify_all(&self) {
        // Runs for every core event. The model holds every job's log and the full history, so share it
        // rather than clone it.
        let snapshot = Rc::clone(&self.model.borrow());
        let mut current = std::mem::take(&mut *self.listeners.borrow_mut());
        current.retain(|cb| cb(&snapshot));
        let mut guard = self.listeners.borrow_mut();
        current.append(&mut *guard);
        *guard = current;
    }

    /// Handle an incoming push event from `DownloaderService` on GTK's main thread.
    pub fn handle_event(&self, event: DownloaderEvent) {
        let mut maybe_toast: Option<String> = None;
        let mut maybe_notify_job: Option<JobSnapshot> = None;

        match event {
            DownloaderEvent::JobUpdated { job } => {
                if matches!(job.state, JobState::Completed | JobState::Failed) {
                    maybe_notify_job = Some(job.clone());
                }
                self.model_mut().upsert_job(job);
            }
            DownloaderEvent::JobLogAppended { job_id, line } => {
                self.model_mut().append_log_line(&job_id, line);
            }
            DownloaderEvent::FileCommitted { .. } => {
                // Job snapshot updates arrive via `JobUpdated`; nothing extra required.
            }
            DownloaderEvent::QueueChanged { jobs } => {
                self.model_mut().replace_jobs(jobs);
            }
            DownloaderEvent::SidecarStatusChanged { status } => {
                let mut model = self.model_mut();
                if model.sidecar_status.health == SidecarHealth::Updating
                    && status.health != SidecarHealth::Updating
                    && !status.summary_message.trim().is_empty()
                {
                    maybe_toast = Some(status.summary_message.clone());
                }
                model.sidecar_status = status;
            }
            DownloaderEvent::SettingsChanged { settings } => {
                self.model_mut().apply_settings(settings);
            }
            DownloaderEvent::HistoryChanged => {
                if let Ok(entries) = self.service.list_history(200) {
                    self.model_mut().history = entries;
                }
            }
            DownloaderEvent::AppUpdateStateChanged { state } => {
                let mut model = self.model_mut();
                if !matches!(state, AppUpdateState::ReadyToInstall { .. }) {
                    model.update_inline_error = None;
                }
                model.app_update = state;
            }
        }

        self.notify_all();

        if let Some(msg) = maybe_toast {
            self.emit_toast(&msg);
        }
        if let Some(job) = maybe_notify_job {
            if let Some(handler) = self.notification_handler.borrow().as_ref() {
                handler(&job);
            }
        }
    }

    // -------------------------------------------------------------------------
    // Form state mutations
    // -------------------------------------------------------------------------

    pub fn set_target(&self, target: DownloadTarget) {
        if self.model.borrow().target != target {
            self.mutate(|model| model.set_target(target));
        }
    }

    pub fn set_url(&self, url: String) {
        let detected = self.service.detect_target(&url);
        let toast = {
            let mut model = self.model_mut();
            if model.url_input == url {
                return;
            }
            model.set_url_with_detected(url, detected)
        };
        self.notify_all();
        if let Some(msg) = toast {
            self.emit_toast(&msg);
        }
    }

    pub fn set_youtube_mode(&self, mode: YouTubeMode) {
        if self.model.borrow().youtube_mode != mode {
            self.mutate(|model| model.set_youtube_mode(mode));
        }
    }

    pub fn set_resolution(&self, resolution: VideoResolution) {
        if self.model.borrow().resolution != resolution {
            self.mutate(|model| model.set_resolution(resolution));
        }
    }

    pub fn set_firefox_cookies(&self, enabled: bool) {
        if self.model.borrow().firefox_cookies != enabled {
            self.mutate(|model| model.set_firefox_cookies(enabled));
        }
    }

    pub fn set_advanced_cookie_mode(&self, mode: AdvancedCookieMode) {
        if self.model.borrow().advanced_cookie_mode != mode {
            self.mutate(|model| model.set_advanced_cookie_mode(mode));
        }
    }

    pub fn set_other_browser(&self, browser: BrowserKind) {
        if self.model.borrow().selected_other_browser != Some(browser) {
            self.mutate(|model| model.set_other_browser(browser));
        }
    }

    pub fn set_cookie_file_path(&self, path: String) {
        self.mutate(|model| model.set_cookie_file_path(path));
    }

    pub fn clear_cookie_file(&self) {
        self.mutate(|model| model.clear_cookie_file());
    }

    pub fn set_output_dir_draft(&self, path: String) {
        let mut model = self.model_mut();
        model.output_dir = path;
        model.form_error = None;
    }

    pub fn set_activity_log_expanded(&self, expanded: bool) {
        if self.model.borrow().activity_log_expanded != expanded {
            self.mutate(|model| model.activity_log_expanded = expanded);
        }
    }

    pub fn set_queue_filter(&self, filter: QueueFilter) {
        if self.model.borrow().queue_filter != filter {
            self.mutate(|model| model.set_queue_filter(filter));
        }
    }

    pub fn set_downloads_sidebar_open(&self, open: bool) {
        if self.model.borrow().downloads_sidebar_open != open {
            self.mutate(|model| model.set_downloads_sidebar_open(open));
        }
    }

    pub fn toggle_downloads_sidebar(&self) {
        self.mutate(|model| model.toggle_downloads_sidebar());
    }

    /// Load a historical URL back into the Command Stage for editing or re-downloading.
    pub fn load_url_from_history(&self, target: DownloadTarget, url: String) {
        self.mutate(|model| model.load_url_from_history(target, url));
        if let Some(handler) = self.dismiss_overlay_handler.borrow().as_ref() {
            handler();
        }
        self.emit_toast("Loaded link into capture bar");
    }

    // -------------------------------------------------------------------------
    // Service commands (delegating 100% of domain logic to `downloader-core`)
    // -------------------------------------------------------------------------

    pub fn commit_output_dir(&self, path: String) {
        match self.service.set_output_dir(path) {
            Ok(resolved) => {
                self.mutate(|model| {
                    model.output_dir = resolved;
                    model.form_error = None;
                    model.settings_error = None;
                });
            }
            Err(err) => {
                self.mutate(|model| {
                    model.form_error = Some(err.to_string());
                    model.settings_error = Some(err.to_string());
                });
            }
        }
    }

    pub fn submit_download(&self) {
        let request = self.model.borrow().build_download_request();
        match self.service.enqueue_download(request) {
            Ok(snapshot) => {
                self.mutate(|model| {
                    model.url_input.clear();
                    model.form_error = None;
                    model.upsert_job(snapshot);
                });
            }
            Err(err) => {
                self.mutate(|model| model.form_error = Some(err.to_string()));
            }
        }
    }

    pub fn cancel_job(&self, job_id: &str) {
        if let Err(err) = self.service.cancel_job(job_id) {
            self.emit_toast(&err.to_string());
        }
    }

    pub fn cancel_active_download(&self) {
        let target_id = {
            let model = self.model.borrow();
            model
                .focal_job()
                .filter(|j| j.state.is_active() || j.state == JobState::Queued)
                .map(|j| j.id.clone())
        };
        if let Some(id) = target_id {
            self.cancel_job(&id);
        }
    }

    pub fn retry_job(&self, job_id: &str) {
        match self.service.retry_job(job_id) {
            Ok(snapshot) => {
                self.mutate(|model| model.upsert_job(snapshot));
            }
            Err(err) => {
                self.emit_toast(&err.to_string());
            }
        }
    }

    /// 1-click error recovery: enables `Firefox cookies` (resetting Advanced Cookies to `None`)
    /// and retries the failed job with `CookieConfig::FirefoxDefault`.
    pub fn switch_to_firefox_cookies_and_retry(&self, job_id: &str) {
        self.mutate(|model| model.set_firefox_cookies(true));
        match self
            .service
            .retry_job_with_cookies(job_id, CookieConfig::FirefoxDefault)
        {
            Ok(snapshot) => {
                self.mutate(|model| {
                    model.form_error = None;
                    model.upsert_job(snapshot);
                });
                self.emit_toast("Enabled Firefox cookies & retrying");
            }
            Err(err) => {
                self.mutate(|model| model.form_error = Some(err.to_string()));
                self.emit_toast(&err.to_string());
            }
        }
    }

    pub fn remove_item(&self, id: &str, is_live_job: bool) {
        let res = if is_live_job {
            self.service.remove_job(id)
        } else {
            self.service.delete_history_entry(id)
        };
        if let Err(err) = res {
            self.emit_toast(&err.to_string());
        }
    }

    pub fn clear_finished_jobs_only(&self) {
        self.service.clear_finished_jobs();
    }

    /// Everything the History tab lists: this session's finished jobs and the saved history.
    pub fn clear_done(&self) {
        self.service.clear_finished_jobs();
        if let Err(err) = self.service.clear_history() {
            self.emit_toast(&err.to_string());
        }
    }

    /// Header button: flip the visible appearance in one click (see `toggle_theme_preference`).
    pub fn toggle_theme(&self, effective_is_dark: bool) {
        self.set_theme(toggle_theme_preference(effective_is_dark));
    }

    pub fn set_theme(&self, theme: ThemePreference) {
        let mut settings = self.service.get_settings();
        if settings.theme == theme {
            return;
        }
        settings.theme = theme;
        self.update_settings(settings);
    }

    pub fn update_settings(&self, updated: AppSettings) {
        match self.service.update_settings(updated) {
            Ok(persisted) => {
                self.mutate(|model| {
                    model.apply_settings(persisted);
                    model.settings_error = None;
                });
            }
            Err(err) => {
                // Also puts the control that was changed back to the saved value.
                self.mutate(|model| model.settings_error = Some(err.to_string()));
                self.emit_toast(&err.to_string());
            }
        }
    }

    pub fn clear_settings_error(&self) {
        self.model_mut().settings_error = None;
    }

    pub fn trigger_yt_dlp_update(&self) {
        if let Err(err) = self.service.trigger_yt_dlp_update() {
            self.emit_toast(&err.to_string());
        }
    }

    pub fn refresh_sidecars(&self) {
        self.service.refresh_sidecars();
    }

    // -------------------------------------------------------------------------
    // App self-update (docs/specs/APP_UPDATES.md)
    // -------------------------------------------------------------------------

    /// Launch + periodic automatic checks; idempotent in the core.
    pub fn start_app_update_checks(&self) {
        self.service.start_automatic_app_update_checks();
    }

    pub fn check_for_app_update(&self) {
        self.model_mut().update_dismissed_version = None;
        self.service.check_for_app_update(true);
    }

    pub fn download_app_update(&self) {
        if let Err(err) = self.service.download_app_update() {
            self.emit_toast(&err.to_string());
        }
    }

    pub fn skip_app_update_version(&self) {
        let version = state_info(&self.model.borrow().app_update).map(|i| i.latest_version.clone());
        if let Some(version) = version {
            if let Err(err) = self.service.skip_app_update_version(version) {
                self.emit_toast(&err.to_string());
            }
        }
    }

    pub fn dismiss_update_banner(&self) {
        self.mutate(|model| {
            model.update_dismissed_version =
                state_info(&model.app_update).map(|i| i.latest_version.clone());
        });
    }

    pub fn update_release_url(&self) -> Option<String> {
        state_info(&self.model.borrow().app_update).map(|i| i.release_url.clone())
    }

    /// Install the verified update off the main thread; on success quit (and relaunch).
    pub fn install_app_update(self: &Rc<Self>) {
        let service = Arc::clone(&self.service);
        let store = Rc::clone(self);
        gtk::glib::spawn_future_local(async move {
            let result = gtk::gio::spawn_blocking(move || service.install_app_update()).await;
            match result {
                Ok(Ok(outcome)) => {
                    if let Some(handler) = store.quit_for_update_handler.borrow().as_ref() {
                        handler(outcome.relaunch_path);
                    }
                }
                Ok(Err(CoreError::AppUpdateBlocked(message))) => {
                    store.mutate(|model| model.update_inline_error = Some(message));
                }
                Ok(Err(_)) => {
                    // The core already pushed `AppUpdateState::Failed` with the message.
                }
                Err(_) => store.emit_toast("Update install crashed unexpectedly."),
            }
        });
    }

    pub fn shutdown(&self) {
        self.service.shutdown();
    }
}
