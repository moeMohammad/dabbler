//! Pure, GTK-free presentation of Dabbler's self-update state (`docs/specs/APP_UPDATES.md` §5):
//! update banner content/actions and the Preferences status line.

use downloader_core::{AppUpdateInfo, AppUpdateState};

/// Buttons the update banner can show, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerAction {
    /// `download_app_update` (also used for Retry after a failed download/install).
    UpdateNow,
    Retry,
    /// Open `release_url` (notify-only builds, or "Download Manually" after a failure).
    Download,
    DownloadManually,
    ReleaseNotes,
    SkipVersion,
    RestartToUpdate,
}

impl BannerAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::UpdateNow => "Update",
            Self::Retry => "Retry",
            Self::Download => "Download",
            Self::DownloadManually => "Download",
            Self::ReleaseNotes => "Release notes",
            Self::SkipVersion => "Skip",
            Self::RestartToUpdate => "Restart to update",
        }
    }

    /// The suggested (primary) action is styled as the CTA.
    pub fn is_primary(self) -> bool {
        matches!(
            self,
            Self::UpdateNow | Self::Retry | Self::Download | Self::RestartToUpdate
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateBanner {
    pub message: String,
    /// Secondary detail shown as the message tooltip (installed version, MB progress).
    pub tooltip: Option<String>,
    /// `Some(fraction)` shows a progress bar (`None` inside = indeterminate).
    pub progress: Option<Option<f64>>,
    pub busy: bool,
    pub actions: Vec<BannerAction>,
    pub dismissible: bool,
    pub is_error: bool,
    /// Version this banner refers to (used for session dismissal).
    pub version: String,
}

/// Version an update state refers to, if any.
pub fn state_version(state: &AppUpdateState) -> Option<&str> {
    state_info(state).map(|i| i.latest_version.as_str())
}

pub fn state_info(state: &AppUpdateState) -> Option<&AppUpdateInfo> {
    match state {
        AppUpdateState::Available { info }
        | AppUpdateState::Downloading { info, .. }
        | AppUpdateState::ReadyToInstall { info }
        | AppUpdateState::Installing { info } => Some(info),
        AppUpdateState::Failed { info, .. } => info.as_ref(),
        _ => None,
    }
}

pub fn format_megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 100.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

/// Banner for `state`, or `None` when hidden. `dismissed_version` hides banners the user
/// closed this session; `inline_error` is an install refusal shown inside the banner.
pub fn update_banner(
    state: &AppUpdateState,
    dismissed_version: Option<&str>,
    inline_error: Option<&str>,
) -> Option<UpdateBanner> {
    let info = state_info(state)?;
    let version = info.latest_version.clone();
    // Busy states can't be dismissed, so they always show.
    let busy = matches!(
        state,
        AppUpdateState::Downloading { .. } | AppUpdateState::Installing { .. }
    );
    if !busy && dismissed_version == Some(version.as_str()) {
        return None;
    }

    let banner = match state {
        AppUpdateState::Available { info } => {
            let actions = if info.can_auto_install {
                vec![
                    BannerAction::UpdateNow,
                    BannerAction::ReleaseNotes,
                    BannerAction::SkipVersion,
                ]
            } else {
                vec![BannerAction::Download, BannerAction::SkipVersion]
            };
            UpdateBanner {
                message: format!("Dabbler {} is available", info.latest_version),
                tooltip: Some(format!("You have {}", info.current_version)),
                progress: None,
                busy: false,
                actions,
                dismissible: true,
                is_error: false,
                version,
            }
        }
        AppUpdateState::Downloading {
            info,
            downloaded_bytes,
            total_bytes,
        } => {
            let (message, fraction) = match total_bytes.filter(|t| *t > 0) {
                Some(total) => {
                    let fraction = (*downloaded_bytes as f64 / total as f64).clamp(0.0, 1.0);
                    (
                        format!(
                            "Downloading {}… {:.0}%",
                            info.latest_version,
                            fraction * 100.0
                        ),
                        Some(fraction),
                    )
                }
                None => (
                    format!(
                        "Downloading {}… {}",
                        info.latest_version,
                        format_megabytes(*downloaded_bytes)
                    ),
                    None,
                ),
            };
            UpdateBanner {
                message,
                tooltip: total_bytes.filter(|t| *t > 0).map(|total| {
                    format!(
                        "{} of {}",
                        format_megabytes(*downloaded_bytes),
                        format_megabytes(total)
                    )
                }),
                progress: Some(fraction),
                busy: true,
                actions: Vec::new(),
                dismissible: false,
                is_error: false,
                version,
            }
        }
        AppUpdateState::ReadyToInstall { info } => UpdateBanner {
            message: match inline_error {
                Some(err) => err.to_string(),
                None => format!("Dabbler {} is ready", info.latest_version),
            },
            tooltip: None,
            progress: None,
            busy: false,
            actions: vec![BannerAction::RestartToUpdate],
            dismissible: true,
            is_error: inline_error.is_some(),
            version,
        },
        AppUpdateState::Installing { .. } => UpdateBanner {
            message: "Installing update…".to_string(),
            tooltip: None,
            progress: None,
            busy: true,
            actions: Vec::new(),
            dismissible: false,
            is_error: false,
            version,
        },
        AppUpdateState::Failed {
            message,
            info: Some(info),
        } => {
            let actions = if info.can_auto_install {
                vec![BannerAction::Retry, BannerAction::DownloadManually]
            } else {
                vec![BannerAction::DownloadManually]
            };
            UpdateBanner {
                message: format!("Update failed: {message}"),
                tooltip: Some(message.clone()),
                progress: None,
                busy: false,
                actions,
                dismissible: true,
                is_error: true,
                version,
            }
        }
        _ => return None,
    };
    Some(banner)
}

/// One-line status for the Preferences "App Updates" group.
pub fn update_status_line(state: &AppUpdateState) -> String {
    match state {
        AppUpdateState::Idle => String::new(),
        AppUpdateState::Checking => "Checking for updates…".to_string(),
        AppUpdateState::UpToDate { .. } => "Dabbler is up to date.".to_string(),
        AppUpdateState::Available { info } => {
            format!("Version {} is available.", info.latest_version)
        }
        AppUpdateState::Downloading {
            info,
            downloaded_bytes,
            total_bytes,
        } => match total_bytes.filter(|t| *t > 0) {
            Some(total) => format!(
                "Downloading {}… {:.0}%",
                info.latest_version,
                (*downloaded_bytes as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
            ),
            None => format!("Downloading {}…", info.latest_version),
        },
        AppUpdateState::ReadyToInstall { info } => {
            format!("Version {} is ready to install.", info.latest_version)
        }
        AppUpdateState::Installing { .. } => "Installing update…".to_string(),
        AppUpdateState::Failed { message, .. } => message.clone(),
    }
}

/// Whether "Check for Updates" should be clickable.
pub fn can_check_now(state: &AppUpdateState) -> bool {
    !matches!(
        state,
        AppUpdateState::Checking
            | AppUpdateState::Downloading { .. }
            | AppUpdateState::Installing { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(auto: bool) -> AppUpdateInfo {
        AppUpdateInfo {
            current_version: "0.1.0".into(),
            latest_version: "0.2.0".into(),
            release_notes: String::new(),
            release_url: "https://example.invalid".into(),
            published_at: None,
            asset_size: Some(200_000_000),
            can_auto_install: auto,
        }
    }

    #[test]
    fn hidden_for_non_update_states() {
        for state in [
            AppUpdateState::Idle,
            AppUpdateState::Checking,
            AppUpdateState::UpToDate {
                current_version: "0.1.0".into(),
            },
            AppUpdateState::Failed {
                message: "offline".into(),
                info: None,
            },
        ] {
            assert!(update_banner(&state, None, None).is_none(), "{state:?}");
        }
    }

    #[test]
    fn available_actions_depend_on_install_capability() {
        let auto =
            update_banner(&AppUpdateState::Available { info: info(true) }, None, None).unwrap();
        assert_eq!(
            auto.actions,
            vec![
                BannerAction::UpdateNow,
                BannerAction::ReleaseNotes,
                BannerAction::SkipVersion
            ]
        );
        assert_eq!(auto.message, "Dabbler 0.2.0 is available");
        let manual =
            update_banner(&AppUpdateState::Available { info: info(false) }, None, None).unwrap();
        assert_eq!(
            manual.actions,
            vec![BannerAction::Download, BannerAction::SkipVersion]
        );
    }

    #[test]
    fn dismissal_hides_idle_banners_but_not_busy_ones() {
        let available = AppUpdateState::Available { info: info(true) };
        assert!(update_banner(&available, Some("0.2.0"), None).is_none());
        assert!(update_banner(&available, Some("0.1.9"), None).is_some());
        let downloading = AppUpdateState::Downloading {
            info: info(true),
            downloaded_bytes: 50_000_000,
            total_bytes: Some(200_000_000),
        };
        let banner = update_banner(&downloading, Some("0.2.0"), None).unwrap();
        assert_eq!(banner.progress, Some(Some(0.25)));
        assert_eq!(banner.message, "Downloading 0.2.0… 25%");
        assert!(banner.busy && !banner.dismissible);
    }

    #[test]
    fn ready_failed_and_status_lines() {
        let ready = AppUpdateState::ReadyToInstall { info: info(true) };
        let b = update_banner(&ready, None, Some("Finish downloads first.")).unwrap();
        assert_eq!(b.actions, vec![BannerAction::RestartToUpdate]);
        assert!(b.is_error && b.message == "Finish downloads first.");

        let failed = AppUpdateState::Failed {
            message: "Checksum verification failed".into(),
            info: Some(info(true)),
        };
        let b = update_banner(&failed, None, None).unwrap();
        assert_eq!(
            b.actions,
            vec![BannerAction::Retry, BannerAction::DownloadManually]
        );
        assert_eq!(
            update_status_line(&ready),
            "Version 0.2.0 is ready to install."
        );
        assert!(!can_check_now(&AppUpdateState::Checking));
        assert!(can_check_now(&ready));
    }
}
