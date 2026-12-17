using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.ViewModels;

/// <summary>
/// Presentation state for Dabbler's own self-update (<c>docs/specs/APP_UPDATES.md</c> §5): the update
/// banner above the hero card and the "App Updates" group in Settings. Shared by
/// <see cref="MainViewModel"/> (banner) and <see cref="SettingsViewModel"/> (settings group).
/// All checking, downloading, verification, and installation live in <c>downloader-core</c>;
/// this class only maps <see cref="AppUpdateState"/> to copy/visibility and forwards user commands.
/// </summary>
public sealed partial class AppUpdateViewModel : ObservableObject
{
    private const double BytesPerMegabyte = 1024d * 1024d;

    private readonly IDownloaderClient _client;
    private readonly IAppUpdateHost? _host;
    private bool _automaticChecksStarted;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CurrentInfo))]
    [NotifyPropertyChangedFor(nameof(IsBannerVisible))]
    [NotifyPropertyChangedFor(nameof(CanDismissBanner))]
    [NotifyPropertyChangedFor(nameof(IsBannerError))]
    [NotifyPropertyChangedFor(nameof(BannerMessage))]
    [NotifyPropertyChangedFor(nameof(BannerTooltip))]
    [NotifyPropertyChangedFor(nameof(ShowDownloadProgress))]
    [NotifyPropertyChangedFor(nameof(IsDownloadProgressIndeterminate))]
    [NotifyPropertyChangedFor(nameof(DownloadProgressPercent))]
    [NotifyPropertyChangedFor(nameof(ShowInstallingSpinner))]
    [NotifyPropertyChangedFor(nameof(ShowBannerActions))]
    [NotifyPropertyChangedFor(nameof(PrimaryBannerActionLabel))]
    [NotifyPropertyChangedFor(nameof(ShowReleaseNotesAction))]
    [NotifyPropertyChangedFor(nameof(ShowDownloadManuallyAction))]
    [NotifyPropertyChangedFor(nameof(ShowSkipAction))]
    [NotifyPropertyChangedFor(nameof(SettingsStatusText))]
    [NotifyPropertyChangedFor(nameof(HasSettingsStatus))]
    [NotifyPropertyChangedFor(nameof(IsSettingsStatusError))]
    [NotifyPropertyChangedFor(nameof(IsChecking))]
    [NotifyPropertyChangedFor(nameof(CanCheckForUpdates))]
    [NotifyCanExecuteChangedFor(nameof(CheckForUpdatesCommand))]
    private AppUpdateState _state = new AppUpdateState.Idle();

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(VersionText))]
    private string _currentVersion = string.Empty;

    /// <summary>
    /// Latest version whose banner the user closed with ✕ (or skipped) during this session.
    /// </summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsBannerVisible))]
    private string? _dismissedVersion;

    /// <summary>
    /// Inline banner error, e.g. <c>UpdateBlocked</c> from <b>Restart to Update</b> while downloads are active.
    /// </summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasBannerInlineError))]
    [NotifyPropertyChangedFor(nameof(IsBannerError))]
    private string? _bannerInlineError;

    /// <summary>
    /// True while the blocking <c>install_app_update</c> call runs on a worker thread.
    /// </summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanDismissBanner))]
    [NotifyPropertyChangedFor(nameof(ShowInstallingSpinner))]
    [NotifyPropertyChangedFor(nameof(ShowBannerActions))]
    [NotifyPropertyChangedFor(nameof(CanCheckForUpdates))]
    [NotifyCanExecuteChangedFor(nameof(CheckForUpdatesCommand))]
    private bool _isInstallRequested;

    public AppUpdateViewModel(IDownloaderClient client, IAppUpdateHost? host = null)
    {
        _client = client;
        _host = host;
    }

    // -------------------------------------------------------------------------
    // Computed Presentation Properties
    // -------------------------------------------------------------------------

    /// <summary>
    /// The offered release for states that carry one (<c>Failed</c> only when it has info).
    /// </summary>
    public AppUpdateInfo? CurrentInfo =>
        State switch
        {
            AppUpdateState.Available a => a.Info,
            AppUpdateState.Downloading d => d.Info,
            AppUpdateState.ReadyToInstall r => r.Info,
            AppUpdateState.Installing i => i.Info,
            AppUpdateState.Failed f => f.Info,
            _ => null,
        };

    /// <summary>
    /// Hidden for <c>Idle</c>, <c>Checking</c>, <c>UpToDate</c>, <c>Failed { info: None }</c>, and after ✕
    /// for the same version in this session. <c>Downloading</c>/<c>Installing</c> cannot be dismissed.
    /// </summary>
    public bool IsBannerVisible
    {
        get
        {
            var info = CurrentInfo;
            if (info is null)
            {
                return false;
            }

            if (State is AppUpdateState.Downloading or AppUpdateState.Installing)
            {
                return true;
            }

            return !string.Equals(DismissedVersion, info.LatestVersion, StringComparison.Ordinal);
        }
    }

    public bool CanDismissBanner =>
        !IsInstallRequested &&
        State is AppUpdateState.Available or AppUpdateState.ReadyToInstall or AppUpdateState.Failed { Info: not null };

    public bool HasBannerInlineError => !string.IsNullOrWhiteSpace(BannerInlineError);

    public bool IsBannerError => State is AppUpdateState.Failed || HasBannerInlineError;

    public string BannerMessage =>
        State switch
        {
            AppUpdateState.Available a => $"Dabbler {a.Info.LatestVersion} is available",
            AppUpdateState.Downloading d => FormatBannerDownloadProgress(d),
            AppUpdateState.ReadyToInstall r => $"Dabbler {r.Info.LatestVersion} is ready",
            AppUpdateState.Installing => "Installing update…",
            AppUpdateState.Failed { Info: not null } f => $"Update failed: {f.Message}",
            _ => string.Empty,
        };

    /// <summary>Hover detail for the compact banner message (installed version, MB progress, full error).</summary>
    public string? BannerTooltip =>
        State switch
        {
            AppUpdateState.Available a => $"You have {a.Info.CurrentVersion}",
            AppUpdateState.Downloading d => FormatDownloadProgress(d),
            AppUpdateState.Failed { Info: not null } f => f.Message,
            _ => null,
        };

    public bool ShowDownloadProgress => State is AppUpdateState.Downloading;

    public bool IsDownloadProgressIndeterminate =>
        State is AppUpdateState.Downloading d && ResolveTotalBytes(d) is null;

    public double DownloadProgressPercent =>
        State is AppUpdateState.Downloading d && ResolveTotalBytes(d) is { } total
            ? Math.Clamp(d.DownloadedBytes * 100d / total, 0d, 100d)
            : 0d;

    public bool ShowInstallingSpinner => IsInstallRequested || State is AppUpdateState.Installing;

    public bool ShowBannerActions =>
        !IsInstallRequested &&
        State is AppUpdateState.Available or AppUpdateState.ReadyToInstall or AppUpdateState.Failed { Info: not null };

    public string PrimaryBannerActionLabel =>
        State switch
        {
            AppUpdateState.Available { Info.CanAutoInstall: true } => "Update",
            AppUpdateState.Available => "Download",
            AppUpdateState.ReadyToInstall => "Restart to update",
            AppUpdateState.Failed { Info.CanAutoInstall: true } => "Retry",
            AppUpdateState.Failed { Info: not null } => "Download",
            _ => string.Empty,
        };

    public bool ShowReleaseNotesAction => State is AppUpdateState.Available { Info.CanAutoInstall: true };

    public bool ShowDownloadManuallyAction => State is AppUpdateState.Failed { Info.CanAutoInstall: true };

    public bool ShowSkipAction => State is AppUpdateState.Available;

    public string VersionText =>
        string.IsNullOrWhiteSpace(CurrentVersion) ? "Version unknown" : $"Version {CurrentVersion}";

    public string SettingsStatusText =>
        State switch
        {
            AppUpdateState.Checking => "Checking…",
            AppUpdateState.UpToDate => "Dabbler is up to date.",
            AppUpdateState.Available a => $"Version {a.Info.LatestVersion} is available.",
            AppUpdateState.Downloading d => FormatDownloadProgress(d),
            AppUpdateState.ReadyToInstall r => $"Version {r.Info.LatestVersion} is ready to install.",
            AppUpdateState.Installing => "Installing update…",
            AppUpdateState.Failed f => f.Message,
            _ => string.Empty,
        };

    public bool HasSettingsStatus => !string.IsNullOrEmpty(SettingsStatusText);

    public bool IsSettingsStatusError => State is AppUpdateState.Failed;

    public bool IsChecking => State is AppUpdateState.Checking;

    public bool CanCheckForUpdates =>
        !IsInstallRequested &&
        State is not (AppUpdateState.Checking or AppUpdateState.Downloading or AppUpdateState.Installing);

    // -------------------------------------------------------------------------
    // Lifecycle & Core Events
    // -------------------------------------------------------------------------

    /// <summary>
    /// Hydrates the current app version and update state snapshot from core.
    /// </summary>
    public void Initialize()
    {
        CurrentVersion = _client.CurrentAppVersion();
        ApplyState(_client.GetAppUpdateState());
    }

    /// <summary>
    /// Starts the core's launch + periodic background checks. Safe to call more than once.
    /// </summary>
    public void StartAutomaticChecks()
    {
        if (_automaticChecksStarted)
        {
            return;
        }

        _automaticChecksStarted = true;
        _client.StartAutomaticAppUpdateChecks();
    }

    /// <summary>
    /// Applies a pushed or polled <see cref="AppUpdateState"/>. Must run on the UI thread
    /// (events arrive via <c>CoreEventBridge</c> → <see cref="MainViewModel.HandleEvent"/>).
    /// </summary>
    public void ApplyState(AppUpdateState state)
    {
        if (state.GetType() != State.GetType())
        {
            BannerInlineError = null;
        }

        State = state;
    }

    // -------------------------------------------------------------------------
    // User Commands
    // -------------------------------------------------------------------------

    /// <summary>
    /// Banner primary button: Update Now / Download / Restart to Update / Retry / Download Manually.
    /// </summary>
    [RelayCommand]
    private async Task PrimaryBannerActionAsync()
    {
        switch (State)
        {
            case AppUpdateState.Available { Info.CanAutoInstall: true }:
            case AppUpdateState.Failed { Info.CanAutoInstall: true }:
                UpdateNow();
                break;

            case AppUpdateState.Available available:
                OpenUrl(available.Info.ReleaseUrl);
                break;

            case AppUpdateState.ReadyToInstall:
                await RestartToUpdateAsync();
                break;

            case AppUpdateState.Failed { Info: { } failedInfo }:
                OpenUrl(failedInfo.ReleaseUrl);
                break;
        }
    }

    /// <summary>
    /// <b>Update Now</b> / <b>Retry</b>: starts the verified download (non-blocking).
    /// </summary>
    [RelayCommand]
    public void UpdateNow()
    {
        BannerInlineError = null;
        try
        {
            _client.DownloadAppUpdate();
        }
        catch (DownloaderException ex)
        {
            BannerInlineError = ex.Message;
        }
    }

    /// <summary>
    /// <b>Restart to Update</b>: runs the blocking install off the UI thread, then asks the host to
    /// shut down the core and exit. <c>UpdateBlocked</c> (active downloads) is shown inline.
    /// </summary>
    [RelayCommand]
    public async Task RestartToUpdateAsync()
    {
        if (IsInstallRequested)
        {
            return;
        }

        BannerInlineError = null;
        IsInstallRequested = true;

        AppUpdateInstallResult result;
        try
        {
            result = await Task.Run(() => _client.InstallAppUpdate());
        }
        catch (DownloaderException ex)
        {
            IsInstallRequested = false;

            // Other failures also move core to Failed { info } (shown by BannerMessage); only surface the
            // exception inline when it is UpdateBlocked or that state change has not arrived yet.
            if (ex.Kind == DownloaderErrorKind.UpdateBlocked || State is AppUpdateState.ReadyToInstall)
            {
                BannerInlineError = ex.Message;
            }

            return;
        }

        _host?.ExitForUpdate(result.RelaunchPath);
    }

    /// <summary>
    /// <b>Skip This Version</b>: persisted by core (<c>skipped_app_version</c>); hides the banner now.
    /// </summary>
    [RelayCommand]
    public void SkipThisVersion()
    {
        if (CurrentInfo is not { } info)
        {
            return;
        }

        BannerInlineError = null;
        try
        {
            _client.SkipAppUpdateVersion(info.LatestVersion);
        }
        catch (DownloaderException ex)
        {
            BannerInlineError = ex.Message;
            return;
        }

        DismissedVersion = info.LatestVersion;
    }

    /// <summary>
    /// ✕: hides the banner for this version until the next launch (or a manual check).
    /// </summary>
    [RelayCommand]
    public void DismissBanner()
    {
        if (CurrentInfo is { } info)
        {
            DismissedVersion = info.LatestVersion;
        }

        BannerInlineError = null;
    }

    /// <summary>
    /// <b>Release Notes</b> / <b>Download</b> / <b>Download Manually</b>: opens <c>release_url</c>.
    /// </summary>
    [RelayCommand]
    public void OpenReleaseNotes()
    {
        if (CurrentInfo is { } info)
        {
            OpenUrl(info.ReleaseUrl);
        }
    }

    /// <summary>
    /// Settings <b>Check for Updates</b>: a user-initiated check (ignores the skipped version and
    /// re-shows a banner the user dismissed earlier this session).
    /// </summary>
    [RelayCommand(CanExecute = nameof(CanCheckForUpdates))]
    public void CheckForUpdates()
    {
        DismissedVersion = null;
        BannerInlineError = null;
        _client.CheckForAppUpdate(userInitiated: true);
    }

    // -------------------------------------------------------------------------
    // Formatting Helpers
    // -------------------------------------------------------------------------

    /// <summary>
    /// "Downloading Dabbler {latest}… {n}% ({x} MB of {y} MB)", or "… {x} MB" when the size is unknown.
    /// </summary>
    public static string FormatDownloadProgress(string latestVersion, ulong downloadedBytes, ulong? totalBytes)
    {
        var downloadedMb = Math.Round(downloadedBytes / BytesPerMegabyte);
        if (totalBytes is { } total && total > 0)
        {
            var percent = (int)Math.Clamp(Math.Floor(downloadedBytes * 100d / total), 0d, 100d);
            var totalMb = Math.Round(total / BytesPerMegabyte);
            return $"Downloading Dabbler {latestVersion}… {percent}% ({downloadedMb:0} MB of {totalMb:0} MB)";
        }

        return $"Downloading Dabbler {latestVersion}… {downloadedMb:0} MB";
    }

    /// <summary>Compact banner form: "Downloading {latest}… {n}%" (or "… {x} MB" when the size is unknown).</summary>
    public static string FormatBannerDownloadProgress(string latestVersion, ulong downloadedBytes, ulong? totalBytes)
    {
        if (totalBytes is { } total && total > 0)
        {
            var percent = (int)Math.Clamp(Math.Floor(downloadedBytes * 100d / total), 0d, 100d);
            return $"Downloading {latestVersion}… {percent}%";
        }

        return $"Downloading {latestVersion}… {Math.Round(downloadedBytes / BytesPerMegabyte):0} MB";
    }

    private static string FormatBannerDownloadProgress(AppUpdateState.Downloading state) =>
        FormatBannerDownloadProgress(state.Info.LatestVersion, state.DownloadedBytes, ResolveTotalBytes(state));

    private static string FormatDownloadProgress(AppUpdateState.Downloading state) =>
        FormatDownloadProgress(state.Info.LatestVersion, state.DownloadedBytes, ResolveTotalBytes(state));

    private static ulong? ResolveTotalBytes(AppUpdateState.Downloading state)
    {
        var total = state.TotalBytes ?? state.Info.AssetSize;
        return total is > 0 ? total : null;
    }

    private void OpenUrl(string url)
    {
        if (!string.IsNullOrWhiteSpace(url))
        {
            _host?.OpenUrl(url);
        }
    }
}
