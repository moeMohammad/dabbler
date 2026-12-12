use crate::models::BrowserKind;

/// Logical OS classification for deterministic cross-platform cookie resolution and testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetOs {
    MacOs,
    Windows,
    Linux,
}

impl TargetOs {
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Self::Linux
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MacOs => "macos",
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BrowserSpec {
    pub kind: BrowserKind,
    pub display_name: &'static str,
    pub chromium: bool,
    pub linux_path: Option<&'static str>,
    pub macos_path: Option<&'static str>,
    pub windows_path: Option<&'static str>,
    pub windows_roaming: bool,
    pub snap_name: Option<&'static str>,
    pub flatpak_id: Option<&'static str>,
}

pub const BROWSER_SPECS: &[BrowserSpec] = &[
    BrowserSpec {
        kind: BrowserKind::Firefox,
        display_name: "Firefox",
        chromium: false,
        linux_path: Some("mozilla/firefox"),
        macos_path: Some("Firefox/Profiles"),
        windows_path: Some(r"Mozilla\Firefox\Profiles"),
        windows_roaming: true,
        snap_name: Some("firefox"),
        flatpak_id: Some("org.mozilla.firefox"),
    },
    BrowserSpec {
        kind: BrowserKind::Chrome,
        display_name: "Google Chrome",
        chromium: true,
        linux_path: Some("google-chrome"),
        macos_path: Some("Google/Chrome"),
        windows_path: Some(r"Google\Chrome\User Data"),
        windows_roaming: false,
        snap_name: None,
        flatpak_id: Some("com.google.Chrome"),
    },
    BrowserSpec {
        kind: BrowserKind::Chromium,
        display_name: "Chromium",
        chromium: true,
        linux_path: Some("chromium"),
        macos_path: Some("Chromium"),
        windows_path: Some(r"Chromium\User Data"),
        windows_roaming: false,
        snap_name: Some("chromium"),
        flatpak_id: Some("org.chromium.Chromium"),
    },
    BrowserSpec {
        kind: BrowserKind::Brave,
        display_name: "Brave",
        chromium: true,
        linux_path: Some("BraveSoftware/Brave-Browser"),
        macos_path: Some("BraveSoftware/Brave-Browser"),
        windows_path: Some(r"BraveSoftware\Brave-Browser\User Data"),
        windows_roaming: false,
        snap_name: Some("brave"),
        flatpak_id: Some("com.brave.Browser"),
    },
    BrowserSpec {
        kind: BrowserKind::Edge,
        display_name: "Microsoft Edge",
        chromium: true,
        linux_path: Some("microsoft-edge"),
        macos_path: Some("Microsoft Edge"),
        windows_path: Some(r"Microsoft\Edge\User Data"),
        windows_roaming: false,
        snap_name: None,
        flatpak_id: Some("com.microsoft.Edge"),
    },
    BrowserSpec {
        kind: BrowserKind::Opera,
        display_name: "Opera",
        chromium: true,
        linux_path: Some("opera"),
        macos_path: Some("com.operasoftware.Opera"),
        windows_path: Some(r"Opera Software\Opera Stable"),
        windows_roaming: true,
        snap_name: Some("opera"),
        flatpak_id: Some("com.opera.Opera"),
    },
    BrowserSpec {
        kind: BrowserKind::Vivaldi,
        display_name: "Vivaldi",
        chromium: true,
        linux_path: Some("vivaldi"),
        macos_path: Some("Vivaldi"),
        windows_path: Some(r"Vivaldi\User Data"),
        windows_roaming: false,
        snap_name: Some("vivaldi"),
        flatpak_id: Some("com.vivaldi.Vivaldi"),
    },
    BrowserSpec {
        kind: BrowserKind::Safari,
        display_name: "Safari",
        chromium: false,
        linux_path: None,
        macos_path: None,
        windows_path: None,
        windows_roaming: false,
        snap_name: None,
        flatpak_id: None,
    },
];

pub fn browser_spec(kind: BrowserKind) -> &'static BrowserSpec {
    BROWSER_SPECS
        .iter()
        .find(|spec| spec.kind == kind)
        .expect("Every BrowserKind variant must have a BrowserSpec entry")
}

pub fn supported_browser_kinds(os: TargetOs) -> Vec<BrowserKind> {
    let mut kinds = vec![
        BrowserKind::Firefox,
        BrowserKind::Chrome,
        BrowserKind::Chromium,
        BrowserKind::Brave,
        BrowserKind::Edge,
        BrowserKind::Opera,
        BrowserKind::Vivaldi,
    ];
    if os == TargetOs::MacOs {
        kinds.push(BrowserKind::Safari);
    }
    kinds
}

pub fn is_supported_on(kind: BrowserKind, os: TargetOs) -> bool {
    kind != BrowserKind::Safari || os == TargetOs::MacOs
}
