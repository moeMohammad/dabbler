//! Live pure-GTK4 UI layout, hit-testing, resize, and interaction stress tests.
//!
//! Run locally with `cargo test -p universal-downloader-linux --test ui_stress` (or under
//! `xvfb-run -a` on headless CI). Exercises real GTK4 allocations and `Widget::pick()` hit tests
//! across window sizes, breakpoint crossings, inline/overlay sidebar modes, long/spaceless text,
//! error banners, disclosures, update banners, themes, DE profiles, and the Preferences window.

#![cfg(feature = "gui")]

use std::rc::Rc;

use downloader_core::{
    AppUpdateInfo, AppUpdateState, DownloadTarget, DownloaderEvent, DownloaderService, JobSnapshot,
    JobState, SidecarHealth, SidecarStatus, ThemePreference, ToolVersionInfo, VideoResolution,
    YouTubeMode,
};
use gtk::prelude::*;
use gtk::{gdk, gio, glib, Application, CssProvider, IconTheme, PickFlags, Widget};
use universal_downloader_linux::platform::desktop::AppearanceMonitor;
use universal_downloader_linux::register_resources;
use universal_downloader_linux::state::desktop::{
    DesktopEnvironment, SIDEBAR_INLINE_BREAKPOINT_PX,
};
use universal_downloader_linux::state::model::{AdvancedCookieMode, QueueFilter, RESOURCE_PREFIX};
use universal_downloader_linux::state::store::DownloaderStore;
use universal_downloader_linux::ui::preferences_dialog::present_preferences_dialog;
use universal_downloader_linux::ui::window::MainWindowController;

const EPS: f32 = 2.0;

#[test]
fn gtk4_ui_layout_and_hit_test_stress_suite() {
    gtk::init().expect("failed to initialize GTK4 (run under xvfb-run on headless CI)");
    register_resources();
    if let Some(display) = gdk::Display::default() {
        let provider = CssProvider::new();
        provider.load_from_resource(&format!("{RESOURCE_PREFIX}/style.css"));
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        IconTheme::for_display(&display)
            .add_resource_path(&format!("{RESOURCE_PREFIX}/icons/hicolor"));
    }

    let tmp_root = std::env::temp_dir().join(format!("dabbler-ui-stress-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_root);
    let cfg_dir = tmp_root.join("config");
    let data_dir = tmp_root.join("data");
    let cache_dir = tmp_root.join("cache");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&cache_dir).unwrap();

    // SAFETY: single-threaded GTK test binary with no concurrent env readers.
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", &cfg_dir);
        std::env::set_var("XDG_DATA_HOME", &data_dir);
        std::env::set_var("XDG_CACHE_HOME", &cache_dir);
    }

    let app = Application::builder()
        .application_id("io.github.moemohammad.Dabbler.UiStressTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(gio::Cancellable::NONE)
        .expect("failed to register test gtk::Application");

    let mut violations = Vec::new();

    audit_sidebar_overlay_and_inline_matrix(&app, &mut violations);
    audit_worst_case_density_and_spaceless_text(&app, &mut violations);
    audit_rapid_sidebar_toggles_and_dismiss(&app, &mut violations);
    audit_breakpoint_resize_transitions(&app, &mut violations);
    audit_all_desktop_environments_and_themes(&app, &mut violations);
    audit_preferences_window_stress(&app, &mut violations);

    let _ = std::fs::remove_dir_all(&tmp_root);

    assert!(
        violations.is_empty(),
        "UI stress test found {} violation(s):\n  - {}",
        violations.len(),
        violations.join("\n  - ")
    );
}

fn audit_sidebar_overlay_and_inline_matrix(app: &Application, violations: &mut Vec<String>) {
    // Test across critical widths: min (540), default (720), user screenshot width (768),
    // right below breakpoint (819), right at breakpoint (820), wide (1080), ultrawide (1440).
    let cases = [
        ("min_540_closed", 540, 560, false),
        ("min_540_overlay", 540, 560, true),
        ("default_720_closed", 720, 600, false),
        ("default_720_overlay", 720, 600, true),
        ("medium_768_overlay", 768, 640, true),
        ("below_bp_819_overlay", 819, 600, true),
        ("at_bp_820_inline", 820, 600, true),
        ("at_bp_820_closed", 820, 600, false),
        ("wide_1080_inline", 1080, 700, true),
        ("wide_1080_closed", 1080, 700, false),
        ("ultrawide_1440_inline", 1440, 600, true),
    ];

    for (name, req_w, req_h, sidebar_open) in cases {
        let (controller, store, _appearance) = new_window(app, Some("kde"));
        let window = controller.window();

        // Populate realistic active + failed + completed jobs so sidebar rows and status card render.
        populate_rich_state(&store);
        window.set_default_size(req_w, req_h);
        window.present();
        settle_window(window);

        store.set_downloads_sidebar_open(sidebar_open);
        settle_sidebar(window, sidebar_open);

        let actual_w = window.width();
        let actual_h = window.height();
        if actual_w > req_w + 4 {
            violations.push(format!(
                "[{name}] Window widened beyond requested {req_w}px to {actual_w}px (minimum width overflow)"
            ));
        }
        if actual_h <= 0 || actual_w <= 0 {
            violations.push(format!(
                "[{name}] Invalid window size {actual_w}x{actual_h}"
            ));
            window.destroy();
            store.shutdown();
            continue;
        }

        let expect_overlay = actual_w < SIDEBAR_INLINE_BREAKPOINT_PX;
        audit_main_window_invariants(name, window, sidebar_open, expect_overlay, violations);

        window.destroy();
        drain_events();
        store.shutdown();
    }
}

fn audit_worst_case_density_and_spaceless_text(app: &Application, violations: &mut Vec<String>) {
    // Stress test worst-case horizontal/vertical density:
    // - Long spaceless URL, long spaceless output dir, long spaceless form error & status error
    // - Update banner in Available state (Update + Release notes + Skip + Close)
    // - Advanced cookies expanded with Other Browser & long cookies.txt path
    // - Activity log expanded with long spaceless lines
    // - Tested at tightest inline width (820x560) and minimum width (540x560)
    for (name, req_w, req_h, sidebar_open) in [
        ("dense_min_540x560_closed", 540, 560, false),
        ("dense_min_540x560_overlay", 540, 560, true),
        ("dense_bp_820x560_inline", 820, 560, true),
        ("dense_wide_1080x650_inline", 1080, 650, true),
    ] {
        let (controller, store, _appearance) = new_window(app, Some("kde"));
        let window = controller.window();

        populate_worst_case_state(&store);
        let root = window.upcast_ref::<Widget>();
        let adv_exp: gtk::Expander = find(root, "advanced_cookies_expander").unwrap();
        adv_exp.set_expanded(true);
        store.set_activity_log_expanded(true);

        window.set_default_size(req_w, req_h);
        window.present();
        settle_window(window);

        store.set_downloads_sidebar_open(sidebar_open);
        settle_sidebar(window, sidebar_open);

        let actual_w = window.width();
        if actual_w > req_w + 4 {
            violations.push(format!(
                "[{name}] Worst-case content forced window wider than {req_w}px -> {actual_w}px"
            ));
        }

        // Verify left_stage minimum width fits inside left_pane_scroll (critical at 820px inline = 500px).
        let left_stage: gtk::Box = find(root, "left_stage").unwrap();
        let (stage_min_w, _, _, _) = left_stage.measure(gtk::Orientation::Horizontal, -1);
        let max_allowed_stage_min = if actual_w >= SIDEBAR_INLINE_BREAKPOINT_PX && sidebar_open {
            actual_w - 320
        } else {
            actual_w
        };
        if stage_min_w > max_allowed_stage_min {
            violations.push(format!(
                "[{name}] left_stage min width ({stage_min_w}px) exceeds available left pane ({max_allowed_stage_min}px)"
            ));
        }

        // Verify queue_rail minimum width never exceeds 320px even with 200-char spaceless titles.
        let queue_rail: gtk::Box = find(root, "queue_rail").unwrap();
        let (rail_min_w, _, _, _) = queue_rail.measure(gtk::Orientation::Horizontal, -1);
        if rail_min_w > 322 {
            violations.push(format!(
                "[{name}] queue_rail min width ({rail_min_w}px) exceeds 320px budget"
            ));
        }

        // Verify Activity Log Copy button does not overlap log_scroll or title label.
        let copy_btn: gtk::Button = find(root, "copy_log_btn").unwrap();
        let log_scroll: gtk::ScrolledWindow = find(root, "log_scroll").unwrap();
        let log_title: gtk::Label = find(root, "activity_log_title_label").unwrap();
        if let (Some(cb), Some(ls)) = (
            copy_btn.compute_bounds(root),
            log_scroll.compute_bounds(root),
        ) {
            if rects_overlap(&cb, &ls) {
                violations.push(format!(
                    "[{name}] copy_log_btn {:?} overlaps log_scroll {:?}",
                    fmt_rect(&cb),
                    fmt_rect(&ls)
                ));
            }
        }
        if let (Some(cb), Some(lt)) = (
            copy_btn.compute_bounds(root),
            log_title.compute_bounds(root),
        ) {
            if rects_overlap(&cb, &lt) {
                violations.push(format!(
                    "[{name}] copy_log_btn {:?} overlaps activity_log_title_label {:?}",
                    fmt_rect(&cb),
                    fmt_rect(&lt)
                ));
            }
        }

        let expect_overlay = actual_w < SIDEBAR_INLINE_BREAKPOINT_PX;
        audit_main_window_invariants(name, window, sidebar_open, expect_overlay, violations);

        window.destroy();
        drain_events();
        store.shutdown();
    }
}

fn audit_rapid_sidebar_toggles_and_dismiss(app: &Application, violations: &mut Vec<String>) {
    let (controller, store, _appearance) = new_window(app, Some("kde"));
    let window = controller.window();
    populate_rich_state(&store);

    // Enable animations so we stress real 150ms transition races!
    let settings = gtk::Settings::default().unwrap();
    let prev_anim = settings.is_gtk_enable_animations();
    settings.set_gtk_enable_animations(true);

    window.set_default_size(720, 600);
    window.present();
    settle_window(window);

    let root = window.upcast_ref::<Widget>();
    let overlay_layer: gtk::Box = find(root, "overlay_drawer_layer").unwrap();
    let download_btn: gtk::Button = find(root, "download_btn").unwrap();
    let url_entry: gtk::Entry = find(root, "url_entry").unwrap();

    // 1. Rapid toggle burst (open -> close -> open -> close) without waiting for animations.
    for _ in 0..5 {
        store.set_downloads_sidebar_open(true);
        glib::MainContext::default().iteration(false);
        store.set_downloads_sidebar_open(false);
        glib::MainContext::default().iteration(false);
    }

    // Immediately after closing (even BEFORE 150ms animation completes), form controls must be clickable!
    assert_widget_pickable(
        "rapid_toggle_immediate_close",
        root,
        download_btn.upcast_ref(),
        "download_btn",
        violations,
    );
    assert_widget_pickable(
        "rapid_toggle_immediate_close",
        root,
        url_entry.upcast_ref(),
        "url_entry",
        violations,
    );

    // Wait for slide-out to finish; overlay_layer must end hidden.
    wait_until_or_record(
        "rapid_toggle_settled_hidden",
        || !overlay_layer.get_visible(),
        violations,
    );

    // 2. Open overlay, wait for full reveal, then close via store & verify immediate clickability.
    store.set_downloads_sidebar_open(true);
    settle_sidebar(window, true);
    audit_main_window_invariants("after_open_720", window, true, true, violations);

    // Simulate clicking "load into capture bar" on a history entry while overlay is open:
    // overlay should dismiss so the user can actually see and click Download!
    store.load_url_from_history(
        DownloadTarget::YouTube,
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
    );
    drain_events();
    if store.snapshot().downloads_sidebar_open {
        violations.push(
            "[overlay_load_history] Loading a history URL into capture bar left the narrow overlay sidebar open covering the form".to_string(),
        );
    }
    assert_widget_pickable(
        "overlay_after_load_history",
        root,
        download_btn.upcast_ref(),
        "download_btn",
        violations,
    );

    // 3. Re-open overlay, invoke win.focus-url (Ctrl+L): overlay should dismiss so user can type!
    store.set_downloads_sidebar_open(true);
    settle_sidebar(window, true);
    gtk::prelude::WidgetExt::activate_action(window, "win.focus-url", None).unwrap();
    drain_events();
    if store.snapshot().downloads_sidebar_open {
        violations.push(
            "[overlay_focus_url] Ctrl+L (focus-url) left the narrow overlay sidebar open covering the URL bar".to_string(),
        );
    }
    assert_widget_pickable(
        "overlay_after_focus_url",
        root,
        url_entry.upcast_ref(),
        "url_entry",
        violations,
    );

    // 4. Toast active over the bottom of the window must NEVER intercept clicks.
    store.emit_toast("Stress test toast notification message");
    drain_events();
    assert_widget_pickable(
        "toast_visible_download_btn",
        root,
        download_btn.upcast_ref(),
        "download_btn",
        violations,
    );

    settings.set_gtk_enable_animations(prev_anim);
    window.destroy();
    drain_events();
    store.shutdown();
}

fn audit_breakpoint_resize_transitions(app: &Application, violations: &mut Vec<String>) {
    // Exercise opening the sidebar in overlay mode, resizing to inline mode, back to overlay,
    // and back to inline, checking layout & hit-test invariants at every step.
    let (controller, store, _appearance) = new_window(app, Some("kde"));
    let window = controller.window();
    populate_rich_state(&store);

    window.set_default_size(720, 600);
    window.present();
    settle_window(window);

    // Open overlay at 720 -> close -> verify clean hit-testing.
    store.set_downloads_sidebar_open(true);
    settle_sidebar(window, true);
    audit_main_window_invariants("resize_step1_720_overlay", window, true, true, violations);

    // Resize above 820 -> sidebar transitions cleanly to inline (320px fixed).
    window.set_default_size(960, 600);
    settle_window(window);
    if window.width() >= SIDEBAR_INLINE_BREAKPOINT_PX {
        store.set_downloads_sidebar_open(true);
        settle_sidebar(window, true);
        audit_main_window_invariants("resize_step2_960_inline", window, true, false, violations);

        // Close inline -> left pane must reclaim 100% of window width.
        store.set_downloads_sidebar_open(false);
        settle_sidebar(window, false);
        audit_main_window_invariants("resize_step3_960_closed", window, false, false, violations);
    }

    window.destroy();
    drain_events();
    store.shutdown();
}

fn audit_all_desktop_environments_and_themes(app: &Application, violations: &mut Vec<String>) {
    for (de_env, theme) in [
        ("gnome", ThemePreference::Light),
        ("gnome", ThemePreference::Dark),
        ("kde", ThemePreference::Light),
        ("kde", ThemePreference::Dark),
        ("tiling", ThemePreference::Dark),
        ("xfce", ThemePreference::Light),
        ("other", ThemePreference::Dark),
    ] {
        let label = format!("de_{de_env}_{theme:?}");
        let (controller, store, _appearance) = new_window(app, Some(de_env));
        let window = controller.window();
        store.set_theme(theme);
        populate_rich_state(&store);

        // Make tool status visible too so header bar has all 4 trailing items at min width 540!
        store.handle_event(DownloaderEvent::SidecarStatusChanged {
            status: SidecarStatus {
                health: SidecarHealth::Degraded,
                summary_message: "ffmpeg missing".to_string(),
                yt_dlp: tool_info("yt-dlp", true, "/usr/bin/yt-dlp"),
                ffmpeg: tool_info("ffmpeg", false, ""),
                deno: tool_info("deno", true, "/usr/bin/deno"),
            },
        });

        window.set_default_size(540, 560);
        window.present();
        settle_window(window);

        let root = window.upcast_ref::<Widget>();
        let header: gtk::HeaderBar = find(root, "header_bar").unwrap();
        let expected_de = DesktopEnvironment::detect_from_env();
        let _ = expected_de;
        if let Some(hb) = header.compute_bounds(root) {
            if hb.width() > window.width() as f32 + EPS {
                violations.push(format!(
                    "[{label}] header_bar width {} exceeds window width {}",
                    hb.width(),
                    window.width()
                ));
            }
        }

        // Verify all visible header controls are clickable and non-overlapping.
        let header_controls = [
            "tool_status_button",
            "theme_button",
            "preferences_button",
            "sidebar_toggle_button",
        ];
        let mut rects = Vec::new();
        for id in header_controls {
            if let Some(w) = find::<Widget>(root, id) {
                if w.is_mapped() && w.get_visible() {
                    assert_widget_pickable(&label, root, &w, id, violations);
                    if let Some(b) = w.compute_bounds(root) {
                        rects.push((id, b));
                    }
                }
            }
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if rects_overlap(&rects[i].1, &rects[j].1) {
                    violations.push(format!(
                        "[{label}] Header buttons `{}` and `{}` overlap: {} vs {}",
                        rects[i].0,
                        rects[j].0,
                        fmt_rect(&rects[i].1),
                        fmt_rect(&rects[j].1)
                    ));
                }
            }
        }

        window.destroy();
        drain_events();
        store.shutdown();
    }
}

fn audit_preferences_window_stress(app: &Application, violations: &mut Vec<String>) {
    let (controller, store, appearance) = new_window(app, Some("kde"));
    let window = controller.window();
    window.set_default_size(720, 600);
    window.present();
    settle_window(window);

    // Populate long paths, updating spinner, and long error message.
    store.handle_event(DownloaderEvent::SidecarStatusChanged {
        status: SidecarStatus {
            health: SidecarHealth::Updating,
            summary_message: "Updating yt-dlp from https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.26/yt-dlp_linux".to_string(),
            yt_dlp: tool_info(
                "yt-dlp",
                true,
                "/home/mohammad/.local/share/dabbler/sidecars/extremely_long_nested_directory_name_without_spaces/yt-dlp",
            ),
            ffmpeg: tool_info("ffmpeg", true, "/usr/bin/ffmpeg"),
            deno: tool_info("deno", true, "/usr/bin/deno"),
        },
    });
    store.handle_event(DownloaderEvent::AppUpdateStateChanged {
        state: AppUpdateState::Failed {
            info: Some(AppUpdateInfo {
                current_version: "0.2.2".to_string(),
                latest_version: "0.3.0".to_string(),
                release_url: "https://github.com/moemohammad/dabbler/releases/tag/v0.3.0".to_string(),
                release_notes: "Fixes and polish".to_string(),
                published_at: None,
                asset_size: Some(42_000_000),
                can_auto_install: true,
            }),
            message: "DownloadFailedFromhttps://github.com/moemohammad/dabbler/releases/download/v0.3.0/Dabbler-0.3.0-x86_64.AppImage:ConnectionResetByPeer".to_string(),
        },
    });

    for (tab_name, start_on_tools, health, req_w, req_h) in [
        (
            "prefs_general_min_480x420",
            false,
            SidecarHealth::Ready,
            480,
            420,
        ),
        (
            "prefs_tools_ready_min_480x420",
            true,
            SidecarHealth::Ready,
            480,
            420,
        ),
        (
            "prefs_tools_updating_min_480x420",
            true,
            SidecarHealth::Updating,
            480,
            420,
        ),
        (
            "prefs_tools_ready_default_600x540",
            true,
            SidecarHealth::Ready,
            600,
            540,
        ),
    ] {
        store.handle_event(DownloaderEvent::SidecarStatusChanged {
            status: SidecarStatus {
                health,
                summary_message: "Updating yt-dlp from https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.26/yt-dlp_linux".to_string(),
                yt_dlp: tool_info(
                    "yt-dlp",
                    true,
                    "/home/mohammad/.local/share/dabbler/sidecars/extremely_long_nested_directory_name_without_spaces/yt-dlp",
                ),
                ffmpeg: tool_info("ffmpeg", true, "/usr/bin/ffmpeg"),
                deno: tool_info("deno", true, "/usr/bin/deno"),
            },
        });
        present_preferences_dialog(window, Rc::clone(&store), &appearance, start_on_tools);
        let dialog = gtk::Window::list_toplevels()
            .into_iter()
            .find(|w| w.buildable_id().as_deref() == Some("preferences_dialog"))
            .and_downcast::<gtk::Window>()
            .expect("Preferences dialog did not open");
        dialog.set_default_size(req_w, req_h);
        settle_window(&dialog);

        let actual_w = dialog.width();
        if actual_w > req_w + 4 {
            violations.push(format!(
                "[{tab_name}] Preferences dialog widened from {req_w}px to {actual_w}px (content overflow)"
            ));
        }

        let droot = dialog.upcast_ref::<Widget>();
        let controls: &[&str] = if start_on_tools {
            &[
                "pref_tab_general",
                "pref_tab_tools",
                "pref_check_app_update_btn",
                "pref_auto_check_app_updates_row",
                "pref_refresh_tools_btn",
                "pref_update_ytdlp_btn",
            ]
        } else {
            &[
                "pref_tab_general",
                "pref_tab_tools",
                "pref_browse_folder_btn",
                "pref_theme_row",
                "pref_yt_mode_row",
                "pref_yt_resolution_row",
                "pref_firefox_cookies_row",
            ]
        };

        for id in controls {
            if let Some(w) = find::<Widget>(droot, id) {
                if w.is_mapped() && w.get_visible() {
                    if let Some(b) = w.compute_bounds(droot) {
                        if b.x() < -EPS || b.x() + b.width() > actual_w as f32 + EPS {
                            violations.push(format!(
                                "[{tab_name}] Control `{id}` clipped horizontally: {} in {actual_w}px",
                                fmt_rect(&b)
                            ));
                        }
                        // Only hit-test sensitive controls currently inside the visible vertical viewport.
                        if w.is_sensitive()
                            && b.y() >= 0.0
                            && b.y() + b.height() <= dialog.height() as f32
                        {
                            assert_widget_pickable(tab_name, droot, &w, id, violations);
                        }
                    }
                }
            }
        }

        // On Tools tab, verify the Status summary subtitle isn't crushed to an unreadable narrow column.
        if start_on_tools {
            if let Some(sub) = find::<gtk::Label>(droot, "pref_tools_summary_subtitle") {
                if let Some(b) = sub.compute_bounds(droot) {
                    if b.width() < 110.0 {
                        violations.push(format!(
                            "[{tab_name}] pref_tools_summary_subtitle crushed to {:.1}px width (< 110px)",
                            b.width()
                        ));
                    }
                }
            }
        }

        dialog.close();
        drain_events();
    }

    window.destroy();
    drain_events();
    store.shutdown();
}

fn audit_main_window_invariants(
    scenario: &str,
    window: &gtk::ApplicationWindow,
    sidebar_open: bool,
    expect_overlay: bool,
    violations: &mut Vec<String>,
) {
    let root = window.upcast_ref::<Widget>();
    let win_w = window.width() as f32;
    let win_h = window.height() as f32;

    let split_overlay: gtk::Overlay = find(root, "split_overlay").unwrap();
    let left_pane: gtk::ScrolledWindow = find(root, "left_pane_scroll").unwrap();
    let inline_rev: gtk::Revealer = find(root, "inline_sidebar_revealer").unwrap();
    let overlay_layer: gtk::Box = find(root, "overlay_drawer_layer").unwrap();
    let overlay_backdrop: gtk::Box = find(root, "overlay_backdrop").unwrap();
    let overlay_rev: gtk::Revealer = find(root, "overlay_sidebar_revealer").unwrap();
    let queue_rail: gtk::Box = find(root, "queue_rail").unwrap();

    let split_bounds = split_overlay.compute_bounds(root).unwrap();
    let left_bounds = left_pane.compute_bounds(root).unwrap();

    // Header buttons must ALWAYS be clickable and within bounds.
    for id in [
        "theme_button",
        "preferences_button",
        "sidebar_toggle_button",
    ] {
        let w: Widget = find(root, id).unwrap();
        assert_within_rect(scenario, root, &w, id, 0.0, win_w, violations);
        assert_widget_pickable(scenario, root, &w, id, violations);
    }

    if !sidebar_open {
        // Closed sidebar invariants.
        if overlay_layer.get_visible() {
            violations.push(format!(
                "[{scenario}] overlay_drawer_layer is STILL visible while sidebar is closed"
            ));
        }
        if inline_rev.is_child_revealed() || inline_rev.reveals_child() {
            violations.push(format!(
                "[{scenario}] inline_sidebar_revealer is still revealed while sidebar is closed"
            ));
        }
        if (left_bounds.width() - split_bounds.width()).abs() > EPS {
            violations.push(format!(
                "[{scenario}] left_pane_scroll width {:.1} != split_overlay width {:.1} when sidebar closed",
                left_bounds.width(),
                split_bounds.width()
            ));
        }
        audit_capture_controls(scenario, root, &left_bounds, true, violations);
    } else if expect_overlay {
        // Narrow-window overlay sidebar invariants (the exact mode that caused the user's bug!).
        if !overlay_layer.get_visible() {
            violations.push(format!(
                "[{scenario}] overlay_drawer_layer not visible when overlay sidebar is open"
            ));
            return;
        }
        if overlay_rev.child().is_none() {
            violations.push(format!(
                "[{scenario}] queue_rail not mounted inside overlay_sidebar_revealer in overlay mode"
            ));
            return;
        }
        if inline_rev.is_child_revealed() {
            violations.push(format!(
                "[{scenario}] inline_sidebar_revealer revealed in overlay mode (< 820px)"
            ));
        }

        let rail_bounds = queue_rail.compute_bounds(root).unwrap();
        let backdrop_bounds = overlay_backdrop.compute_bounds(root).unwrap();

        // Sidebar must be ~320px wide and flush with the right edge.
        if (rail_bounds.width() - 320.0).abs() > 4.0 {
            violations.push(format!(
                "[{scenario}] Overlay queue_rail width is {:.1}px (expected 320px)",
                rail_bounds.width()
            ));
        }
        let rail_right = rail_bounds.x() + rail_bounds.width();
        let split_right = split_bounds.x() + split_bounds.width();
        if (rail_right - split_right).abs() > EPS {
            violations.push(format!(
                "[{scenario}] Overlay queue_rail right edge ({rail_right:.1}) not flush with window right ({split_right:.1})"
            ));
        }

        // CRITICAL INVARIANT: overlay_backdrop must span 100% of [split_left .. rail_left] with ZERO gap!
        let expected_backdrop_w = rail_bounds.x() - split_bounds.x();
        if (backdrop_bounds.x() - split_bounds.x()).abs() > EPS
            || (backdrop_bounds.width() - expected_backdrop_w).abs() > EPS
        {
            violations.push(format!(
                "[{scenario}] Overlay backdrop gap/misalignment! backdrop={} expected x={:.1} w={:.1} (rail starts at {:.1})",
                fmt_rect(&backdrop_bounds),
                split_bounds.x(),
                expected_backdrop_w,
                rail_bounds.x()
            ));
        }
        if expected_backdrop_w < 100.0 {
            violations.push(format!(
                "[{scenario}] Overlay dismiss backdrop too narrow: {expected_backdrop_w:.1}px"
            ));
        }

        // Hit-test sweep across the ENTIRE region to the left of queue_rail: EVERY point must hit overlay_backdrop!
        for x_frac in [0.05_f32, 0.25, 0.50, 0.75, 0.95] {
            for y_frac in [0.15_f32, 0.50, 0.85] {
                let px = split_bounds.x() + expected_backdrop_w * x_frac;
                let py = split_bounds.y() + split_bounds.height() * y_frac;
                if px > split_bounds.x() + 1.0 && px < rail_bounds.x() - 1.0 && py < win_h - 1.0 {
                    let picked = root.pick(f64::from(px), f64::from(py), PickFlags::DEFAULT);
                    let hits_backdrop = picked.as_ref().is_some_and(|w| {
                        w == overlay_backdrop.upcast_ref::<Widget>()
                            || w.is_ancestor(overlay_backdrop.upcast_ref::<Widget>())
                    });
                    if !hits_backdrop {
                        violations.push(format!(
                            "[{scenario}] DEAD ZONE at ({px:.1}, {py:.1}) ({:.0}% across non-sidebar area): pick() hit {:?} instead of overlay_backdrop",
                            x_frac * 100.0,
                            picked.map(|w| format!("{}({:?})", w.widget_name(), w.buildable_id()))
                        ));
                    }
                }
            }
        }

        // Sidebar controls must be clickable and inside rail_bounds.
        audit_sidebar_controls(scenario, root, &rail_bounds, violations);
    } else {
        // Wide-window inline sidebar invariants (>= 820px).
        if overlay_layer.get_visible() {
            violations.push(format!(
                "[{scenario}] overlay_drawer_layer visible in inline mode (>= 820px)"
            ));
        }
        if inline_rev.child().is_none() || !inline_rev.is_child_revealed() {
            violations.push(format!(
                "[{scenario}] queue_rail not revealed inside inline_sidebar_revealer in inline mode"
            ));
            return;
        }

        let rail_bounds = queue_rail.compute_bounds(root).unwrap();

        // Sidebar MUST stay 320px wide (never greedily stretch to half the window via hexpand!).
        if (rail_bounds.width() - 320.0).abs() > 4.0 {
            violations.push(format!(
                "[{scenario}] Inline queue_rail stretched to {:.1}px (expected fixed 320px! Check hexpand: false)",
                rail_bounds.width()
            ));
        }

        // Left pane and sidebar must NOT overlap, and must sum to split width.
        if rects_overlap(&left_bounds, &rail_bounds) {
            violations.push(format!(
                "[{scenario}] Inline queue_rail {} overlaps left_pane_scroll {}",
                fmt_rect(&rail_bounds),
                fmt_rect(&left_bounds)
            ));
        }
        let expected_left_w = split_bounds.width() - rail_bounds.width();
        if (left_bounds.width() - expected_left_w).abs() > EPS {
            violations.push(format!(
                "[{scenario}] Inline left_pane_scroll width {:.1} != expected {:.1}",
                left_bounds.width(),
                expected_left_w
            ));
        }

        // BOTH main capture controls AND sidebar controls must be simultaneously clickable!
        audit_capture_controls(scenario, root, &left_bounds, true, violations);
        audit_sidebar_controls(scenario, root, &rail_bounds, violations);
    }
}

fn audit_capture_controls(
    scenario: &str,
    root: &Widget,
    pane_bounds: &gtk::graphene::Rect,
    check_pick: bool,
    violations: &mut Vec<String>,
) {
    let pane_left = pane_bounds.x();
    let pane_right = pane_bounds.x() + pane_bounds.width();
    let pane_bottom = pane_bounds.y() + pane_bounds.height();

    let controls = [
        "tab_youtube",
        "tab_instagram",
        "url_entry",
        "paste_button",
        "mode_video_btn",
        "mode_audio_btn",
        "res_1080_btn",
        "res_720_btn",
        "res_480_btn",
        "firefox_cookies_check",
        "output_dir_entry",
        "browse_folder_btn",
        "download_btn",
    ];

    for id in controls {
        let w: Widget = find(root, id).unwrap();
        if !w.is_mapped() || !w.get_visible() {
            continue;
        }
        assert_within_rect(scenario, root, &w, id, pane_left, pane_right, violations);
        if check_pick {
            if let Some(b) = w.compute_bounds(root) {
                // Only hit-test controls scrolled into view vertically.
                if b.y() >= pane_bounds.y() && b.y() + b.height() <= pane_bottom {
                    assert_widget_pickable(scenario, root, &w, id, violations);
                }
            }
        }
    }

    // Verify horizontal sibling rows have zero overlap.
    for row_ids in [
        &["url_entry", "clear_url_btn", "paste_button"][..],
        &["output_dir_entry", "browse_folder_btn", "download_btn"][..],
        &["tab_youtube", "tab_instagram"][..],
        &[
            "mode_video_btn",
            "mode_audio_btn",
            "res_1080_btn",
            "res_720_btn",
            "res_480_btn",
        ][..],
    ] {
        let mut rects = Vec::new();
        for id in row_ids {
            if let Some(w) = find::<Widget>(root, id) {
                if w.is_mapped() && w.get_visible() {
                    if let Some(b) = w.compute_bounds(root) {
                        rects.push((*id, b));
                    }
                }
            }
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if rects_overlap(&rects[i].1, &rects[j].1) {
                    violations.push(format!(
                        "[{scenario}] Sibling controls `{}` and `{}` overlap: {} vs {}",
                        rects[i].0,
                        rects[j].0,
                        fmt_rect(&rects[i].1),
                        fmt_rect(&rects[j].1)
                    ));
                }
            }
        }
    }
}

fn audit_sidebar_controls(
    scenario: &str,
    root: &Widget,
    rail_bounds: &gtk::graphene::Rect,
    violations: &mut Vec<String>,
) {
    let rail_left = rail_bounds.x();
    let rail_right = rail_bounds.x() + rail_bounds.width();
    let rail_bottom = rail_bounds.y() + rail_bounds.height();

    for id in [
        "filter_all_btn",
        "filter_active_btn",
        "filter_history_btn",
        "clear_done_btn",
        "clear_history_btn",
    ] {
        if let Some(w) = find::<Widget>(root, id) {
            if w.is_mapped() && w.get_visible() {
                assert_within_rect(scenario, root, &w, id, rail_left, rail_right, violations);
                assert_widget_pickable(scenario, root, &w, id, violations);
            }
        }
    }

    // Check first visible queue row's title and action buttons fit inside rail_bounds and are pickable.
    let list_box: gtk::ListBox = find(root, "queue_list_box").unwrap();
    if let Some(row) = list_box.row_at_index(0) {
        let row_w = row.upcast_ref::<Widget>();
        for id in [
            "row_title_label",
            "row_cancel_btn",
            "row_reveal_btn",
            "row_copy_url_btn",
            "row_retry_btn",
            "row_remove_btn",
        ] {
            if let Some(w) = find::<Widget>(row_w, id) {
                if w.is_mapped() && w.get_visible() {
                    assert_within_rect(scenario, root, &w, id, rail_left, rail_right, violations);
                    if id.ends_with("_btn") {
                        if let Some(b) = w.compute_bounds(root) {
                            if b.y() >= rail_bounds.y() && b.y() + b.height() <= rail_bottom {
                                assert_widget_pickable(scenario, root, &w, id, violations);
                            }
                        }
                    }
                }
            }
        }
    }
}

fn assert_within_rect(
    scenario: &str,
    root: &Widget,
    widget: &Widget,
    name: &str,
    min_x: f32,
    max_x: f32,
    violations: &mut Vec<String>,
) {
    let Some(b) = widget.compute_bounds(root) else {
        violations.push(format!("[{scenario}] `{name}` has no bounds in root"));
        return;
    };
    if b.width() <= 0.0 || b.height() <= 0.0 {
        violations.push(format!(
            "[{scenario}] `{name}` has degenerate bounds {}",
            fmt_rect(&b)
        ));
    }
    if b.x() < min_x - EPS || b.x() + b.width() > max_x + EPS {
        violations.push(format!(
            "[{scenario}] `{name}` clipped outside [{min_x:.1}..{max_x:.1}]: {}",
            fmt_rect(&b)
        ));
    }
}

fn assert_widget_pickable(
    scenario: &str,
    root: &Widget,
    widget: &Widget,
    name: &str,
    violations: &mut Vec<String>,
) {
    let Some(b) = widget.compute_bounds(root) else {
        violations.push(format!("[{scenario}] `{name}` not laid out for pick()"));
        return;
    };
    let cx = f64::from(b.x() + b.width() * 0.5);
    let cy = f64::from(b.y() + b.height() * 0.5);
    let picked = root.pick(cx, cy, PickFlags::DEFAULT);
    let hits_target = picked
        .as_ref()
        .is_some_and(|w| w == widget || w.is_ancestor(widget));
    if !hits_target {
        violations.push(format!(
            "[{scenario}] `{name}` NOT CLICKABLE at ({cx:.1}, {cy:.1}): pick() hit {:?} instead",
            picked.map(|w| format!("{}({:?})", w.widget_name(), w.buildable_id()))
        ));
    }
}

fn rects_overlap(a: &gtk::graphene::Rect, b: &gtk::graphene::Rect) -> bool {
    let ax2 = a.x() + a.width();
    let ay2 = a.y() + a.height();
    let bx2 = b.x() + b.width();
    let by2 = b.y() + b.height();
    // Allow 1px hairline touching without counting as overlap.
    a.x() < bx2 - 1.0 && ax2 > b.x() + 1.0 && a.y() < by2 - 1.0 && ay2 > b.y() + 1.0
}

fn fmt_rect(r: &gtk::graphene::Rect) -> String {
    format!(
        "(x={:.1}, y={:.1}, w={:.1}, h={:.1})",
        r.x(),
        r.y(),
        r.width(),
        r.height()
    )
}

fn new_window(
    app: &Application,
    de_override: Option<&str>,
) -> (
    Rc<MainWindowController>,
    Rc<DownloaderStore>,
    Rc<AppearanceMonitor>,
) {
    // SAFETY: single-threaded GTK test binary.
    unsafe {
        match de_override {
            Some(de) => std::env::set_var("DABBLER_DE", de),
            None => std::env::remove_var("DABBLER_DE"),
        }
    }
    let appearance = AppearanceMonitor::new();
    unsafe { std::env::remove_var("DABBLER_DE") };
    let service = DownloaderService::new(None, None).expect("DownloaderService::new");
    let store = DownloaderStore::new(service);
    let controller = MainWindowController::new(app, Rc::clone(&store), Rc::clone(&appearance));
    (controller, store, appearance)
}

fn populate_rich_state(store: &DownloaderStore) {
    store.set_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string());
    store.set_target(DownloadTarget::YouTube);
    store.set_youtube_mode(YouTubeMode::Video);
    store.set_resolution(VideoResolution::P1080);
    store.set_queue_filter(QueueFilter::All);

    let jobs = vec![
        JobSnapshot {
            id: "active-1".to_string(),
            target: DownloadTarget::YouTube,
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: Some("Synthwave Architecture (4K HDR Documentary)".to_string()),
            format_summary: "MP4 1080p".to_string(),
            output_dir: "/home/mohammad/Videos/downloads".to_string(),
            output_files: Vec::new(),
            state: JobState::Downloading,
            status_message: "Downloading video".to_string(),
            percent: Some(64.2),
            total_size: Some("42.8 MiB".to_string()),
            speed: Some("3.4 MiB/s".to_string()),
            eta: Some("00:12".to_string()),
            playlist_index: Some(1),
            playlist_count: Some(3),
            error: None,
            error_hint: None,
            logs: vec![
                "[youtube] Extracting URL".to_string(),
                "yt-dlp warning: Some formats may be skipped".to_string(),
            ],
            created_at_ms: 300,
        },
        JobSnapshot {
            id: "done-1".to_string(),
            target: DownloadTarget::Instagram,
            url: "https://www.instagram.com/reel/C8abc123/".to_string(),
            title: Some("Kyoto Morning Coffee Reel".to_string()),
            format_summary: "Instagram".to_string(),
            output_dir: "/home/mohammad/Videos/downloads".to_string(),
            output_files: vec!["/home/mohammad/Videos/downloads/kyoto.mp4".to_string()],
            state: JobState::Completed,
            status_message: "Completed".to_string(),
            percent: Some(100.0),
            total_size: None,
            speed: None,
            eta: None,
            playlist_index: None,
            playlist_count: None,
            error: None,
            error_hint: None,
            logs: Vec::new(),
            created_at_ms: 200,
        },
        JobSnapshot {
            id: "fail-1".to_string(),
            target: DownloadTarget::YouTube,
            url: "https://www.youtube.com/watch?v=membersOnly".to_string(),
            title: Some("Members-Only Clip".to_string()),
            format_summary: "MP4 720p".to_string(),
            output_dir: "/home/mohammad/Videos/downloads".to_string(),
            output_files: Vec::new(),
            state: JobState::Failed,
            status_message: "Failed".to_string(),
            percent: None,
            total_size: None,
            speed: None,
            eta: None,
            playlist_index: None,
            playlist_count: None,
            error: Some("Sign in to confirm you're not a bot".to_string()),
            error_hint: Some("Enable Firefox cookies and retry.".to_string()),
            logs: Vec::new(),
            created_at_ms: 100,
        },
    ];
    store.handle_event(DownloaderEvent::QueueChanged { jobs });
}

fn populate_worst_case_state(store: &DownloaderStore) {
    let long_url = format!(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list={}",
        "ExtremelyLongSpacelessPlaylistSegment".repeat(6)
    );
    store.set_url(long_url.clone());
    store.set_output_dir_draft(format!(
        "/home/mohammad/{}/downloads",
        "very_long_spaceless_directory_segment".repeat(4)
    ));
    store.set_advanced_cookie_mode(AdvancedCookieMode::CookieFile);
    store.set_cookie_file_path(format!(
        "/home/mohammad/{}/cookies.txt",
        "very_long_spaceless_cookie_export_dir".repeat(4)
    ));

    // Trigger inline form validation error with a long spaceless URL inside.
    store.set_url(format!(
        "https://not-supported.example.com/{}",
        "long_spaceless_path_component".repeat(6)
    ));
    store.submit_download();

    // Show update banner with all 4 controls (Update, Release notes, Skip, Close).
    store.handle_event(DownloaderEvent::AppUpdateStateChanged {
        state: AppUpdateState::Available {
            info: AppUpdateInfo {
                current_version: "0.2.2".to_string(),
                latest_version: "0.3.0".to_string(),
                release_url: "https://github.com/moemohammad/dabbler/releases/tag/v0.3.0"
                    .to_string(),
                release_notes: "Fixes and polish".to_string(),
                published_at: None,
                asset_size: Some(42_000_000),
                can_auto_install: true,
            },
        },
    });

    let spaceless_title = "VeryLongSpacelessVideoTitleWithoutAnyWordBreaksWhatsoever2026".repeat(4);
    let spaceless_err = format!(
        "FailedFetchinghttps://www.youtube.com/watch?v={}:HTTP403Forbidden",
        "SpacelessToken".repeat(12)
    );
    let jobs = vec![JobSnapshot {
        id: "dense-fail".to_string(),
        target: DownloadTarget::YouTube,
        url: long_url,
        title: Some(spaceless_title),
        format_summary: "MP4 1080p".to_string(),
        output_dir: "/home/mohammad/Videos/downloads".to_string(),
        output_files: Vec::new(),
        state: JobState::Failed,
        status_message: "Failed".to_string(),
        percent: None,
        total_size: None,
        speed: None,
        eta: None,
        playlist_index: None,
        playlist_count: None,
        error: Some(spaceless_err.clone()),
        error_hint: Some(format!(
            "TryEnablingFirefoxCookiesForURLhttps://www.youtube.com/watch?v={}",
            "SpacelessHintSegment".repeat(10)
        )),
        logs: vec![
            format!("yt-dlp error: {spaceless_err}"),
            "Normal log line 2".to_string(),
        ],
        created_at_ms: 500,
    }];
    store.handle_event(DownloaderEvent::QueueChanged { jobs });
}

fn tool_info(name: &str, available: bool, path: &str) -> ToolVersionInfo {
    ToolVersionInfo {
        name: name.to_string(),
        available,
        version: available.then(|| "2026.12.26".to_string()),
        resolved_path: (!path.is_empty()).then(|| path.to_string()),
        is_user_updated: false,
    }
}

fn settle_window(window: &impl IsA<Widget>) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while window.width() <= 0 && std::time::Instant::now() < deadline {
        glib::MainContext::default().iteration(false);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Pump enough frames for idle layout callbacks and initial CSS/size allocation to settle.
    let settle_until = std::time::Instant::now() + std::time::Duration::from_millis(80);
    while std::time::Instant::now() < settle_until {
        while glib::MainContext::default().iteration(false) {}
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn settle_sidebar(window: &gtk::ApplicationWindow, open: bool) {
    let root = window.upcast_ref::<Widget>();
    let inline_rev: gtk::Revealer = find(root, "inline_sidebar_revealer").unwrap();
    let overlay_rev: gtk::Revealer = find(root, "overlay_sidebar_revealer").unwrap();
    let overlay_layer: gtk::Box = find(root, "overlay_drawer_layer").unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while std::time::Instant::now() < deadline {
        while glib::MainContext::default().iteration(false) {}
        let settled = if open {
            if window.width() < SIDEBAR_INLINE_BREAKPOINT_PX {
                overlay_layer.get_visible() && overlay_rev.is_child_revealed()
            } else {
                !overlay_layer.get_visible() && inline_rev.is_child_revealed()
            }
        } else {
            !overlay_layer.get_visible() && !inline_rev.is_child_revealed()
        };
        if settled {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    drain_events();
}

fn wait_until_or_record(label: &str, done: impl Fn() -> bool, violations: &mut Vec<String>) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while !done() && std::time::Instant::now() < deadline {
        while glib::MainContext::default().iteration(false) {}
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    if !done() {
        violations.push(format!("[{label}] Timed out waiting for condition"));
    }
}

fn drain_events() {
    let ctx = glib::MainContext::default();
    for _ in 0..3 {
        while ctx.pending() {
            ctx.iteration(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn find<T: IsA<Widget>>(root: &Widget, id: &str) -> Option<T> {
    if root.buildable_id().as_deref() == Some(id) {
        return root.clone().downcast().ok();
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find(&widget, id) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}
