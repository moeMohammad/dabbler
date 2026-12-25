using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.Abstractions;

/// <summary>
/// UI-framework-agnostic contract mirroring <c>DownloaderClient</c> from
/// <c>docs/specs/FFI_CONTRACT.md</c>. Implemented in the WinUI app by adapting
/// the generated <c>UniversalDownloader.Native.DownloaderClient</c>.
/// </summary>
public interface IDownloaderClient : IDisposable
{
    /// <summary>
    /// Raised on the UI thread when <c>downloader-core</c> emits an event.
    /// </summary>
    event Action<DownloaderEvent>? EventReceived;

    // Validation & Discovery
    DownloadTarget? DetectTarget(string url);
    IReadOnlyList<BrowserInfo> SupportedBrowsers();

    // Settings
    AppSettingsDto GetSettings();
    AppSettingsDto UpdateSettings(AppSettingsDto settings);
    string SetOutputDir(string outputDir);

    // Downloads & Queue
    JobSnapshot EnqueueDownload(DownloadRequestDto request);
    IReadOnlyList<JobSnapshot> ListJobs();
    JobSnapshot? GetJob(string jobId);
    void CancelJob(string jobId);
    JobSnapshot RetryJob(string jobId);
    JobSnapshot RetryJobWithCookies(string jobId, CookieConfig cookies);
    void RemoveJob(string jobId);
    void ClearFinishedJobs();

    // History
    IReadOnlyList<HistoryEntryDto> ListHistory(uint limit);
    void DeleteHistoryEntry(string id);
    void ClearHistory();

    // Sidecars / Tools
    SidecarStatusDto GetSidecarStatus();
    void RefreshSidecars();
    void TriggerYtDlpUpdate();

    // App Self-Update (docs/specs/APP_UPDATES.md §4)
    string CurrentAppVersion();
    AppUpdateState GetAppUpdateState();

    /// <summary>Idempotent; call once after the main window is shown.</summary>
    void StartAutomaticAppUpdateChecks();

    /// <summary>Non-blocking; the result arrives as <see cref="DownloaderEvent.AppUpdateStateChanged"/>.</summary>
    void CheckForAppUpdate(bool userInitiated);

    /// <summary>Non-blocking. Throws <see cref="DownloaderException"/> (<see cref="DownloaderErrorKind.UpdateBlocked"/>) when not allowed.</summary>
    void DownloadAppUpdate();

    /// <summary>
    /// BLOCKING — never call on the UI thread. On success the app must shut down the core and exit.
    /// Throws <see cref="DownloaderException"/> (<see cref="DownloaderErrorKind.UpdateBlocked"/>) while downloads are active.
    /// </summary>
    AppUpdateInstallResult InstallAppUpdate();

    void SkipAppUpdateVersion(string version);

    // Lifecycle
    void Shutdown();
}
